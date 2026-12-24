# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D1.10 do Degrau 1: fechar a janela encerra o processo.

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDoFechamento.kt sobre o
hello-kotlin.apk, numa Instalação nova por pedido, com o processo-do-app: sem janela e com a janela
nativa de teste do macOS. O fim é pedido pelo botão de fechar da janela, por sair do app (o que o
Cmd+Q e o fim da sessão fazem), por SIGTERM e pela própria Activity: a Activity passa por onPause,
onStop e onDestroy, a preferência que ela grava no onStop está no disco, e o processo sai com 0,
sem deixar nenhum outro. Com a thread de interface parada, o Runtime encerra o processo 3 s depois
do pedido e diz por quê. Uma exceção que o app não trata também encerra o processo, com a pilha no
log."""

from __future__ import annotations

import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_janela import APK, RAIZ, app_em_primeiro_plano, pids_do_grupo
from teste_vm_art import instalacao_de_teste, servicos_no_android

PRAZO_S = 60
# O prazo que a camada de hospedeiro dá ao app (crates/host/src/hospedeiro/fechamento.rs).
PRAZO_DO_FECHAMENTO_S = 3
CODIGO_DO_PRAZO = 3
# O código de saída de um app que cai no Android (RuntimeInit).
CODIGO_DA_EXCECAO = 10
MARCADOR = re.compile(r"HelloKotlin.*: (Activity\.on\w+)")
FIM_DA_ACTIVITY = ["Activity.onPause", "Activity.onStop", "Activity.onDestroy"]


def processo_do_app(grupo: int) -> int:
    """O pid do processo-do-app no grupo de processos do lançador."""
    saida = subprocess.run(
        ["pgrep", "-g", str(grupo), "-f", "processo-do-app"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    return int(saida.split()[-1])


class Fechamento(unittest.TestCase):
    def fechar(self, modo: str, pedido: str) -> tuple[int, float, str, str]:
        """O código de saída, o tempo do pedido até o fim, o log e as preferências do app."""
        if not APK.is_file():
            self.fail(f"{APK} ausente: rode scripts/compilar-hello-kotlin")
        raizes, classpath = servicos_no_android()
        with tempfile.TemporaryDirectory() as pasta:
            instalacao = Path(pasta) / "instalacao"
            comando = [
                str(RAIZ / "scripts" / "executar-art"),
                *raizes,
                *instalacao_de_teste(instalacao, APK),
                "--framework",
                modo,
                "-Xmx128m",
                "-cp",
                classpath,
                "apkruntime.servicos.TestesDoFechamento",
                "/data/app/apkruntime.hello/base.apk",
                pedido,
            ]
            erros = Path(pasta) / "erros.txt"
            with (
                erros.open("w", encoding="utf-8") as saida_de_erros,
                subprocess.Popen(
                    comando,
                    stdin=subprocess.DEVNULL,
                    stdout=subprocess.PIPE,
                    stderr=saida_de_erros,
                    text=True,
                    encoding="utf-8",
                    start_new_session=True,
                ) as processo,
            ):
                assert processo.stdout
                linha = processo.stdout.readline()
                inicio = time.monotonic()
                if pedido == "SINAL":
                    os.kill(processo_do_app(processo.pid), signal.SIGTERM)
                self.assertNotIn(app_em_primeiro_plano(), pids_do_grupo(processo.pid))
                codigo = processo.wait(timeout=PRAZO_S)
                tempo = time.monotonic() - inicio
                resto = processo.stdout.read()
                self.assertEqual(pids_do_grupo(processo.pid), set(), "processo vivo depois do fim")
            log = erros.read_text(encoding="utf-8")
            self.assertEqual((linha + resto).strip(), f"fim pedido: {pedido}", log[-4000:])
            preferencias = [p.read_text(encoding="utf-8") for p in instalacao.rglob("hello.xml")]
        return codigo, tempo, log, "".join(preferencias)

    def conferir_fim_do_app(self, modo: str, pedido: str) -> None:
        with self.subTest(pedido=pedido):
            codigo, tempo, log, preferencias = self.fechar(modo, pedido)
            self.assertEqual(codigo, 0, log[-4000:])
            self.assertLess(tempo, PRAZO_DO_FECHAMENTO_S)
            self.assertEqual(MARCADOR.findall(log)[-3:], FIM_DA_ACTIVITY, log[-4000:])
            self.assertIn('<boolean name="parou" value="true" />', preferencias)
            print(f"medida: fim do app por {pedido}: {tempo:.2f} s", file=sys.stderr)

    def test_sem_janela(self) -> None:
        for pedido in ("JANELA", "SAIR", "ACTIVITY", "SINAL"):
            self.conferir_fim_do_app("--sem-janela", pedido)

    def test_janela_nativa(self) -> None:
        for pedido in ("JANELA", "SAIR", "ACTIVITY"):
            self.conferir_fim_do_app("--janela-de-teste", pedido)

    def test_thread_de_interface_parada(self) -> None:
        codigo, tempo, log, _ = self.fechar("--sem-janela", "PARADA")
        self.assertEqual(codigo, CODIGO_DO_PRAZO, log[-4000:])
        self.assertGreater(tempo, PRAZO_DO_FECHAMENTO_S - 0.5)
        self.assertLess(tempo, PRAZO_DO_FECHAMENTO_S + 1.5)
        self.assertIn(
            "APK Runtime: a thread de interface do app não leu o pedido de fechar em 3 s; "
            "o Runtime encerrou o processo",
            log,
        )

    def test_excecao_nao_tratada(self) -> None:
        codigo, tempo, log, _ = self.fechar("--sem-janela", "EXCECAO")
        self.assertEqual(codigo, CODIGO_DA_EXCECAO, log[-4000:])
        self.assertLess(tempo, PRAZO_DO_FECHAMENTO_S)
        self.assertRegex(log, r"AndroidRuntime: FATAL EXCEPTION: main, PID: \d+")
        self.assertIn("java.lang.IllegalStateException: do app", log)


if __name__ == "__main__":
    unittest.main()
