# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Confere a coluna do Android da tabela de constantes da camada de hospedeiro (ADR 0008,
crates/host/src/constantes/macos.rs) contra o fonte do Android.

A coluna é digitada à mão, e os testes de ida e volta do crate não pegam um número errado nela.
Cada constante da tabela tem de valer, no Android, o que o bloco static de
android.system.OsConstants do libcore baixado fixa; o que o Java não fixa (os valores que o
OsConstantsHolder preenche e os que só o bionic declara) é conferido nos cabeçalhos do bionic do
NDK para arm64, pelo pré-processador do clang do NDK. Os dois nomes que só o macOS tem valem o
errno do Linux de mesmo sentido.
"""

from __future__ import annotations

import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
TABELA = RAIZ / "crates" / "host" / "src" / "constantes" / "macos.rs"
OS_CONSTANTS = (
    RAIZ
    / "fontes"
    / "aosp"
    / "libcore"
    / "luni"
    / "src"
    / "main"
    / "java"
    / "android"
    / "system"
    / "OsConstants.java"
)
CABECALHOS_DO_BIONIC = (
    "errno.h",
    "fcntl.h",
    "netdb.h",
    "poll.h",
    "signal.h",
    "unistd.h",
    "sys/socket.h",
    "netinet/in.h",
    "netinet/tcp.h",
    "linux/udp.h",
)
# Errno do macOS sem par no Linux, que a volta leva ao errno do Linux de mesmo sentido.
SO_DO_HOSPEDEIRO = {"ENOATTR": "ENODATA", "EQFULL": "ENOBUFS"}
ENTRADA = re.compile(r"\b(?:c|sem|curta)!\(\s*(\w+)\s*,\s*([0-9a-fA-Fxo_]+)\s*[,)]")
FIXA_NO_JAVA = re.compile(r"^\s+(\w+) = (-?(?:0x[0-9a-fA-F]+|\d+));", re.MULTILINE)
OCTAL_DO_C = re.compile(r"\b0([0-7]+)\b")


def entradas_da_tabela() -> list[tuple[str, int]]:
    return [(nome, int(valor, 0)) for nome, valor in ENTRADA.findall(TABELA.read_text())]


def fixas_no_java() -> dict[str, int]:
    texto = OS_CONSTANTS.read_text(encoding="utf-8")
    bloco = texto[texto.index("    static {") :]
    return {nome: int(valor, 0) for nome, valor in FIXA_NO_JAVA.findall(bloco)}


def clang_do_ndk() -> Path:
    ndk = Path(os.environ["ANDROID_NDK"])
    return ndk / "toolchains" / "llvm" / "prebuilt" / "darwin-x86_64" / "bin" / "clang"


def valores_do_bionic(nomes: list[str]) -> dict[str, int | None]:
    """Valor de cada nome nos cabeçalhos do bionic para arm64; None se o bionic não o define."""
    fonte = "".join(f"#include <{c}>\n" for c in CABECALHOS_DO_BIONIC)
    fonte += "".join(f"VALOR_{nome} {nome}\n" for nome in nomes)
    with tempfile.NamedTemporaryFile("w", suffix=".c") as arquivo:
        arquivo.write(fonte)
        arquivo.flush()
        saida = subprocess.run(
            [str(clang_do_ndk()), "--target=aarch64-linux-android36", "-E", "-P", arquivo.name],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
    valores: dict[str, int | None] = {}
    for linha in saida.splitlines():
        if not linha.startswith("VALOR_"):
            continue
        nome, expressao = linha[len("VALOR_") :].split(" ", 1)
        if expressao.strip() == nome:
            valores[nome] = None
            continue
        valores[nome] = int(eval(OCTAL_DO_C.sub(r"0o\1", expressao), {"__builtins__": {}}))
    return valores


class ColunaDoAndroid(unittest.TestCase):
    def test_cada_constante_vale_o_que_o_android_define(self) -> None:
        entradas = entradas_da_tabela()
        self.assertGreater(len(entradas), 300)
        java = fixas_no_java()
        valor_da_tabela = {nome: valor for nome, valor in entradas}
        fora_do_java = sorted(
            {nome for nome, _ in entradas if nome not in java and nome not in SO_DO_HOSPEDEIRO}
        )
        bionic = valores_do_bionic(fora_do_java)
        for nome, valor in entradas:
            with self.subTest(constante=nome):
                if nome in SO_DO_HOSPEDEIRO:
                    self.assertEqual(valor, valor_da_tabela[SO_DO_HOSPEDEIRO[nome]])
                elif nome in java:
                    self.assertEqual(valor, java[nome], "OsConstants.java")
                else:
                    self.assertIsNotNone(bionic[nome], "nem OsConstants.java nem o bionic definem")
                    self.assertEqual(valor, bionic[nome], "cabeçalhos do bionic")


if __name__ == "__main__":
    unittest.main()
