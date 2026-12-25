# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários de scripts/guardrails.py."""

from __future__ import annotations

import hashlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import guardrails as g

MARCADOR = "TO" + "DO"
LICENCA_GPL = "GNU General " + "Public License"


class TesteRepositorio(unittest.TestCase):
    def setUp(self) -> None:
        self._temporario = tempfile.TemporaryDirectory()
        self.raiz = Path(self._temporario.name)
        subprocess.run(["git", "init", "-q", str(self.raiz)], check=True)

    def tearDown(self) -> None:
        self._temporario.cleanup()

    def escrever(self, nome: str, conteudo: str | bytes) -> Path:
        caminho = self.raiz / nome
        caminho.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(conteudo, bytes):
            caminho.write_bytes(conteudo)
        else:
            caminho.write_text(conteudo)
        return caminho

    def arvore(self) -> g.Arvore:
        return g.Arvore(raiz=self.raiz, conteudo=self.raiz, indice=False)


class ExpressaoSpdx(unittest.TestCase):
    def test_licencas_da_lista(self) -> None:
        for expressao in (
            "MIT",
            "Apache-2.0",
            "BSD-3-Clause",
            "ISC",
            "Zlib",
            "CC0-1.0",
            "Unicode-3.0",
        ):
            self.assertTrue(g.expressao_spdx_permitida(expressao), expressao)

    def test_ou_basta_um_lado(self) -> None:
        self.assertTrue(g.expressao_spdx_permitida("MIT OR GPL-3.0-only"))
        self.assertTrue(g.expressao_spdx_permitida("MIT/Apache-2.0"))

    def test_e_exige_os_dois(self) -> None:
        self.assertTrue(g.expressao_spdx_permitida("MIT AND Apache-2.0"))
        self.assertFalse(g.expressao_spdx_permitida("MIT AND LGPL-2.1-only"))
        self.assertTrue(g.expressao_spdx_permitida("(MIT OR Apache-2.0) AND Unicode-3.0"))
        self.assertFalse(g.expressao_spdx_permitida("Unicode-3.0 AND MPL-2.0"))

    def test_excecao(self) -> None:
        self.assertTrue(g.expressao_spdx_permitida("Apache-2.0 WITH LLVM-exception"))
        self.assertFalse(g.expressao_spdx_permitida("GPL-2.0-only WITH Classpath-exception-2.0"))

    def test_fora_da_lista(self) -> None:
        for expressao in ("GPL-3.0-only", "AGPL-3.0", "LGPL-2.1+", "EPL-2.0", "MPL-2.0"):
            self.assertFalse(g.expressao_spdx_permitida(expressao), expressao)

    def test_malformada(self) -> None:
        for expressao in ("(MIT", "MIT OR", "AND MIT", "MIT )"):
            with self.assertRaises(ValueError, msg=expressao):
                g.expressao_spdx_permitida(expressao)

    def test_licencas_de_projeto_fora_da_lista_geral(self) -> None:
        for expressao in ("FTL", "Libpng", "libpng-2.0", "IJG", "OFL-1.1", "MIT AND IJG"):
            self.assertFalse(g.expressao_spdx_permitida(expressao), expressao)

    def test_licenca_de_projeto_so_no_projeto(self) -> None:
        freetype = g.LICENCAS_POR_PROJETO["external/freetype"]
        self.assertTrue(g.expressao_spdx_permitida("FTL AND MIT", freetype))
        self.assertFalse(g.expressao_spdx_permitida("IJG", freetype))
        self.assertFalse(g.expressao_spdx_permitida("OFL-1.1", freetype))
        jpeg = g.LICENCAS_POR_PROJETO["external/libjpeg-turbo"]
        self.assertTrue(g.expressao_spdx_permitida("IJG AND BSD-3-Clause AND Zlib", jpeg))
        self.assertFalse(g.expressao_spdx_permitida("FTL", jpeg))


class LicencaMaven(unittest.TestCase):
    def test_nomes_comuns(self) -> None:
        casos = {
            ("The Apache Software License, Version 2.0", ""): "Apache-2.0",
            ("Apache License, Version 2.0", ""): "Apache-2.0",
            ("MIT License", ""): "MIT",
            ("The MIT License", ""): "MIT",
            ("BSD-3-Clause", ""): "BSD-3-Clause",
            ("New BSD License", ""): "BSD-3-Clause",
            ("Unicode-3.0", ""): "Unicode-3.0",
            ("Unicode License v3", ""): "Unicode-3.0",
            ("", "https://www.apache.org/licenses/LICENSE-2.0.txt"): "Apache-2.0",
            ("", "https://opensource.org/licenses/MIT"): "MIT",
        }
        for (nome, url), esperado in casos.items():
            self.assertEqual(g.licenca_maven_para_spdx(nome, url), esperado, nome or url)

    def test_desconhecida(self) -> None:
        self.assertIsNone(g.licenca_maven_para_spdx("Eclipse Public License 2.0", ""))
        self.assertIsNone(g.licenca_maven_para_spdx("GNU Lesser General " + "Public License", ""))
        self.assertIsNone(g.licenca_maven_para_spdx("Unicode/ICU License", ""))


class SemCacheDoGradle(TesteRepositorio):
    """A integração contínua no Linux não tem o cache do Gradle, que só um build num Mac cria."""

    def projeto(self) -> None:
        self.escrever("services/build.gradle.kts", "")
        self.escrever("services/gradle.lockfile", "x:ausente:1=compileClasspath\n")

    def test_diz_quantos_modulos_ficaram_sem_conferir(self) -> None:
        self.projeto()
        avisos: list[str] = []
        self.assertEqual(g.regra_licencas_das_dependencias(self.arvore(), None, None, avisos), [])
        self.assertIn(
            "varredura de licenças: 1 módulos Maven NÃO conferidos (--sem-gradle)", avisos
        )

    def test_a_trava_do_gradle_continua_exigida(self) -> None:
        self.escrever("services/build.gradle.kts", "")
        problemas = g.regra_licencas_das_dependencias(self.arvore(), None, None, [])
        self.assertIn("gradle.lockfile ausente", problemas[0])


