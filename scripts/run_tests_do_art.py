# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Executor do conjunto ampliado de run-tests do ART: os 90 da meta D0.7, as séries 4xx a 8xx e os
2xxx que conferem o compilador, em qualquer modo de execução do Java. A lista fica em
tests/degrau-j-java-mais-rapido/jit/conjunto.txt.

A compilação é a do próprio AOSP: o run_test_build.py de fontes/aosp/art/test monta o jar de cada
teste, com o build.py do teste quando existe, usando o javac 21, o d8 do SDK e o smali registrado em
fontes.json. A execução segue o default_run.py na variante sem dex2oat (--no-prebuild --no-image):
dalvikvm com as opções do run.py do teste, a biblioteca nativa de teste (libarttest) e a comparação
da saída padrão e da de erro com os arquivos esperados. As opções que só servem ao dex2oat não têm
efeito nessa variante e são ignoradas.

Os testes de nome *-checker-* rodam pela execução. O texto que eles conferem é o do dex2oat, com
imagem de boot, que o Runtime não tem. A regra das referências no código gerado é conferida à parte,
por codigo_do_jit.py, na mesma pasta.

A saída esperada é a do AOSP. A pasta esperado/, ao lado da lista, tem a de um teste em que a do
Runtime difere, com o motivo na lista.

Cada execução tem uma pasta própria, que o teste vê em /data/run-test/<nome>.

    scripts/run_tests_do_art.py --modo MODO [--rodadas N] [--pacote PASTA] [--bibliotecas PASTA]
                                [--saida ARQUIVO] [NOME...]
    scripts/run_tests_do_art.py --compilar    só compila o conjunto inteiro, com o que mudou
