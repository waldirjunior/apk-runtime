# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""O chaveiro dos testes nunca faz o macOS pedir a senha na tela."""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from chaveiro_de_teste import SENHA, ChaveiroTrancado, criar_chaveiro, security

PASTA = Path(__file__).resolve().parent
# O teste_cef só lê os atributos de um item do chaveiro do usuário, o que não pede a senha.
CHAMAM_DIRETO = {"chaveiro_de_teste.py", "teste_cef.py", Path(__file__).name}


class ChaveiroDeTeste(unittest.TestCase):
    def test_trancado_falha_em_vez_de_perguntar(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        chaveiro = Path(pasta.name).resolve() / "teste.keychain-db"
        criar_chaveiro(self, chaveiro)
        gravar = ("add-generic-password", "-s", "servico", "-a", "conta", "-w", "valor")
        security("lock-keychain", chaveiro=chaveiro)
        with self.assertRaises(ChaveiroTrancado):
            security(*gravar, chaveiro=chaveiro)
        security("unlock-keychain", "-p", SENHA, chaveiro=chaveiro)
        security(*gravar, chaveiro=chaveiro)
        self.assertIn("servico", security("find-generic-password", chaveiro=chaveiro).stdout)

    def test_nao_tranca_sozinho(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        chaveiro = Path(pasta.name).resolve() / "teste.keychain-db"
        criar_chaveiro(self, chaveiro)
        # O security mostra as opções do chaveiro na saída de erro.
        opcoes = security("show-keychain-info", chaveiro=chaveiro).stderr
        self.assertIn("no-timeout", opcoes)
        self.assertNotIn("lock-on-sleep", opcoes)

    def test_os_testes_chamam_o_security_por_aqui(self) -> None:
        arquivos = [p for p in PASTA.glob("*.py") if '"security",' in p.read_text(encoding="utf-8")]
        self.assertEqual({p.name for p in arquivos} - CHAMAM_DIRETO, set())


if __name__ == "__main__":
    unittest.main()
