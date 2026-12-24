# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Leva uma pasta a ficar igual a outra mexendo só no que é diferente, para o build seguinte
recompilar só o que mudou.

  sincronizar_pasta.py NOVA ATUAL

Arquivo de conteúdo igual fica como está, com a data que tem. O que muda, ou volta a uma versão
antiga, entra com a data de agora, e as pastas acima dele também, porque há regras do build que
dependem de uma pasta: a data do original seria mais velha que o objeto já compilado. O que não está
na NOVA sai da ATUAL. A NOVA é desfeita no processo. A pasta .git não entra."""

from __future__ import annotations

import filecmp
import os
import shutil
import sys
from pathlib import Path


def tipo(caminho: Path) -> str:
    if caminho.is_symlink():
        return "link"
    if caminho.is_dir():
        return "pasta"
    return "arquivo" if caminho.exists() else "nada"


def iguais(nova: Path, atual: Path) -> bool:
    if nova.is_symlink():
        return os.readlink(nova) == os.readlink(atual)
    antes, depois = atual.stat(), nova.stat()
    if (antes.st_mode, antes.st_size) != (depois.st_mode, depois.st_size):
        return False
    # Os dois vêm por clone do mesmo original, com a data dele, se ninguém os mudou.
    return antes.st_mtime_ns == depois.st_mtime_ns or filecmp.cmp(nova, atual, shallow=False)


def apagar(caminho: Path) -> None:
    if tipo(caminho) == "pasta":
        shutil.rmtree(caminho)
    else:
        caminho.unlink()


def tocar(caminho: Path) -> None:
    os.utime(caminho, follow_symlinks=False)
    for pasta, _, arquivos in os.walk(caminho) if tipo(caminho) == "pasta" else ():
        os.utime(pasta)
        for arquivo in arquivos:
            os.utime(Path(pasta, arquivo), follow_symlinks=False)


def sincronizar(nova: Path, atual: Path) -> int:
    """Devolve quantos itens mudaram abaixo de `atual`."""
    mudaram = 0
    nomes = {item.name for item in nova.iterdir()} - {".git"}
    for sobra in {item.name for item in atual.iterdir()} - nomes - {".git"}:
        apagar(atual / sobra)
        mudaram += 1
    for nome in nomes:
        de, para = nova / nome, atual / nome
        if tipo(de) == tipo(para) == "pasta":
            mudaram += sincronizar(de, para)
        elif tipo(de) != tipo(para) or not iguais(de, para):
            if tipo(para) != "nada":
                apagar(para)
            os.replace(de, para)
            tocar(para)
            mudaram += 1
    if mudaram:
        os.utime(atual)
    return mudaram


if __name__ == "__main__":
    print(sincronizar(Path(sys.argv[1]), Path(sys.argv[2])))