"""

from __future__ import annotations

import argparse
import concurrent.futures
import dataclasses
import functools
import hashlib
import importlib.util
import inspect
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import types
import zipfile
from collections.abc import Callable
from pathlib import Path

import subconjunto_art as base

RAIZ = base.RAIZ
TESTES_DO_ART = base.TESTES_DO_ART
CONJUNTO = RAIZ / "tests" / "degrau-j-java-mais-rapido" / "jit" / "conjunto.txt"
CONSTRUCAO = base.CONSTRUCAO / "ampliado"
JDK = base.JAVAC.parent.parent
MAVEN = RAIZ / "fontes" / "maven"
SMALI = (
    "com.android.tools.smali/smali-3.0.7.jar",
    "com.android.tools.smali/smali-util-3.0.7.jar",
    "com.android.tools.smali/smali-dexlib2-3.0.7.jar",
    "org.antlr/antlr-runtime-3.5.2.jar",
    "com.beust/jcommander-1.64.jar",
    "com.google.guava/guava-31.1-android.jar",
)
# As opções da VM de cada modo. As do teste vêm depois e valem sobre estas, como no run-test.
MODOS = {
    "switch": ("-Xusejit:false", "-Xint"),
    "nterp": ("-Xusejit:false",),
    "jit": ("-Xusejit:true",),
    "tudo": ("-Xusejit:true", "-Xjitthreshold:0"),
    "jit-gcstress": ("-Xusejit:true", *base.MODOS["nterp-gcstress"]),
    "tudo-gcstress": ("-Xusejit:true", "-Xjitthreshold:0", *base.MODOS["nterp-gcstress"]),
}
SEM_JIT = ("switch", "nterp")
OPCOES_DO_RUN_TEST = (
    *base.OPCOES_DO_RUN_TEST,
    "-Xcompiler-option",
    "--compile-art-test",
    "-Xcompiler-option",
    "--generate-mini-debug-info",
)
BOOT_CLASSPATH = (
    "/apex/com.android.art/javalib/core-oj.jar",
    "/apex/com.android.art/javalib/core-libart.jar",
    "/apex/com.android.art/javalib/okhttp.jar",
    "/apex/com.android.art/javalib/bouncycastle.jar",
    "/apex/com.android.art/javalib/apache-xml.jar",
    "/apex/com.android.i18n/javalib/core-icu4j.jar",
    "/apex/com.android.conscrypt/javalib/conscrypt.jar",
)
BIBLIOTECAS_DE_TESTE = "/data/bibliotecas-de-teste"


@dataclasses.dataclass(frozen=True)
class Runtime:
    """O que está em teste: o pacote, as bibliotecas de teste do mesmo build, o modo e opções da VM
    a mais, que valem sobre as do teste."""

    pacote: Path
    bibliotecas: Path
    modo: str
    opcoes: tuple[str, ...] = ()


PRAZO_S = 600
# O dex2oat e a imagem não existem: as opções que só servem a eles não mudam a execução.
SO_DO_DEX2OAT = frozenset(
    {
        "app_image",
        "compiler_only_option",
        "dex2oat_dm",
        "prebuild",
        "profile",
        "relocate",
        "runtime_dm",
        "secondary_app_image",
        "secondary_class_loader_context",
        "secondary_compilation",
        "vdex",
        "vdex_filter",
    }
)
ERRO_SEM_IMAGEM = re.compile(
    r"^.* E dalvikvm(?:32|64)?: .*(?:Unable to open file|Could not create image space).*\n",
    re.MULTILINE,
)
# O sed do macOS pede o sufixo da cópia depois de -i.
SED_DO_GNU = (
    'sed() { if [ "$1" = -i ]; then shift; command sed -i "" "$@"; else command sed "$@"; fi; }\n'
)


@dataclasses.dataclass(frozen=True)
class Item:
    """Uma linha do conjunto: roda em todos os modos, menos nos de `fora`, com o motivo."""

    nome: str
    fora: frozenset[str]
    motivo: str


def ler_conjunto(texto: str) -> list[Item]:
    """Linhas `roda<TAB>nome`, `fora<TAB>nome<TAB>motivo` e `fora:modo,modo<TAB>nome<TAB>motivo`."""
    itens = []
    for numero, linha in enumerate(texto.splitlines(), 1):
        if not linha.strip() or linha.startswith("#"):
            continue
        estado, nome, *resto = linha.split("\t")
        estado, _, modos = estado.partition(":")
        fora = frozenset(modos.split(",")) if modos else frozenset(MODOS)
        if (
            estado not in ("roda", "fora")
            or (estado == "roda") != (not resto and not modos)
            or not fora <= set(MODOS)
            or not all(r.strip() for r in resto)
        ):
            raise ValueError(f"linha {numero} do conjunto fora do formato: {linha}")
        itens.append(Item(nome, frozenset() if estado == "roda" else fora, "".join(resto)))
    return itens


def itens_do_modo(modo: str) -> list[str]:
    da_d07 = [
        nome
        for tipo, nome in base.ler_lista()
        if tipo == "run-test" and not ("gcstress" in modo and nome == base.SEM_GCSTRESS)
    ]
    ampliados = ler_conjunto(CONJUNTO.read_text(encoding="utf-8"))
    return [*da_d07, *(item.nome for item in ampliados if modo not in item.fora)]


def _carregar(nome: str, caminho: Path) -> types.ModuleType:
    especificacao = importlib.util.spec_from_file_location(nome, caminho)
    assert especificacao is not None and especificacao.loader is not None
    modulo = importlib.util.module_from_spec(especificacao)
    especificacao.loader.exec_module(modulo)
    return modulo


@functools.cache
def _run_test_build() -> types.ModuleType:
    # O BuildTestContext acha o javac por aqui.
    os.environ["JAVA_HOME"] = str(JDK)
    sys.path.append(str(TESTES_DO_ART))
    return _carregar("run_test_build", TESTES_DO_ART / "run_test_build.py")


def boot_classpath_de_compilacao() -> Path:
    """O art-run-test-bootclasspath do AOSP: os jars de compilação num só, para o --lib do d8."""
    destino = CONSTRUCAO / "boot-classpath.jar"
    jars = base.jars_de_compilacao()
    if destino.is_file() and destino.stat().st_mtime >= max(j.stat().st_mtime for j in jars):
        return destino
    destino.parent.mkdir(parents=True, exist_ok=True)
    provisorio = destino.with_suffix(".provisorio")
    vistos = set()
    with zipfile.ZipFile(provisorio, "w", zipfile.ZIP_STORED) as junto:
        for jar in jars:
            with zipfile.ZipFile(jar) as origem:
                for nome in origem.namelist():
                    if nome.endswith(".class") and nome not in vistos:
                        vistos.add(nome)
                        junto.writestr(nome, origem.read(nome))
    provisorio.rename(destino)
    return destino


def zipar(argumentos: list[object]) -> None:
    """O que o run_test_build.py pede ao soong_zip: -o ARQUIVO -C PASTA [-L 0] -f ARQUIVO..."""
    destino, pasta, metodo, arquivos = Path(), Path(), zipfile.ZIP_DEFLATED, []
    opcoes = iter(argumentos)
    for opcao in opcoes:
        valor = next(opcoes)
        if opcao == "-o":
            destino = Path(str(valor))
        elif opcao == "-C":
            pasta = Path(str(valor))
        elif opcao == "-L" and valor == "0":
            metodo = zipfile.ZIP_STORED
        elif opcao == "-f":
            arquivos.append(Path(str(valor)))
        else:
            raise ValueError(f"opção do soong_zip fora do previsto: {opcao}")
    with zipfile.ZipFile(destino, "w", metodo) as pacote:
        for arquivo in arquivos:
            pacote.write(arquivo, arquivo.relative_to(pasta))


def _assinatura(nome: str, boot: Path) -> str:
    resumo = hashlib.sha256(f"{boot.stat().st_mtime_ns}\n".encode())
    for funcao in (boot_classpath_de_compilacao, zipar, compilar):
        resumo.update(inspect.getsource(funcao).encode())
    resumo.update(f"{JDK}{SMALI}".encode())
    resumo.update((TESTES_DO_ART / "run_test_build.py").read_bytes())
    pasta = TESTES_DO_ART / nome
    for arquivo in sorted(p for p in pasta.rglob("*") if p.is_file()):
        resumo.update(f"{arquivo.relative_to(pasta)}\n".encode())
        resumo.update(arquivo.read_bytes())
    return resumo.hexdigest()


def compilar(nome: str) -> Path:
    """Compila o teste para saida/testes-art/ampliado/testes/<nome>/, só quando ele, o modo de
    compilar ou o boot classpath mudou."""
    boot = boot_classpath_de_compilacao()
    destino = CONSTRUCAO / "testes" / nome
    assinatura = _assinatura(nome, boot)
    carimbo = destino.with_name(f"{nome}.sha256")
    if carimbo.is_file() and carimbo.read_text(encoding="utf-8") == assinatura:
        return destino
    carimbo.unlink(missing_ok=True)
    shutil.rmtree(destino, ignore_errors=True)
    shutil.copytree(TESTES_DO_ART / nome, destino)
    if nome in base.TRANSFORMADORES:
        shutil.copy(base.compilar_run_test(nome), destino)
        carimbo.write_text(assinatura, encoding="utf-8")
        return destino
    ferramentas = Path(os.environ["ANDROID_BUILD_TOOLS"])
    ausente = CONSTRUCAO / "ausente"
    contexto = _run_test_build().BuildTestContext(
        types.SimpleNamespace(
            bootclasspath=boot,
            mode="host",
            d8=ferramentas / "d8",
            zipalign=ferramentas / "zipalign",
            jasmin=ausente,
            smali=ausente,
            soong_zip=ausente,
            rewrapper=ausente,
            hiddenapi=None,
        ),
        RAIZ,
        destino,
    )
    java = JDK / "bin" / "java"
    smali = ":".join(str(MAVEN / jar) for jar in SMALI)
    contexto.soong_zip = zipar
    contexto.smali = lambda argumentos: contexto.run(
        java, ["-Xmx512m", "-cp", smali, "com.android.tools.smali.smali.Main", *argumentos[1:]]
    )
    contexto.build()
    carimbo.write_text(assinatura, encoding="utf-8")
    return destino


class FalhaDoTeste(Exception):
    pass


class Ambiente:
    """O ctx.env do run-test: variáveis de ambiente como atributos."""

    def __init__(self, **valores: str) -> None:
        self.__dict__.update(valores)

    def __getattr__(self, nome: str) -> None:
        return None


class Contexto:
    """O RunTestContext que o run.py de cada teste recebe. Os comandos rodam na hora, e não num
    script montado antes, na mesma ordem."""

    def __init__(self, nome: str, pasta: Path, runtime: Runtime) -> None:
        self.test_name = nome
        self.pasta = pasta
        self.pacote = runtime.pacote
        self.bibliotecas = runtime.bibliotecas
        self.modo = runtime.modo
        self.opcoes = runtime.opcoes
        self.dex_location = f"/data/run-test/{nome}"
        self.env = Ambiente(DEX_LOCATION=self.dex_location, TEST_NAME=nome)
        self.expected_stdout = pasta / "expected-stdout.txt"
        self.expected_stderr = pasta / "expected-stderr.txt"

    def argumentos(self) -> types.SimpleNamespace:
        return types.SimpleNamespace(
            testlib=["arttest"],
            test_args=[],
            stdout_file=str(self.pasta / "test-stdout.txt"),
            stderr_file=str(self.pasta / "test-stderr.txt"),
            runtime_option=[],
            android_runtime_option=[],
            Xcompiler_option=[],
            android_log_tags="*:i",
            main="Main",
            expected_exit_code=0,
            timeout=0,
            jit=self.modo not in SEM_JIT,
            interpreter=self.modo == "nterp",
            switch_interpreter=self.modo == "switch",
            jvm=False,
            host=True,
            O=True,
            prebuild=False,
            relocate=False,
            secondary=False,
            verify=True,
            verify_soft_fail=False,
            zygote=False,
            jvmti_redefine_stress=False,
        )

    def echo(self, texto: str) -> None:
        with (self.pasta / "test-stdout.txt").open("a", encoding="utf-8") as saida:
            saida.write(f"{texto}\n")

    def run(self, comando: str, check: bool = True, expected_exit_code: int = 0) -> None:
        feito = subprocess.run(
            ["/bin/bash", "-c", SED_DO_GNU + comando],
            cwd=self.pasta,
            capture_output=True,
            text=True,
            check=False,
        )
        if check and feito.returncode != expected_exit_code:
            raise FalhaDoTeste(f"{comando}\nsaiu com {feito.returncode}: {feito.stderr}")

    def default_run(self, argumentos: types.SimpleNamespace, **mudancas: object) -> None:
        a = types.SimpleNamespace(**vars(argumentos))
        for nome, valor in mudancas.items():
            if nome in SO_DO_DEX2OAT:
                continue
            atual = getattr(a, nome)
            setattr(a, nome, [*atual, *valor] if isinstance(atual, list) else valor)
        classpath = f"{self.dex_location}/{self.test_name}.jar"
        if (self.pasta / f"{self.test_name}-aotex.jar").is_file():
            classpath += f":{self.dex_location}/{self.test_name}-aotex.jar"
        if a.secondary:
            classpath += f":{self.dex_location}/{self.test_name}-ex.jar"
        boot = ":".join(BOOT_CLASSPATH)
        if (self.pasta / f"{self.test_name}-bcpex.jar").is_file():
            boot += f":{self.dex_location}/{self.test_name}-bcpex.jar"
        verificar = "all" if a.verify else "none"
        # "-Xcompiler-option X" pode vir num argumento só, que o script do run-test separa.
        opcoes = [
            parte
            for opcao in (*a.android_runtime_option, *a.runtime_option)
            for parte in opcao.split(" ")
        ]
        opcoes += [parte for opcao in a.Xcompiler_option for parte in ("-Xcompiler-option", opcao)]
        comando = [
            "/usr/bin/nice",
            "-n",
            "10",
            "/usr/sbin/taskpolicy",
            "-c",
            "utility",
            str(self.pacote / "system" / "bin" / "dalvikvm"),
            f"-Xbootclasspath:{boot}",
            f"-Xbootclasspath-locations:{boot}",
            "-XX:NativeBridge=libhost.dylib",
            "-Xforce-nb-testing",
            f"-Djava.library.path={BIBLIOTECAS_DE_TESTE}",
            "-Djava.io.tmpdir=/data/local/tmp",
            f"-Xverify:{'softfail' if a.verify_soft_fail else verificar}",
            *OPCOES_DO_RUN_TEST,
            *MODOS["jit" if a.jit and self.modo in SEM_JIT else self.modo],
            *opcoes,
            *self.opcoes,
            *(("-Xzygote",) if a.zygote else ()),
            "-cp",
            classpath,
            a.main,
            *a.testlib,
            *a.test_args,
        ]
        vezes = int(self.env.ART_TIME_OUT_MULTIPLIER or 1)
        with tempfile.TemporaryDirectory(dir=self.pasta.parent, prefix="vm-") as dados:
            feito = base.executar_com_prazo(
                comando,
                (a.timeout or PRAZO_S) * vezes,
                self._ambiente_da_vm(Path(dados), a.android_log_tags),
                self.pasta,
            )
        for arquivo, texto in ((a.stdout_file, feito.stdout), (a.stderr_file, feito.stderr)):
            with Path(arquivo).open("a", encoding="utf-8") as saida:
                saida.write(texto)
        erro = Path(a.stderr_file)
        erro.write_text(
            ERRO_SEM_IMAGEM.sub("", base.filtrar_saida_de_erro(erro.read_text(encoding="utf-8"))),
            encoding="utf-8",
        )
        if feito.returncode != a.expected_exit_code:
            raise FalhaDoTeste(f"a VM saiu com {feito.returncode}, e não {a.expected_exit_code}")

    def _ambiente_da_vm(self, dados: Path, log: str) -> dict[str, str]:
        """As raízes e o ambiente que o lançador do pacote monta, mais a pasta do teste e a das
        bibliotecas nativas de teste."""
        for pasta in ("tmp", "dalvik-cache", "dalvik-cache-do-art"):
            (dados / pasta).mkdir()
        raizes = (
            ("leitura", "/system", self.pacote / "system"),
            ("leitura", "/apex", self.pacote / "apex"),
            ("escrita", "/dev/null", "/dev/null"),
            ("leitura", "/dev/zero", "/dev/zero"),
            ("leitura", "/dev/random", "/dev/random"),
            ("leitura", "/dev/urandom", "/dev/urandom"),
            ("escrita", "/data/local/tmp", dados / "tmp"),
            ("escrita", "/data/dalvik-cache", dados / "dalvik-cache"),
            (
                "leitura",
                "/data/misc/apexdata/com.android.art/dalvik-cache",
                dados / "dalvik-cache-do-art",
            ),
            ("escrita", self.dex_location, self.pasta),
            ("leitura", BIBLIOTECAS_DE_TESTE, self.bibliotecas),
        )
        linhas = [f"raiz\t{acesso}\t{prefixo}\t{pasta}" for acesso, prefixo, pasta in raizes]
        return {
            "APKRUNTIME_FACHADA": "\n".join([*linhas, "rede\tnenhuma", "fuso\tteste", "uid\t2000"]),
            "ANDROID_ROOT": "/system",
            "ANDROID_ART_ROOT": "/apex/com.android.art",
            "ANDROID_I18N_ROOT": "/apex/com.android.i18n",
            "ANDROID_TZDATA_ROOT": "/apex/com.android.tzdata",
            "ANDROID_DATA": "/data",
            "ANDROID_LOG_TAGS": log,
            "DEX_LOCATION": self.dex_location,
            "LD_LIBRARY_PATH": "/system/lib64",
            "PATH": "/system/bin",
            "TMPDIR": "/data/local/tmp",
            "HOME": "/data/local/tmp",
        }


def _diferenca(esperado: Path, obtido: Path) -> str:
    return subprocess.run(
        [
            "/usr/bin/diff",
            "--strip-trailing-cr",
            "-u",
            *("--label", esperado.name, "--label", obtido.name),
            str(esperado),
            str(obtido),
        ],
        capture_output=True,
        text=True,
        errors="replace",
        check=False,
    ).stdout


def rodar_teste(
    nome: str, runtime: Runtime, colher: Callable[[Path], None] = lambda pasta: None
) -> base.Resultado:
    """Compila e roda o teste. `colher` recebe a pasta da execução antes de ela ser apagada."""
    inicio = time.monotonic()
    try:
        compilado = compilar(nome)
    except Exception as erro:
        return base.Resultado("run-test", nome, False, 0.0, f"não compila: {str(erro)[-3000:]}")
    execucoes = CONSTRUCAO / "execucoes"
    execucoes.mkdir(parents=True, exist_ok=True)
    pasta = Path(tempfile.mkdtemp(dir=execucoes, prefix=f"{nome}."))
    subprocess.run(["/bin/cp", "-c", "-R", f"{compilado}/.", str(pasta)], check=True)
    esperado = CONJUNTO.parent / "esperado" / nome
    if esperado.is_dir():
        shutil.copytree(esperado, pasta, dirs_exist_ok=True)
    contexto = Contexto(nome, pasta, runtime)
    argumentos = contexto.argumentos()
    problema = ""
    for arquivo in (argumentos.stdout_file, argumentos.stderr_file):
        Path(arquivo).touch()
    try:
        roteiro = pasta / "run.py"
        if roteiro.is_file():
            _carregar(f"run_{nome}", roteiro).run(contexto, argumentos)
        else:
            contexto.default_run(argumentos)
    except (FalhaDoTeste, AttributeError) as erro:
        # AttributeError: o run.py do teste usa uma opção que default_run não conhece.
        problema = f"{erro}\n"
    diferencas = _diferenca(contexto.expected_stdout, Path(argumentos.stdout_file)) + _diferenca(
        contexto.expected_stderr, Path(argumentos.stderr_file)
    )
    problema += diferencas
    colher(pasta)
    shutil.rmtree(pasta)
    return base.Resultado(
        "run-test", nome, not problema, time.monotonic() - inicio, problema[-20000:]
    )


def compilar_todos(nomes: list[str]) -> dict[str, str]:
    """Compila os testes e devolve, por nome, o erro dos que não compilam."""
    erros = {}
    boot_classpath_de_compilacao()
    _run_test_build()
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, base.nucleos() - 2)) as fila:
        tarefas = {nome: fila.submit(compilar, nome) for nome in nomes}
        for nome, tarefa in tarefas.items():
            try:
                tarefa.result()
            except Exception as erro:
                erros[nome] = str(erro)
    return erros


def compilar_o_conjunto() -> int:
    nomes = sorted({nome for modo in MODOS for nome in itens_do_modo(modo)})
    erros = compilar_todos(nomes)
    for nome, erro in erros.items():
        print(f"não compila {nome}: {erro[-3000:]}")
    print(f"{len(nomes) - len(erros)} de {len(nomes)} run-tests compilados")
    return 1 if erros else 0


def rodar(nomes: list[str], runtime: Runtime) -> list[base.Resultado]:
    compilar_todos(nomes)
    # Boa parte dos testes espera: quatro VMs com o JIT ao mesmo tempo usam 1,7 núcleo na média do
    # modo que compila tudo, e 3,1 nos modos com gcstress.
    with concurrent.futures.ThreadPoolExecutor(max_workers=base.nucleos()) as fila:
        return list(fila.map(lambda nome: rodar_teste(nome, runtime), nomes))


def main() -> int:
    argumentos = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    oque = argumentos.add_mutually_exclusive_group(required=True)
    oque.add_argument("--modo", choices=tuple(MODOS))
    oque.add_argument("--compilar", action="store_true", help="só compila o conjunto")
    argumentos.add_argument("--rodadas", type=int, default=1)
    argumentos.add_argument("--pacote", type=Path, default=RAIZ / "saida" / "pacote")
    argumentos.add_argument(
        "--bibliotecas", type=Path, default=base.CONSTRUCAO_NATIVA / "bibliotecas-de-teste"
    )
    argumentos.add_argument("--saida", type=Path, help="grava os resultados em JSON")
    argumentos.add_argument("nomes", nargs="*", help="só estes, mesmo que fora do conjunto")
    opcoes = argumentos.parse_args()
    if opcoes.compilar:
        return compilar_o_conjunto()
    nomes = opcoes.nomes or itens_do_modo(opcoes.modo)
    runtime = Runtime(opcoes.pacote.resolve(), opcoes.bibliotecas.resolve(), opcoes.modo)
    falhou = False
    rodadas = []
    for rodada in range(1, opcoes.rodadas + 1):
        inicio = time.monotonic()
        resultados = rodar(nomes, runtime)
        rodadas.append([dataclasses.asdict(r) for r in resultados])
        for r in resultados:
            if not r.passou:
                falhou = True
                print(f"não passa {r.nome} ({r.segundos:.1f} s)")
                print("          " + r.detalhe.strip()[-1500:].replace("\n", "\n          "))
        print(
            f"{opcoes.modo}, rodada {rodada}: {sum(r.passou for r in resultados)} de "
            f"{len(resultados)} testes passam; {time.monotonic() - inicio:.0f} s",
            flush=True,
        )
        if opcoes.saida:
            opcoes.saida.write_text(json.dumps(rodadas, ensure_ascii=False, indent=1), "utf-8")
    return 1 if falhou else 0


if __name__ == "__main__":
    sys.exit(main())