class LicencasGradle(unittest.TestCase):
    def setUp(self) -> None:
        self._temporario = tempfile.TemporaryDirectory()
        self.cache = Path(self._temporario.name)

    def tearDown(self) -> None:
        self._temporario.cleanup()

    def pom(self, coordenada: str, corpo: str) -> None:
        grupo, modulo, versao = coordenada.split(":")
        pasta = self.cache / "caches/modules-2/files-2.1" / grupo / modulo / versao / "abc"
        pasta.mkdir(parents=True)
        (pasta / f"{modulo}-{versao}.pom").write_text(
            '<project xmlns="http://maven.apache.org/POM/4.0.0">' + corpo + "</project>"
        )

    def test_lockfile_filtra_classpaths_do_produto(self) -> None:
        conteudo = "\n".join(
            [
                "# comentário",
                "a:b:1=compileClasspath,kotlinCompilerClasspath",
                "c:d:2=kotlinCompilerClasspath",
                "e:f:3=testRuntimeClasspath",
                "empty=annotationProcessor",
            ]
        )
        self.assertEqual(g.coordenadas_do_lockfile_gradle(conteudo), ["a:b:1", "e:f:3"])

    def test_licenca_permitida(self) -> None:
        self.pom("x:ok:1", "<licenses><license><name>MIT</name></license></licenses>")
        self.assertEqual(g.problemas_de_licenca_gradle(self.cache, ["x:ok:1"]), [])

    def test_licenca_proibida(self) -> None:
        self.pom("x:epl:1", "<licenses><license><name>EPL 2.0</name></license></licenses>")
        problemas = g.problemas_de_licenca_gradle(self.cache, ["x:epl:1"])
        self.assertEqual(len(problemas), 1)
        self.assertIn("x:epl:1", problemas[0])

    def test_alternativas_basta_uma(self) -> None:
        self.pom(
            "x:duas:1",
            "<licenses><license><name>EPL 2.0</name></license>"
            "<license><name>Apache License, Version 2.0</name></license></licenses>",
        )
        self.assertEqual(g.problemas_de_licenca_gradle(self.cache, ["x:duas:1"]), [])

    def test_herda_do_pai(self) -> None:
        self.pom("x:pai:1", "<licenses><license><name>BSD-2-Clause</name></license></licenses>")
        self.pom(
            "x:filho:1",
            "<parent><groupId>x</groupId><artifactId>pai</artifactId><version>1</version></parent>",
        )
        self.assertEqual(g.problemas_de_licenca_gradle(self.cache, ["x:filho:1"]), [])

    def test_sem_licenca(self) -> None:
        self.pom("x:nada:1", "")
        self.assertIn(
            "não declara licença", g.problemas_de_licenca_gradle(self.cache, ["x:nada:1"])[0]
        )

    def test_pom_ausente(self) -> None:
        with self.assertRaises(g.ErroDeUso):
            g.problemas_de_licenca_gradle(self.cache, ["x:ausente:1"])


class LicencasCargo(unittest.TestCase):
    def test_ignora_membros_e_barra_fora_da_lista(self) -> None:
        metadados = {
            "workspace_members": ["proprio"],
            "packages": [
                {"id": "proprio", "name": "proprio", "version": "0", "license": None},
                {"id": "a", "name": "a", "version": "1", "license": "MIT OR Apache-2.0"},
                {
                    "id": "u",
                    "name": "unicode-ident",
                    "version": "1",
                    "license": "(MIT OR Apache-2.0) AND Unicode-3.0",
                },
                {"id": "b", "name": "b", "version": "1", "license": "GPL-3.0-only"},
                {"id": "c", "name": "c", "version": "1", "license": None},
            ],
        }
        problemas = g.problemas_de_licenca_cargo(metadados)
        self.assertEqual(len(problemas), 2)
        self.assertIn("b 1", problemas[0])
        self.assertIn("c 1", problemas[1])

    def test_licenca_aceita_so_para_um_projeto_barra_crate(self) -> None:
        for licenca in ("FTL", "IJG", "libpng-2.0", "OFL-1.1"):
            metadados = {
                "workspace_members": [],
                "packages": [{"id": "f", "name": "f", "version": "1", "license": licenca}],
            }
            problemas = g.problemas_de_licenca_cargo(metadados)
            self.assertEqual(len(problemas), 1, licenca)
            self.assertIn("fora da lista", problemas[0])


class Terceiros(TesteRepositorio):
    CABECALHO = "| Pasta | Tipo | Origem | Commit | Licença |\n|---|---|---|---|---|\n"

    def test_pasta_sem_entrada(self) -> None:
        self.escrever("THIRD_PARTY.md", self.CABECALHO)
        self.escrever("third_party/lib/a.c", "int a;\n")
        problemas = g.regra_terceiros(self.arvore(), self.arvore().arquivos())
        self.assertEqual(problemas, ["third_party/lib sem entrada em THIRD_PARTY.md"])

    def test_entrada_completa(self) -> None:
        self.escrever(
            "THIRD_PARTY.md", self.CABECALHO + "| `lib` | código | https://x | abc | MIT |\n"
        )
        self.escrever("third_party/lib/a.c", "int a;\n")
        self.assertEqual(g.regra_terceiros(self.arvore(), self.arvore().arquivos()), [])

    def test_codigo_com_licenca_proibida(self) -> None:
        self.escrever(
            "THIRD_PARTY.md", self.CABECALHO + "| lib | código | https://x | abc | GPL-2.0 |\n"
        )
        self.escrever("third_party/lib/a.c", "int a;\n")
        problemas = g.regra_terceiros(self.arvore(), self.arvore().arquivos())
        self.assertIn("fora da lista", problemas[0])

    def test_licenca_da_w3c_so_na_pasta_dela(self) -> None:
        for pasta, esperados in (("w3c", 0), ("lib", 1)):
            self.escrever(
                "THIRD_PARTY.md",
                self.CABECALHO + f"| {pasta} | código | https://x | abc | W3C-20021231 |\n",
            )
            arquivos = [f"third_party/{pasta}/LICENSE"]
            self.assertEqual(len(g.regra_terceiros(self.arvore(), arquivos)), esperados, pasta)

    def test_dados_aceitam_licenca_registrada(self) -> None:
        self.escrever(
            "THIRD_PARTY.md", self.CABECALHO + "| fontes | dados | https://x | abc | CC-BY-4.0 |\n"
        )
        self.escrever("third_party/fontes/a.ttf", b"\0\1")
        self.assertEqual(g.regra_terceiros(self.arvore(), self.arvore().arquivos()), [])

    def test_dados_com_licenca_aceita_so_para_outro_projeto(self) -> None:
        self.escrever(
            "THIRD_PARTY.md", self.CABECALHO + "| fontes | dados | https://x | abc | OFL-1.1 |\n"
        )
        self.escrever("third_party/fontes/a.ttf", b"\0\1")
        problemas = g.regra_terceiros(self.arvore(), self.arvore().arquivos())
        self.assertEqual(
            problemas, ["third_party/fontes: licença aceita só para outro projeto (G1): OFL-1.1"]
        )

    def test_entrada_sem_pasta(self) -> None:
        self.escrever(
            "THIRD_PARTY.md", self.CABECALHO + "| velha | código | https://x | abc | MIT |\n"
        )
        problemas = g.regra_terceiros(self.arvore(), self.arvore().arquivos())
        self.assertIn("não existe", problemas[0])

    def test_dados_fora_de_third_party(self) -> None:
        self.assertEqual(
            len(g.regra_dados_embarcados(["a/Roboto.ttf", "b/icudt.dat", "third_party/x/c.pem"])),
            2,
        )


