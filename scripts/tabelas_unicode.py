# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Gera crates/shims/src/unicode.rs: as classes de caractere largo do Android (iswdigit, iswpunct e
iswprint) fora do ASCII, a partir do UnicodeData.txt do ICU do Android 16, que o bionic consulta.

  tabelas_unicode.py            confere o arquivo
  tabelas_unicode.py --gravar   grava o arquivo

As outras classes saem das propriedades de `char` do Rust, que são as mesmas do Unicode."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

from avisos_de_licenca import aviso_de

RAIZ = Path(__file__).resolve().parent.parent
DADOS = RAIZ / "fontes/aosp/external/icu/icu4c/source/data/unidata/UnicodeData.txt"
SAIDA = RAIZ / "crates/shims/src/unicode.rs"
PRIMEIRO, ULTIMO = 0x80, 0x10FFFF
SEPARADORES_DE_LINHA = {0x2028, 0x2029}
TABELAS = {
    "DIGITOS": ("Dígitos decimais (`Nd`).", lambda _, c: c == "Nd"),
    "PONTUACAO": ("Pontuação (`P*`).", lambda _, c: c.startswith("P")),
    "SEM_IMPRESSAO": (
        "O que não se imprime: controles, substitutos, separadores de linha e o que o Unicode não "
        "atribuiu.",
        lambda ponto, c: c in {"Cc", "Cs", "Cn"} or ponto in SEPARADORES_DE_LINHA,
    ),
}


def categorias() -> list[str]:
    todas = ["Cn"] * (ULTIMO + 1)
    inicio = None
    for linha in DADOS.read_text(encoding="utf-8").splitlines():
        codigo, nome, categoria = linha.split(";")[:3]
        ponto = int(codigo, 16)
        if nome.endswith(", First>"):
            inicio = ponto
            continue
        for p in range(ponto if inicio is None else inicio, ponto + 1):
            todas[p] = categoria
        inicio = None
    return todas


def faixas(todas: list[str], pertence) -> list[tuple[int, int]]:
    achadas: list[tuple[int, int]] = []
    for ponto in range(PRIMEIRO, ULTIMO + 1):
        if not pertence(ponto, todas[ponto]):
            continue
        if achadas and achadas[-1][1] == ponto - 1:
            achadas[-1] = (achadas[-1][0], ponto)
        else:
            achadas.append((ponto, ponto))
    return achadas


def gerar() -> str:
    todas = categorias()
    partes = [
        aviso_de("crates/shims/src/unicode.rs", "//") + "\n"
        "//! Classes de caractere fora do ASCII, em faixas fechadas e em ordem. Gerado por\n"
        "//! `scripts/tabelas_unicode.py` do UnicodeData.txt do ICU do Android 16; não se edita à\n"
        "//! mão.\n"
    ]
    for nome, (descricao, pertence) in TABELAS.items():
        linhas = "".join(f"({a:#x}, {b:#x})," for a, b in faixas(todas, pertence))
        partes.append(f"\n/// {descricao}\npub const {nome}: &[(u32, u32)] = &[{linhas}];\n")
    return subprocess.run(
        ["rustfmt", "--edition", "2024"],
        input="".join(partes),
        capture_output=True,
        text=True,
        check=True,
    ).stdout


def principal(argumentos: list[str]) -> int:
    gerado = gerar()
    if argumentos == ["--gravar"]:
        SAIDA.write_text(gerado, encoding="utf-8")
        return 0
    if gerado != SAIDA.read_text(encoding="utf-8"):
        print(f"FALHA {SAIDA.relative_to(RAIZ)} difere do que o UnicodeData.txt gera")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(principal(sys.argv[1:]))
