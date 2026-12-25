# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da área que cada quadro do app redesenha (patches/frameworks/base/0080).

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDaAreaRedesenhada.kt sobre o
hello-kotlin.apk, sem janela e com a janela nativa de teste do macOS: cada mudança numa View é
comparada com a mesma tela redesenhada por inteiro, pixel a pixel."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste

IGUAL = "igual à tela redesenhada por inteiro"
ESPERADO = [
    f"ok um anel no fundo da View gira: {IGUAL}, com pouca área",
    f"ok uma View que desenha fora dos limites anda: {IGUAL}, com pouca área",
    f"ok um grupo cresce com o filho que desenha fora dele: {IGUAL}, com pouca área",
    f"ok o filho anda dentro do grupo que gira: {IGUAL}, com pouca área",
    f"ok uma View some e volta: {IGUAL}, com pouca área",
    f"ok traços de menos de um pixel andam: {IGUAL}, com pouca área",
    f"ok um anel gira dentro de uma camada: {IGUAL}, com pouca área",
    f"ok uma View com sombra anda: {IGUAL}",
    f"ok uma View numa camada anda: {IGUAL}",
    f"ok uma camada muda escondida, e volta com outra dentro: {IGUAL}",
    f"ok o desenho para com camadas por desenhar, e volta: {IGUAL}",
    f"ok a janela muda de tamanho com uma camada por desenhar: {IGUAL}",
    f"ok uma camada encolhe com o que mudou fora do tamanho novo: {IGUAL}",
    f"ok anda um grupo com mais Views do que a área mede: {IGUAL}",
    f"ok uma View inclina em perspectiva: {IGUAL}",
    f"ok um texto anda: {IGUAL}",
    f"ok anda o pai de quem recorta e tem desfoque: {IGUAL}",
    f"ok anda o avô de um ripple que desenha fora do grupo: {IGUAL}",
    f"ok o filho troca de pai e de lugar no mesmo quadro: {IGUAL}",
    f"ok o filho vai para uma camada feita antes do quadro: {IGUAL}",
    f"ok o filho troca de pai no quadro em que o avô some: {IGUAL}",
    f"ok uma View redesenha o que tem fora dos limites: {IGUAL}, com pouca área",
    f"ok um grupo grava de novo a lista em que o filho andou: {IGUAL}, com pouca área",
    f"ok uma View sai e volta para o pai: {IGUAL}",
    f"ok o filho vai para outra janela, desenhada antes: {IGUAL}",
]


class AreaRedesenhada(unittest.TestCase):
    def test_sem_janela(self) -> None:
        app_em_teste.rodar(self, app_em_teste.SEM_JANELA, "TestesDaAreaRedesenhada", [], ESPERADO)

    def test_janela_nativa(self) -> None:
        app_em_teste.rodar(
            self, app_em_teste.JANELA_NATIVA, "TestesDaAreaRedesenhada", [], ESPERADO
        )


if __name__ == "__main__":
    unittest.main()
