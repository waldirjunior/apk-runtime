# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Executor do subconjunto dos testes do próprio ART da meta D0.7 do Degrau 0
(tests/degrau-0-art-macos/subconjunto-d0.7.txt), fora do build do AOSP.

Run-tests: cada um é compilado como o run_test_build.py do AOSP faz por padrão (javac -source e
-target 1.8 contra o boot classpath de compilação dos run-tests, art-run-test-bootclasspath; d8
--min-api 26 com esse boot classpath como biblioteca) e roda como o default_run.py roda no
hospedeiro sem o JIT: dalvikvm, as opções de JNI e de VM do run-test, o argumento
de biblioteca de teste e ANDROID_LOG_TAGS=*:i. A saída padrão e a de erro, esta sem as linhas de
log abaixo de E (o filtro do default_run.py), são comparadas com expected-stdout.txt e
expected-stderr.txt, como o run-test faz.

Gtests: cada arquivo de teste da lista roda pelo executável art_libartbase_tests, compilado em
saida/art/build/, com o filtro de gtest das suítes definidas no arquivo e o executor isolado do
gtest_extras (um processo por caso). O ambiente é o que os testes de hospedeiro do ART esperam de
uma árvore do AOSP: ANDROID_BUILD_TOP, OUT_DIR, ANDROID_HOST_OUT e ANDROID_ROOT numa raiz montada em
saida/testes-art/raiz, com o boot classpath em apex/<módulo>/javalib, como o "m art-host-tests"
instala, e as raízes do ART, do i18n e do tzdata.

Todo teste roda num grupo de processos próprio, morto inteiro quando vence o prazo.

    scripts/subconjunto_art.py [--so run-test|gtest] [--modo MODO]... [NOME...]
                              roda e imprime o resultado e o tempo de cada teste, nos modos de MODOS
