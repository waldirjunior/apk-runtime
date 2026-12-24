# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D1.9 do Degrau 1: o Instalador instala, executa, lista e remove.

Roda o comando apk-runtime do pacote do Runtime (crates/instalador) com o hello-kotlin.apk, numa
raiz de Instalações temporária: a raiz padrão, no Application Support do usuário, nunca é tocada.
Instala o APK, confere a pasta, lista, executa pelo nome do pacote até a Activity retomada, recusa
abrir de novo e remover com o app aberto, encerra o app, confere que os dados ficaram, remove e
confere que a pasta da Instalação sumiu."""

from __future__ import annotations

import json
import os
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_fechamento import processo_do_app
from teste_janela import APK, RAIZ, pids_do_grupo

COMANDO = RAIZ / "saida" / "pacote" / "apk-runtime"
PACOTE = "apkruntime.hello"
PRAZO_S = 60


class Instalador(unittest.TestCase):
    def setUp(self) -> None:
        for caminho in (COMANDO, APK):
            if not caminho.exists():
                self.fail(f"{caminho} ausente: rode scripts/testar")
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.raiz = Path(pasta.name) / "Instalacoes"
        padrao = Path.home() / "Library" / "Application Support" / "APK Runtime"
        antes = padrao.exists()
        self.addCleanup(lambda: self.assertEqual(padrao.exists(), antes, "a raiz padrão mudou"))

    def comando(self, *argumentos: str) -> tuple[int, str, str]:
        r = subprocess.run(
            [str(COMANDO), "--raiz", str(self.raiz), *argumentos],
            capture_output=True,
            text=True,
            check=False,
            timeout=PRAZO_S,
        )
        return r.returncode, r.stdout, r.stderr

    def test_instala_executa_lista_e_remove(self) -> None:
        self.assertEqual(self.comando("listar"), (0, "", ""))
        instalacao = self.raiz / PACOTE
        codigo, saida, erro = self.comando("instalar", str(APK))
        self.assertEqual(
            (codigo, saida),
            (0, f"{PACOTE} instalado: Hello Kotlin, versão 1.0, em {instalacao}\n"),
            erro,
        )
        self.assertEqual((instalacao / "base.apk").read_bytes(), APK.read_bytes())
        registro = json.loads((instalacao / "instalacao.json").read_text(encoding="utf-8"))
        self.assertEqual((registro["pacote"], registro["uid"]), (PACOTE, 10000))
        self.assertEqual(self.comando("listar"), (0, f"{PACOTE}\t1.0\tHello Kotlin\n", ""))
        codigo, _, erro = self.comando("instalar", str(APK))
        self.assertEqual(codigo, 1)
        self.assertIn("já está instalado", erro)

        self.executar_e_encerrar(instalacao)

        preferencias = instalacao / "dados" / "shared_prefs" / "hello.xml"
        self.assertIn('name="parou" value="true"', preferencias.read_text(encoding="utf-8"))
        self.assertEqual(
            self.comando("remover", PACOTE), (0, f"{PACOTE} removido: {instalacao} apagada\n", "")
        )
        self.assertEqual(list(self.raiz.iterdir()), [])
        codigo, _, erro = self.comando("executar", PACOTE)
        self.assertEqual((codigo, erro), (1, f"apk-runtime: {PACOTE} não está instalado\n"))

    def executar_e_encerrar(self, instalacao: Path) -> None:
        log = instalacao.parent.parent / "log.txt"
        with (
            log.open("w", encoding="utf-8") as saida,
            subprocess.Popen(
                [str(COMANDO), "--raiz", str(self.raiz), "executar", PACOTE, "--sem-janela"],
                stdin=subprocess.DEVNULL,
                stdout=saida,
                stderr=saida,
                start_new_session=True,
            ) as processo,
        ):
            limite = time.monotonic() + PRAZO_S
            while "Activity.onResume" not in log.read_text(encoding="utf-8"):
                self.assertIsNone(processo.poll(), log.read_text(encoding="utf-8")[-3000:])
                self.assertLess(time.monotonic(), limite, "a Activity não foi retomada")
                time.sleep(0.05)
            aberto = f"apk-runtime: {PACOTE} está aberto\n"
            self.assertEqual(self.comando("remover", PACOTE), (1, "", aberto))
            self.assertEqual(self.comando("executar", PACOTE, "--sem-janela"), (1, "", aberto))
            self.assertTrue((instalacao / "base.apk").exists())
            os.kill(processo_do_app(processo.pid), signal.SIGTERM)
            self.assertEqual(processo.wait(timeout=PRAZO_S), 0)
            self.assertEqual(pids_do_grupo(processo.pid), set())

    def test_apk_recusado_e_uso_errado(self) -> None:
        invalido = self.raiz.parent / "invalido.apk"
        invalido.write_bytes(b"nada")
        codigo, _, erro = self.comando("instalar", str(invalido))
        self.assertEqual((codigo, erro), (1, f"apk-runtime: {invalido}: não é um arquivo ZIP\n"))
        for argumentos in (("instalar",), ("remover",), ("outro",), ("listar", "x")):
            codigo, _, erro = self.comando(*argumentos)
            self.assertEqual(codigo, 2, argumentos)
            self.assertIn("uso: apk-runtime", erro)
        codigo, _, erro = self.comando("remover", "../invalido.apk")
        self.assertEqual(codigo, 1)
        self.assertIn("nome de pacote inválido", erro)
        self.assertTrue(invalido.exists())


if __name__ == "__main__":
    unittest.main()
