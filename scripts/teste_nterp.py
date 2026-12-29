# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do nterp, o interpretador em montagem do ART, no macOS (Degrau J), com o JIT desligado por
opção, e das opções que escolhem quem executa o Java.

O nterp guarda a referência em 32 bits e completa o endereço antes de ler o objeto ou de marcar o
cartão dele (ADR 0033). Quem lê sem completar cai na hora. Quem marca o cartão errado não falha: o
coletor libera um objeto em uso, e o estrago aparece longe. Dois programas
(tests/degrau-j-java-mais-rapido/nterp) cobrem um caso cada:

- CadaInstrucao passa por toda instrução do DEX que lê, escreve ou passa uma referência, e o teste
  confere no DEX que nenhuma ficou de fora;
- EscritasComColeta escreve por todos os caminhos com a coleta parcial, a que depende dos cartões,
  rodando sem parar, e confere o conteúdo.

Rodam nos modos dos testes do ART (scripts/subconjunto_art.py). O gcstress sozinho não percebe um
cartão que falta, porque pede coletas completas, que não os usam: quem percebe ali é a verificação
do ART que o -Xgc:preverify liga (patches/art/0069), antes de cada coleta. Que os testes percebem o
defeito que procuram, tests/degrau-j-java-mais-rapido/nterp/mutacoes.py prova.
"""

from __future__ import annotations

import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path

from subconjunto_art import MODOS
from teste_janela import pids_do_grupo
from teste_vm_art import TESTE, compilar, executar_art, raiz_de_teste

RAIZ = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(RAIZ / "tests" / "degrau-1-app-kotlin-em-janela"))

from memoria_e_repouso import instrucoes  # noqa: E402

PROGRAMAS = sorted((RAIZ / "tests" / "degrau-j-java-mais-rapido" / "nterp").glob("*.java"))
GERADO = RAIZ / "saida" / "art" / "build" / "gerado"
ART = RAIZ / "saida" / "art" / "aosp" / "art"
JNI = RAIZ / "saida" / "art" / "aosp" / "libnativehelper" / "include_jni"
PRAZO_S = 300
RODADAS = 5
VOLTAS = 30
# Heap curto, para a coleta parcial rodar a toda hora, e uma linha no registro a cada coleta.
OPCOES_DAS_ESCRITAS = (
    *("-Xmx64m", "-XX:HeapMinFree=256k", "-XX:HeapMaxFree=512k"),
    "-XX:LongGCLogThreshold=0",
)
# As threads de PilhaCheia, na ordem.
THREADS = (
    *("main", "do Java, pilha padrão", "do Java, 64 KB", "do Java, 8 MB", "de executor"),
    *("nativa, 128 KB", "nativa, 512 KB", "nativa, 8 MB"),
)
# As instruções que leem, escrevem ou passam uma referência. Faltam as que o d8 não gera de Java:
# invoke-custom, const-method-handle e const-method-type.
TIPOS = ("", "-wide", "-object", "-boolean", "-byte", "-char", "-short")
CHAMADAS = ("virtual", "super", "direct", "static", "interface", "polymorphic")
COM_REFERENCIA = {
    *(f"{acesso}{tipo}" for acesso in ("aget", "aput", "iget", "iput") for tipo in TIPOS),
    *(f"{acesso}{tipo}" for acesso in ("sget", "sput") for tipo in TIPOS),
    *(f"invoke-{chamada}{forma}" for chamada in CHAMADAS for forma in ("", "/range")),
    *("move-object", "move-object/from16", "move-result-object", "move-exception"),
    *("return-object", "const-string", "const-class", "monitor-enter", "monitor-exit"),
    *("check-cast", "instance-of", "array-length", "new-instance", "new-array", "throw"),
    *("filled-new-array", "filled-new-array/range", "fill-array-data"),
}


class MacrosDeReferencia(unittest.TestCase):
    """As duas macros da montagem do ART que completam e normalizam uma referência."""

    def montar(self, instrucao: str) -> subprocess.CompletedProcess[str]:
        inclusoes = (
            GERADO / "montagem_macho" / "art" / "runtime" / "arch" / "arm64",
            GERADO / "montagem_macho" / "art" / "runtime",
            *(GERADO / "asm_defines", ART / "runtime", ART / "libartbase"),
            ART / "tools" / "cpp-define-generator",
        )
        return subprocess.run(
            [
                *("clang", "-c", "-arch", "arm64", "-x", "assembler-with-cpp", "-"),
                *("-DART_STACK_OVERFLOW_GAP_arm64=8192", "-DART_PAGE_SIZE_AGNOSTIC=1"),
                *(f"-I{pasta}" for pasta in inclusoes),
                *("-o", os.devnull),
            ],
            check=False,
            input=f'#include "asm_support_arm64.S"\n    .text\n    {instrucao}\n',
            capture_output=True,
            text=True,
        )

    def test_registrador_que_guarda_referencia_monta(self) -> None:
        for macro in ("DECODE_HEAP_REF", "NORMALIZE_HEAP_REF"):
            for registrador in ("w0", "x0", "w17", "x22", "w27", "x16"):
                with self.subTest(macro, registrador=registrador):
                    resultado = self.montar(f"{macro} {registrador}")
                    self.assertEqual(resultado.returncode, 0, resultado.stderr)

    def test_qualquer_outro_registrador_e_erro_de_compilacao(self) -> None:
        for macro in ("DECODE_HEAP_REF", "NORMALIZE_HEAP_REF"):
            for registrador in ("x18", "w19", "x20", "w20", "x21", "x28", "x29", "wzr", "sp", "s0"):
                with self.subTest(macro, registrador=registrador):
                    resultado = self.montar(f"{macro} {registrador}")
                    self.assertNotEqual(resultado.returncode, 0)
                    self.assertIn("this register cannot hold a reference", resultado.stderr)


class Programas:
    """Os programas do Degrau J, nos modos de quem herda: o nterp aqui, e o JIT em teste_jit.py."""

    MODOS: dict[str, tuple[str, ...]]
    MODOS_DA_PILHA: tuple[str, ...]
    RODADAS = RODADAS
    SCRIPT = RAIZ / "scripts" / "executar-art"

    @classmethod
    def setUpClass(cls) -> None:
        cls.pasta = Path(tempfile.mkdtemp())
        cls.addClassCleanup(shutil.rmtree, cls.pasta)
        cls.dex = cls.pasta / "nterp.jar"
        compilar(PROGRAMAS, cls.dex, cls.pasta)

    def rodar(self, *argumentos: str) -> subprocess.CompletedProcess[str]:
        resultado = executar_art(
            [*raiz_de_teste(self.pasta), *argumentos], PRAZO_S, script=self.SCRIPT
        )
        self.assertEqual(
            resultado.returncode, 0, resultado.stdout[-2000:] + resultado.stderr[-3000:]
        )
        return resultado

    def test_cada_instrucao(self) -> None:
        for modo, opcoes in self.MODOS.items():
            with self.subTest(modo):
                resultado = self.rodar(
                    *("-Xmx64m", "-XX:LongGCLogThreshold=0", *opcoes),
                    *("-cp", f"{TESTE}/nterp.jar", "j.CadaInstrucao"),
                )
                self.assertEqual(resultado.stdout, "conferidos: 210\n")
                if "gcstress" in modo:
                    self.assertGreater(resultado.stderr.count(" GC freed "), 500)

    def test_pilha_cheia_em_cada_tipo_de_thread(self) -> None:
        # O nterp toca uma página protegida, e fora da thread principal do processo o macOS avisa
        # com SIGBUS. Sem o tratamento dele (patches/art/0013), a recursão sem fim derruba o
        # processo. Com --sem-janela, o main roda numa thread nativa anexada à VM, como em todo app.
        biblioteca = self.pasta / "pilha_cheia.dylib"
        subprocess.run(
            [
                *("clang", "-dynamiclib", f"-I{JNI}", "-o", str(biblioteca)),
                str(PROGRAMAS[0].parent / "pilha_cheia.c"),
            ],
            check=True,
        )
        for modo in self.MODOS_DA_PILHA:
            for processo in ((), ("--sem-janela",)):
                with self.subTest(modo, processo=processo):
                    resultado = self.rodar(
                        *(*processo, "-Xmx64m", *self.MODOS[modo], "-cp", f"{TESTE}/nterp.jar"),
                        *("j.PilhaCheia", f"{TESTE}/{biblioteca.name}"),
                    )
                    self.assertEqual(
                        [linha.partition(": ")[::2] for linha in resultado.stdout.splitlines()],
                        [(thread, "3 3 3") for thread in THREADS],
                    )

    def test_escritas_com_coleta(self) -> None:
        for modo in self.MODOS:
            for rodada in range(self.RODADAS):
                with self.subTest(modo, rodada=rodada):
                    resultado = self.rodar(
                        *(*OPCOES_DAS_ESCRITAS, *self.MODOS[modo], "-cp", f"{TESTE}/nterp.jar"),
                        *("j.EscritasComColeta", str(VOLTAS)),
                    )
                    self.assertEqual(resultado.stdout, f"voltas: {VOLTAS}, estragados: 0\n")
                    parciais = resultado.stderr.count("sticky mark sweep GC freed")
                    self.assertGreater(parciais, VOLTAS, resultado.stderr[-1500:])


class Nterp(Programas, unittest.TestCase):
    MODOS = MODOS
    MODOS_DA_PILHA = ("nterp", "switch")

    def test_o_programa_tem_toda_instrucao_com_referencia(self) -> None:
        texto = subprocess.run(
            [str(Path(os.environ["ANDROID_BUILD_TOOLS"]) / "dexdump"), "-d", str(self.dex)],
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        instrucoes = set(re.findall(r"\|[0-9a-f]{4}: ([a-z0-9/-]+)", texto))
        self.assertEqual(COM_REFERENCIA - instrucoes, set())

    def test_o_jit_e_o_padrao_e_cada_opcao_o_desliga(self) -> None:
        for opcoes, com_jit in (
            ((), True),
            (("-Xusejit:false",), False),
            (("-Xint",), False),
            (("-Xusejit:false", "-Xint"), False),
        ):
            with self.subTest(opcoes=opcoes):
                resultado = self.rodar(
                    *("-Xmx64m", "-verbose:jit", *opcoes, "-cp", f"{TESTE}/nterp.jar", "j.Laco")
                )
                self.assertEqual("Created JitMemoryRegion" in resultado.stderr, com_jit)

    def test_sem_o_jit_roda_o_nterp_e_o_xint_volta_ao_interpretador_em_cpp(self) -> None:
        por_volta = {modo: self.instrucoes_por_volta(*MODOS[modo]) for modo in ("nterp", "switch")}
        # O interpretador em C++ gasta quatro vezes as instruções do nterp neste laço. Com um só dos
        # dois nos dois modos, a razão é 1: o limite fica no meio.
        self.assertGreater(por_volta["switch"], 2 * por_volta["nterp"], por_volta)

    def instrucoes_por_volta(self, *opcoes: str) -> float:
        """Quantas instruções da máquina cada volta do Laco custa. Ao contrário do tempo de CPU, não
        muda com a carga do computador."""
        with subprocess.Popen(
            [
                *(str(self.SCRIPT), *raiz_de_teste(self.pasta), "-Xmx64m", *opcoes),
                *("-cp", f"{TESTE}/nterp.jar", "j.Laco"),
            ],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            start_new_session=True,
        ) as processo:
            prazo = threading.Timer(PRAZO_S, os.killpg, (processo.pid, signal.SIGKILL))
            prazo.start()
            try:
                voltas = int(processo.stdout.readline())
                antes = instrucoes(pids_do_grupo(processo.pid))
                processo.stdin.write("\n")
                processo.stdin.flush()
                processo.stdout.readline()
                gastas = instrucoes(pids_do_grupo(processo.pid)) - antes
                processo.stdin.close()
                self.assertEqual(processo.wait(), 0)
            finally:
                prazo.cancel()
        return gastas / voltas

    def test_um_sigbus_que_nao_e_da_pilha_derruba_o_processo(self) -> None:
        resultado = executar_art(
            [
                *(*raiz_de_teste(self.pasta), "-Xmx64m", *MODOS["nterp"]),
                *("-cp", f"{TESTE}/nterp.jar"),
                "j.ArquivoEncolhido",
            ],
            PRAZO_S,
        )
        self.assertNotEqual(resultado.returncode, 0)
        self.assertEqual(resultado.stdout, "antes: 0\n")
        self.assertIn("Fatal signal 10 (SIGBUS)", resultado.stderr)


if __name__ == "__main__":
    unittest.main()
