# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Framework do Android 16 em DEX para o boot classpath do ART (Degrau B, B.1; ADR 0006).

O framework vem do `android-all` do Robolectric, que traz também cópias de partes do boot
classpath que o projeto compila do fonte (`core-libart`, ICU4J, Conscrypt, OkHttp), de outra
versão do Android 16. A separação é por pacote: cada pacote pertence a um módulo só, e todo pacote
que o boot classpath compilado define vem inteiro dele. Ficam fora do framework as classes do
`android-all` nesses pacotes, com o mesmo nome de uma compilada ou não.

Um recurso Java pertence ao pacote mais próximo acima dele que tenha classes, e só entra se esse
pacote for do framework. Os dados dos tipos de arquivo (`res/*.mime.types`) ficam fora da pasta da
classe que os lê e entram pelo nome. Com isso ficam fora os recursos dos pacotes do boot classpath
(os dados do ICU4J em `android/icu/impl/data`) e tudo o mais que o `android-all` traz fora de pacote
de classe: o `framework-res` (`res/`, `assets/`, `resources.arsc`, `AndroidManifest.xml`), o
`build.prop`, os dados do ICU4C e de fuso horário, os de hifenização, e a `libandroid_runtime`
pré-compilada em `native/`, que o ADR 0006 deixa fora do Runtime.

As referências do framework a classes (no pool de constantes e nos descritores), campos e métodos
de pacotes do boot classpath são resolvidas contra as classes compiladas, como na resolução da JVM
e do ART (a classe, as superclasses e as interfaces, com o controle de acesso): o que não resolve
vai para `referencias-sem-definicao.txt`, uma linha por alvo, com quem o cita.

O `framework-res` que o `android-all` traz já compilado (`resources.arsc`, `AndroidManifest.xml`,
`res/` e `assets/` em formato binário) sai também, como o APK de recursos do sistema que o
`AssetManager` abre (`framework-res.apk`, B.4).

As chamadas de rastreamento da fila de mensagens saem (`rastreamento.py`), e também as peças cuja
licença está fora do G1 (`FORA_DO_G1`; docs/pesquisa/licencas-do-pacote.md).

O jar de DEX e o APK de recursos saem com as entradas sem compressão e alinhadas a 4 bytes, para o
ART mapear cada DEX do próprio arquivo em vez de extraí-lo para a memória (`DexFileLoader` no
libdexfile), e o `libandroidfw` mapear o `resources.arsc`.

