# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compila o boot classpath do ART do fonte e converte cada jar para DEX (Degrau 0, D0.3b).

Sem o sistema de build do AOSP: as listas de fontes vêm dos Android.bp (blueprint.py), todos os
fontes compilam juntos numa só chamada do javac como o módulo `java.base` (como o `core-all` do
AOSP, que existe porque `core-oj`, `core-libart` e os demais se referem uns aos outros), e as
classes resultantes são repartidas entre os jars pelo arquivo de origem de cada classe (atributo
`SourceFile` mais o pacote). Cada jar vira DEX pelo `d8`.

Anotações que só servem para compilar (`android.annotation`, `android.compat.annotation`) e o
`module-info` não entram em jar nenhum, como no AOSP, que as remove com jarjar.

Fontes gerados por regras do AOSP (genrule) vêm prontos do build nativo, em --gerado: o
`NativeConstants`, o `StaticBlocklist` e o `ConscryptStatsLog` do Conscrypt
(compilacao/CMakeLists.txt).

Uso: boot_classpath.py --raiz AOSP --saida DIR --gerado DIR --javac JAVAC --d8 D8
         --release R [--release R...]
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
import zipfile
from dataclasses import dataclass, field
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import aconfig
import arquivo_de_classe
import blueprint

ARQUIVOS_BP = (
    "libcore/JavaLibrary.bp",
    "libcore/openjdk_java_files.bp",
    "libcore/non_openjdk_java_files.bp",
    "external/okhttp/Android.bp",
    "external/bouncycastle/Android.bp",
    "external/apache-xml/Android.bp",
    "external/icu/android_icu4j/Android.bp",
    "external/conscrypt/Android.bp",
)
MODULE_INFO = "libcore/luni/src/module/java/module-info.java"
ANOTACOES_SO_PARA_COMPILAR = (
    "frameworks/libs/modules-utils/java/android/annotation/FlaggedApi.java",
    "frameworks/libs/modules-utils/java/android/annotation/IntDef.java",
    "frameworks/libs/modules-utils/java/android/annotation/NonNull.java",
    "frameworks/libs/modules-utils/java/android/annotation/Nullable.java",
    "frameworks/libs/modules-utils/java/android/annotation/SystemApi.java",
    "frameworks/libs/modules-utils/java/android/annotation/TestApi.java",
    "frameworks/libs/modules-utils/java/android/annotation/UserIdInt.java",
)
PASTA_DAS_ANOTACOES_DE_COMPATIBILIDADE = "tools/platform-compat/java/android/compat/annotation"


@dataclass
class Jar:
    nome: str
    modulos: tuple[str, ...]
    flags: tuple[tuple[str, str], ...] = ()
    recursos: tuple[tuple[str, str], ...] = ()
    gerados: tuple[tuple[str, str], ...] = ()
    fontes: list[str] = field(default_factory=list)


