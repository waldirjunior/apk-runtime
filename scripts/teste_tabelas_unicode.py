# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Confere as classes de caractere largo dos shims contra o UnicodeData.txt do ICU do Android."""

from __future__ import annotations

import unittest

import tabelas_unicode as t


class Tabelas(unittest.TestCase):
    def test_arquivo_igual_ao_gerado(self) -> None:
        self.assertEqual(t.principal([]), 0)

    def test_faixas(self) -> None:
        todas = t.categorias()
        self.assertEqual(todas[0x4E00], "Lo")
        self.assertEqual(todas[0x9FFF], "Lo")
        digitos = t.faixas(todas, t.TABELAS["DIGITOS"][1])
        self.assertIn((0x660, 0x669), digitos)
        self.assertEqual(digitos, sorted(digitos))


if __name__ == "__main__":
    unittest.main()
