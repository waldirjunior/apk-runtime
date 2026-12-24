# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes da fachada de /system/lib64 (Degrau 2, D2.8): no pacote do Runtime há um arquivo ELF para
cada biblioteca de sistema do Android que o loader atende, com o nome que o SoLoader procura, e o
readelf do NDK o lê como biblioteca arm64 válida, com o nome e as dependências certas e os mesmos
símbolos da tabela do loader."""

from __future__ import annotations

import os
import re
import subprocess
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
PASTA = RAIZ / "saida" / "pacote" / "system" / "lib64"
BIBLIOTECAS = [
    "libandroid.so",
    "libc.so",
    "libdl.so",
    "libjnigraphics.so",
    "liblog.so",
    "libm.so",
    "libz.so",
]
DA_LIBDL = {"dl_iterate_phdr", "dladdr", "dlclose", "dlerror", "dlopen", "dlsym"}


def readelf(*argumentos: str) -> str:
    ndk = Path(os.environ["ANDROID_NDK"])
    programa = ndk / "toolchains" / "llvm" / "prebuilt" / "darwin-x86_64" / "bin" / "llvm-readelf"
    r = subprocess.run(
        [str(programa), "--wide", *argumentos], capture_output=True, text=True, check=True
    )
    if r.stderr:
        raise AssertionError(r.stderr)
    return r.stdout


class BibliotecasDeSistema(unittest.TestCase):
    def setUp(self) -> None:
        if not PASTA.is_dir():
            self.fail(f"{PASTA} ausente: rode scripts/empacotar")

    def test_os_arquivos_sao_os_das_bibliotecas_que_o_loader_atende(self) -> None:
        self.assertEqual(sorted(p.name for p in PASTA.glob("*.so")), BIBLIOTECAS)

    def test_cada_um_e_uma_biblioteca_arm64_com_o_nome_e_as_dependencias(self) -> None:
        for nome in BIBLIOTECAS:
            with self.subTest(nome=nome):
                texto = readelf("--all", str(PASTA / nome))
                self.assertRegex(texto, r"Type: +DYN")
                self.assertRegex(texto, r"Machine: +AArch64")
                self.assertIn(f"Library soname: [{nome}]", texto)
                dependencias = re.findall(r"Shared library: \[(.+)\]", texto)
                esperadas = [d for d in ("libc.so", "libdl.so") if d != nome != "libdl.so"]
                self.assertEqual(dependencias, esperadas)

    def test_os_simbolos_da_libdl(self) -> None:
        texto = readelf("--dyn-syms", str(PASTA / "libdl.so"))
        self.assertEqual(set(re.findall(r" GLOBAL DEFAULT +\d+ (\w+)$", texto, re.M)), DA_LIBDL)


if __name__ == "__main__":
    unittest.main()
