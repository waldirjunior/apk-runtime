# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários de compilacao/ferramentas/aconfig.py."""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import aconfig as a

DECLARACOES = """
# comentário
package: "com.exemplo.flags"
container: "com.exemplo"

flag {
  name: "fixa_ligada"
  namespace: "x"
  description: "uma descrição "
    "em duas partes"
  bug: "1"
  is_fixed_read_only: true
}
flag {
  name: "fixa_sem_valor"
  namespace: "x"
  description: "d"
  bug: "2"
  is_fixed_read_only: true
}
flag {
  name: "leitura_escrita"
  namespace: "x"
  description: "d"
  bug: "3"
  metadata { purpose: PURPOSE_BUGFIX }
}
flag {
  name: "somente_leitura_por_valor"
  namespace: "x"
  description: "d"
  bug: "4"
}
"""


def valores(pasta: Path, nome: str, conteudo: str) -> Path:
    pasta.mkdir(parents=True, exist_ok=True)
    (pasta / f"{nome}_flag_values.textproto").write_text(conteudo)
    return pasta


def valor(nome: str, estado: str, permissao: str) -> str:
    return (
        f'flag_value {{ package: "com.exemplo.flags" name: "{nome}" '
        f"state: {estado} permission: {permissao} }}\n"
    )


class Carregar(unittest.TestCase):
    def setUp(self) -> None:
        self.pasta = Path(tempfile.mkdtemp())
        self.declaracoes = self.pasta / "x.aconfig"
        self.declaracoes.write_text(DECLARACOES)
        antiga = valores(
            self.pasta / "ap3a",
            "a",
            valor("fixa_ligada", "DISABLED", "READ_ONLY")
            + valor("leitura_escrita", "ENABLED", "READ_WRITE"),
        )
        nova = valores(
            self.pasta / "bp4a",
            "b",
            valor("fixa_ligada", "ENABLED", "READ_ONLY")
            + valor("somente_leitura_por_valor", "ENABLED", "READ_ONLY"),
        )
        self.pacote = a.carregar(self.declaracoes, [antiga, self.pasta / "ausente", nova])

    def flag(self, nome: str) -> a.Flag:
        return next(f for f in self.pacote.flags if f.nome == nome)

    def test_ultima_configuracao_vence(self) -> None:
        self.assertTrue(self.flag("fixa_ligada").ativa)

    def test_sem_valor_fica_desligada(self) -> None:
        self.assertFalse(self.flag("fixa_sem_valor").ativa)
        self.assertTrue(self.flag("fixa_sem_valor").fixa)

    def test_permissao(self) -> None:
        self.assertFalse(self.flag("leitura_escrita").somente_leitura)
        self.assertTrue(self.flag("leitura_escrita").ativa)
        self.assertTrue(self.flag("somente_leitura_por_valor").somente_leitura)
        self.assertFalse(self.flag("somente_leitura_por_valor").fixa)

    def test_diretorio_ausente_nao_entra_na_origem(self) -> None:
        self.assertEqual(len(self.pacote.origem_dos_valores), 2)

    def test_valor_de_flag_nao_declarada(self) -> None:
        pasta = valores(self.pasta / "outra", "c", valor("nao_existe", "ENABLED", "READ_ONLY"))
        with self.assertRaises(a.ErroDeAconfig):
            a.carregar(self.declaracoes, [pasta])

    def test_textproto_malformado(self) -> None:
        with self.assertRaises(a.ErroDeAconfig):
            a.ler_textproto("flag { name: ", "x")


class Gerar(unittest.TestCase):
    def setUp(self) -> None:
        self.pacote = a.Pacote(
            "com.exemplo.flags",
            (
                a.Flag("fixa_ligada", ativa=True, somente_leitura=True, fixa=True),
                a.Flag("leitura_escrita", ativa=False, somente_leitura=False, fixa=False),
                a.Flag("somente_leitura", ativa=True, somente_leitura=True, fixa=False),
            ),
            ("valores",),
        )

    def test_cc(self) -> None:
        cabecalho, fonte = a.gerar_cc(self.pacote)
        self.assertIn("#define COM_EXEMPLO_FLAGS_FIXA_LIGADA true", cabecalho)
        self.assertNotIn("COM_EXEMPLO_FLAGS_LEITURA_ESCRITA ", cabecalho)
        self.assertIn(
            "constexpr inline bool fixa_ligada() { return COM_EXEMPLO_FLAGS_FIXA_LIGADA; }",
            cabecalho,
        )
        self.assertIn("inline bool leitura_escrita() { return false; }", cabecalho)
        self.assertNotIn("constexpr inline bool leitura_escrita", cabecalho)
        self.assertIn("constexpr inline bool somente_leitura() { return true; }", cabecalho)
        self.assertIn("namespace com::exemplo::flags {", cabecalho)
        self.assertIn("bool com_exemplo_flags_leitura_escrita();", cabecalho)
        self.assertIn(
            "bool com_exemplo_flags_fixa_ligada() { return com::exemplo::flags::fixa_ligada(); }",
            fonte,
        )

    def test_java(self) -> None:
        java = a.gerar_java(self.pacote)
        self.assertIn("package com.exemplo.flags;", java)
        self.assertIn(
            'public static final String FLAG_FIXA_LIGADA = "com.exemplo.flags.fixa_ligada";', java
        )
        self.assertIn("public static boolean leituraEscrita() {", java)
        self.assertTrue(java.rstrip().endswith("}"))

    def test_programa_grava_arquivos(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        declaracoes = pasta / "x.aconfig"
        declaracoes.write_text(DECLARACOES)
        self.assertEqual(
            a.main(["cc", "--declaracoes", str(declaracoes), "--saida", str(pasta)]), 0
        )
        self.assertTrue((pasta / "com_exemplo_flags.h").is_file())
        self.assertTrue((pasta / "com_exemplo_flags.cc").is_file())
        self.assertEqual(
            a.main(["java", "--declaracoes", str(declaracoes), "--saida", str(pasta)]), 0
        )
        self.assertTrue((pasta / "com" / "exemplo" / "flags" / "Flags.java").is_file())


if __name__ == "__main__":
    unittest.main()
