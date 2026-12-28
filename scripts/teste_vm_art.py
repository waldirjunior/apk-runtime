# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D0.5 do Degrau 0: a VM do ART compilada para macOS inicia com o boot classpath do
Android 16, compilado do fonte, e executa um DEX que imprime uma linha.

Os programas (tests/degrau-0-art-macos/vm) são compilados aqui contra a API pública do
Android 36 e convertidos para DEX pelo d8 do SDK, como o conjunto DEX de D0.1, e rodam por
scripts/executar-art com heap pequeno e prazo, a partir de /data/local/tmp/teste (ADR 0012). Desde o
Degrau 1, o mesmo programa roda também pelo processo-do-app sem janela (ADR 0014), que cria a VM
numa thread e sai com o código do main.
"""

from __future__ import annotations

import hashlib
import os
import re
import shutil
import signal
import subprocess
import tempfile
import unittest
import zlib
from collections.abc import Sequence
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
PROGRAMAS = sorted((RAIZ / "tests" / "degrau-0-art-macos" / "vm").glob("*.java"))
FORA_DO_CLASSPATH = PROGRAMAS[0].parent / "fora-do-classpath" / "Alvo.java"
SAIDA_ESPERADA = "ola do ART no macOS\n"
PRAZO_S = 120
# Onde os testes mostram ao processo do ART, só para leitura, a pasta do hospedeiro com o que ele
# roda (ADR 0012: a VM só recebe caminhos do Android).
TESTE = "/data/local/tmp/teste"
JAVAC_21 = f"{os.environ.get('JAVA21_HOME', '/opt/homebrew/opt/openjdk@21')}/bin/javac"


def raiz_de_teste(pasta: Path, prefixo: str = TESTE) -> list[str]:
    """Opções de scripts/executar-art que mostram a pasta do hospedeiro em `prefixo`."""
    return ["--raiz-leitura", f"{prefixo}={pasta}"]


def instalacao_de_teste(
    pasta: Path, apk: Path, pacote: str = "apkruntime.hello", uid: int = 10000
) -> list[str]:
    """Cria em `pasta` a Instalação do APK (instalacao.json com o pacote e o uid, e o base.apk) e
    devolve a opção de scripts/executar-art que a usa: o app a enxerga em
    /data/app/<pacote>/base.apk e nas pastas de dados dele, com o uid dela."""
    pasta.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(apk, pasta / "base.apk")
    (pasta / "instalacao.json").write_text(f'{{"pacote": "{pacote}", "uid": {uid}}}\n')
    return ["--instalacao", str(pasta)]


def servicos_no_android() -> tuple[list[str], str]:
    """As opções de scripts/executar-art e o classpath dos serviços falsos e dos testes deles
    (saida/services/dex, de scripts/compilar-servicos), em /data/local/tmp/servicos."""
    prefixo = "/data/local/tmp/servicos"
    raizes = raiz_de_teste(RAIZ / "saida" / "services" / "dex", prefixo)
    return raizes, f"{prefixo}/servicos.jar:{prefixo}/servicos-testes.jar"


def compilar_contra_o_framework(fonte: Path, pasta: Path) -> Path:
    """Compila um programa de teste contra a API oculta do framework (as classes do android-all
    antes do android.jar da API 36; o javac do JDK 21 lê os arquivos de classe dele, compilados
    para Java 21) e o converte pelo d8 num jar DEX em `pasta`, que devolve."""
    android_jar = Path(os.environ["ANDROID_HOME"]) / "platforms" / "android-36" / "android.jar"
    stubs = Path(os.environ["ANDROID_BUILD_TOOLS"]) / "core-lambda-stubs.jar"
    framework = RAIZ / "saida" / "art" / "framework" / "classes.jar"
    classes = pasta / "classes"
    classes.mkdir()
    subprocess.run(
        [
            JAVAC_21,
            "-source",
            "8",
            "-target",
            "8",
            "-Xlint:-options",
            "-nowarn",
            "-bootclasspath",
            f"{framework}:{android_jar}:{stubs}",
            "-d",
            str(classes),
            str(fonte),
        ],
        check=True,
        capture_output=True,
    )
    dex = pasta / f"{fonte.stem}.jar"
    subprocess.run(
        [
            str(Path(os.environ["ANDROID_BUILD_TOOLS"]) / "d8"),
            "--release",
            "--min-api",
            "36",
            "--lib",
            str(android_jar),
            "--output",
            str(dex),
            *sorted(str(c) for c in classes.rglob("*.class")),
        ],
        check=True,
        capture_output=True,
    )
    return dex


def compilar(fontes: Sequence[Path], destino: Path, pasta: Path) -> None:
    """Compila contra a API pública e converte para DEX: um jar, ou o classes.dex numa pasta. As
    classes ficam numa pasta nova dentro de `pasta`."""
    android_jar = Path(os.environ["ANDROID_HOME"]) / "platforms" / "android-36" / "android.jar"
    ferramentas = Path(os.environ["ANDROID_BUILD_TOOLS"])
    classes = Path(tempfile.mkdtemp(dir=pasta))
    subprocess.run(
        [
            *("javac", "-source", "8", "-target", "8", "-Xlint:-options"),
            *("-bootclasspath", f"{android_jar}:{ferramentas / 'core-lambda-stubs.jar'}"),
            *("-d", str(classes), *map(str, fontes)),
        ],
        check=True,
    )
    subprocess.run(
        [
            *(str(ferramentas / "d8"), "--release"),
            *("--min-api", "36", "--lib", str(android_jar), "--output", str(destino)),
            *sorted(str(c) for c in classes.rglob("*.class")),
        ],
        check=True,
        capture_output=True,
    )


def executar_art(
    argumentos: list[str],
    prazo_s: int,
    quem_chama: Sequence[str] = (),
    script: Path = RAIZ / "scripts" / "executar-art",
) -> subprocess.CompletedProcess[str]:
    """Roda scripts/executar-art, ou o lançador de outro pacote em `script`, num grupo de processos
    próprio e, vencido o prazo, mata o grupo inteiro: ele roda o dalvikvm como processo filho, que
    sobreviveria a um sinal só no pai. `quem_chama` é um comando que roda o script, dado depois
    dele."""
    with subprocess.Popen(
        [*quem_chama, str(script), *argumentos],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        stdin=subprocess.DEVNULL,
        text=True,
        encoding="utf-8",
        start_new_session=True,
    ) as processo:
        try:
            saida, erro = processo.communicate(timeout=prazo_s)
        except subprocess.TimeoutExpired:
            os.killpg(processo.pid, signal.SIGKILL)
            saida, erro = processo.communicate()
            erro += f"\nprazo de {prazo_s} s vencido"
        return subprocess.CompletedProcess(processo.args, processo.returncode, saida, erro)


def com_retorno_do_tipo_errado(dex: bytes) -> bytes:
    """O DEX de Alvo com `return-object` no lugar de `return` num método que devolve int, e a
    assinatura e a soma do cabeçalho refeitas."""
    devolve_sete = bytes.fromhex("1270 0f00")
    assert dex.count(devolve_sete) == 1
    dex = dex.replace(devolve_sete, bytes.fromhex("1270 1100"))
    dex = dex[:12] + hashlib.sha1(dex[32:], usedforsecurity=False).digest() + dex[32:]
    return dex[:8] + zlib.adler32(dex[12:]).to_bytes(4, "little") + dex[12:]


class VmDoArt(unittest.TestCase):
    def setUp(self) -> None:
        if not (RAIZ / "saida" / "art" / "build" / "dalvikvm").is_file():
            self.fail("dalvikvm ausente: rode scripts/compilar-art")
        self.pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.pasta)
        self.dex = self.pasta / "ola.jar"
        compilar(PROGRAMAS, self.dex, self.pasta)

    def memoria_residente(self, xmx: str) -> int:
        """Pico de memória residente, em bytes, do dalvikvm rodando o programa com o -Xmx dado
        (o /usr/bin/time -l dá o maior entre os processos filhos)."""
        resultado = subprocess.run(
            [
                "/usr/bin/time",
                "-l",
                str(RAIZ / "scripts" / "executar-art"),
                *raiz_de_teste(self.pasta),
                f"-Xmx{xmx}",
                "-cp",
                f"{TESTE}/ola.jar",
                "d05.Ola",
            ],
            capture_output=True,
            text=True,
            timeout=PRAZO_S,
            check=True,
        )
        linha = next(x for x in resultado.stderr.splitlines() if "maximum resident set size" in x)
        return int(linha.split()[0])

    def test_memoria_residente_nao_acompanha_o_xmx(self) -> None:
        # Sem patches/art/0030, o RosAlloc zerava com memset a capacidade inteira do heap, e a
        # memória residente crescia com o -Xmx (72 MB com 64m, 1,08 GB com 1g).
        pequeno = self.memoria_residente("64m")
        grande = self.memoria_residente("1g")
        self.assertLess(grande - pequeno, 32 * 1024 * 1024, f"64m: {pequeno}, 1g: {grande}")

    def test_imprime_uma_linha(self) -> None:
        resultado = executar_art(
            [*raiz_de_teste(self.pasta), "-Xmx64m", "-cp", f"{TESTE}/ola.jar", "d05.Ola"], PRAZO_S
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
        self.assertEqual(resultado.stdout, SAIDA_ESPERADA, resultado.stderr[-2000:])

    def test_matriz_nova_vem_zerada(self) -> None:
        # Sem patches/art/0086, a memória de um objeto grande coletado voltava ao app com o que
        # tinha: o madvise do macOS não zera, e o ART conta com isso.
        resultado = executar_art(
            [*raiz_de_teste(self.pasta), "-Xmx64m", "-cp", f"{TESTE}/ola.jar", "d05.MatrizesNovas"],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
        linhas = resultado.stdout.splitlines()
        self.assertEqual(len(linhas), 8)
        self.assertEqual([x for x in linhas if not x.endswith(": 0 sujas")], [])

    def test_memoria_mapeada_com_os_numeros_do_android(self) -> None:
        # Sem patches/libcore/0087, o Os.mmap anônimo falhava, o Os.madvise não zerava e o MS_SYNC
        # do Os.msync descartava as páginas.
        escrita = self.pasta / "escrita"
        escrita.mkdir()
        resultado = executar_art(
            [
                *(*raiz_de_teste(self.pasta), "--raiz", f"/data/local/tmp/escrita={escrita}"),
                *("-Xmx64m", "-cp", f"{TESTE}/ola.jar", "d05.MemoriaMapeada"),
                "/data/local/tmp/escrita",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
        self.assertEqual(
            resultado.stdout,
            "madvise: intacta zerada intacta\nmsync: AA\n",
            resultado.stderr[-2000:],
        )
        self.assertEqual((escrita / "mapa").read_bytes()[:1], b"A")

    def test_so_as_classes_do_boot_classpath_dispensam_a_verificacao(self) -> None:
        # O -Xverify:app (patches/art/0066) dispensa as classes do sistema. O app também põe classe
        # no carregador delas, com DexFile.loadClass(nome, null), e essa tem de ser verificada.
        compilar([FORA_DO_CLASSPATH], self.pasta, self.pasta)
        bom = self.pasta / "classes.dex"
        ruim = self.pasta / "ruim.dex"
        ruim.write_bytes(com_retorno_do_tipo_errado(bom.read_bytes()))
        for dex in (bom, ruim):
            dex.chmod(0o444)
        for dex, carregador, esperado in (
            (bom, "nulo", "BootClassLoader: 7"),
            (ruim, "nulo", "VerifyError"),
            (bom, "do app", "PathClassLoader: 7"),
            (ruim, "do app", "VerifyError"),
        ):
            with self.subTest(dex=dex.name, carregador=carregador):
                resultado = executar_art(
                    [
                        *(*raiz_de_teste(self.pasta), "-Xmx64m", "-verbose:class"),
                        *("-cp", f"{TESTE}/ola.jar", "d05.ClasseForaDoClasspath"),
                        *(f"{TESTE}/{dex.name}", carregador),
                    ],
                    PRAZO_S,
                )
                self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
                self.assertEqual(resultado.stdout, f"{esperado}\n", resultado.stderr[-2000:])
                verificadas = re.findall(
                    r"Beginning verification for class: (\S+)", resultado.stderr
                )
                self.assertIn("d05.Alvo", verificadas)
                self.assertEqual([c for c in verificadas if not c.startswith("d05.")], [])

    def test_biblioteca_que_sai_da_memoria_nao_recebe_o_ambiente(self) -> None:
        # Sem a retirada do environ no repasse da libc, a mudança do ambiente escrevia na memória da
        # biblioteca que saiu com o carregador de classes dela, e o processo caía.
        resultado = executar_art(
            [
                *(*raiz_de_teste(self.pasta), "-Xmx64m", "-cp", f"{TESTE}/ola.jar"),
                *("d05.BibliotecaDescarregada", f"{TESTE}/ola.jar", "/system/lib64/libssl.so"),
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
        self.assertEqual(
            resultado.stdout, "carregador coletado\nambiente: 1\n", resultado.stderr[-2000:]
        )

    def test_termina_com_o_sigquit_ignorado(self) -> None:
        # Sem patches/art/0055, a VM não terminava quando quem a iniciou ignora o SIGQUIT, como um
        # shell faz com o que põe em segundo plano.
        resultado = executar_art(
            [*raiz_de_teste(self.pasta), "-Xmx64m", "-cp", f"{TESTE}/ola.jar", "d05.Ola"],
            PRAZO_S,
            quem_chama=["/bin/bash", "-c", 'trap "" QUIT; exec "$@"', "bash"],
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
        self.assertEqual(resultado.stdout, SAIDA_ESPERADA)

    def test_processo_do_app_sem_janela_roda_o_main_numa_thread_da_vm(self) -> None:
        # O executável do processo do app (Degrau 1, ADR 0014): a VM numa thread de 8 MiB, a
        # thread principal no laço do hospedeiro sem janela, e o processo sai com o código do main.
        resultado = executar_art(
            [
                *raiz_de_teste(self.pasta),
                "--sem-janela",
                "-Xmx64m",
                "-cp",
                f"{TESTE}/ola.jar",
                "d05.Ola",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
        self.assertEqual(resultado.stdout, SAIDA_ESPERADA, resultado.stderr[-2000:])
        sem_classe = executar_art(
            [
                *raiz_de_teste(self.pasta),
                "--sem-janela",
                "-cp",
                f"{TESTE}/ola.jar",
                "d05.NaoExiste",
            ],
            PRAZO_S,
        )
        self.assertEqual(sem_classe.returncode, 1)
        self.assertIn("processo-do-app: classe d05/NaoExiste não encontrada", sem_classe.stderr)


if __name__ == "__main__":
    unittest.main()
