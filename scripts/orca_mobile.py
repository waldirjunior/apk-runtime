# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""As versões do Orca Mobile oficial com que os testes rodam: a de referência do projeto e a mais
recente registrada em fontes.json."""

from __future__ import annotations

from pathlib import Path

PACOTE = "dev.orca.app"
REFERENCIA = "0.0.78"
RECENTE = "0.0.82"
VERSOES = (REFERENCIA, RECENTE)


def registrado(versao: str) -> str:
    """O caminho do APK como fontes.json o registra."""
    return f"aplicativos/orca-mobile-android-v{versao}.apk"


def apk(versao: str) -> Path:
    return Path(__file__).resolve().parent.parent / "fontes" / registrado(versao)
