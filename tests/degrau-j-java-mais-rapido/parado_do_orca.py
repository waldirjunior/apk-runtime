# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta do app parado (integracao.sh): o Orca Mobile oficial, na tela inicial e com a
janela de teste, gasta até 25 milhões de instruções por segundo, somando os processos do app. A meta
é a do portão P4. As instruções não variam com a frequência do processador nem com a carga da
máquina: uma rodada basta, e o teto não leva folga a mais. O nterp gasta 17 milhões, e o JIT, 9."""

from __future__ import annotations

import sys
import unittest
from collections import defaultdict
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RAIZ / "tests" / "desempenho-do-java"))

import comparar  # noqa: E402

MILHOES_POR_SEGUNDO = 25


class AppParado(unittest.TestCase):
    def test_orca_mobile_parado_na_tela_inicial(self) -> None:
        medidas: dict[str, list[float]] = defaultdict(list)
        comparar.rodar("orca", "parado", RAIZ / "saida" / "pacote", [], medidas)
        [instrucoes] = medidas["milhões de instruções/s"]
        print(f"medida: {instrucoes:.1f} milhões de instruções por segundo", flush=True)
        self.assertLessEqual(instrucoes, MILHOES_POR_SEGUNDO)


if __name__ == "__main__":
    unittest.main()
