# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Copia a montagem (.S) de um diretório do AOSP com os rótulos locais no formato do Mach-O.

No ELF, rótulo local de montagem começa com `.L`; no Mach-O, com `L`. Para o montador da Apple,
`.Lfoo` é um símbolo comum, que parte a função em pedaços e torna inválidas as diretivas `.cfi`
que avançam além dele ("invalid CFI advance_loc expression"). Em vez de reescrever os fontes do
AOSP, o build compila cópias em que `.Lfoo` vira `Lfoo`; as cópias ficam num diretório espelho
que vem antes do original no caminho de inclusão, para que os `#include` entre arquivos .S também
peguem as cópias.

Uso: montagem_macho.py ORIGEM DESTINO CARIMBO (copia todo *.S, convertido, e todo *.h de ORIGEM
para DESTINO, mantendo a árvore, grava só o que mudou e toca CARIMBO)
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROTULO_LOCAL_ELF = re.compile(r"(?<![\w.$])\.L(?=[A-Za-z0-9_$])")


def para_macho(conteudo: str) -> str:
    return ROTULO_LOCAL_ELF.sub("L", conteudo)


def espelhar(origem: Path, destino: Path) -> list[Path]:
    """Copia cada .S convertido e cada .h como está: um .S inclui cabeçalhos pelo diretório dele,
    que no espelho precisa tê-los."""
    escritos = []
    for arquivo in sorted([*origem.rglob("*.S"), *origem.rglob("*.h")]):
        alvo = destino / arquivo.relative_to(origem)
        texto = arquivo.read_text(errors="surrogateescape")
        conteudo = para_macho(texto) if arquivo.suffix == ".S" else texto
        if not alvo.is_file() or alvo.read_text(errors="surrogateescape") != conteudo:
            alvo.parent.mkdir(parents=True, exist_ok=True)
            alvo.write_text(conteudo, errors="surrogateescape")
        escritos.append(alvo)
    return escritos


def main(argumentos: list[str]) -> int:
    if len(argumentos) != 3:
        print("\n".join(__doc__.strip().splitlines()[-2:]), file=sys.stderr)
        return 2
    origem, destino, carimbo = (Path(a) for a in argumentos)
    espelhar(origem, destino)
    carimbo.parent.mkdir(parents=True, exist_ok=True)
    carimbo.touch()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