class LicencasDosProjetos(TesteRepositorio):
    AVISOS = "| Projeto | Tipo | Tag | Commit | Licença |\n|---|---|---|---|---|\n"

    def registrar(self, projetos: list[dict], avisos: list[tuple[str, str, str]]) -> None:
        registro = {"binarios": [], "aosp": {"pasta": "aosp", "projetos": projetos}}
        self.escrever("fontes.json", json.dumps(registro))
        linhas = "".join(
            f"| `{caminho}` | código | android-16.0.0_r1 | `{commit}` | {licenca} |\n"
            for caminho, commit, licenca in avisos
        )
        self.escrever("THIRD_PARTY.md", "# Terceiros\n\n" + self.AVISOS + linhas)

    def problemas(self) -> list[str]:
        return g.regra_licencas_dos_projetos(self.arvore())

    def test_licenca_do_proprio_projeto_com_aviso(self) -> None:
        self.registrar(
            [
                {"caminho": "external/freetype", "commit": "a", "licenca": "FTL AND MIT"},
                {"caminho": "external/libpng", "commit": "b", "licenca": "libpng-2.0"},
                {"caminho": "external/skia", "commit": "c"},
            ],
            [("external/freetype", "a", "FTL AND MIT"), ("external/libpng", "b", "libpng-2.0")],
        )
        self.assertEqual(self.problemas(), [])

    def test_freetype_registrado_sob_gpl(self) -> None:
        for licenca in ("GPL-2.0-only", "FTL OR GPL-2.0-only", "GPL-2.0-or-later"):
            self.registrar(
                [{"caminho": "external/freetype", "commit": "a", "licenca": licenca}],
                [("external/freetype", "a", licenca)],
            )
            problemas = self.problemas()
            self.assertIn(
                f"fontes.json: external/freetype: licença registrada com GPL ({licenca}); "
                "registre só a escolhida",
                problemas,
            )

    def test_licenca_de_projeto_em_outra_dependencia(self) -> None:
        for licenca in ("FTL", "OFL-1.1", "IJG", "Libpng"):
            self.registrar(
                [{"caminho": "external/harfbuzz_ng", "commit": "a", "licenca": licenca}], []
            )
            self.assertEqual(
                self.problemas(),
                [f"fontes.json: external/harfbuzz_ng tem licença fora da lista: {licenca}"],
            )

    def test_licenca_de_um_projeto_em_outro_projeto_da_lista(self) -> None:
        self.registrar(
            [{"caminho": "external/libpng", "commit": "a", "licenca": "IJG"}],
            [("external/libpng", "a", "IJG")],
        )
        self.assertIn(
            "fontes.json: external/libpng tem licença fora da lista: IJG", self.problemas()
        )

    def test_projeto_da_lista_sem_licenca_ou_sem_aviso(self) -> None:
        self.registrar(
            [
                {"caminho": "external/freetype", "commit": "a"},
                {"caminho": "external/libjpeg-turbo", "commit": "b", "licenca": "IJG"},
            ],
            [],
        )
        self.assertEqual(
            self.problemas(),
            [
                "fontes.json: external/freetype sem licenca registrada",
                "THIRD_PARTY.md sem o aviso de external/freetype",
                "THIRD_PARTY.md sem o aviso de external/libjpeg-turbo",
            ],
        )

    def test_aviso_diferente_do_registro_ou_sem_projeto(self) -> None:
        self.registrar(
            [{"caminho": "external/libpng", "commit": "a", "licenca": "libpng-2.0"}],
            [("external/libpng", "outro", "libpng-2.0"), ("external/zlib", "z", "Zlib")],
        )
        self.assertEqual(
            self.problemas(),
            [
                "THIRD_PARTY.md: external/libpng com commit ou licença diferente de fontes.json",
                "THIRD_PARTY.md: external/zlib sem registro em fontes.json",
            ],
        )


class LicencaProibidaEMarcadores(TesteRepositorio):
    def test_texto_gpl_fora_de_docs(self) -> None:
        self.escrever("COPYING", f"{LICENCA_GPL}\nVersion 3\n")
        self.escrever("docs/pesquisa.md", f"cita a {LICENCA_GPL}\n")
        problemas = g.regra_licenca_proibida(self.arvore(), self.arvore().arquivos())
        self.assertEqual(len(problemas), 1)
        self.assertTrue(problemas[0].startswith("COPYING"))

    def test_spdx_gpl(self) -> None:
        self.escrever("a.c", "// SPDX-License-Identifier: " + "LGPL-2.1-only\n")
        self.assertEqual(len(g.regra_licenca_proibida(self.arvore(), self.arvore().arquivos())), 1)

    def test_marcadores_em_codigo(self) -> None:
        self.escrever("crates/x/src/lib.rs", f"// {MARCADOR}: terminar\nfn a() {{ to" + "do!() }\n")
        self.escrever("docs/plano.md", f"{MARCADOR} na documentação não conta\n")
        problemas = g.regra_marcadores(self.arvore(), self.arvore().arquivos())
        self.assertEqual(len(problemas), 2)

    def test_palavras_parecidas_nao_contam(self) -> None:
        self.escrever("a.py", "todos = 1\nhackathon = 2\n")
        self.assertEqual(g.regra_marcadores(self.arvore(), self.arvore().arquivos()), [])


