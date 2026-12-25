# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A etapa de integração e a linha final de ./verificar dizem quando nenhuma integração rodou. Só as
duas funções rodam, tiradas do script, para o teste valer também fora do Mac."""

from __future__ import annotations

import re
import subprocess
import tempfile
import unittest
from pathlib import Path

VERIFICAR = Path(__file__).resolve().parent.parent / "verificar"
SEM_INTEGRACAO = "SEM INTEGRAÇÃO: nenhum teste de integração rodou"


def funcao(nome: str) -> str:
    fonte = VERIFICAR.read_text(encoding="utf-8")
    achada = re.search(rf"^{nome}\(\) \{{\n.*?^\}}\n", fonte, re.M | re.S)
    assert achada, f"verificar não tem a função {nome}"
    return achada.group()


def bash(script: str, *argumentos: str) -> str:
    return subprocess.run(
        ["bash", "-c", "set -euo pipefail\n" + script, "teste", *argumentos],
        check=True,
        capture_output=True,
        text=True,
    ).stdout


class Integracao(unittest.TestCase):
    def rodar(self, estados: dict[str, str]) -> str:
        with tempfile.TemporaryDirectory() as pasta:
            raiz = Path(pasta)
            (raiz / "docs/roadmap").mkdir(parents=True)
            for degrau, estado in estados.items():
                (raiz / f"docs/roadmap/{degrau}.md").write_text(
                    f"**Estado:** {estado}\n", encoding="utf-8"
                )
                script = raiz / f"tests/{degrau}/integracao.sh"
                script.parent.mkdir(parents=True)
                script.write_text(f"#!/bin/sh\necho rodou {degrau}\n", encoding="utf-8")
                script.chmod(0o755)
            apoio = 'etapa() { :; }\nfalha() { exit 1; }\npesado() { "$@"; }\nRAIZ="$1"\n'
            return bash(apoio + funcao("integracao") + "integracao\n", pasta)

    def test_sem_degrau_concluido_avisa(self) -> None:
        saida = self.rodar({"degrau-1": "Em andamento"})
        self.assertIn("AVISO: NENHUMA integração rodou", saida)
        self.assertIn("integração executada: 0", saida)
        self.assertNotIn("rodou degrau-1", saida)

    def test_com_degrau_concluido_roda_sem_aviso(self) -> None:
        saida = self.rodar({"degrau-1": "Concluído em 2026-12-22"})
        self.assertIn("rodou degrau-1", saida)
        self.assertIn("integração executada: 1", saida)
        self.assertNotIn("AVISO", saida)


class LinhaVerde(unittest.TestCase):
    def linha(self, log: str) -> str:
        with tempfile.NamedTemporaryFile("w", encoding="utf-8") as arquivo:
            arquivo.write(log)
            arquivo.flush()
            return bash(funcao("linha_verde") + 'linha_verde "$1"\n', arquivo.name)

    def test_sem_integracao(self) -> None:
        for log in ("", "Degraus concluídos com integração executada: 0\n"):
            with self.subTest(log=log):
                self.assertEqual(self.linha(log), f"VERIFICAÇÃO LOCAL VERDE, {SEM_INTEGRACAO}\n")

    def test_com_integracao(self) -> None:
        for quantas in (1, 12):
            with self.subTest(quantas=quantas):
                log = f"Degraus concluídos com integração executada: {quantas}\n"
                self.assertEqual(self.linha(log), "VERIFICAÇÃO LOCAL VERDE\n")


if __name__ == "__main__":
    unittest.main()
