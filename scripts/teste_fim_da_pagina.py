# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do que uma página guarda logo antes de o app fechar: o localStorage, os cookies e o
IndexedDB gravados no instante do fechamento estão lá na abertura seguinte (ADR 0046).

Instala o hello-webview numa raiz temporária e o abre pelo comando do Runtime, com a janela nativa
de teste e o RoteiroDoFimDaPagina no lugar do programa do app: uma abertura grava e fecha, a
seguinte lê. O app fecha por cada caminho que existe: o botão da janela, o Cmd+Q, o evento com que o
Mac manda sair no fim da sessão, ao desligar e pelo Dock, SIGTERM, a própria Activity e System.exit,
e também com a página ocupada, com o processo dela morto, com três páginas e com a thread de
interface do app parada. Em todos, nenhum processo passa do prazo do fechamento, nem com o motor das
páginas parado.

A janela some no pedido, mesmo com o app parado. Quem abre o app com o processo antigo ainda
gravando não vê erro: pelo comando, a abertura espera; pelo Finder ou pelo Dock, em que o macOS
entrega o pedido ao processo antigo, o acompanhante abre outro."""

from __future__ import annotations

import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import teste_instalador
from teste_fechamento import CODIGO_DO_PRAZO, processo_do_app
from teste_janela import app_em_primeiro_plano, pids_do_grupo
from teste_lancador import runtime_de_teste
from teste_vm_art import servicos_no_android
from teste_webview import APK

PACOTE = "apkruntime.hellowebview"
PRAZO_S = 90
# A meta do projeto: nenhum processo 5 s depois de fechar.
PRAZO_DO_FIM_S = 5
PRAZO_DA_JANELA_MS = 1000
# O do processo, desde o pedido (crates/host/src/hospedeiro/fechamento.rs).
PRAZO_DO_MOTOR_S = 3.3
JEITOS = {
    "JANELA": 1,
    "SAIR": 1,
    "SESSAO": 1,
    "SINAL": 1,
    "ACTIVITY": 1,
    "SYSTEM_EXIT": 1,
    "OCUPADA": 1,
    "MORTA": 1,
    "VARIAS": 3,
    "PARADA": 1,
}


@dataclass
class Fim:
    codigo: int
    # Do pedido de fechar até não haver mais nenhum processo.
    durou_s: float
    log: str
    # O que o roteiro disse depois do pedido.
    saida: str


class NaInstalacao:
    """O hello-webview numa raiz temporária, com o roteiro do teste no lugar do programa dele."""

    def __init__(self, pasta: Path, runtime: Path | None = None) -> None:
        """Com um `runtime` de teste, o app tem Lançador, e é por ele que abre."""
        self.pasta = pasta
        comando = runtime / teste_instalador.COMANDO.name if runtime else teste_instalador.COMANDO
        self.apk_runtime = [str(comando), "--raiz", str(pasta / "Instalacoes")]
        if runtime:
            self.apk_runtime += ["--lancadores", str(pasta / "Lancadores")]
            self.apk_runtime += ["--chaveiro", str(pasta / "teste.keychain-db")]
        subprocess.run([*self.apk_runtime, "instalar", str(APK)], check=True, capture_output=True)

    def abrir(self, *argumentos: str) -> subprocess.Popen[str]:
        servicos, classpath = servicos_no_android()
        with (self.pasta / "log.txt").open("a", encoding="utf-8") as log:
            return subprocess.Popen(
                [
                    *(*self.apk_runtime, "executar", PACOTE, "--janela-de-teste", "--so-no-log"),
                    *(*servicos, "--", "-cp", classpath),
                    *("apkruntime.servicos.RoteiroDoFimDaPagina", f"/data/app/{PACOTE}/base.apk"),
                    *argumentos,
                ],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=log,
                text=True,
                encoding="utf-8",
                start_new_session=True,
            )

    def log(self) -> str:
        return (self.pasta / "log.txt").read_text(encoding="utf-8")

    def gravar_e_fechar(
        self,
        jeito: str,
        valor: str,
        pausa_s: float = 0,
        ao_fechar: Callable[[int], None] = lambda _grupo: None,
    ) -> Fim:
        """Chama `ao_fechar`, com o grupo de processos do app, logo depois do pedido de fechar."""
        with self.abrir(jeito, valor, str(int(pausa_s * 1000))) as app:
            assert app.stdout
            for linha in app.stdout:
                if linha == "encerrar o processo da página\n":
                    self.sinalizar(app.pid, "type=renderer", signal.SIGKILL)
                if linha == f"fim pedido: {jeito}\n":
                    break
            else:
                raise AssertionError(f"o app não gravou:\n{self.log()[-4000:]}")
            inicio = time.monotonic()
            if jeito in ("SINAL", "PRINCIPAL_PARADA"):
                os.kill(processo_do_app(app.pid), signal.SIGTERM)
            if app_em_primeiro_plano() in pids_do_grupo(app.pid):
                raise AssertionError("o app de teste tomou o foco")
            ao_fechar(app.pid)
            while pids_do_grupo(app.pid):
                app.poll()
                if time.monotonic() - inicio > PRAZO_S:
                    raise AssertionError(f"o app não terminou:\n{self.log()[-4000:]}")
                time.sleep(0.01)
            durou_s = time.monotonic() - inicio
            return Fim(app.wait(), durou_s, self.log(), app.stdout.read())

    @staticmethod
    def sinalizar(grupo: int, comando: str, sinal: signal.Signals) -> None:
        achados = subprocess.run(
            ["pgrep", "-g", str(grupo), "-f", comando], capture_output=True, text=True, check=True
        ).stdout
        for pid in achados.split():
            os.kill(int(pid), sinal)

    def ler(self, paginas: int = 1) -> list[dict[str, str]]:
        """O que cada página lê do que a abertura anterior guardou."""
        return self.lido(self.abrir("ler", str(paginas)), paginas)

    def lido(self, aberto: subprocess.Popen[str], paginas: int = 1) -> list[dict[str, str]]:
        with aberto as app:
            saida, _ = app.communicate(timeout=PRAZO_S)
        if app.returncode != 0:
            raise AssertionError(f"código {app.returncode}:\n{self.log()[-4000:]}")
        lidos = re.findall(r"^página \d+: (\S+) (\S+) (\S+)$", saida, re.M)
        if len(lidos) != paginas:
            raise AssertionError(f"faltam páginas:\n{saida}\n{self.log()[-4000:]}")
        return [dict(zip(("localStorage", "cookie", "IndexedDB"), lido)) for lido in lidos]


class FimDaPagina(unittest.TestCase):
    def fechar_e_ler(self, numero: int, jeito: str) -> tuple[Fim, list[dict[str, str]]]:
        with tempfile.TemporaryDirectory() as pasta:
            app = NaInstalacao(Path(pasta).resolve())
            return app.gravar_e_fechar(jeito, f"v{numero}"), app.ler(JEITOS.get(jeito, 1))

    def test_janela_nativa_o_que_a_pagina_guardou_fica(self) -> None:
        with ThreadPoolExecutor(int(os.environ.get("NUCLEOS_MAX", "4"))) as juntos:
            feitos = list(zip(JEITOS, juntos.map(self.fechar_e_ler, range(len(JEITOS)), JEITOS)))
        for numero, (jeito, (fim, lidos)) in enumerate(feitos):
            print(f"medida: fechar por {jeito}: tudo fora em {fim.durou_s:.2f} s", file=sys.stderr)
            with self.subTest(jeito=jeito):
                codigo = CODIGO_DO_PRAZO if jeito == "PARADA" else 0
                self.assertEqual(fim.codigo, codigo, fim.log[-4000:])
                self.assertLess(fim.durou_s, PRAZO_DO_FIM_S, fim.log[-4000:])
                esperado = dict.fromkeys(("localStorage", "cookie", "IndexedDB"), f"v{numero}")
                self.assertEqual(lidos, [esperado] * JEITOS[jeito], fim.log[-4000:])
                if jeito == "PARADA":
                    # O app segura o processo por 3 s, e a janela não espera por ele.
                    dito = re.fullmatch(r"janela fora em (\d+) ms\n", fim.saida)
                    self.assertTrue(dito, fim.saida)
                    self.assertLess(int(dito[1]), PRAZO_DA_JANELA_MS)
                    print(f"medida: {fim.saida.strip()}, com o app parado", file=sys.stderr)

    def test_janela_nativa_o_motor_que_nao_desliga_nao_segura_o_processo(self) -> None:
        with tempfile.TemporaryDirectory() as pasta:
            fim = NaInstalacao(Path(pasta).resolve()).gravar_e_fechar("MOTOR_PARADO", "v")
        print(f"medida: com o motor parado: tudo fora em {fim.durou_s:.2f} s", file=sys.stderr)
        self.assertEqual(fim.codigo, 0, fim.log[-4000:])
        self.assertGreater(fim.durou_s, PRAZO_DO_MOTOR_S - 0.5)
        self.assertLess(fim.durou_s, PRAZO_DO_FIM_S)
        self.assertRegex(fim.log, r"WebView: o motor das páginas não desligou em \d+ ms")
        self.assertNotIn("ciclo de vida", fim.log)

    def test_janela_nativa_o_que_a_pagina_guardou_fica_sem_o_motor_desligar(self) -> None:
        """O app que trava 3 s deixa ao motor 0,3 s, e às vezes as páginas não fechavam a tempo: o
        localStorage se perdia em 6 de 165. Com a thread principal parada, elas nunca
        fecham. O que as páginas gravaram está noutro processo, e só os cookies estão no motor."""
        fim, [lido] = self.fechar_e_ler(7, "PRINCIPAL_PARADA")
        self.assertLess(fim.durou_s, PRAZO_DO_FIM_S)
        self.assertIn("WebView: o motor das páginas não desligou", fim.log)
        guardado = (lido["localStorage"], lido["IndexedDB"])
        self.assertEqual(guardado, ("v7", "v7"), fim.log[-4000:])

    def test_janela_nativa_abrir_de_novo_antes_de_o_processo_sair(self) -> None:
        with tempfile.TemporaryDirectory() as pasta:
            app = NaInstalacao(Path(pasta).resolve())
            abertos = []

            def abrir(grupo: int) -> None:
                self.assertNotEqual(pids_do_grupo(grupo), set())
                abertos.append((app.abrir("ler", "1"), time.monotonic()))

            # A thread de interface parada segura o processo antigo por mais de 3 s.
            fim = app.gravar_e_fechar("PARADA", "v", ao_fechar=abrir)
            [(novo, inicio)] = abertos
            [lido] = app.lido(novo)
            self.assertEqual(set(lido.values()), {"v"}, app.log()[-4000:])
            self.assertGreater(time.monotonic() - inicio, fim.durou_s)
            self.assertNotIn("está aberto", app.log())

    def test_janela_nativa_o_finder_reabre_o_app_que_esta_fechando(self) -> None:
        with tempfile.TemporaryDirectory() as temporaria:
            pasta = Path(temporaria).resolve()
            app = NaInstalacao(pasta, runtime_de_teste(pasta))
            fim = app.gravar_e_fechar("REABERTO", "v")
            self.assertEqual(fim.codigo, 0, fim.log[-4000:])
            [lancador] = (pasta / "Lancadores").glob("*.app")
            pedidos = re.findall("^acompanhante: (.*)$", fim.log, re.M)
            self.assertEqual(pedidos, [f"reabriria {lancador}"], fim.log[-4000:])


if __name__ == "__main__":
    unittest.main()