class Links(TesteRepositorio):
    def problemas(self) -> list[str]:
        return g.regra_links(self.arvore(), self.arvore().arquivos())

    def test_links_certos_passam(self) -> None:
        self.escrever("patches/art/0001-x.patch", "")
        self.escrever(
            "docs/adr/0009-janela.md", "# A janela de 4 GiB\n\n## Números\n\n## Números\n"
        )
        self.escrever(
            "docs/guias/art.md",
            "# O `libart` no macOS\n\n"
            "[a](../adr/0009-janela.md#a-janela-de-4-gib) [b](../adr/0009-janela.md#números-1)\n"
            "[c](../../patches/art/) [d](../../patches/art/0001-x.patch) [e](#o-libart-no-macos)\n"
            "[f](https://exemplo.org/x#y) `[g](nada.md)`\n\n```\n[h](nada.md)\n# título\n```\n",
        )
        self.escrever("README.md", "[guias](docs/guias/art.md)\n")
        self.assertEqual(self.problemas(), [])

    def test_arquivo_e_secao_que_nao_existem(self) -> None:
        self.escrever("docs/plano.md", "# Plano\n\n```\n# nota\n```\n")
        self.escrever(
            "docs/guias/art.md",
            "[a](nada.md)\n[b](../plano.md#riscos)\n[c](../plano.md#nota)\n[d](#art)\n",
        )
        self.assertEqual(
            self.problemas(),
            [
                "docs/guias/art.md:1: o link leva a um arquivo que não existe: nada.md",
                "docs/guias/art.md:2: o link leva a uma seção que não existe: ../plano.md#riscos",
                "docs/guias/art.md:3: o link leva a uma seção que não existe: ../plano.md#nota",
                "docs/guias/art.md:4: o link leva a uma seção que não existe: #art",
            ],
        )

    def test_guias_em_ingles_e_readme_em_outra_lingua_sao_conferidos(self) -> None:
        self.escrever("docs/en/guides/art.md", "[a](../../adr/nada.md)\n")
        self.escrever("README.pt-BR.md", "[a](nada.md)\n")
        self.assertEqual(len(self.problemas()), 2)

    def test_arquivo_fora_do_versionamento_nao_conta(self) -> None:
        self.escrever(".gitignore", "saida/\n")
        self.escrever("saida/build.txt", "")
        self.escrever("README.md", "[build](saida/build.txt)\n")
        self.assertEqual(len(self.problemas()), 1)

    def test_outros_documentos_ficam_de_fora(self) -> None:
        self.escrever("docs/roadmap/degrau-0.md", "[a](nada.md)\n")
        self.assertEqual(self.problemas(), [])


CABECALHO_OPENJDK = f"""/*
 * Copyright (c) 1994, 2021, Oracle and/or its affiliates. All rights reserved.
 * DO NOT ALTER OR REMOVE COPYRIGHT NOTICES OR THIS FILE HEADER.
 *
 * This code is free software; you can redistribute it and/or modify it
 * under the terms of the {LICENCA_GPL} version 2 only, as
 * published by the Free Software Foundation.  Oracle designates this
 * particular file as subject to the "Classpath" exception as provided
 * by Oracle in the LICENSE file that accompanied this code.
 *
 * This code is distributed in the hope that it will be useful, but WITHOUT
 * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
 * FITNESS FOR A PARTICULAR PURPOSE.  See the {LICENCA_GPL}
 * version 2 for more details (a copy is included in the LICENSE file that
 * accompanied this code).
 *
 * You should have received a copy of the {LICENCA_GPL} version
 * 2 along with this work; if not, write to the Free Software Foundation,
 * Inc., 51 Franklin St, Fifth Floor, Boston, MA 02110-1301 USA.
 */
"""
CORPO_DO_ARQUIVO = ["", "package java.lang;", "", "public class Object {", "}"]


def diff_de_arquivo(caminho: str, cabecalho: str, adicionadas: list[str] | None = None) -> str:
    """Diff no formato do git que acrescenta linhas ao fim de um arquivo com o cabeçalho dado."""
    contexto = cabecalho.splitlines() + CORPO_DO_ARQUIVO
    adicionadas = adicionadas or ["// Motivo: espera sem futex no macOS."]
    corpo = [f" {linha}" for linha in contexto] + [f"+{linha}" for linha in adicionadas]
    return "\n".join(
        [
            f"diff --git a/{caminho} b/{caminho}",
            "index 1111111..2222222 100644",
            f"--- a/{caminho}",
            f"+++ b/{caminho}",
            f"@@ -1,{len(contexto)} +1,{len(contexto) + len(adicionadas)} @@",
            *corpo,
            "",
        ]
    )


PREAMBULO = "Motivo: espera sem futex no macOS.\nOrigem: própria.\n---\n"
OBJECT_DO_OJLUNI = "ojluni/src/main/java/java/lang/Object.java"


