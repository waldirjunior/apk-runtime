# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D0.6 do Degrau 0: o conjunto DEX de D0.1 (apps/dex-testes/) roda no ART compilado
para macOS com a saída esperada.

Cada programa de programas.json roda por scripts/executar-art, com prazo, com as opções da VM e os
argumentos que o manifesto declara e, sem -Xmx declarado, com -Xmx64m. A saída padrão tem de ser
igual, byte a byte, a apps/dex-testes/esperado/<Programa>.txt, e o código de saída, zero. Requer
scripts/compilar-dex-testes, scripts/compilar-art e scripts/compilar-boot-classpath.
"""

from __future__ import annotations

import json
import shutil
import tempfile
import unittest
from pathlib import Path

from teste_vm_art import TESTE, executar_art, raiz_de_teste

RAIZ = Path(__file__).resolve().parent.parent
ORIGEM = RAIZ / "apps" / "dex-testes"
CONSTRUCAO = RAIZ / "saida" / "dex-testes"
HEAP_PADRAO = "-Xmx64m"
PRAZO_S = 120
PASTA_VAZIA = "/data/local/tmp/vazia"


class ConjuntoDexNoArt(unittest.TestCase):
    def setUp(self) -> None:
        if not (RAIZ / "saida" / "art" / "build" / "dalvikvm").is_file():
            self.fail("dalvikvm ausente: rode scripts/compilar-art")
        self.manifesto = json.loads((ORIGEM / "programas.json").read_text())
        self.dex = CONSTRUCAO / self.manifesto["pacote_dex"]
        if not self.dex.is_file():
            self.fail("conjunto DEX ausente: rode scripts/compilar-dex-testes")

    def argumentos(self, programa: dict) -> tuple[list[str], list[str]]:
        """As opções do lançador (a pasta vazia, para leitura e escrita) e os argumentos do
        programa, com os caminhos do Android."""
        substituicoes = {
            "{biblioteca_jni}": f"{TESTE}/{self.manifesto['biblioteca_jni']}",
        }
        raizes = []
        if any("{pasta_vazia}" in a for a in programa.get("argumentos", [])):
            pasta = Path(tempfile.mkdtemp())
            self.addCleanup(shutil.rmtree, pasta)
            raizes = ["--raiz", f"{PASTA_VAZIA}={pasta}"]
            substituicoes["{pasta_vazia}"] = PASTA_VAZIA
        return raizes, [substituicoes.get(a, a) for a in programa.get("argumentos", [])]

    def test_programas_imprimem_a_saida_esperada(self) -> None:
        for programa in self.manifesto["programas"]:
            nome = programa["classe"].rsplit(".", 1)[1]
            with self.subTest(programa=nome):
                opcoes = programa.get("opcoes_da_vm", [])
                if not any(o.startswith("-Xmx") for o in opcoes):
                    opcoes = [HEAP_PADRAO, *opcoes]
                raizes, argumentos = self.argumentos(programa)
                resultado = executar_art(
                    [
                        *raiz_de_teste(CONSTRUCAO),
                        *raizes,
                        *opcoes,
                        "-cp",
                        f"{TESTE}/{self.manifesto['pacote_dex']}",
                        programa["classe"],
                        *argumentos,
                    ],
                    PRAZO_S,
                )
                esperado = (ORIGEM / "esperado" / f"{nome}.txt").read_text(encoding="utf-8")
                self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
                self.assertEqual(resultado.stdout, esperado, resultado.stderr[-2000:])


if __name__ == "__main__":
    unittest.main()