# Os jars do boot classpath de hospedeiro do ART (art/build/Android.common_path.mk).
# `flags` são os pacotes do aconfig que o jar embute (static_libs dos Android.bp); `recursos` são
# pares (pasta, padrão) de java_resources, relativos à raiz; `gerados` liga cada regra do AOSP que
# gera fonte Java ao arquivo que o build nativo gravou em --gerado.
JARS = (
    Jar(
        "core-oj",
        ("core_oj_java_files",),
        recursos=(
            ("libcore/luni/src/main/java", "java/util/logging/logging.properties"),
            ("libcore/luni/src/main/java", "java/security/security.properties"),
            ("libcore/ojluni/src/main/resources", "**/*"),
        ),
    ),
    Jar(
        "core-libart",
        ("core_libart_java_files",),
        flags=(
            ("art/build/flags/art-flags.aconfig", "com.android.art.flags"),
            ("libcore/libcore.aconfig", "com.android.libcore"),
        ),
    ),
    Jar("okhttp", ("okhttp_impl_files",)),
    Jar("bouncycastle", ("bouncycastle_java_files",)),
    Jar(
        "apache-xml",
        ("apache-xml",),
        recursos=(("external/apache-xml/src/main/java", "**/*"),),
    ),
    Jar(
        "core-icu4j",
        ("android_icu4j_repackaged_src_files", "libcore_icu_bridge_src_files"),
        flags=(("external/icu/icu.aconfig", "com.android.icu"),),
        recursos=(("external/icu/android_icu4j/resources", "**/*"),),
    ),
    Jar(
        "conscrypt",
        ("conscrypt_java_files", "conscrypt_public_api_files", "conscrypt-statslog-java"),
        flags=(
            ("external/conscrypt/conscrypt.aconfig", "com.android.org.conscrypt.flags"),
            ("external/conscrypt/networksecurity.aconfig", "com.android.org.conscrypt.net.flags"),
        ),
        gerados=(
            ("conscrypt_generated_constants", "com/android/org/conscrypt/NativeConstants.java"),
            ("conscrypt_generated_blocklist", "com/android/org/conscrypt/StaticBlocklist.java"),
            (
                "conscrypt-statslog-java-gen",
                "com/android/org/conscrypt/metrics/ConscryptStatsLog.java",
            ),
        ),
    ),
)
EXTENSOES_FORA_DOS_RECURSOS = (".java", ".src", ".html", ".bp", ".mk")


class ErroDeBootClasspath(Exception):
    pass


def ler_classe(dados: bytes) -> tuple[str | None, set[str]]:
    """Valor do atributo SourceFile de um arquivo de classe (None se não houver) e as classes que
    ele referencia no pool de constantes, em nome interno (`java/lang/Object`)."""
    try:
        classe = arquivo_de_classe.ler(dados)
    except arquivo_de_classe.ErroDeArquivoDeClasse as erro:
        raise ErroDeBootClasspath(str(erro)) from erro
    return classe.origem, set(classe.classes_referenciadas)


def indice_de_origem(jars: tuple[Jar, ...]) -> dict[str, list[tuple[str, str]]]:
    """Nome do arquivo-fonte -> [(caminho, jar)], para achar o jar de cada classe."""
    indice: dict[str, list[tuple[str, str]]] = {}
    for jar in jars:
        for fonte in jar.fontes:
            indice.setdefault(Path(fonte).name, []).append((fonte, jar.nome))
    return indice


def jar_da_classe(
    relativo: str, origem: str, indice: dict[str, list[tuple[str, str]]]
) -> str | None:
    """Jar de uma classe compilada (`pacote/Classe.class`), pelo arquivo de origem. None quando a
    origem é um fonte que não vai para jar nenhum (anotações só de compilação, module-info)."""
    pacote = str(Path(relativo).parent)
    sufixo = f"/{pacote}/{origem}" if pacote != "." else f"/{origem}"
    candidatos = {jar for caminho, jar in indice.get(origem, []) if caminho.endswith(sufixo)}
    if len(candidatos) > 1:
        raise ErroDeBootClasspath(f"{relativo}: origem {origem} em mais de um jar: {candidatos}")
    return candidatos.pop() if candidatos else None


def recursos_do_jar(raiz: Path, jar: Jar) -> list[tuple[Path, str]]:
    recursos = []
    for pasta, padrao in jar.recursos:
        base = raiz / pasta
        for caminho in sorted(base.glob(padrao)):
            if caminho.is_file() and not caminho.name.endswith(EXTENSOES_FORA_DOS_RECURSOS):
                recursos.append((caminho, caminho.relative_to(base).as_posix()))
    return recursos


