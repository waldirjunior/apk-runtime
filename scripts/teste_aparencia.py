# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do modo noturno do app pela aparência do sistema hospedeiro (Degrau 5).

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDaAparencia.kt sobre o
hello-kotlin.apk, sem janela e com a janela nativa de teste do macOS, aberto na aparência clara e na
escura: o app a vê na abertura, sem ser recriado, e cada mudança com ele aberto recria a Activity
uma vez. A aparência é sintética e só do processo do teste: a do Mac nem é mudada nem conta. Que um
app que declara uiMode não é recriado está em tests/degrau-5-orca-tela-inicial, e a página de um
WebView, em teste_webview.py."""

from __future__ import annotations

import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste

CRIADA = re.compile(r"HelloKotlin.*: Activity\.onCreate")


class Aparencia(unittest.TestCase):
    def rodar(self, modo: str) -> None:
        for argumentos in ([], ["ESCURA"]):
            inicial, outro = ("ligado", "desligado") if argumentos else ("desligado", "ligado")
            esperado = [
                f"ok modo noturno {estado}: na Activity, no Application e no UiModeManager"
                for estado in (inicial, outro, inicial)
            ]
            with self.subTest(argumentos=argumentos):
                log = app_em_teste.rodar(self, modo, "TestesDaAparencia", argumentos, esperado)
                self.assertEqual(len(CRIADA.findall(log)), 3, log[-3000:])

    def test_sem_janela(self) -> None:
        self.rodar(app_em_teste.SEM_JANELA)

    def test_janela_nativa(self) -> None:
        self.rodar(app_em_teste.JANELA_NATIVA)


if __name__ == "__main__":
    unittest.main()