class PatchesDoOjluni(TesteRepositorio):
    def setUp(self) -> None:
        super().setUp()
        self.escrever(".gitignore", "/fontes/\n")

    def problemas(self) -> list[str]:
        return g.regra_licenca_proibida(self.arvore(), self.arvore().arquivos())

    def test_patch_do_ojluni_em_patches_libcore_passa(self) -> None:
        self.escrever(
            "patches/libcore/0001-espera.patch",
            PREAMBULO + diff_de_arquivo(OBJECT_DO_OJLUNI, CABECALHO_OPENJDK),
        )
        self.assertEqual(self.problemas(), [])

    def test_arquivo_novo_no_ojluni_passa(self) -> None:
        linhas = (CABECALHO_OPENJDK + "class Novo {}").splitlines()
        caminho = "ojluni/src/main/java/java/lang/Novo.java"
        conteudo = "\n".join(
            [
                "--- /dev/null",
                f"+++ b/{caminho}",
                f"@@ -0,0 +1,{len(linhas)} @@",
                *[f"+{linha}" for linha in linhas],
                "",
            ]
        )
        self.escrever("patches/libcore/0002-novo.patch", PREAMBULO + conteudo)
        self.assertEqual(self.problemas(), [])

    def test_mesmo_cabecalho_fora_de_patch_barra(self) -> None:
        self.escrever("glue/Object.java", CABECALHO_OPENJDK)
        self.escrever("patches/libcore/notas.txt", CABECALHO_OPENJDK)
        self.assertEqual(len(self.problemas()), 2)

    def test_patch_do_ojluni_em_outra_pasta_de_patches_barra(self) -> None:
        conteudo = PREAMBULO + diff_de_arquivo(OBJECT_DO_OJLUNI, CABECALHO_OPENJDK)
        self.escrever("patches/art/0001-espera.patch", conteudo)
        self.escrever("patches/libcore/sub/../0001-espera.diff", conteudo)
        self.assertEqual(len(self.problemas()), 2)

    def test_patch_de_libcore_fora_do_ojluni_barra(self) -> None:
        caminho = "luni/src/main/java/libcore/io/Os.java"
        self.escrever(
            "patches/libcore/0001-os.patch", PREAMBULO + diff_de_arquivo(caminho, CABECALHO_OPENJDK)
        )
        self.assertEqual(len(self.problemas()), 1)

    def test_patch_que_toca_ojluni_e_outro_arquivo_com_gpl_barra(self) -> None:
        conteudo = (
            PREAMBULO
            + diff_de_arquivo(OBJECT_DO_OJLUNI, CABECALHO_OPENJDK)
            + diff_de_arquivo("luni/src/main/java/libcore/io/Os.java", CABECALHO_OPENJDK)
        )
        self.escrever("patches/libcore/0001-misto.patch", conteudo)
        self.assertEqual(len(self.problemas()), 1)

    def test_gpl_sem_classpath_exception_barra(self) -> None:
        sem_excecao = CABECALHO_OPENJDK.replace(
            '  Oracle designates this\n * particular file as subject to the "Classpath" '
            "exception as provided\n * by Oracle in the LICENSE file that accompanied this code.",
            "",
        )
        self.assertNotIn("Classpath", sem_excecao)
        self.escrever(
            "patches/libcore/0001-espera.patch",
            PREAMBULO + diff_de_arquivo(OBJECT_DO_OJLUNI, sem_excecao),
        )
        self.assertEqual(len(self.problemas()), 1)

    def test_patch_que_remove_a_designacao_barra(self) -> None:
        linhas = CABECALHO_OPENJDK.splitlines()
        indice = next(i for i, linha in enumerate(linhas) if "Classpath" in linha)
        corpo = [f" {linha}" for linha in linhas]
        corpo[indice] = f"-{linhas[indice]}"
        conteudo = "\n".join(
            [
                f"--- a/{OBJECT_DO_OJLUNI}",
                f"+++ b/{OBJECT_DO_OJLUNI}",
                f"@@ -1,{len(linhas)} +1,{len(linhas) - 1} @@",
                *corpo,
                "",
            ]
        )
        self.escrever("patches/libcore/0001-remove.patch", PREAMBULO + conteudo)
        self.assertEqual(len(self.problemas()), 1)

    def test_outra_gpl_dentro_do_diff_do_ojluni_barra(self) -> None:
        for indice, adicionada in enumerate(
            [
                f"// {LICENCA_GPL} version 3",
                "// GNU Lesser General " + "Public License version 2",
                "// SPDX-License-Identifier: " + "GPL-2.0-only",
            ]
        ):
            self.escrever(
                f"patches/libcore/000{indice}-outra.patch",
                PREAMBULO + diff_de_arquivo(OBJECT_DO_OJLUNI, CABECALHO_OPENJDK, [adicionada]),
            )
        self.assertEqual(len(self.problemas()), 3)

    def test_gpl_no_cabecalho_do_patch_barra(self) -> None:
        self.escrever(
            "patches/libcore/0001-espera.patch",
            f"Motivo: veja a {LICENCA_GPL} version 2.\n---\n"
            + diff_de_arquivo(OBJECT_DO_OJLUNI, CABECALHO_OPENJDK),
        )
        self.assertEqual(len(self.problemas()), 1)

    def test_sem_diff_barra(self) -> None:
        self.escrever("patches/libcore/0001-espera.patch", CABECALHO_OPENJDK)
        self.assertEqual(len(self.problemas()), 1)

    def contexto_parcial(self, caminho: str) -> str:
        """Diff com só o fim do cabeçalho no contexto, sem a linha da designação."""
        linhas = CABECALHO_OPENJDK.splitlines()
        inicio = next(i for i, linha in enumerate(linhas) if "received a copy" in linha)
        contexto = linhas[inicio:] + CORPO_DO_ARQUIVO
        return "\n".join(
            [
                f"--- a/{caminho}",
                f"+++ b/{caminho}",
                f"@@ -{inicio + 1},{len(contexto)} +{inicio + 1},{len(contexto) + 1} @@",
                *[f" {linha}" for linha in contexto],
                "+// Motivo: espera sem futex no macOS.",
                "",
            ]
        )

    def test_contexto_parcial_confere_o_original_baixado(self) -> None:
        self.escrever(f"fontes/aosp/libcore/{OBJECT_DO_OJLUNI}", CABECALHO_OPENJDK)
        self.escrever(
            "patches/libcore/0001-espera.patch",
            PREAMBULO + self.contexto_parcial(OBJECT_DO_OJLUNI),
        )
        self.assertEqual(self.problemas(), [])

    def test_contexto_parcial_sem_original_barra(self) -> None:
        self.escrever(
            "patches/libcore/0001-espera.patch",
            PREAMBULO + self.contexto_parcial(OBJECT_DO_OJLUNI),
        )
        self.assertEqual(len(self.problemas()), 1)

    def test_contexto_parcial_de_original_sem_classpath_barra(self) -> None:
        caminho = "ojluni/src/main/native/OnLoad.cpp"
        self.escrever(
            f"fontes/aosp/libcore/{caminho}",
            CABECALHO_OPENJDK.replace('"Classpath"', "outra"),
        )
        self.escrever(
            "patches/libcore/0001-onload.patch", PREAMBULO + self.contexto_parcial(caminho)
        )
        self.assertEqual(len(self.problemas()), 1)

    def test_remover_a_designacao_de_original_designado_barra(self) -> None:
        self.escrever(f"fontes/aosp/libcore/{OBJECT_DO_OJLUNI}", CABECALHO_OPENJDK)
        self.test_patch_que_remove_a_designacao_barra()

    def test_original_fora_do_libcore_nao_conta(self) -> None:
        self.escrever("fontes/aosp/art/Object.java", CABECALHO_OPENJDK)
        caminho = "ojluni/../../art/Object.java"
        self.escrever("patches/libcore/0001-fuga.patch", PREAMBULO + self.contexto_parcial(caminho))
        self.assertEqual(len(self.problemas()), 1)

    def test_linha_removida_com_dois_hifens_nao_abre_outro_arquivo(self) -> None:
        caminho = "luni/src/main/java/libcore/io/Os.java"
        falso = f"-- a/{OBJECT_DO_OJLUNI}\n++ b/{OBJECT_DO_OJLUNI}"
        conteudo = "\n".join(
            [
                f"--- a/{caminho}",
                f"+++ b/{caminho}",
                "@@ -1,3 +1,1 @@",
                *[f"-{linha}" for linha in falso.splitlines()],
                f"-// {LICENCA_GPL} version 2 only",
                "+// trocado",
                "",
            ]
        )
        _, trechos = g.ler_diff(conteudo)
        self.assertEqual([t.antes for t in trechos], [f"a/{caminho}"])
        self.escrever("patches/libcore/0001-hifens.patch", PREAMBULO + conteudo)
        self.assertEqual(len(self.problemas()), 1)


