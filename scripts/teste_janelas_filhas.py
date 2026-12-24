# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste das janelas que o app abre por cima da Activity (Degrau 1; ADR 0015).

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDasJanelasFilhas.kt sobre o
hello-kotlin.apk, sem janela e com a janela nativa de teste do macOS. Os cliques e as teclas são
feitos pelo próprio processo, sem permissão de privacidade e sem tomar o foco. Confere, na foto do
que a janela mostra, a alça do cursor, a seleção com a barra de copiar, um menu e o diálogo, cada
um no lugar em que o framework o pôs, com o toque e o teclado indo para a janela certa."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste

ESPERADO = [
    "ok clique num campo com texto: a alça do cursor na tela, no lugar dela",
    "ok alça arrastada: o cursor no começo do texto",
    "ok com a alça aberta, o toque fora dela chega à Activity",
    "ok alça fechada: a tela é a da Activity",
    "ok clique duplo: a palavra selecionada, com as duas alças e a barra de copiar",
    "ok Copiar na barra: a palavra na área de transferência",
    "ok toque longo numa palavra: ela selecionada, com a barra de copiar",
    "ok menu preso ao botão: a escolha chega ao app, e o toque fora dele só o fecha",
    "ok diálogo no meio da tela, com o foco e a Activity escurecida",
    "ok tecla e OK no diálogo: ele fecha, e o foco volta ao campo da Activity",
    "ok toque fora do diálogo: ele fecha, e a Activity não recebe o toque",
    "ok diálogo escondido no meio de um toque: o gesto é cancelado, e o foco volta à Activity",
    "ok janela redimensionada com o diálogo aberto: ele vai para o meio da tela nova",
    "ok SurfaceView: a área vazia, sem superfície, e o app continua",
    "ok imagem do app na janela, com a cor certa",
]


class JanelasFilhas(unittest.TestCase):
    def rodar_roteiro(self, modo: str) -> None:
        log = app_em_teste.rodar(self, modo, "TestesDasJanelasFilhas", [], ESPERADO)
        self.assertRegex(log, r'SurfaceView: .*camada "Background for .* SurfaceView\[')

    def test_sem_janela(self) -> None:
        self.rodar_roteiro(app_em_teste.SEM_JANELA)

    def rodar_com_dialogo_na_abertura(self, modo: str) -> None:
        for quando in ("ONCREATE", "ONRESUME"):
            with self.subTest(quando=quando):
                esperado = [
                    f"ok diálogo aberto no {quando}: por cima da Activity, com o foco e o toque"
                ]
                app_em_teste.rodar(self, modo, "TestesDasJanelasFilhas", [quando], esperado)

    def test_dialogo_na_abertura_sem_janela(self) -> None:
        self.rodar_com_dialogo_na_abertura(app_em_teste.SEM_JANELA)

    def test_dialogo_na_abertura_janela_nativa(self) -> None:
        self.rodar_com_dialogo_na_abertura(app_em_teste.JANELA_NATIVA)

    def test_janela_nativa(self) -> None:
        self.rodar_roteiro(app_em_teste.JANELA_NATIVA)


if __name__ == "__main__":
    unittest.main()
