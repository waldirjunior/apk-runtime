# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Gera as opções de ligação que unem os nomes de símbolo da montagem do ART aos nomes do Mach-O.

No ELF, o símbolo de uma função C chamada `artFoo` é `artFoo`; no Mach-O é `_artFoo`. A montagem
arm64 do ART define e chama funções pelo nome sem sublinhado. Em vez de reescrever a montagem,
o ligador da Apple recebe um apelido por símbolo (`-alias`): cada global definido na montagem
ganha o nome com um sublinhado a mais, que é o que o C++ procura (`artFoo` vira `_artFoo`,
`__memcmp16` vira `___memcmp16`), e cada símbolo externo chamado sem sublinhado passa a apontar
para o nome com sublinhado que o C++ define.

Uso: simbolos_macho.py SAIDA OBJETO... (grava um arquivo de resposta para o clang, um argumento
por linha, só se o conteúdo mudou)
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path


def simbolos(objetos: list[str]) -> tuple[set[str], set[str]]:
    """Globais definidos e externos não definidos dos objetos, pelo `nm`."""
    definidos: set[str] = set()
    externos: set[str] = set()
    saida = subprocess.run(
        ["nm", "-g", "-P", *objetos], capture_output=True, text=True, check=True
    ).stdout
    for linha in saida.splitlines():
        partes = linha.split()
        if len(partes) < 2 or linha.endswith(":"):
            continue
        nome, tipo = partes[0], partes[1]
        if tipo == "U":
            externos.add(nome)
        else:
            definidos.add(nome)
    return definidos, externos - definidos


def opcoes_de_apelido(definidos: set[str], externos: set[str]) -> list[str]:
    """Todo global definido na montagem tem nome de ELF e ganha apelido. Um externo já escrito
    com o sublinhado do Mach-O (começa com `_`) fica como está."""
    opcoes = [f"-Wl,-alias,{nome},_{nome}" for nome in sorted(definidos)]
    for nome in sorted(externos):
        if not nome.startswith("_"):
            opcoes.append(f"-Wl,-alias,_{nome},{nome}")
    return opcoes


def main(argumentos: list[str]) -> int:
    if len(argumentos) < 2:
        print("\n".join(__doc__.strip().splitlines()[-2:]), file=sys.stderr)
        return 2
    saida = Path(argumentos[0])
    definidos, externos = simbolos(argumentos[1:])
    conteudo = "".join(f"{o}\n" for o in opcoes_de_apelido(definidos, externos))
    if not saida.is_file() or saida.read_text() != conteudo:
        saida.parent.mkdir(parents=True, exist_ok=True)
        saida.write_text(conteudo)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