def gerar_flags(raiz: Path, jar: Jar, releases: list[str], saida: Path) -> list[str]:
    gerados = []
    for declaracoes, pacote in jar.flags:
        valores = [raiz / "build/release/aconfig" / r / pacote for r in releases]
        carregado = aconfig.carregar(raiz / declaracoes, valores)
        if carregado.nome != pacote:
            raise ErroDeBootClasspath(f"{declaracoes} declara {carregado.nome}, esperado {pacote}")
        destino = saida / Path(*pacote.split(".")) / "Flags.java"
        destino.parent.mkdir(parents=True, exist_ok=True)
        destino.write_text(aconfig.gerar_java(carregado))
        gerados.append(str(destino))
    return gerados


def fontes_do_jar(
    projeto: blueprint.Projeto, raiz: Path, gerado: Path, jar: Jar, contexto: blueprint.Contexto
) -> list[str]:
    """Fontes Java dos módulos de um jar, com cada referência a regra geradora trocada pelo arquivo
    que o build nativo gravou para ela."""
    gerados = dict(jar.gerados)
    fontes = []
    for modulo in jar.modulos:
        arquivos, referencias = projeto.fontes(modulo, "static", contexto)
        fontes += [str(raiz / f) for f in arquivos]
        for referencia in referencias:
            if referencia not in gerados:
                raise ErroDeBootClasspath(f"{jar.nome}: {modulo} usa {referencia}, sem regra aqui")
            arquivo = gerado / gerados[referencia]
            if not arquivo.is_file():
                raise ErroDeBootClasspath(f"{arquivo} não existe: rode scripts/compilar-art antes")
            fontes.append(str(arquivo))
    return fontes


def compilar(argumentos: argparse.Namespace) -> None:
    raiz: Path = argumentos.raiz.resolve()
    saida: Path = argumentos.saida.resolve()
    if saida.exists():
        shutil.rmtree(saida)
    classes = saida / "classes"
    classes.mkdir(parents=True)

    projeto = blueprint.Projeto(raiz)
    for arquivo in ARQUIVOS_BP:
        projeto.ler(arquivo)
    contexto = blueprint.Contexto()
    gerados = saida / "gerado"
    fontes_por_caminho: dict[str, str] = {}
    for jar in JARS:
        jar.fontes = fontes_do_jar(projeto, raiz, argumentos.gerado.resolve(), jar, contexto)
        jar.fontes += gerar_flags(raiz, jar, argumentos.release, gerados)
        for fonte in jar.fontes:
            if fonte in fontes_por_caminho:
                raise ErroDeBootClasspath(f"{fonte} em {fontes_por_caminho[fonte]} e {jar.nome}")
            fontes_por_caminho[fonte] = jar.nome

    so_para_compilar = [str(raiz / MODULE_INFO)]
    so_para_compilar += [str(raiz / f) for f in ANOTACOES_SO_PARA_COMPILAR]
    so_para_compilar += [
        str(p) for p in sorted((raiz / PASTA_DAS_ANOTACOES_DE_COMPATIBILIDADE).glob("*.java"))
    ]
    lista = saida / "fontes.txt"
    lista.write_text("".join(f"{f}\n" for f in [*fontes_por_caminho, *so_para_compilar]))
    print(f"javac: {len(fontes_por_caminho)} fontes do boot classpath")
    subprocess.run(
        [
            argumentos.javac,
            "-J-Xmx4g",
            "--system=none",
            "-source",
            "21",
            "-target",
            "21",
            "-encoding",
            "UTF-8",
            "-proc:none",
            # Como no build do AOSP: concatenação de strings sem invokedynamic (o libcore não traz
            # StringConcatFactory) e sem pontes duplicadas.
            "-XDstringConcat=inline",
            "-XDskipDuplicateBridges=true",
            "-nowarn",
            "-Xmaxerrs",
            "50",
            "-g",
            "-d",
            str(classes),
            f"@{lista}",
        ],
        check=True,
    )

    indice = indice_de_origem(JARS)
    por_jar: dict[str, list[Path]] = {jar.nome: [] for jar in JARS}
    sem_jar = 0
    referenciadas: dict[str, str] = {}
    definidas = set()
    for arquivo in sorted(classes.rglob("*.class")):
        relativo = arquivo.relative_to(classes).as_posix()
        origem, referencias = ler_classe(arquivo.read_bytes())
        definidas.add(relativo[: -len(".class")])
        for referencia in referencias:
            referenciadas.setdefault(referencia, relativo)
        if origem is None:
            raise ErroDeBootClasspath(f"{relativo}: sem atributo SourceFile")
        jar = jar_da_classe(relativo, origem, indice)
        if jar is None:
            sem_jar += 1
            continue
        por_jar[jar].append(arquivo)
    print(f"classes só de compilação, fora dos jars: {sem_jar}")
    externas = sorted(r for r in referenciadas if r not in definidas)
    if externas:
        exemplos = ", ".join(f"{r} (em {referenciadas[r]})" for r in externas[:5])
        raise ErroDeBootClasspath(f"classes referenciadas sem definição: {exemplos}")

    jars_de_classes = saida / "jar"
    dex = saida / "dex"
    jars_de_classes.mkdir()
    dex.mkdir()
    for jar in JARS:
        destino = jars_de_classes / f"{jar.nome}.jar"
        recursos = recursos_do_jar(raiz, jar)
        with zipfile.ZipFile(destino, "w", zipfile.ZIP_DEFLATED) as pacote:
            for arquivo in por_jar[jar.nome]:
                pacote.write(arquivo, arquivo.relative_to(classes).as_posix())
            for caminho, nome in recursos:
                pacote.write(caminho, nome)
        print(f"{jar.nome}: {len(por_jar[jar.nome])} classes, {len(recursos)} recursos")
    for jar in JARS:
        outros = [str(jars_de_classes / f"{o.nome}.jar") for o in JARS if o.nome != jar.nome]
        comando = [argumentos.d8, "--release", "--min-api", str(argumentos.min_api)]
        comando += ["--thread-count", str(argumentos.threads)]
        for outro in outros:
            comando += ["--classpath", outro]
        comando += [
            "--output",
            str(dex / f"{jar.nome}.jar"),
            str(jars_de_classes / f"{jar.nome}.jar"),
        ]
        subprocess.run(comando, check=True)
        _copiar_recursos(jars_de_classes / f"{jar.nome}.jar", dex / f"{jar.nome}.jar")
        print(f"d8: {jar.nome}.jar")