class MarcadoresEmPatch(TesteRepositorio):
    def patch(self, contexto: str, removida: str, acrescentada: str, cabecalho: str = "") -> str:
        return "\n".join(
            [
                "Motivo: espera sem futex no macOS.",
                "--- a/runtime/thread.cc",
                "+++ b/runtime/thread.cc",
                f"@@ -1,2 +1,2 @@ {cabecalho}",
                f" {contexto}",
                f"-{removida}",
                f"+{acrescentada}",
                "",
            ]
        )

    def problemas(self) -> list[str]:
        return g.regra_marcadores(self.arvore(), self.arvore().arquivos())

    def test_marcador_no_contexto_removido_ou_cabecalho_passa(self) -> None:
        self.escrever(
            "patches/art/0001-espera.patch",
            self.patch(
                f"// {MARCADOR}: original",
                f"// {MARCADOR}: removido",
                "// trocado",
                f"void Park() // {MARCADOR}",
            ),
        )
        self.assertEqual(self.problemas(), [])

    def test_marcador_em_linha_acrescentada_barra(self) -> None:
        self.escrever(
            "patches/art/0001-espera.patch",
            self.patch("int a;", "int b;", f"// {MARCADOR}: terminar"),
        )
        self.assertEqual(
            self.problemas(), ["patches/art/0001-espera.patch:7: marcador de trabalho inacabado"]
        )

    def test_marcador_no_texto_do_patch_barra(self) -> None:
        self.escrever(
            "patches/art/0001-espera.patch",
            f"{MARCADOR}: escrever o motivo\n" + self.patch("int a;", "int b;", "int c;"),
        )
        self.assertEqual(len(self.problemas()), 1)

    def test_linha_removida_com_dois_hifens_nao_vira_arquivo(self) -> None:
        conteudo = "\n".join(
            [
                "--- a/x.cc",
                "+++ b/x.cc",
                "@@ -1,2 +1,1 @@",
                f"--- {MARCADOR} original",
                f"-++ {MARCADOR} original",
                "+novo",
                "",
            ]
        )
        self.escrever("patches/art/0001-x.patch", conteudo)
        self.assertEqual(self.problemas(), [])

    def test_fora_de_arquivo_de_patch_nada_muda(self) -> None:
        conteudo = self.patch(f"// {MARCADOR}: original", "int b;", "int c;")
        self.escrever("patches/art/notas.txt", conteudo)
        self.escrever("tests/dados/0001-espera.patch", conteudo)
        self.escrever("patches/art/0001-espera.diff", conteudo)
        self.assertEqual(len(self.problemas()), 3)

    def test_classificacao_das_linhas(self) -> None:
        tipos = [
            tipo
            for _, tipo, _ in g.classificar_linhas_do_diff(
                self.patch("a", "b", "c") + "\\ No newline at end of file\n"
            )
        ]
        self.assertEqual(
            tipos,
            [
                g.LINHA_FORA,
                g.LINHA_DE_ARQUIVO,
                g.LINHA_DE_ARQUIVO,
                g.LINHA_DE_CABECALHO_DE_TRECHO,
                g.LINHA_DE_CONTEXTO,
                g.LINHA_REMOVIDA,
                g.LINHA_ACRESCENTADA,
                g.LINHA_DE_CONTROLE,
            ],
        )


class Classificacao(unittest.TestCase):
    def test_tipos_de_arquivo(self) -> None:
        casos = {
            "glue/a.cc": "cpp",
            "crates/loader/tests/nativas/a.c": "cpp",
            "apps/dex-testes/java/dextestes/A.java": "java",
            "services/src/main/kotlin/A.kt": "kotlin",
            "scripts/guardrails.py": "python",
            "patches/libcore/A.java": None,
            "third_party/x/A.java": None,
        }
        for nome, tipo in casos.items():
            self.assertEqual(g.classificar(nome, b"class A {}\n"), tipo, nome)


class Limites(unittest.TestCase):
    def test_chamadas_sem_limitado(self) -> None:
        conteudo = "\n".join(
            [
                "cargo build",
                "limitado cargo test",
                'x="$(gradle --version)"',
                "if true; then cmake --build b; fi",
                '"$ANDROID_BUILD_TOOLS/d8" --version',
                "echo 'cargo build'",
                "# cargo build",
                "printf '%s' \\",
                "  cargo x \\",
                "  java y",
                "CC=clang make -j6",
                "limitado ninja --version",
                'ausentes+=("d8 (faltando)")',
            ]
        )
        encontradas = g.chamadas_sem_limite(conteudo)
        self.assertEqual(
            encontradas,
            [(1, "cargo"), (3, "gradle"), (4, "cmake"), (5, "d8"), (11, "make")],
        )

    def test_reconhece_script_shell(self) -> None:
        self.assertTrue(g.eh_script_shell("verificar", b"#!/usr/bin/env bash\n"))
        self.assertTrue(g.eh_script_shell("x.sh", b""))
        self.assertFalse(g.eh_script_shell("x.py", b"#!/usr/bin/env python3\n"))


class Apks(unittest.TestCase):
    def test_por_extensao(self) -> None:
        self.assertTrue(g.eh_apk("app.APK", b""))

    def test_por_conteudo(self) -> None:
        memoria = io.BytesIO()
        with zipfile.ZipFile(memoria, "w") as arquivo:
            arquivo.writestr("AndroidManifest.xml", "x")
            arquivo.writestr("classes.dex", "x")
        self.assertTrue(g.eh_apk("disfarcado.bin", memoria.getvalue()))

    def test_zip_comum(self) -> None:
        memoria = io.BytesIO()
        with zipfile.ZipFile(memoria, "w") as arquivo:
            arquivo.writestr("a.txt", "x")
        self.assertFalse(g.eh_apk("a.zip", memoria.getvalue()))

    def test_binarios_em_apps(self) -> None:
        self.assertEqual(
            len(g.regra_binarios_em_apps(["apps/a/b.dex", "apps/a/Main.kt", "crates/x.so"])), 1
        )


class UnsafeEApiDoSistema(TesteRepositorio):
    RAIZ_CARGO = (
        '[workspace]\nmembers = ["crates/*"]\n\n[workspace.lints.rust]\nunsafe_code = "forbid"\n'
    )

    def test_crate_comum_precisa_herdar_lints(self) -> None:
        self.escrever("Cargo.toml", self.RAIZ_CARGO)
        self.escrever("crates/instalador/Cargo.toml", '[package]\nname = "instalador"\n')
        self.escrever("crates/loader/Cargo.toml", '[package]\nname = "loader"\n')
        problemas = g.regra_unsafe(self.arvore(), self.arvore().arquivos())
        self.assertEqual(len(problemas), 1)
        self.assertIn("crates/instalador", problemas[0])

    def test_crate_com_lints_do_workspace(self) -> None:
        self.escrever("Cargo.toml", self.RAIZ_CARGO)
        self.escrever(
            "crates/cli/Cargo.toml", '[package]\nname = "cli"\n\n[lints]\nworkspace = true\n'
        )
        self.assertEqual(g.regra_unsafe(self.arvore(), self.arvore().arquivos()), [])

    def test_raiz_sem_forbid(self) -> None:
        self.escrever("Cargo.toml", '[workspace]\nmembers = ["crates/*"]\n')
        self.assertEqual(len(g.regra_unsafe(self.arvore(), self.arvore().arquivos())), 1)

    def test_dependencia_de_api_do_sistema(self) -> None:
        metadados = {
            "workspace_members": ["host", "fachada"],
            "packages": [
                {"id": "host", "name": "host", "dependencies": [{"name": "libc"}]},
                {
                    "id": "fachada",
                    "name": "fachada",
                    "dependencies": [{"name": "objc2-foundation"}],
                },
            ],
        }
        problemas = g.regra_api_do_so(self.arvore(), [], metadados)
        self.assertEqual(len(problemas), 1)
        self.assertIn("fachada depende de objc2-foundation", problemas[0])

    def test_fonte_chamando_sistema_fora_do_host(self) -> None:
        self.escrever("crates/fachada/src/lib.rs", 'unsafe extern "C" {\n    fn open();\n}\n')
        self.escrever("crates/host/src/lib.rs", 'extern "C" {\n    fn open();\n}\n')
        self.escrever("crates/shims/src/lib.rs", 'pub extern "C" fn strlen() {}\n')
        problemas = g.regra_api_do_so(self.arvore(), self.arvore().arquivos(), None)
        self.assertEqual(
            problemas,
            ['crates/fachada/src/lib.rs:1: bloco extern "..." { } fora da camada de hospedeiro'],
        )


