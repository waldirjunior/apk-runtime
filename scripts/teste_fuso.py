# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do fuso horário do app pelo do sistema hospedeiro (Degrau 5).

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDoFuso.kt sobre o
hello-kotlin.apk, sem janela e com a janela nativa de teste do macOS, aberto no fuso dos testes,
GMT, e em outro: o app o vê na abertura, e cada mudança com ele aberto chega como
ACTION_TIMEZONE_CHANGED, sem recriar a Activity. O fuso é sintético e só do processo do teste: o do
Mac não conta. O da libc das bibliotecas nativas do app, que é o mesmo, está nos testes de
crates/shims."""

from __future__ import annotations

import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste

CRIADA = re.compile(r"HelloKotlin.*: Activity\.onCreate")
DEPOIS = ["ok America/New_York: 07:00, 08:00", "ok America/Sao_Paulo: 09:00, 09:00"]


class Fuso(unittest.TestCase):
    def rodar(self, modo: str) -> None:
        for argumentos, inicial in (
            ([], "ok GMT: 12:00, 12:00"),
            (["Asia/Kolkata"], "ok Asia/Kolkata: 17:30, 17:30"),
        ):
            with self.subTest(argumentos=argumentos):
                log = app_em_teste.rodar(self, modo, "TestesDoFuso", argumentos, [inicial, *DEPOIS])
                self.assertEqual(len(CRIADA.findall(log)), 1, log[-3000:])

    def test_sem_janela(self) -> None:
        self.rodar(app_em_teste.SEM_JANELA)

    def test_janela_nativa(self) -> None:
        self.rodar(app_em_teste.JANELA_NATIVA)


if __name__ == "__main__":
    unittest.main()