Uso: framework.py --android-all JAR --boot-classpath DIR --saida DIR --d8 D8 [--threads N]
"""

from __future__ import annotations

import argparse
import shutil
import struct
import subprocess
import sys
import zipfile
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import arquivo_de_classe as ac
import rastreamento

# Os jars do boot classpath compilado do fonte (compilacao/ferramentas/boot_classpath.py).
JARS_DO_BOOT_CLASSPATH = (
    "core-oj",
    "core-libart",
    "okhttp",
    "bouncycastle",
    "apache-xml",
    "core-icu4j",
    "conscrypt",
)
ALINHAMENTO_DO_DEX = 4
ENTRADAS_DO_FRAMEWORK_RES = ("resources.arsc", "AndroidManifest.xml")
PASTAS_DO_FRAMEWORK_RES = ("res/", "assets/")
# Os dados do mapa de tipos de arquivo, que o módulo mimemap do AOSP põe no framework.jar, ao lado
# da classe que os lê (android.content.type.DefaultMimeMapFactory).
DADOS_DO_MIMEMAP = tuple(f"res/{nome}.mime.types" for nome in ("debian", "android", "vendor"))
# O que o android-all traz sob licença fora da lista do G1 (docs/guardrails.md), pelo começo do
# nome. Só o system_server as cita, que o Runtime não roda, ou ninguém.
FORA_DO_G1 = {
    "javax/annotation/concurrent/": "CC-BY-2.5 (anotações do JCIP, no jsr305)",
    "android/net/connectivity/javax/annotation/concurrent/": "CC-BY-2.5 (outra cópia delas)",
    "com/android/server/permission/": "BSL-1.0 (kotlin.math, na cópia do Kotlin deste serviço)",
    "org/apache/commons/math/": "Minpack (o ajuste de curvas, com cláusula de propaganda)",
    "android/media/internal/guava_thirdparty/": "MPL-2.0 na origem dos dados (Public Suffix List)",
    "android/media/internal/guava_common/net/InternetDomainName": "só serve à lista acima",
    "android/media/internal/guava_common/net/HostSpecifier": "só serve à lista acima",
}
# Campo extra de alinhamento do Android (o que o zipalign e o apksigner gravam): identificador,
# tamanho dos dados, alinhamento pedido, e o enchimento.
CAMPO_DE_ALINHAMENTO = 0xD935
POLIMORFICOS_DE_ASSINATURA = ("java/lang/invoke/MethodHandle", "java/lang/invoke/VarHandle")
ACC_VARARGS = 0x0080
ACC_NATIVE = 0x0100


class ErroDeFramework(Exception):
    pass


@dataclass(frozen=True)
class ClasseFora:
    nome: str
    jar: str
    mesmo_nome: bool


def pacote(nome: str) -> str:
    return nome.rpartition("/")[0]


def pacotes_do_boot_classpath(classes_por_jar: dict[str, set[str]]) -> dict[str, str]:
    """Pacote -> jar (ou jars, unidos por `+`) do boot classpath que o define. No libcore há
    pacotes repartidos entre jars, como `java/lang` em `core-oj` e `core-libart`."""
    jars: dict[str, set[str]] = {}
    for jar, classes in classes_por_jar.items():
        for nome in classes:
            jars.setdefault(pacote(nome), set()).add(jar)
    return {p: "+".join(sorted(j, key=JARS_DO_BOOT_CLASSPATH.index)) for p, j in jars.items()}


def _pacote_do_recurso(entrada: str, com_classes: set[str]) -> str | None:
    pasta = pacote(entrada)
    while pasta:
        if pasta in com_classes:
            return pasta
        pasta = pacote(pasta)
    return None


def separar(
    entradas: list[str], pacotes: dict[str, str], compiladas: dict[str, str]
) -> tuple[list[str], list[str], list[ClasseFora]]:
    """Reparte as entradas do android-all em classes do framework, recursos do framework e
    classes que ficam fora, com o jar do boot classpath que vale no lugar delas (`pacotes` dá o
    jar de cada pacote do boot classpath, `compiladas` o de cada classe compilada)."""
    classes: list[str] = []
    fora: list[ClasseFora] = []
    possiveis_recursos: list[str] = []
    pacotes_do_framework: set[str] = set()
    for entrada in entradas:
        if entrada.endswith("/"):
            continue
        if not entrada.endswith(".class"):
            possiveis_recursos.append(entrada)
            continue
        nome = entrada[: -len(".class")]
        dono = pacotes.get(pacote(nome))
        if dono is None:
            classes.append(entrada)
            pacotes_do_framework.add(pacote(nome))
        else:
            fora.append(ClasseFora(nome, compiladas.get(nome, dono), nome in compiladas))
    com_classes = pacotes_do_framework | set(pacotes)
    recursos = [
        entrada
        for entrada in possiveis_recursos
        if entrada in DADOS_DO_MIMEMAP
        or _pacote_do_recurso(entrada, com_classes) in pacotes_do_framework
    ]
    return classes, recursos, fora


def sem_as_pecas_fora_do_g1(entradas: list[str]) -> list[str]:
    return [entrada for entrada in entradas if not entrada.startswith(tuple(FORA_DO_G1))]


def conferir_pecas_fora_do_g1(entradas: list[str]) -> None:
    """Uma peça que sumiu do android-all pode ter mudado de nome e voltado ao framework."""
    ausentes = [p for p in FORA_DO_G1 if not any(e.startswith(p) for e in entradas)]
    if ausentes:
        raise ErroDeFramework(f"peças fora do G1 que o android-all não traz: {ausentes}")


def do_framework_res(entrada: str) -> bool:
    return entrada in ENTRADAS_DO_FRAMEWORK_RES or (
        entrada.startswith(PASTAS_DO_FRAMEWORK_RES)
        and not entrada.endswith("/")
        and entrada not in DADOS_DO_MIMEMAP
    )


class Resolvedor:
    """Resolução de referências simbólicas contra um conjunto de classes (JVMS 5.4.3 e 5.4.4)."""

    def __init__(self, classes: dict[str, ac.Classe]) -> None:
        self.classes = classes
        self._membros = {
            nome: {(m.campo, m.nome, m.descritor): m for m in classe.membros}
            for nome, classe in classes.items()
        }

    def ancestrais(self, nome: str) -> list[str]:
        """A classe, as superclasses e todas as superinterfaces, em largura, sem repetição."""
        vistos: list[str] = []
        pendentes = [nome]
        while pendentes:
            atual = pendentes.pop(0)
            if atual in vistos or atual not in self.classes:
                continue
            vistos.append(atual)
            classe = self.classes[atual]
            if classe.superclasse:
                pendentes.append(classe.superclasse)
            pendentes.extend(classe.interfaces)
        return vistos

    def membro(self, referencia: ac.ReferenciaAMembro) -> tuple[str, ac.Membro] | None:
        chave = (referencia.campo, referencia.nome, referencia.descritor)
        ancestrais = self.ancestrais(referencia.dono)
        if not referencia.campo and self.classes[referencia.dono].interface:
            ancestrais.append("java/lang/Object")
        for nome in ancestrais:
            membro = self._membros.get(nome, {}).get(chave)
            if membro is not None:
                return nome, membro
        if not referencia.campo and referencia.dono in POLIMORFICOS_DE_ASSINATURA:
            for membro in self.classes[referencia.dono].membros:
                nativo_variadico = ACC_NATIVE | ACC_VARARGS
                polimorfico = membro.acesso & nativo_variadico == nativo_variadico
                if not membro.campo and membro.nome == referencia.nome and polimorfico:
                    return referencia.dono, membro
        return None


def _acessivel(de: str, dono: str, membro: ac.Membro) -> bool:
    if membro.acesso & ac.ACC_PUBLIC:
        return True
    if membro.acesso & ac.ACC_PRIVATE:
        return de.partition("$")[0] == dono.partition("$")[0]
    if membro.acesso & ac.ACC_PROTECTED:
        return True
    return pacote(de) == pacote(dono)


def _descrever(referencia: ac.ReferenciaAMembro) -> str:
    if referencia.campo:
        return f"campo {referencia.dono}.{referencia.nome}:{referencia.descritor}"
    return f"método {referencia.dono}.{referencia.nome}{referencia.descritor}"


def referencias_sem_definicao(
    framework: dict[str, ac.Classe], boot: dict[str, ac.Classe], pacotes: dict[str, str]
) -> dict[str, set[str]]:
    """Alvo que não resolve -> classes do framework que o citam, para toda referência do framework a
    pacote do boot classpath: classe ausente, membro ausente, membro inacessível, ou método citado
    com o tipo errado de dono (de classe numa interface ou o contrário)."""
    resolvedor = Resolvedor(boot)
    problemas: dict[str, set[str]] = {}

    def anotar(alvo: str, de: str) -> None:
        problemas.setdefault(alvo, set()).add(de)

    for nome, classe in framework.items():
        for referenciada in classe.classes_referenciadas | classe.tipos_dos_descritores:
            if pacote(referenciada) in pacotes and referenciada not in boot:
                anotar(f"classe {referenciada}", nome)
        for referencia in classe.referencias_a_membros:
            dono = referencia.dono
            if dono.startswith("[") or pacote(dono) not in pacotes or dono not in boot:
                continue
            if not referencia.campo and referencia.de_interface != boot[dono].interface:
                tipo = "interface" if referencia.de_interface else "classe"
                anotar(f"{_descrever(referencia)} citado como de {tipo}", nome)
                continue
            achado = resolvedor.membro(referencia)
            if achado is None:
                anotar(_descrever(referencia), nome)
            elif not _acessivel(nome, *achado):
                anotar(f"{_descrever(referencia)} inacessível", nome)
    return problemas


def gravar_alinhado(origem: Path, destino: Path) -> None:
    """Copia o jar do d8 com cada entrada sem compressão e o início dos dados alinhado a
    ALINHAMENTO_DO_DEX bytes, pelo campo extra de alinhamento do Android."""
    with (
        zipfile.ZipFile(origem) as entrada,
        open(destino, "wb") as arquivo,
        zipfile.ZipFile(arquivo, "w", zipfile.ZIP_STORED) as saida,
    ):
        for nome in sorted(entrada.namelist()):
            dados = entrada.read(nome)
            info = zipfile.ZipInfo(nome, date_time=(1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_STORED
            inicio = arquivo.tell() + 30 + len(nome.encode()) + 6
            enchimento = -inicio % ALINHAMENTO_DO_DEX
            info.extra = struct.pack(
                "<HHH", CAMPO_DE_ALINHAMENTO, 2 + enchimento, ALINHAMENTO_DO_DEX
            ) + bytes(enchimento)
            saida.writestr(info, dados)


def ler_classes_do_jar(caminho: Path) -> dict[str, ac.Classe]:
    classes = {}
    with zipfile.ZipFile(caminho) as jar:
        for entrada in jar.namelist():
            if entrada.endswith(".class"):
                classe = ac.ler(jar.read(entrada))
                classes[classe.nome] = classe
    return classes


def compilar(opcoes: argparse.Namespace) -> None:
    saida: Path = opcoes.saida.resolve()
    if saida.exists():
        shutil.rmtree(saida)
    saida.mkdir(parents=True)

    boot: dict[str, ac.Classe] = {}
    classes_por_jar: dict[str, set[str]] = {}
    jars_do_boot = []
    for jar in JARS_DO_BOOT_CLASSPATH:
        caminho = opcoes.boot_classpath / f"{jar}.jar"
        if not caminho.is_file():
            raise ErroDeFramework(f"{caminho} não existe: rode scripts/compilar-boot-classpath")
        classes = ler_classes_do_jar(caminho)
        boot.update(classes)
        classes_por_jar[jar] = set(classes)
        jars_do_boot.append(caminho)
    pacotes = pacotes_do_boot_classpath(classes_por_jar)

    jar_de_classes = saida / "classes.jar"
    framework: dict[str, ac.Classe] = {}
    with zipfile.ZipFile(opcoes.android_all) as android_all:
        jar_de_cada_classe = {n: jar for jar, nomes in classes_por_jar.items() for n in nomes}
        entradas = android_all.namelist()
        conferir_pecas_fora_do_g1(entradas)
        classes, recursos, fora = separar(
            sem_as_pecas_fora_do_g1(entradas), pacotes, jar_de_cada_classe
        )
        rastreamento.conferir_opcao(android_all.read(f"{rastreamento.OPCOES}.class"))
        rastreadas = {f"{nome}.class" for nome in rastreamento.COMANDOS}
        if not rastreadas <= set(classes):
            raise ErroDeFramework(f"faltam no framework: {rastreadas - set(classes)}")
        with zipfile.ZipFile(jar_de_classes, "w", zipfile.ZIP_DEFLATED) as destino:
            for entrada in classes:
                dados = android_all.read(entrada)
                if entrada in rastreadas:
                    dados = rastreamento.retirar(dados)
                classe = ac.ler(dados)
                framework[classe.nome] = classe
                destino.writestr(entrada, dados)
        recursos_lidos = {entrada: android_all.read(entrada) for entrada in recursos}
        framework_res = saida / "framework-res.zip"
        with zipfile.ZipFile(framework_res, "w", zipfile.ZIP_STORED) as destino:
            for entrada in android_all.namelist():
                if do_framework_res(entrada):
                    destino.writestr(entrada, android_all.read(entrada))
    gravar_alinhado(framework_res, saida / "framework-res.apk")
    framework_res.unlink()

    with open(saida / "fora-do-framework.txt", "w") as relatorio:
        for classe_fora in sorted(fora, key=lambda c: c.nome):
            motivo = "mesmo nome" if classe_fora.mesmo_nome else "pacote"
            relatorio.write(f"{classe_fora.nome}\t{classe_fora.jar}\t{motivo}\n")
    contagem = Counter((c.jar, c.mesmo_nome) for c in fora)
    print(f"framework: {len(classes)} classes, {len(recursos)} recursos")
    print(f"fora do framework: {len(fora)} classes do android-all em pacotes do boot classpath")
    for jar in sorted({j for j, _ in contagem}):
        mesmo_nome, so_pacote = contagem[(jar, True)], contagem[(jar, False)]
        print(f"  {jar}: {mesmo_nome} com o nome de uma compilada, {so_pacote} só no pacote")

    problemas = referencias_sem_definicao(framework, boot, pacotes)
    with open(saida / "referencias-sem-definicao.txt", "w") as relatorio:
        for alvo in sorted(problemas):
            relatorio.write(f"{alvo}\t{' '.join(sorted(problemas[alvo]))}\n")
    print(f"referências do framework ao boot classpath sem definição: {len(problemas)}")

    jar_do_d8 = saida / "d8.jar"
    comando = [opcoes.d8, "--release", "--min-api", str(opcoes.min_api)]
    comando += ["--thread-count", str(opcoes.threads)]
    for caminho in jars_do_boot:
        comando += ["--classpath", str(caminho)]
    comando += ["--output", str(jar_do_d8), str(jar_de_classes)]
    subprocess.run(comando, check=True)
    with zipfile.ZipFile(jar_do_d8, "a") as jar:
        for entrada, dados in recursos_lidos.items():
            jar.writestr(entrada, dados)
    dex = saida / "dex"
    dex.mkdir()
    gravar_alinhado(jar_do_d8, dex / "framework.jar")
    jar_do_d8.unlink()
    print("d8: framework.jar")


def main(argumentos: list[str] | None = None) -> int:
    analisador = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    analisador.add_argument("--android-all", type=Path, required=True)
    analisador.add_argument("--boot-classpath", type=Path, required=True)
    analisador.add_argument("--saida", type=Path, required=True)
    analisador.add_argument("--d8", required=True)
    analisador.add_argument("--min-api", type=int, default=36)
    analisador.add_argument("--threads", type=int, default=4)
    opcoes = analisador.parse_args(argumentos)
    try:
        compilar(opcoes)
    except (
        ErroDeFramework,
        ac.ErroDeArquivoDeClasse,
        rastreamento.ErroDeRastreamento,
    ) as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 2
    except subprocess.CalledProcessError as erro:
        print(f"ERRO: {erro.cmd[0]} saiu com {erro.returncode}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
