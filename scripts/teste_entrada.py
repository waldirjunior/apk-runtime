# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D1.6 do Degrau 1: o clique do mouse chega ao app como toque.

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDaEntrada.kt sobre o hello-kotlin.apk,
numa Instalação nova, com o processo-do-app: sem janela, com a entrada posta na fila de eventos do
hospedeiro, e com a janela nativa de teste do macOS, com a entrada feita de eventos do AppKit
criados no próprio processo e entregues à janela dele, sem permissão de privacidade e sem tomar o
foco. Confere o toque que o app recebe, o contador na tela, o marcador do app no log, o arrasto, o
CANCEL quando a janela perde o foco no meio do clique, a animação de toque do botão e a janela
parada depois.
"""

from __future__ import annotations

import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste

ESPERADO = [
    "ok janela com o foco do teclado",
    "ok clique no botão: DOWN e UP de um dedo na tela de toque, na posição do clique",
    r'ok contador na tela: "Olá do APK Runtime \(1\)", com \d+ pixels mudados no texto e \d+ fora '
    "dele",
    "ok arrasto para fora do botão: 12 amostras na ordem, sem clique",
    "ok perda do foco com o botão apertado: CANCEL, sem clique e sem o resto do gesto",
    "ok trackpad e roda: ACTION_SCROLL de mouse, com os pixels do sistema nos eixos",
    r"medida: do clique ao quadro, em 5 cliques: mediana [\d.]+ ms, de [\d.]+ ms a [\d.]+ ms",
    "ok animação de toque do botão no RenderThread em todos os cliques",
    r"medida: animação de toque do botão: [\d.]+ quadros por segundo",
    "ok parada depois dos cliques: nenhum quadro novo",
]


class Entrada(unittest.TestCase):
    def rodar(self, modo: str) -> None:
        log = app_em_teste.rodar(self, modo, "TestesDaEntrada", [], ESPERADO)
        self.assertRegex(log, re.compile(r"HelloKotlin.*: botão: 1$", re.M))

    def test_sem_janela(self) -> None:
        self.rodar(app_em_teste.SEM_JANELA)

    def test_janela_nativa(self) -> None:
        self.rodar(app_em_teste.JANELA_NATIVA)


if __name__ == "__main__":
    unittest.main()