class Fontes(TesteRepositorio):
    def registrar(self, binarios: list[dict], projetos: list[dict] | None = None) -> None:
        registro = {"binarios": binarios, "aosp": {"pasta": "aosp", "projetos": projetos or []}}
        self.escrever("fontes.json", json.dumps(registro))

    def entrada(self, caminho: str, dados: bytes) -> dict:
        return {
            "caminho": caminho,
            "origem": "https://repo1.maven.org/x",
            "sha256": hashlib.sha256(dados).hexdigest(),
            "licenca": "Apache-2.0",
            "redistribuicao": "sim",
        }

    def test_binario_registrado_e_conferido(self) -> None:
        self.escrever("fontes/maven/a.jar", b"abc")
        self.registrar([self.entrada("maven/a.jar", b"abc")])
        self.assertEqual(g.regra_fontes(self.arvore(), []), [])

    def test_binario_sem_registro(self) -> None:
        self.escrever("fontes/maven/a.jar", b"abc")
        self.registrar([])
        self.assertEqual(
            g.regra_fontes(self.arvore(), []),
            ["fontes/maven/a.jar: binário sem registro em fontes.json"],
        )

    def test_sha_diferente(self) -> None:
        self.escrever("fontes/maven/a.jar", b"abc")
        self.registrar([self.entrada("maven/a.jar", b"outro")])
        self.assertIn("SHA-256 diferente", g.regra_fontes(self.arvore(), [])[0])

    def test_campo_faltando(self) -> None:
        entrada = self.entrada("maven/a.jar", b"abc")
        entrada["redistribuicao"] = ""
        self.registrar([entrada])
        self.assertIn("sem redistribuicao", g.regra_fontes(self.arvore(), [])[0])

    def test_so_o_pacote_do_cef_tem_partes_lgpl_e_mpl(self) -> None:
        [(caminho, sha256)] = g.BINARIOS_COM_PARTES_LGPL_E_MPL.items()
        cef = self.entrada(caminho, b"") | {
            "sha256": sha256,
            "licenca": "BSD-3-Clause, com partes sob LGPL e MPL",
        }
        self.registrar([cef])
        self.assertEqual(g.regra_fontes(self.arvore(), []), [])
        outra_versao = cef | {"sha256": hashlib.sha256(b"outra").hexdigest()}
        outro_nome = cef | {"caminho": "cef/outro.tar.bz2"}
        for entrada in (outra_versao, outro_nome):
            with self.subTest(entrada["caminho"]):
                self.registrar([entrada])
                [problema] = g.regra_fontes(self.arvore(), [])
                self.assertIn("exceção do G1 é só do pacote do CEF", problema)
        for licenca in ("LGPL-2.1-or-later", "MIT e LGPLv2.1", "MPL-2.0", "GPL-3.0", "AGPL"):
            with self.subTest(licenca):
                self.registrar([self.entrada("maven/ffmpeg.jar", b"abc") | {"licenca": licenca}])
                [problema] = g.regra_fontes(self.arvore(), [])
                self.assertIn("binário maven/ffmpeg.jar com GPL, LGPL ou MPL", problema)

    def test_ausente_vira_aviso(self) -> None:
        self.registrar([self.entrada("maven/a.jar", b"abc")])
        avisos: list[str] = []
        self.assertEqual(g.regra_fontes(self.arvore(), avisos), [])
        self.assertEqual(len(avisos), 1)

    def test_projeto_aosp_no_commit_registrado(self) -> None:
        projeto = self.raiz / "fontes/aosp/system/libbase"
        projeto.mkdir(parents=True)
        subprocess.run(["git", "init", "-q", str(projeto)], check=True)
        subprocess.run(
            [
                "git",
                "-C",
                str(projeto),
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "x",
            ],
            check=True,
        )
        commit = g.git(projeto, "rev-parse", "HEAD").strip()
        self.registrar([], [{"caminho": "system/libbase", "commit": commit}])
        self.assertEqual(g.regra_fontes(self.arvore(), []), [])
        self.registrar([], [{"caminho": "system/libbase", "commit": "0" * 40}])
        self.assertIn("registrado", g.regra_fontes(self.arvore(), [])[0])

    def repositorio(self, caminho: str) -> str:
        pasta = self.raiz / "fontes" / caminho
        pasta.mkdir(parents=True)
        subprocess.run(["git", "init", "-q", str(pasta)], check=True)
        (pasta / "README.md").write_text("leitura\n")
        subprocess.run(["git", "-C", str(pasta), "add", "-A"], check=True)
        subprocess.run(
            [
                "git",
                "-C",
                str(pasta),
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-qm",
                "x",
            ],
            check=True,
        )
        return g.git(pasta, "rev-parse", "HEAD").strip()

    def registrar_repositorio(self, entrada: dict) -> None:
        registro = {"binarios": [], "aosp": {"pasta": "aosp", "projetos": []}}
        registro["repositorios"] = [entrada]
        self.escrever("fontes.json", json.dumps(registro))

    def entrada_de_repositorio(self, commit: str) -> dict:
        return {
            "caminho": "repositorios/art-darwin",
            "origem": "https://github.com/tiann/art-darwin.git",
            "commit": commit,
            "licenca": "Apache-2.0",
            "uso": "leitura",
        }

    def test_repositorio_no_commit_registrado(self) -> None:
        commit = self.repositorio("repositorios/art-darwin")
        self.registrar_repositorio(self.entrada_de_repositorio(commit))
        self.assertEqual(g.regra_fontes(self.arvore(), []), [])

    def test_repositorio_lido_com_o_ambiente_do_gancho(self) -> None:
        commit = self.repositorio("repositorios/art-darwin")
        self.registrar_repositorio(self.entrada_de_repositorio(commit))
        with mock.patch.dict(os.environ, {"GIT_DIR": str(self.raiz / ".git")}):
            self.assertEqual(g.regra_fontes(self.arvore(), []), [])

    def test_repositorio_em_outro_commit(self) -> None:
        self.repositorio("repositorios/art-darwin")
        self.registrar_repositorio(self.entrada_de_repositorio("0" * 40))
        problemas = g.regra_fontes(self.arvore(), [])
        self.assertEqual(len(problemas), 1)
        self.assertIn("fontes/repositorios/art-darwin está em", problemas[0])

    def test_repositorio_sem_campo(self) -> None:
        commit = self.repositorio("repositorios/art-darwin")
        entrada = self.entrada_de_repositorio(commit)
        del entrada["licenca"]
        self.registrar_repositorio(entrada)
        self.assertEqual(
            g.regra_fontes(self.arvore(), []),
            ["fontes.json: repositório repositorios/art-darwin sem licenca"],
        )

    def test_repositorio_sem_registro_tem_arquivos_sem_registro(self) -> None:
        self.repositorio("repositorios/outro")
        self.registrar_repositorio(self.entrada_de_repositorio("0" * 40))
        problemas = g.regra_fontes(self.arvore(), [])
        self.assertIn(
            "fontes/repositorios/outro/README.md: binário sem registro em fontes.json", problemas
        )

    def test_repositorio_ausente_vira_aviso(self) -> None:
        self.registrar_repositorio(self.entrada_de_repositorio("0" * 40))
        avisos: list[str] = []
        self.assertEqual(g.regra_fontes(self.arvore(), avisos), [])
        self.assertEqual(avisos, ["fontes/repositorios/art-darwin registrado e ainda não baixado"])

    def test_projeto_aosp_sem_registro(self) -> None:
        (self.raiz / "fontes/aosp/frameworks/base").mkdir(parents=True)
        self.registrar([], [{"caminho": "system/libbase", "commit": "0" * 40}])
        self.assertEqual(
            g.regra_fontes(self.arvore(), []),
            ["fontes/aosp/frameworks: projeto sem registro em fontes.json"],
        )


