# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes de quem usa um binário opcional do fontes.json (ter_opcionais, em scripts/lib/fontes.sh),
com os scripts deste projeto e um endereço que recusa a conexão."""

from __future__ import annotations

import json
import shutil
import subprocess
import unittest

from repositorio_de_teste import RAIZ, ComRepositorio

QUEM_USA = (
    "scripts/conferir-outros-sistemas",
    "tests/degrau-5-orca-tela-inicial/integracao.sh",
    "tests/degrau-6-primeira-entrega/medir-saida-continua.sh",
    "tests/degrau-6-primeira-entrega/pareamento.sh",
    "tests/degrau-j-java-mais-rapido/integracao.sh",
)


class Opcionais(ComRepositorio):
    def preparar_principal(self) -> None:
        registro = json.loads((RAIZ / "fontes.json").read_text(encoding="utf-8"))
        for binario in registro["binarios"]:
            binario["origem"] = "https://127.0.0.1:1/recusado"
        self.escrever(self.principal, "fontes.json", json.dumps(registro))
        for nome in QUEM_USA:
            (self.principal / nome).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(RAIZ / nome, self.principal / nome)

    def test_a_lista_tem_todos_os_que_usam(self) -> None:
        r = subprocess.run(
            [
                "git",
                "-C",
                str(RAIZ),
                "grep",
                "-lE",
                "^ *ter_opcionais [a-z]",
                "--",
                "scripts",
                "tests",
            ],
            check=True,
            capture_output=True,
            text=True,
        )
        self.assertEqual(sorted(r.stdout.split()), sorted(QUEM_USA))

    def test_download_que_falha_e_erro_no_clone_de_quem_mantem_o_projeto(self) -> None:
        self.git(self.principal, "config", "apkruntime.conta", "fulana")
        for nome in QUEM_USA:
            with self.subTest(nome):
                saida = self.rodar(nome)
                self.assertNotEqual(saida.returncode, 0, saida.stdout)
                self.assertIn("ERRO: um binário opcional não foi baixado", saida.stdout)
                self.assertNotIn("pulado", saida.stdout)

    def test_noutro_clone_e_pulado_com_aviso_e_sem_baixar(self) -> None:
        for nome in QUEM_USA:
            with self.subTest(nome):
                saida = self.rodar(nome)
                self.assertEqual(saida.returncode, 0, saida.stdout)
                self.assertRegex(saida.stdout, r"^pulado: falta \S+, que é opcional\.")
                self.assertNotIn("curl", saida.stdout)


if __name__ == "__main__":
    unittest.main()
