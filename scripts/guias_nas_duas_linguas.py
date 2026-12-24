#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Os guias de docs/guias/ e de docs/en/guides/ mudam juntos.

  guias_nas_duas_linguas.py             confere
  guias_nas_duas_linguas.py --gravar    registra os dois textos como a versão conferida

O registro guarda o SHA-256 de cada guia nas duas línguas. Um guia que muda numa língua só deixa de
bater com ele. Os links e os números são comparados sempre, e `--gravar` não registra guias em que
eles diferem. O índice em inglês explica os documentos que só existem em português, e por isso só os
links dele são comparados."""

from __future__ import annotations

import hashlib
import json
import posixpath
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path
from typing import Callable

RAIZ = Path(__file__).resolve().parent.parent
PORTUGUES = "docs/guias/"
INGLES = "docs/en/guides/"
REGISTRO = INGLES + "registro.json"
INDICE = "README.md"
COMANDO = "scripts/guias_nas_duas_linguas.py --gravar"

_DESTINO = re.compile(r"\]\(<?([^)\s>]+)>?\)")
_NUMERO = re.compile(r"\d+(?:[.,]\d+)*")
_EXTERNO = re.compile(r"[a-z][a-z0-9+.-]*:", re.I)

Leitor = Callable[[str], bytes]


def _alvo(pasta: str, destino: str) -> str:
    """O destino a partir da raiz. A âncora de um guia fica de fora: o título é traduzido."""
    if _EXTERNO.match(destino):
        return destino
    if destino.startswith("#"):
        return "#"
    caminho, separador, ancora = destino.partition("#")
    alvo = posixpath.normpath(pasta + caminho)
    if alvo.startswith(INGLES):
        alvo = PORTUGUES + alvo.removeprefix(INGLES)
    return alvo if alvo.startswith(PORTUGUES) else alvo + separador + ancora


def links(pasta: str, conteudo: str) -> Counter[str]:
    return Counter(_alvo(pasta, destino) for destino in _DESTINO.findall(conteudo))


def numeros(conteudo: str) -> Counter[str]:
    """Os números sem a pontuação, que muda com a língua: 1.500 e 0,77 são 1,500 e 0.77."""
    return Counter(re.sub(r"[.,]", "", n) for n in _NUMERO.findall(_DESTINO.sub("]", conteudo)))


def _diferenca(assunto: str, portugues: Counter[str], ingles: Counter[str]) -> list[str]:
    return [
        f"{assunto} só em {lingua}: {', '.join(sorted(sobra))}"
        for lingua, sobra in (("português", portugues - ingles), ("inglês", ingles - portugues))
        if sobra
    ]


def guias(arquivos: list[str]) -> list[str]:
    return sorted(
        {
            nome.removeprefix(pasta)
            for pasta in (PORTUGUES, INGLES)
            for nome in arquivos
            if nome.startswith(pasta) and nome.endswith(".md")
        }
    )


def diferencas(ler: Leitor, arquivos: list[str]) -> list[str]:
    """O que se vê comparando os dois textos, sem o registro."""
    existentes = set(arquivos)
    problemas = []
    for guia in guias(arquivos):
        faltam = [pasta + guia for pasta in (PORTUGUES, INGLES) if pasta + guia not in existentes]
        if faltam:
            problemas.append(f"{faltam[0]}: o guia só existe na outra língua")
            continue
        portugues, ingles = (ler(pasta + guia).decode() for pasta in (PORTUGUES, INGLES))
        achados = _diferenca("link", links(PORTUGUES, portugues), links(INGLES, ingles))
        if guia != INDICE:
            achados += _diferenca("número", numeros(portugues), numeros(ingles))
        problemas += [f"{INGLES}{guia}: {achado}" for achado in achados]
    return problemas


def resumos(ler: Leitor, arquivos: list[str]) -> dict[str, dict[str, str]]:
    existentes = set(arquivos)
    return {
        guia: {
            lingua: hashlib.sha256(ler(pasta + guia)).hexdigest()
            for lingua, pasta in (("pt", PORTUGUES), ("en", INGLES))
            if pasta + guia in existentes
        }
        for guia in guias(arquivos)
    }


def problemas(ler: Leitor, arquivos: list[str]) -> list[str]:
    achados = diferencas(ler, arquivos)
    atuais = resumos(ler, arquivos)
    registrados = json.loads(ler(REGISTRO)) if REGISTRO in arquivos else {}
    for guia, atual in atuais.items():
        registrado = registrados.get(guia, {})
        mudou = [lingua for lingua in atual if atual[lingua] != registrado.get(lingua)]
        if mudou == ["pt"]:
            achados.append(f"{PORTUGUES}{guia}: mudou só em português: leve a mudança ao inglês")
        elif mudou == ["en"]:
            achados.append(f"{INGLES}{guia}: mudou só em inglês: leve a mudança ao português")
        elif mudou:
            achados.append(f"{guia}: mudou nas duas línguas: confira os textos e rode {COMANDO}")
    achados += [f"{REGISTRO}: {guia} não existe mais" for guia in registrados if guia not in atuais]
    return achados


def main(argumentos: list[str]) -> int:
    if argumentos not in ([], ["--gravar"]):
        raise SystemExit(__doc__)
    listados = subprocess.run(
        ["git", "-C", str(RAIZ), "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.split("\0")
    arquivos = sorted({n for n in listados if n and (RAIZ / n).is_file()})

    def ler(nome: str) -> bytes:
        return (RAIZ / nome).read_bytes()

    achados = diferencas(ler, arquivos) if argumentos else problemas(ler, arquivos)
    for achado in achados:
        print(achado)
    if argumentos and not achados:
        registro = json.dumps(resumos(ler, arquivos), indent=2, sort_keys=True)
        (RAIZ / REGISTRO).write_text(registro + "\n", encoding="utf-8")
    return 1 if achados else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
