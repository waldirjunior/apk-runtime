# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Confere a cobertura dos shims: todo símbolo que o app importa existe em crates/shims."""

from __future__ import annotations

import subprocess
import unittest
from pathlib import Path

from cobertura_dos_shims import comparar, exportados, importados

RAIZ = Path(__file__).resolve().parent.parent


class Cobertura(unittest.TestCase):
    def test_todos_os_simbolos_da_lista(self) -> None:
        resultado = subprocess.run(
            [str(RAIZ / "scripts" / "cobertura-dos-shims")],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stdout + resultado.stderr)
        self.assertIn("cobertura: 100.0%", resultado.stdout)

    def test_falta_e_sobra(self) -> None:
        pedidos = importados()
        self.assertIn(("libc", "setbuf"), pedidos)
        self.assertIn(("libm", "sqrtl"), pedidos)
        self.assertNotIn(("libdl", "dlopen"), pedidos)
        oferecidos = exportados("libc.so\tmalloc\nlibm.so\tj0\n")
        self.assertEqual(
            comparar({("libc", "malloc"), ("libc", "free")}, oferecidos),
            ["falta free em libc.so", "libm.so exporta j0, que ninguém importa"],
        )


if __name__ == "__main__":
    unittest.main()
