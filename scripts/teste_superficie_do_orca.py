# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Confere a lista de símbolos que o Orca Mobile importa do Android (meta D2.0): a guardada em
tests/ é a que o script tira do APK oficial, e as contagens são as do levantamento."""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path

from superficie_do_orca import Elf, extrair, importacoes

RAIZ = Path(__file__).resolve().parent.parent
LISTA = RAIZ / "tests" / "degrau-2-biblioteca-nativa" / "simbolos-do-orca-mobile.txt"
# docs/pesquisa/orca-mobile-superficie-android-completo.md, seção 2.
CONTAGENS = {
    "libc": 259,
    "libm": 56,
    "libdl": 6,
    "liblog": 4,
    "libandroid": 16,
    "libjnigraphics": 3,
}
FONTE = """
extern int nome_do_ndk(void) __asm__("getpid");
extern int opcional(void) __attribute__((weak));
extern int do_vizinho(void);
extern struct arquivo *stderr;
int exportada = 3;
int chamar(void) {
  return nome_do_ndk() + (opcional ? opcional() : 0) + do_vizinho() + (stderr != 0);
}
"""


def ndk() -> Path:
    return Path(os.environ["ANDROID_NDK"])


def compilar(fonte: str, saida: Path, *opcoes: str) -> None:
    clang = ndk() / "toolchains" / "llvm" / "prebuilt" / "darwin-x86_64" / "bin" / "clang"
    subprocess.run(
        [
            str(clang),
            "--target=aarch64-linux-android36",
            *opcoes,
            "-shared",
            "-fPIC",
            "-Wl,-z,undefs",
            "-xc",
            "-",
            "-o",
            str(saida),
        ],
        input=fonte,
        text=True,
        check=True,
    )


class Leitura(unittest.TestCase):
    def test_simbolos_de_uma_biblioteca_do_ndk(self) -> None:
        with tempfile.TemporaryDirectory() as pasta:
            compilar(FONTE, Path(pasta) / "libum.so")
            compilar("int do_vizinho(void) { return 1; }", Path(pasta) / "libdois.so")
            achadas = {i.nome: i for i in importacoes(Path(pasta), ndk())}
        self.assertEqual(achadas["getpid"].biblioteca, "libc")
        self.assertEqual(achadas["getpid"].versao, "LIBC")
        self.assertIs(achadas["getpid"].variavel, False)
        self.assertFalse(achadas["getpid"].fraca)
        self.assertIs(achadas["stderr"].variavel, True)
        self.assertEqual(achadas["opcional"].biblioteca, "nenhuma")
        self.assertTrue(achadas["opcional"].fraca)
        self.assertNotIn("do_vizinho", achadas)
        self.assertNotIn("exportada", achadas)

    def test_so_as_bibliotecas_arm64_saem_do_apk(self) -> None:
        with tempfile.TemporaryDirectory() as pasta:
            apk = Path(pasta) / "app.apk"
            with zipfile.ZipFile(apk, "w") as arquivo:
                for nome in ("lib/arm64-v8a/liba.so", "lib/x86_64/libb.so", "lib/arm64-v8a/c.txt"):
                    arquivo.writestr(nome, b"conteudo")
            destino = Path(pasta) / "lib"
            self.assertEqual(extrair(apk, destino), 1)
            self.assertEqual([p.name for p in destino.iterdir()], ["liba.so"])

    def test_arquivo_que_nao_e_elf_de_arm64(self) -> None:
        with self.assertRaisesRegex(ValueError, "não é um ELF"):
            Elf(b"PK\x03\x04" + bytes(60))


class ListaGuardada(unittest.TestCase):
    def test_lista_igual_a_do_apk(self) -> None:
        resultado = subprocess.run(
            [str(RAIZ / "scripts" / "listar-simbolos-do-orca")],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stdout + resultado.stderr)

    def test_contagens_do_levantamento(self) -> None:
        contagens = dict.fromkeys(CONTAGENS, 0)
        for linha in LISTA.read_text(encoding="utf-8").splitlines():
            if linha.startswith("#"):
                continue
            biblioteca, _, _, forca, _, _ = linha.split("\t")
            if forca == "forte":
                contagens[biblioteca] += 1
        self.assertEqual(contagens, CONTAGENS)


if __name__ == "__main__":
    unittest.main()
