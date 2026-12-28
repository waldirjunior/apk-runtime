# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Os três programas do Degrau J com o JIT (teste_nterp.py os descreve): CadaInstrucao, PilhaCheia e
EscritasComColeta, no modo comum, no que compila tudo e nos dois com o coletor sob pressão."""

from __future__ import annotations

import unittest

import run_tests_do_art
import teste_nterp
from teste_jit import PACOTE

MODOS = {
    modo: run_tests_do_art.MODOS[modo] for modo in ("jit", "tudo", "jit-gcstress", "tudo-gcstress")
}


class ProgramasNoJit(teste_nterp.Programas, unittest.TestCase):
    MODOS = MODOS
    MODOS_DA_PILHA = ("jit", "tudo")
    RODADAS = 2
    SCRIPT = PACOTE / "executar"


if __name__ == "__main__":
    unittest.main()
