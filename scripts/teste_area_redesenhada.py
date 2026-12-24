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
    f"ok uma View que o hwui põe numa camada some e volta: {IGUAL}",
    f"ok uma View com sombra anda: {IGUAL}",
    f"ok uma View numa camada anda: {IGUAL}",
    f"ok uma View inclina em perspectiva: {IGUAL}",
    f"ok um texto anda: {IGUAL}",
    f"ok o filho troca de pai e de lugar no mesmo quadro: {IGUAL}",
    f"ok uma View sai e outra entra: {IGUAL}",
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