"""

from __future__ import annotations

import argparse
import concurrent.futures
import dataclasses
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable, Iterable
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
LISTA = RAIZ / "tests" / "degrau-0-art-macos" / "subconjunto-d0.7.txt"
TESTES_DO_ART = RAIZ / "fontes" / "aosp" / "art" / "test"
FONTES_DO_ART = RAIZ / "fontes" / "aosp" / "art"
CONSTRUCAO_NATIVA = RAIZ / "saida" / "art" / "build"
BOOT_CLASSPATH_DE_CLASSES = RAIZ / "saida" / "art" / "boot-classpath" / "jar"
CONSTRUCAO = RAIZ / "saida" / "testes-art"
EXECUTAR_ART = RAIZ / "scripts" / "executar-art"
GTESTS = CONSTRUCAO_NATIVA / "art_libartbase_tests"
# O boot classpath é compilado com o JDK 21 (scripts/compilar-boot-classpath), como no AOSP; o
# javac dos run-tests precisa ler essas classes.
JAVAC = Path(os.environ.get("JAVA21_HOME", "/opt/homebrew/opt/openjdk@21")) / "bin" / "javac"

# Os run-tests com instruções que nem o javac nem o d8 geram de Java (invoke-custom,
# const-method-handle e const-method-type): um transformador do próprio teste, com o ASM, as põe nas
# classes compiladas, como o generate-sources e o javac_post.sh fazem no AOSP.
TRANSFORMADORES = {
    "952-invoke-custom": "transformer.IndyTransformer",
    "979-const-method-handle": "transformer.ConstantTransformer",
}
ASM = RAIZ / "fontes" / "maven" / "org.ow2.asm" / "asm-9.6.jar"

# art-run-test-bootclasspath (art/build/apex/Android.bp), sem as anotações só de compilação.
JARS_DE_COMPILACAO = ("core-oj", "core-libart", "okhttp", "bouncycastle", "apache-xml")
# Opções do run-test no hospedeiro (default_run.py); sem imagem nem compilador, ficam de fora as que
# só servem ao dex2oat.
OPCOES_DO_RUN_TEST = (
    "-XjdwpProvider:none",
    "-Xjnigreflimit:512",
    "-Xcheck:jni",
    "-Xnorelocate",
    "-XX:DumpNativeStackOnSigQuit:false",
)
# O --gcstress do run-test: uma coleta em cada ponto novo de alocação.
COM_GCSTRESS = ("-Xgc:gcstress,preverify", "-Xms2m", "-Xmx16m")
# Os modos sem o JIT, a que o pacote volta por opção: o interpretador em montagem, o em C++ e o
# primeiro com o coletor sob pressão. Os do JIT estão em run_tests_do_art.py.
MODOS = {
    "nterp": ("-Xusejit:false",),
    "switch": ("-Xint",),
    "nterp-gcstress": ("-Xusejit:false", *COM_GCSTRESS),
}
# O AOSP também não o roda com gcstress (test/knownfailures.json, b/35800768): ele pede um heap
# maior que o do modo.
SEM_GCSTRESS = "152-dead-large-object"
# O run-test passa a biblioteca de teste como argumento; "arttest" na VM sem depuração.
ARGUMENTOS_DO_RUN_TEST = ("arttest",)
# Linhas de log V, D, I e W (formato do logger do hospedeiro), que o default_run.py tira da saída de
# erro antes de comparar (--diff-min-log-tag E).
LINHA_DE_LOG_ABAIXO_DE_E = re.compile(
    r"[0-9.]+-[0-9.]+ +[0-9.]+:[0-9.]+:[0-9.]+ +[0-9.]+ +[0-9.]+ +(V|D|I|W) [^\n]*\n"
)
SUITE_DE_GTEST = re.compile(r"^\s*(?:TYPED_)?TEST(?:_F|_P)?\(\s*(\w+)\s*,", re.MULTILINE)
RAIZ_DOS_GTESTS = CONSTRUCAO / "raiz"
SAIDA_DO_HOSPEDEIRO = RAIZ_DOS_GTESTS / "out" / "host" / "linux-x86"
# Onde testing.cc procura cada jar do boot classpath (GetDexFileName): o APEX do módulo dono.
APEX_DOS_JARS = {
    "core-oj": "com.android.art",
    "core-libart": "com.android.art",
    "okhttp": "com.android.art",
    "bouncycastle": "com.android.art",
    "apache-xml": "com.android.art",
    "core-icu4j": "com.android.i18n",
    "conscrypt": "com.android.conscrypt",
}
BOOT_CLASSPATH_EM_DEX = RAIZ / "saida" / "art" / "boot-classpath" / "dex"
PRAZO_DE_RUN_TEST_S = 600
# Onde o processo do ART vê os jars dos run-tests e a árvore do AOSP dos gtests (ADR 0012).
RUN_TESTS_NO_ANDROID = "/data/local/tmp/run-tests"
AOSP_NO_ANDROID = "/aosp"
PRAZO_DE_GTEST_S = 600


@dataclasses.dataclass(frozen=True)
class Resultado:
    tipo: str
    nome: str
    passou: bool
    segundos: float
    detalhe: str


def ler_lista() -> list[tuple[str, str]]:
    itens = []
    for linha in LISTA.read_text(encoding="utf-8").splitlines():
        if linha.strip() and not linha.startswith("#"):
            tipo, nome = linha.split("\t")
            itens.append((tipo, nome))
    return itens


def nucleos() -> int:
    return int(os.environ.get("NUCLEOS_MAX", "6"))


def executar_com_prazo(
    comando: list[str],
    prazo_s: int,
    ambiente: dict[str, str] | None = None,
    pasta: Path | None = None,
) -> subprocess.CompletedProcess[str]:
    """Roda o comando num grupo de processos próprio; vencido o prazo, mata o grupo inteiro."""
    with subprocess.Popen(
        comando,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        stdin=subprocess.DEVNULL,
        text=True,
        encoding="utf-8",
        errors="replace",
        env=ambiente,
        cwd=pasta,
        start_new_session=True,
    ) as processo:
        try:
            saida, erro = processo.communicate(timeout=prazo_s)
        except subprocess.TimeoutExpired:
            os.killpg(processo.pid, signal.SIGKILL)
            saida, erro = processo.communicate()
            erro += f"\nprazo de {prazo_s} s vencido"
        return subprocess.CompletedProcess(comando, processo.returncode, saida, erro)


def _rodar(comando: list[str]) -> None:
    resultado = subprocess.run(comando, capture_output=True, text=True, check=False)
    if resultado.returncode != 0:
        raise RuntimeError(f"{comando[0]} falhou:\n{resultado.stdout}{resultado.stderr}")


def jars_de_compilacao() -> list[Path]:
    return [BOOT_CLASSPATH_DE_CLASSES / f"{nome}.jar" for nome in JARS_DE_COMPILACAO]


def transformar(nome: str, destino: Path, compilar: Callable[..., None]) -> None:
    """Compila as classes do run-test, passa cada uma pelo transformador dele e deixa o resultado em
    destino/classes."""
    pasta = TESTES_DO_ART / nome
    transformador, antes, depois = (destino / p for p in ("transformador", "antes", "classes"))
    for p in (transformador, antes):
        p.mkdir()
    ferramentas = sorted((pasta / "util-src").glob("**/*.java"))
    _rodar([str(JAVAC), "-cp", str(ASM), "-d", str(transformador), *(str(p) for p in ferramentas)])
    compilar(antes, "-classpath", str(transformador))
    # O 979 confere o que a VM faz sem a classe MissingType.
    for classe in sorted(p for p in antes.glob("*.class") if p.stem != "MissingType"):
        _rodar(
            [
                *(str(JAVAC.with_name("java")), "-cp", f"{ASM}:{transformador}"),
                *(TRANSFORMADORES[nome], str(classe), str(depois / classe.name)),
            ]
        )


def compilar_run_test(nome: str) -> Path:
    """Compila o run-test para saida/testes-art/run-tests/<nome>/<nome>.jar, de novo só quando um
    fonte ou o boot classpath mudou."""
    fontes = sorted((TESTES_DO_ART / nome / "src").glob("**/*.java"))
    transformado = nome in TRANSFORMADORES
    destino = CONSTRUCAO / "run-tests" / nome
    jar = destino / f"{nome}.jar"
    entradas = [*fontes, *jars_de_compilacao()]
    if jar.is_file() and jar.stat().st_mtime >= max(p.stat().st_mtime for p in entradas):
        return jar
    classes = destino / "classes"
    if destino.exists():
        subprocess.run(["rm", "-rf", str(destino)], check=True)
    classes.mkdir(parents=True)
    bootclasspath = ":".join(str(p) for p in jars_de_compilacao())

    def compilar(saida: Path, *opcoes: str) -> None:
        _rodar(
            [
                *(str(JAVAC), "-g", "-Xlint:-options", "-implicit:none", "-encoding", "utf8"),
                *("-d", str(saida), "-source", "1.8", "-target", "1.8"),
                *("-bootclasspath", bootclasspath, *opcoes),
                *(str(p) for p in fontes),
            ]
        )

    if transformado:
        transformar(nome, destino, compilar)
    else:
        compilar(classes)
    bibliotecas = [arg for p in jars_de_compilacao() for arg in ("--lib", str(p))]
    _rodar(
        [
            str(Path(os.environ["ANDROID_BUILD_TOOLS"]) / "d8"),
            "--min-api",
            "28" if transformado else "26",
            "--output",
            str(jar),
            *bibliotecas,
            *(str(p) for p in sorted(classes.glob("**/*.class"))),
        ]
    )
    return jar


def filtrar_saida_de_erro(texto: str) -> str:
    return LINHA_DE_LOG_ABAIXO_DE_E.sub("", texto)


def _sem_cr(texto: str) -> str:
    return texto.replace("\r\n", "\n")


def _esperado(pasta: Path, arquivo: str) -> str:
    caminho = pasta / arquivo
    return caminho.read_text(encoding="utf-8") if caminho.is_file() else ""


def rodar_run_test(nome: str, modo: str) -> Resultado:
    inicio = time.monotonic()
    pasta = TESTES_DO_ART / nome
    jar = compilar_run_test(nome)
    ambiente = dict(os.environ, ANDROID_LOG_TAGS="*:i")
    resultado = executar_com_prazo(
        [
            str(EXECUTAR_ART),
            "--raiz-leitura",
            f"{RUN_TESTS_NO_ANDROID}={CONSTRUCAO / 'run-tests'}",
            *OPCOES_DO_RUN_TEST,
            *MODOS[modo],
            "-cp",
            f"{RUN_TESTS_NO_ANDROID}/{nome}/{jar.name}",
            "Main",
            *ARGUMENTOS_DO_RUN_TEST,
        ],
        PRAZO_DE_RUN_TEST_S,
        ambiente,
    )
    saida = _sem_cr(resultado.stdout)
    erro = _sem_cr(filtrar_saida_de_erro(resultado.stderr))
    problemas = []
    if saida != _sem_cr(_esperado(pasta, "expected-stdout.txt")):
        problemas.append(f"saída padrão diferente da esperada:\n{saida[-3000:]}")
    if erro != _sem_cr(_esperado(pasta, "expected-stderr.txt")):
        problemas.append(f"saída de erro diferente da esperada:\n{erro[-3000:]}")
    return Resultado(
        "run-test",
        f"{nome} [{modo}]",
        not problemas,
        time.monotonic() - inicio,
        "\n".join(problemas) + (f"\ncódigo de saída {resultado.returncode}" if problemas else ""),
    )


def suites_de_gtest(arquivo: str) -> list[str]:
    texto = (FONTES_DO_ART / arquivo).read_text(encoding="utf-8")
    return sorted(set(SUITE_DE_GTEST.findall(texto)))


def montar_raiz_dos_gtests() -> None:
    """A árvore do AOSP que o CommonArtTest procura, com os jars do boot classpath como cópias por
    clone do APFS: a fachada recusa link que sai da raiz."""
    for jar, apex in APEX_DOS_JARS.items():
        destino = SAIDA_DO_HOSPEDEIRO / "apex" / apex / "javalib" / f"{jar}.jar"
        destino.parent.mkdir(parents=True, exist_ok=True)
        if destino.is_symlink() or destino.exists():
            destino.unlink()
        _rodar(["cp", "-c", str(BOOT_CLASSPATH_EM_DEX / f"{jar}.jar"), str(destino)])
    (SAIDA_DO_HOSPEDEIRO / "com.android.art").mkdir(parents=True, exist_ok=True)


def ambiente_dos_gtests(temporario: Path) -> dict[str, str]:
    """O ambiente dos gtests no espaço de nomes do Android (ADR 0012): a árvore do AOSP em /aosp, a
    pasta temporária em /data/local/tmp, as bibliotecas do build em /system/lib64 e as raízes do
    i18n e do tzdata, pela fachada."""
    raizes = [
        ("escrita", AOSP_NO_ANDROID, RAIZ_DOS_GTESTS),
        ("escrita", "/data/local/tmp", temporario),
        ("leitura", "/apex/com.android.i18n", CONSTRUCAO_NATIVA / "raiz" / "i18n"),
        ("leitura", "/apex/com.android.tzdata", CONSTRUCAO_NATIVA / "raiz" / "tzdata"),
        ("leitura", "/system/lib64", CONSTRUCAO_NATIVA),
        ("escrita", "/dev/null", Path("/dev/null")),
        ("leitura", "/dev/urandom", Path("/dev/urandom")),
    ]
    configuracao = "\n".join(
        [*(f"raiz\t{acesso}\t{prefixo}\t{pasta}" for acesso, prefixo, pasta in raizes), "uid\t2000"]
    )
    saida = f"{AOSP_NO_ANDROID}/out/host/linux-x86"
    return dict(
        os.environ,
        APKRUNTIME_FACHADA=configuracao,
        ANDROID_BUILD_TOP=AOSP_NO_ANDROID,
        OUT_DIR=f"{AOSP_NO_ANDROID}/out",
        ANDROID_HOST_OUT=saida,
        ANDROID_ROOT=saida,
        ANDROID_ART_ROOT=f"{saida}/com.android.art",
        ANDROID_I18N_ROOT="/apex/com.android.i18n",
        ANDROID_TZDATA_ROOT="/apex/com.android.tzdata",
        TMPDIR="/data/local/tmp",
    )


def rodar_gtest(arquivo: str) -> Resultado:
    inicio = time.monotonic()
    filtro = ":".join(f"{suite}.*:{suite}/*.*:*/{suite}.*" for suite in suites_de_gtest(arquivo))
    with tempfile.TemporaryDirectory(dir=CONSTRUCAO) as temporario:
        resultado = executar_com_prazo(
            [str(GTESTS), f"--gtest_filter={filtro}", "-j1"],
            PRAZO_DE_GTEST_S,
            ambiente_dos_gtests(Path(temporario)),
        )
    executados = re.search(r"\[  PASSED  \] (\d+) tests?", resultado.stdout)
    passou = (
        resultado.returncode == 0
        and executados is not None
        and int(executados.group(1)) > 0
        and "[  FAILED  ]" not in resultado.stdout
    )
    detalhe = (
        f"{executados.group(1)} casos passam"
        if passou and executados
        else f"{resultado.stdout[-3000:]}{resultado.stderr[-2000:]}"
    )
    return Resultado("gtest", arquivo, passou, time.monotonic() - inicio, detalhe)


def rodar(itens: list[tuple[str, str]], modos: Iterable[str] = MODOS) -> list[Resultado]:
    run_tests = [nome for tipo, nome in itens if tipo == "run-test"]
    CONSTRUCAO.mkdir(parents=True, exist_ok=True)
    montar_raiz_dos_gtests()
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, nucleos() // 2)) as executor:
        list(executor.map(compilar_run_test, run_tests))
    with concurrent.futures.ThreadPoolExecutor(max_workers=nucleos()) as executor:
        tarefas = [
            executor.submit(rodar_run_test, nome, modo)
            for modo in modos
            for nome in run_tests
            if (modo, nome) != ("nterp-gcstress", SEM_GCSTRESS)
        ]
        tarefas += [executor.submit(rodar_gtest, nome) for tipo, nome in itens if tipo == "gtest"]
        return [tarefa.result() for tarefa in tarefas]


def main() -> int:
    argumentos = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    argumentos.add_argument("--so", choices=("run-test", "gtest"))
    argumentos.add_argument("--modo", action="append", choices=MODOS)
    argumentos.add_argument("nomes", nargs="*")
    opcoes = argumentos.parse_args()
    itens = [
        (tipo, nome)
        for tipo, nome in ler_lista()
        if (opcoes.so is None or tipo == opcoes.so) and (not opcoes.nomes or nome in opcoes.nomes)
    ]
    inicio = time.monotonic()
    resultados = rodar(itens, opcoes.modo or MODOS)
    for r in resultados:
        print(
            f"{'passa    ' if r.passou else 'não passa'} {r.tipo:8} {r.nome:58} {r.segundos:6.1f} s"
        )
        if r.passou and r.detalhe:
            print(f"          {r.detalhe}")
        if not r.passou:
            print("          " + r.detalhe.strip().replace("\n", "\n          "))
    passaram = sum(r.passou for r in resultados)
    print(f"{passaram} de {len(resultados)} testes passam; {time.monotonic() - inicio:.1f} s")
    return 0 if passaram == len(resultados) else 1


if __name__ == "__main__":
    sys.exit(main())
