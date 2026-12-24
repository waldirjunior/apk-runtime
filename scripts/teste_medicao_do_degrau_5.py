# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários da medição do Degrau 5 (tests/degrau-5-orca-tela-inicial/medir_degrau_5.py): a
fluidez das trocas de página, sem contar o tempo parado entre elas, e as fases da abertura."""

from __future__ import annotations

import sys
import unittest
from datetime import datetime
from pathlib import Path

sys.path.insert(
    0, str(Path(__file__).resolve().parent.parent / "tests" / "degrau-5-orca-tela-inicial")
)

import medir_degrau_5 as medicao


class Medicao(unittest.TestCase):
    def test_fluidez_das_transicoes(self) -> None:
        inteira = [100 + n * 1000 / 60 for n in range(31)]
        fps, maior, perdidos = medicao.fluidez_das_transicoes([inteira, inteira])
        self.assertEqual((round(fps), round(maior), perdidos), (60, 17, 0))
        fps, maior, perdidos = medicao.fluidez_das_transicoes(
            [inteira, inteira[:10] + inteira[12:]]
        )
        self.assertEqual((round(fps), round(maior), perdidos), (58, 50, 1))

    def test_fases_da_abertura(self) -> None:
        fases = medicao.ORCA_MOBILE.fases
        log = "\n".join(
            f"12-23 10:00:0{n}.500 1 1 I x: {marcador}" for n, (_, marcador) in enumerate(fases)
        )
        inicio = datetime(2026, 12, 23, 10, 0, 0).timestamp()
        tempos = medicao.medicao.fases_do_log(log, inicio, fases)
        self.assertEqual([round(t, 3) for t in tempos], [n + 0.5 for n in range(len(fases))])
        with self.assertRaisesRegex(SystemExit, "tela inicial completa"):
            medicao.medicao.fases_do_log(log.replace("OrcaMobile", "x"), inicio, fases)


if __name__ == "__main__":
    unittest.main()
