# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D1.8 do Degrau 1: redimensionar a janela refaz o layout, na densidade da tela.

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDoTamanho.kt sobre o hello-kotlin.apk,
sem janela e com a janela nativa de teste do macOS, com a borda arrastada pelo próprio processo.
Confere o layout e o quadro no último tamanho de um arrasto, sem recriar a Activity; o tamanho
mínimo; a janela deitada, com a Activity recriada na mesma janela; a mesma janela numa tela de outra
escala; e os marcadores do app com o tamanho novo.
"""

from __future__ import annotations

import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste

DESENHO = [
    r'ok texto "Olá do APK Runtime" desenhado na caixa medida \d+x\d+: tinta em toda a linha, '
    r"\d+% dos pixels",
    r"ok botão desenhado na caixa do layout \d+x\d+",
    r"ok campo desenhado na caixa do layout \d+x\d+",
    "ok abaixo das Views, só o fundo da janela",
]


def tela(largura: int, altura: int) -> list[str]:
    return [
        rf"ok {largura} x {altura} dp a \d+ dpi: layout, quadro e janela de \d+x\d+",
        *DESENHO,
    ]


ESPERADO = [
    *tela(480, 700),
    r"medida: quadros no arrasto de 60 tamanhos em 960 ms: \d+",
    *tela(240, 320),
    r"ok tamanho mínimo da janela: .*conteúdo de 240x320 pontos.*",
    *tela(720, 480),
    "ok janela deitada: Activity recriada na mesma janela, com o texto do campo mantido",
    r"ok antes de o app desenhar o tamanho novo: o quadro anterior no canto e \d+ pixels do fundo "
    "da janela",
    *tela(760, 560),
    *tela(720, 480),
    *tela(720, 480),
    "ok tela de outra escala: a mesma janela em dp, com a densidade nova",
]
LAYOUT = re.compile(r"HelloKotlin.*: layout: (\d+)x(\d+) px a (\d+) dpi$", re.M)
CICLO = re.compile(r"HelloKotlin.*: Activity\.(on\w+)")


class Tamanho(unittest.TestCase):
    def rodar(self, modo: str) -> None:
        log = app_em_teste.rodar(self, modo, "TestesDoTamanho", [], ESPERADO)
        layouts = [tuple(map(int, m)) for m in LAYOUT.findall(log)]
        em_dp = [(largura * 160 // d, altura * 160 // d) for largura, altura, d in layouts]
        densidades = [d for _, _, d in layouts]
        for tamanho in ((360, 640), (480, 700), (240, 320), (720, 480)):
            self.assertIn(tamanho, em_dp)
        self.assertEqual(em_dp[-2:], [(720, 480)] * 2)
        self.assertNotEqual(densidades[-2], densidades[-1])
        ciclo = CICLO.findall(log)
        recriada = ["onPause", "onStop", "onDestroy", "onCreate", "onStart", "onResume"]
        self.assertEqual(ciclo, [*recriada[3:], *(recriada * 3)], log)

    def test_sem_janela(self) -> None:
        self.rodar(app_em_teste.SEM_JANELA)

    def test_janela_nativa(self) -> None:
        self.rodar(app_em_teste.JANELA_NATIVA)

    def test_janela_nativa_aberta_noutra_escala(self) -> None:
        esperado = [
            *tela(360, 640),
            "ok janela aberta noutra tela que a anunciada: a densidade é a da tela dela, e o "
            "clique chega ao botão",
        ]
        modo = app_em_teste.JANELA_NATIVA
        app_em_teste.rodar(self, modo, "TestesDoTamanho", ["ABERTURA"], esperado)


if __name__ == "__main__":
    unittest.main()