def _copiar_recursos(origem: Path, destino: Path) -> None:
    """O d8 grava só os DEX no jar de saída; os recursos Java vão junto, como no AOSP. A
    hora é sempre a mesma: o jar é igual em todo build, e quem atualiza o Runtime não o baixa de
    novo à toa."""
    with zipfile.ZipFile(origem) as entrada, zipfile.ZipFile(destino, "a") as saida:
        existentes = set(saida.namelist())
        for nome in entrada.namelist():
            if not nome.endswith(".class") and not nome.endswith("/") and nome not in existentes:
                info = zipfile.ZipInfo(nome, date_time=(1980, 1, 1, 0, 0, 0))
                saida.writestr(info, entrada.read(nome))


def main(argumentos: list[str] | None = None) -> int:
    analisador = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    analisador.add_argument("--raiz", type=Path, required=True)
    analisador.add_argument("--saida", type=Path, required=True)
    analisador.add_argument("--javac", required=True)
    analisador.add_argument("--d8", required=True)
    analisador.add_argument("--gerado", type=Path, required=True)
    analisador.add_argument("--release", action="append", required=True)
    analisador.add_argument("--min-api", type=int, default=36)
    analisador.add_argument("--threads", type=int, default=4)
    opcoes = analisador.parse_args(argumentos)
    try:
        compilar(opcoes)
    except (ErroDeBootClasspath, blueprint.ErroDeBlueprint, aconfig.ErroDeAconfig) as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 2
    except subprocess.CalledProcessError as erro:
        print(f"ERRO: {erro.cmd[0]} saiu com {erro.returncode}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
