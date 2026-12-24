# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários de scripts/avisos_de_licenca.py e da regra dele em scripts/guardrails.py."""

from __future__ import annotations

import unittest

import avisos_de_licenca as a
import guardrails as g
from teste_guardrails import TesteRepositorio

RAIZ = a.RAIZ

DO_PROJETO = "// " + "\n// ".join(a.MPL) + "\n"
DE_SCRIPT = "# " + "\n# ".join(a.MPL) + "\n"


class Aviso(unittest.TestCase):
    def test_o_aviso_vem_antes_do_codigo_e_nao_se_repete(self) -> None:
        for nome, antes, depois in (
            ("crates/x/src/lib.rs", "//! X.\n", DO_PROJETO + "\n//! X.\n"),
            (
                "scripts/x",
                "#!/bin/bash\n# X.\n",
                "#!/bin/bash\n" + DE_SCRIPT + "#\n# X.\n",
            ),
            (
                "scripts/x.py",
                '#!/usr/bin/env python3\n"""X."""\n',
                "#!/usr/bin/env python3\n" + DE_SCRIPT + '"""X."""\n',
            ),
        ):
            with self.subTest(nome):
                self.assertEqual(a.com_aviso(nome, antes), depois)
                self.assertEqual(a.com_aviso(nome, depois), depois)

    def test_o_adaptado_fica_com_a_licenca_de_origem(self) -> None:
        for nome, licenca in (
            ("crates/loader/src/elf.rs", "Apache-2.0"),
            ("compilacao/rust/minikin/build.rs", "Apache-2.0"),
            ("compilacao/sistema/etc/fonts.xml", "Apache-2.0"),
            ("apps/rn-template/android/build.gradle", "MIT"),
        ):
            com = a.com_aviso(nome, "x\n")
            self.assertIn(f"SPDX-License-Identifier: {licenca}\n", com)
            self.assertNotIn("Mozilla", com)
        com = a.com_aviso("crates/shims/src/finais.rs", "x\n")
        self.assertIn("Mozilla", com)
        self.assertIn("bionic), under BSD-2-Clause;", com)

    def test_o_que_nao_e_codigo_nosso_fica_como_esta(self) -> None:
        for nome in ("docs/x.py", "patches/art/x.c", "third_party/x/x.c", "a.json", "res/a.xml"):
            self.assertEqual(a.com_aviso(nome, "x\n"), "x\n")


class RegraDoAviso(TesteRepositorio):
    def problemas(self) -> list[str]:
        return g.regra_aviso_de_licenca(self.arvore(), self.arvore().arquivos())

    def test_arquivo_sem_aviso_licenca_trocada_e_notice_incompleto(self) -> None:
        for nome in ("LICENSE", "NOTICE", "patches/libcore/LICENSE"):
            self.escrever(nome, (RAIZ / nome).read_text(encoding="utf-8"))
        self.escrever("crates/x/src/lib.rs", DO_PROJETO + "\nfn x() {}\n")
        self.assertEqual(self.problemas(), [])
        self.escrever("crates/x/src/y.rs", "fn y() {}\n")
        self.escrever("LICENSE", "MIT\n")
        notice = (RAIZ / "NOTICE").read_text(encoding="utf-8")
        self.escrever("NOTICE", notice.replace("`crates/loader/src/elf.rs`", ""))
        self.assertEqual(
            self.problemas(),
            [
                "crates/x/src/y.rs: sem o aviso de licença: "
                "rode scripts/avisos_de_licenca.py --gravar",
                "LICENSE: ausente ou diferente do texto oficial da licença",
                "NOTICE: não cita crates/loader/src/elf.rs, que é adaptado de outro projeto",
            ],
        )

    def test_so_os_textos_oficiais_no_lugar_deles_podem_citar_a_gpl(self) -> None:
        for nome in g.TEXTOS_DE_LICENCA:
            oficial = (RAIZ / nome).read_text(encoding="utf-8")
            outros = ("COPYING", f"copia/{nome}", "patches/art/LICENSE", "patches/libcore/COPYING")
            for lugar, conteudo, barrados in (
                (nome, oficial, 0),
                (nome, oficial + "x", 1),
                *((outro, oficial, 1) for outro in outros),
            ):
                with self.subTest(nome=nome, lugar=lugar, mudado=conteudo != oficial):
                    self.escrever(lugar, conteudo)
                    problemas = g.regra_licenca_proibida(self.arvore(), [lugar])
                    self.assertEqual(len(problemas), barrados)


if __name__ == "__main__":
    unittest.main()
