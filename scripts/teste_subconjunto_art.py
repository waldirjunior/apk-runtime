# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D0.7 do Degrau 0: o subconjunto dos testes do próprio ART fechado em D0.2
(tests/degrau-0-art-macos/subconjunto-d0.7.txt, 28 gtests e 90 run-tests, mais 2 do Degrau J)
passa no macOS. Os run-tests rodam nos dois interpretadores e, no nterp, também com o coletor sob
pressão.

Os testes rodam por scripts/subconjunto_art.py, que monta a compilação e a execução fora do build
do AOSP. Requer scripts/compilar-art (que compila o art_libartbase_tests) e
scripts/compilar-boot-classpath.
"""

from __future__ import annotations

import unittest

import subconjunto_art


class SubconjuntoDoArt(unittest.TestCase):
    def test_lista_fechada_em_d02(self) -> None:
        itens = subconjunto_art.ler_lista()
        self.assertEqual(sum(tipo == "gtest" for tipo, _ in itens), 28)
        self.assertEqual(sum(tipo == "run-test" for tipo, _ in itens), 92)

    def test_todos_passam(self) -> None:
        if not subconjunto_art.GTESTS.is_file():
            self.fail("art_libartbase_tests ausente: rode scripts/compilar-art")
        for resultado in subconjunto_art.rodar(subconjunto_art.ler_lista()):
            with self.subTest(teste=f"{resultado.tipo} {resultado.nome}"):
                self.assertTrue(resultado.passou, resultado.detalhe)


if __name__ == "__main__":
    unittest.main()
