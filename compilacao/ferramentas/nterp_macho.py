# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Gera a montagem do nterp do ART, o interpretador em montagem, no formato do Mach-O.

O gen_mterp.py do AOSP junta os tratadores de cada instrução do DEX num arquivo .S escrito para ELF.
Lá cada tratador é um símbolo próprio, e uns saltam para os outros com `b.ne`, `cbz` e `adr`. No
Mach-O, um símbolo que não começa com `L` abre um bloco novo, que o ligador pode mover, e esses
saltos curtos não têm relocação de um bloco para outro. Aqui o nterp inteiro vira um bloco só:

- todo rótulo definido no arquivo ganha `L` na frente, e quem o cita também;
- as macros que abrem e fecham símbolo (OAT_ENTRY, NAME_START, ENTRY) só alinham e põem o rótulo;
- os nomes que o arquivo exporta e o C++ do ART usa voltam no fim como apelidos do rótulo.

As instruções e as diretivas de `.cfi` ficam como estão. A conversão falha se o arquivo do AOSP não
tiver a forma esperada.

Uso: nterp_macho.py GERADOR SAIDA FONTE... (gen_mterp.py, o .S a gravar e os modelos .S do nterp)
"""

from __future__ import annotations

import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import montagem_macho

SIMBOLO_DO_BLOCO = "nterp_macho"
# As macros do nterp que abrem e fecham símbolo, com o corpo no Mach-O.
MACROS = {
    "OAT_ENTRY name": "    .balign 16\n\\name:\n",
    "SIZE name": "",
    "NAME_START name": "    .balign 16\n\\name:\n",
    "NAME_END name": "",
}
# ENTRY e END são das macros comuns da montagem do ART e abrem símbolo: aqui valem estas.
ENTRADA_LOCAL = """.macro LOCAL_ENTRY name
    .balign 16
\\name:
    .cfi_startproc
.endm
.macro LOCAL_END name
    .cfi_endproc
.endm
"""
ABRE_SIMBOLO = r"(?:OAT_ENTRY|NAME_START|LOCAL_ENTRY|NTERP_TRAMPOLINE)"
SO_DO_ELF = re.compile(r"^[ \t]*\.(?:type|size|hidden|global)[ \t][^\n]*\n", re.M)


class ErroDeConversao(Exception):
    pass


def _unico(quantos: int, oque: str) -> None:
    if quantos != 1:
        raise ErroDeConversao(f"{oque}: esperava um, achei {quantos}")


def para_macho(texto: str) -> str:
    for assinatura, corpo in MACROS.items():
        padrao = re.compile(rf"^\.macro {re.escape(assinatura)}\n.*?^\.endm\n", re.M | re.S)
        novo = f".macro {assinatura}\n{corpo}.endm\n"
        texto, quantas = padrao.subn(lambda _, novo=novo: novo, texto)
        _unico(quantas, f"macro {assinatura}")
    texto = re.sub(r"^ENTRY ", "LOCAL_ENTRY ", texto, flags=re.M)
    texto = re.sub(r"^END ", "LOCAL_END ", texto, flags=re.M)

    exportados = re.findall(r"^[ \t]*\.global[ \t]+(\w+)$", texto, re.M)
    exportados += re.findall(r"^OAT_ENTRY (\w+)$", texto, re.M)
    if not exportados:
        raise ErroDeConversao("nenhum nome exportado")
    texto = SO_DO_ELF.sub("", texto)

    definidos = set(re.findall(r"^([A-Za-z_]\w*):", texto, re.M))
    definidos |= set(re.findall(r"^([A-Za-z_]\w*) = ", texto, re.M))
    definidos |= set(re.findall(rf"^[ \t]*{ABRE_SIMBOLO} (\w+)", texto, re.M))
    if faltam := set(exportados) - definidos:
        raise ErroDeConversao(f"exportados sem definição: {sorted(faltam)}")
    nomes = "|".join(sorted(map(re.escape, definidos), key=len, reverse=True))
    texto = montagem_macho.para_macho(texto)
    texto = re.sub(rf"(?<![\w.\\$])(?:{nomes})\b", lambda m: f"L{m[0]}", texto)

    rotulos = re.findall(rf"^[ \t]*(?:{ABRE_SIMBOLO} (\w+)|(\w+):)", texto, re.M)
    soltos = [n for n in map("".join, rotulos) if not n.isdigit() and not n.startswith("L")]
    if soltos:
        raise ErroDeConversao(f"rótulos que abririam outro bloco: {soltos[:5]}")

    primeiro = re.search(r"^OAT_ENTRY ", texto, re.M)
    if primeiro is None:
        raise ErroDeConversao("nenhum OAT_ENTRY")
    abertura = f"{ENTRADA_LOCAL}\n    .text\n    .balign 16\n{SIMBOLO_DO_BLOCO}:\n"
    apelidos = "".join(
        f"    .private_extern {nome}\n    .globl {nome}\n    .set {nome}, L{nome}\n"
        for nome in exportados
    )
    inicio = primeiro.start()
    return f"{texto[:inicio]}{abertura}{texto[inicio:]}\n{apelidos}"


def gerar(gerador: Path, fontes: list[Path]) -> str:
    with tempfile.TemporaryDirectory() as pasta:
        bruto = Path(pasta) / "nterp.S"
        subprocess.run(
            [sys.executable, "-I", str(gerador), str(bruto), *map(str, sorted(fontes))], check=True
        )
        return para_macho(bruto.read_text())


def main(argumentos: list[str]) -> int:
    if len(argumentos) < 3:
        print(__doc__.strip().splitlines()[-1], file=sys.stderr)
        return 2
    gerador, saida, *fontes = (Path(a) for a in argumentos)
    try:
        texto = gerar(gerador, fontes)
    except ErroDeConversao as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 1
    if not saida.is_file() or saida.read_text() != texto:
        saida.parent.mkdir(parents=True, exist_ok=True)
        saida.write_text(texto)
    else:
        saida.touch()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
