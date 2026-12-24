# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compara os símbolos que os shims exportam com os que o Orca Mobile e o app do Degrau 2 importam.

  cobertura_dos_shims.py EXPORTADOS

EXPORTADOS é a saída de crates/shims/examples/exportacoes.rs. Falha se faltar um símbolo exigido, e
também se sobrar um que ninguém importa: o escopo dos shims é a lista. A libdl é do loader."""

from __future__ import annotations

import sys
from collections import Counter
from pathlib import Path

LISTAS = Path(__file__).resolve().parent.parent / "tests" / "degrau-2-biblioteca-nativa"
DO_ORCA = LISTAS / "simbolos-do-orca-mobile.txt"
DO_APP_DO_DEGRAU = LISTAS / "simbolos-do-app-do-degrau.txt"
DO_LOADER = "libdl"
SEM_DONO = "nenhuma"

Simbolo = tuple[str, str]


def ler(texto: str) -> list[list[str]]:
    return [linha.split("\t") for linha in texto.splitlines() if linha and linha[0] != "#"]


def importados() -> set[Simbolo]:
    linhas = ler(DO_ORCA.read_text(encoding="utf-8"))
    linhas += ler(DO_APP_DO_DEGRAU.read_text(encoding="utf-8"))
    return {(b, nome) for b, nome, *_ in linhas if b not in (DO_LOADER, SEM_DONO)}


def exportados(texto: str) -> set[Simbolo]:
    return {(biblioteca.removesuffix(".so"), nome) for biblioteca, nome in ler(texto)}


def comparar(pedidos: set[Simbolo], oferecidos: set[Simbolo]) -> list[str]:
    problemas = [f"falta {nome} em {b}.so" for b, nome in sorted(pedidos - oferecidos)]
    problemas += [
        f"{b}.so exporta {n}, que ninguém importa" for b, n in sorted(oferecidos - pedidos)
    ]
    return problemas


def principal(argumentos: list[str]) -> int:
    (arquivo,) = argumentos
    pedidos = importados()
    oferecidos = exportados(Path(arquivo).read_text(encoding="utf-8"))
    atendidos = Counter(b for b, _ in pedidos & oferecidos)
    for biblioteca, total in sorted(Counter(b for b, _ in pedidos).items()):
        print(f"{biblioteca + '.so':<20} {atendidos[biblioteca]:>4} de {total}")
    problemas = comparar(pedidos, oferecidos)
    for problema in problemas:
        print(f"FALHA {problema}")
    print(f"cobertura: {100 * len(pedidos & oferecidos) / len(pedidos):.1f}%")
    return 1 if problemas else 0


if __name__ == "__main__":
    sys.exit(principal(sys.argv[1:]))
