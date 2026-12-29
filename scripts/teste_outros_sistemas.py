# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes de scripts/conferir-outros-sistemas: a conferência acusa o que só compila no Mac."""

from __future__ import annotations

import shutil
import subprocess
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
CRATES = ("host", "instalador", "janela", "loader", "nativo", "publicar", "shims")


class OutrosSistemas(unittest.TestCase):
    def setUp(self) -> None:
        # Sempre a mesma pasta: o cargo guarda o que compila pelo caminho dela.
        self.arvore = RAIZ / "saida" / "teste-outros-sistemas"
        shutil.rmtree(self.arvore, ignore_errors=True)
        self.addCleanup(shutil.rmtree, self.arvore, ignore_errors=True)
        membros = ", ".join(f'"{crate}"' for crate in CRATES)
        trava = ["version = 4"]
        for crate in CRATES:
            fonte = self.arvore / crate / "src"
            fonte.mkdir(parents=True)
            (fonte / "lib.rs").write_text("")
            (self.arvore / crate / "Cargo.toml").write_text(
                f'[package]\nname = "{crate}"\nversion = "0.0.0"\nedition = "2024"\n'
            )
            trava.append(f'[[package]]\nname = "{crate}"\nversion = "0.0.0"')
        (self.arvore / "Cargo.toml").write_text(
            f'[workspace]\nresolver = "3"\nmembers = [{membros}]\n'
        )
        (self.arvore / "Cargo.lock").write_text("\n\n".join(trava) + "\n")

    def conferir(self, codigo: str) -> subprocess.CompletedProcess[str]:
        (self.arvore / "host" / "src" / "lib.rs").write_text(codigo)
        resultado = subprocess.run(
            [RAIZ / "scripts" / "conferir-outros-sistemas", self.arvore],
            check=False,
            capture_output=True,
            text=True,
        )
        if "pulado:" in resultado.stdout:
            self.skipTest(resultado.stdout.strip())
        return resultado

    def test_aceita_o_que_compila_nos_dois(self) -> None:
        resultado = self.conferir("fn ainda_sem_quem_a_chame() {}\n")
        self.assertEqual(resultado.returncode, 0, resultado.stderr)
        self.assertIn("ok ", resultado.stdout)

    def test_acusa_o_que_falta_no_windows(self) -> None:
        resultado = self.conferir(
            "pub fn d(x: &impl std::os::fd::AsRawFd) -> i32 {\n    x.as_raw_fd()\n}\n"
        )
        self.assertNotEqual(resultado.returncode, 0)
        self.assertIn("could not find `fd` in `os`", resultado.stderr)
        self.assertNotIn("ok ", resultado.stdout)

    def test_acusa_o_que_falta_no_linux(self) -> None:
        resultado = self.conferir('#[cfg(target_os = "linux")]\npub fn f() {\n    do_mac();\n}\n')
        self.assertNotEqual(resultado.returncode, 0)
        self.assertIn("cannot find function `do_mac`", resultado.stderr)


if __name__ == "__main__":
    unittest.main()
