# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

import licencas_do_build as l

GPL = "GNU General " + "Public License version 2"
CLASSPATH = f'{GPL}\n * designates this file as subject to the\n * "Classpath" exception\n'
W3C = "Copyright (c) 2004 World Wide Web Consortium,\n * under the W3C(r) Software License [1]\n"
DOM = "libcore/luni/src/main/java/org/w3c/dom/Attr.java"


class LicencasDoBuild(unittest.TestCase):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.raiz = Path(pasta.name).resolve()

    def escrever(self, caminho: str, conteudo: str) -> Path:
        arquivo = self.raiz / "saida/art/aosp" / caminho
        arquivo.parent.mkdir(parents=True, exist_ok=True)
        arquivo.write_text(conteudo)
        return arquivo

    def problemas(self, caminho: str, conteudo: str) -> list[str]:
        return l.conferir({self.escrever(caminho, conteudo)}, self.raiz).problemas

    def test_licenca_da_lista(self) -> None:
        texto = "/* Licensed under the Apache License, Version 2.0 */"
        self.assertEqual(self.problemas("art/runtime/a.cc", texto), [])

    def test_classpath_exception_so_no_ojluni_e_no_openjdkjvm(self) -> None:
        for caminho in ("libcore/ojluni/src/main/java/A.java", "art/openjdkjvm/OpenjdkJvm.cc"):
            self.assertEqual(self.problemas(caminho, f"/*\n * {CLASSPATH} */"), [], caminho)
        for caminho in ("art/openjdkjvmti/ti.cc", "libcore/luni/A.java", "external/x/a.c"):
            problemas = self.problemas(caminho, f"/*\n * {CLASSPATH} */")
            self.assertEqual(len(problemas), 1, caminho)
            self.assertIn("fora da lista", problemas[0])

    def test_gpl_sem_a_excecao_fica_fora_ate_no_ojluni(self) -> None:
        for caminho in ("libcore/ojluni/A.java", "art/openjdkjvm/a.cc"):
            self.assertIn("GPL, fora da lista", self.problemas(caminho, f"/* {GPL} */")[0])

    def test_w3c_so_nos_arquivos_de_xml(self) -> None:
        xpath = "external/apache-xml/src/main/java/org/apache/xpath/A.java"
        for caminho in (DOM, xpath):
            self.assertEqual(self.problemas(caminho, f"/*\n * {W3C} */"), [], caminho)
        self.assertIn("W3C, fora da lista", self.problemas("external/x/A.java", W3C)[0])

    def test_licenca_fora_da_lista_nao_se_esconde_atras_de_uma_aceita(self) -> None:
        texto = "/* Apache License. Portions: SPDX-License-Identifier: " + "LGPL-2.1 */"
        self.assertIn("LGPL, fora da lista", self.problemas("external/x/a.c", texto)[0])

    def test_cc0_e_a_licenca_e_nao_um_pedaco_de_numero(self) -> None:
        self.assertEqual(l.gerais("spdx-license-identifier: cc0-1.0"), {"domínio público"})
        self.assertEqual(l.gerais('{"\\ucc0dd", 0xcc0a}'), set())

    def test_licenca_de_um_projeto_so_nele(self) -> None:
        texto = "/* under the terms of the FreeType project license, FTL.TXT */"
        self.assertEqual(self.problemas("external/freetype/src/a.c", texto), [])
        self.assertIn("aceita só em", self.problemas("external/x/a.c", texto)[0])

    def test_sem_cabecalho_vale_a_pasta(self) -> None:
        self.escrever("external/x/MODULE_LICENSE_BSD_LIKE", "")
        self.assertEqual(self.problemas("external/x/src/a.c", "int a;"), [])
        self.escrever("external/y/MODULE_LICENSE_EPL", "")
        self.assertIn("MODULE_LICENSE_EPL", self.problemas("external/y/src/a.c", "int a;")[0])

    def test_sem_licenca_nenhuma(self) -> None:
        self.assertIn("sem licença", self.problemas("external/x/a.c", "int a;")[0])

    def test_xmlpull_tem_a_licenca_declarada(self) -> None:
        self.escrever("libcore/NOTICE", GPL)
        caminho = "libcore/xml/src/main/java/org/xmlpull/v1/XmlSerializer.java"
        self.assertEqual(self.problemas(caminho, "package org.xmlpull.v1;"), [])


if __name__ == "__main__":
    unittest.main()
