# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste das fontes de reserva do macOS no Degrau 1.

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDasFontes.kt sobre o hello-kotlin.apk,
com o hospedeiro sem janela. O Runtime traz só a Roboto; as outras escritas, os símbolos e o emoji
vêm das fontes do sistema, enumeradas pela camada de hospedeiro e lidas do lugar delas.
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste

ESPERADO = [
    "ok 10 escritas com fonte do sistema, sem glifo ausente e com tinta",
    "ok o texto latino continua na Roboto",
    r"ok o mesmo ideograma, com a fonte de cada idioma: \S+ e \S+",
    r"ok emoji colorido, de /system/fonts/reserva/AppleColorEmoji.ttc; a sequência de três "
    r"caracteres com 1 glifo\(s\)",
    "ok japonês e emoji no campo do app, no quadro da janela",
    r"medida: montar o mapa com \d+ famílias: [\d.]+ ms",
]


class Fontes(unittest.TestCase):
    def test_reserva_do_sistema(self) -> None:
        app_em_teste.rodar(self, app_em_teste.SEM_JANELA, "TestesDasFontes", [], ESPERADO)


if __name__ == "__main__":
    unittest.main()