class RemotoEGancho(TesteRepositorio):
    def ajustar(self, nome: str, valor: str) -> None:
        subprocess.run(["git", "-C", str(self.raiz), "config", nome, valor], check=True)

    def test_remoto_no_clone_de_quem_mantem_o_projeto(self) -> None:
        self.ajustar("apkruntime.conta", "fulana")
        self.ajustar("apkruntime.remoto", "git@x:fulana/projeto.git")
        self.assertEqual(g.regra_remoto(self.raiz, []), [])
        self.ajustar("remote.origin.url", "git@x:fulana/projeto.git")
        self.assertEqual(g.regra_remoto(self.raiz, []), [])
        self.ajustar("remote.origin.pushurl", "https://x/outro.git")
        self.ajustar("remote.copia.url", "/tmp/copia")
        self.assertEqual(
            g.regra_remoto(self.raiz, []),
            [
                "remoto que não é o do projeto: remote.origin.pushurl",
                "remoto que não é o do projeto: remote.copia.url",
            ],
        )

    def test_remoto_noutro_clone(self) -> None:
        self.ajustar("remote.origin.url", "https://x")
        avisos: list[str] = []
        self.assertEqual(g.regra_remoto(self.raiz, avisos), [])
        self.assertEqual(avisos, ["G2: o remoto só é conferido no clone de quem mantém o projeto"])

    def test_gancho(self) -> None:
        self.assertEqual(len(g.regra_gancho(self.raiz)), 2)
        gancho = self.escrever(".githooks/pre-commit", "#!/usr/bin/env bash\n")
        gancho.chmod(0o755)
        subprocess.run(
            ["git", "-C", str(self.raiz), "config", "core.hooksPath", ".githooks"], check=True
        )
        self.assertEqual(g.regra_gancho(self.raiz), [])


class Processos(unittest.TestCase):
    def test_marca_e_grupo(self) -> None:
        marca = "APK_RUNTIME_VERIFICACAO=t1"
        processos = [
            g.Processo(1, 0, 1, 0.0, "launchd"),
            g.Processo(9, 1, 9, 50.0, "bash -l"),
            g.Processo(10, 9, 10, 100.0, f"bash verificar {marca}"),
            g.Processo(11, 9, 10, 100.0, "tee saida.log"),
            g.Processo(20, 10, 10, 101.0, f"python3 guardrails.py {marca}"),
            g.Processo(30, 20, 10, 130.0, f"ps -A {marca}"),
            g.Processo(40, 1, 40, 110.0, f"java GradleDaemon {marca}"),
            g.Processo(50, 1, 50, 110.0, "java GradleDaemon APK_RUNTIME_VERIFICACAO=outra"),
            g.Processo(60, 1, 10, 115.0, "sleep 4321"),
            g.Processo(70, 1, 70, 115.0, "Safari"),
            g.Processo(80, 40, 80, 116.0, "clang -c a.cc"),
            g.Processo(90, 70, 90, 116.0, "Safari Web Content"),
        ]
        self.assertEqual(g.processos_da_execucao(processos, "t1", 100.0, 20), {40, 60, 80})


class TabelasEToml(unittest.TestCase):
    def test_tabela_markdown(self) -> None:
        conteudo = "| A | B |\n|---|---|\n| 1 | 2 |\n| 3 | |\n"
        self.assertEqual(g.tabelas_markdown(conteudo), [(["A", "B"], [["1", "2"], ["3", ""]])])

    def test_tabela_pela_primeira_coluna(self) -> None:
        conteudo = "| A | B |\n|---|---|\n| 1 | 2 |\n\ntexto\n\n| C | D |\n|---|---|\n| 3 | 4 |\n"
        self.assertEqual(g.linhas_da_tabela(conteudo, "A"), [["1", "2"]])
        self.assertEqual(g.linhas_da_tabela(conteudo, "C"), [["3", "4"]])
        self.assertEqual(g.linhas_da_tabela(conteudo, "E"), [])

    def test_toml_simples(self) -> None:
        secoes = g.secoes_toml('[a]\nx = "1" # comentário\n\n[b.c]\ny = true\n')
        self.assertEqual(secoes["a"], {"x": '"1"'})
        self.assertEqual(secoes["b.c"], {"y": "true"})


if __name__ == "__main__":
    unittest.main()
