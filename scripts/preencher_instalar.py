# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Escreve o instalar.sh de um DMG (compilacao/dmg/instalar.sh), que baixa e instala esse e nenhum
outro.

    preencher_instalar.py DMG APP

APP é o APK Runtime.app que está no DMG. scripts/gerar-dmg usa isto para fazer o script, e
scripts/conferir_versao.py para saber se o que vai ser publicado é ele, letra por letra."""

from __future__ import annotations

import plistlib
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import juntar_fontes

MOLDE = Path(__file__).resolve().parent.parent / "compilacao/dmg/instalar.sh"


def preencher(dmg: Path, app: Path) -> str:
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    arquivos = [item.lstat() for item in app.rglob("*") if item.is_file() and not item.is_symlink()]
    valores = {
        "VERSAO": info["CFBundleShortVersionString"],
        "SHA256": juntar_fontes.sha256_de(dmg),
        "TAMANHO_DO_DMG": str(dmg.stat().st_size),
        "TAMANHO_DO_APP": str(sum(arquivo.st_size for arquivo in arquivos)),
        "MACOS_MINIMO": info["LSMinimumSystemVersion"],
    }
    molde = MOLDE.read_text(encoding="utf-8")
    # Uma marca sem valor é um erro do molde, e para aqui.
    return re.sub(r"@([A-Z0-9_]+)@", lambda marca: valores[marca[1]], molde)


if __name__ == "__main__":
    sys.stdout.write(preencher(*map(Path, sys.argv[1:])))
