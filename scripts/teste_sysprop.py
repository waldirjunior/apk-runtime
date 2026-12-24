# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes do gerador da API C++ dos arquivos .sysprop (compilacao/ferramentas/sysprop.py)."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import sysprop

EXEMPLO = """\
# comentário
owner: Platform
module: "android.exemplo"
prop {
    api_name: "usa.vulkan"
    type: Boolean
    prop_name: "ro.exemplo.usa_vulkan"
    scope: Public
    access: Readonly
}
prop {
    api_name: "nome"
    type: String
    prop_name: "persist.exemplo.nome"
    legacy_prop_name: "exemplo.nome"
    scope: Internal
    access: ReadWrite
}
"""


class Leitura(unittest.TestCase):
    def test_modulo_e_propriedades(self) -> None:
        modulo, propriedades = sysprop.ler(EXEMPLO)
        self.assertEqual(modulo, "android.exemplo")
        self.assertEqual(
            propriedades,
            [
                sysprop.Propriedade(
                    "usa_vulkan", "Boolean", "ro.exemplo.usa_vulkan", "Readonly", None
                ),
                sysprop.Propriedade(
                    "nome", "String", "persist.exemplo.nome", "ReadWrite", "exemplo.nome"
                ),
            ],
        )

    def test_tipo_nao_suportado(self) -> None:
        texto = 'module: "m"\nprop { api_name: "x" type: EnumList prop_name: "a.b" }'
        with self.assertRaisesRegex(sysprop.ErroDeSysprop, "x: tipo EnumList não suportado"):
            sysprop.ler(texto)

    def test_sem_modulo(self) -> None:
        with self.assertRaisesRegex(sysprop.ErroDeSysprop, "sem module"):
            sysprop.ler('owner: Platform\nprop { api_name: "x" type: Integer }')


class Geracao(unittest.TestCase):
    def test_cabecalho(self) -> None:
        modulo, propriedades = sysprop.ler(EXEMPLO)
        self.assertEqual(
            sysprop.cabecalho(modulo, propriedades),
            """\
// Gerado por compilacao/ferramentas/sysprop.py.
#pragma once

#include <cstdint>
#include <optional>
#include <string>

namespace android::exemplo {

std::optional<bool> usa_vulkan();
std::optional<std::string> nome();
bool nome(const std::optional<std::string>& value);

}  // namespace android::exemplo
""",
        )

    def test_fonte_le_grava_e_cai_na_legada(self) -> None:
        modulo, propriedades = sysprop.ler(EXEMPLO)
        fonte = sysprop.fonte(modulo, propriedades, "exemplo.sysprop.h")
        self.assertIn('#include "exemplo.sysprop.h"', fonte)
        self.assertIn(
            'if (valor.empty()) valor = android::base::GetProperty("exemplo.nome", "");', fonte
        )
        self.assertIn(
            'return android::base::SetProperty("persist.exemplo.nome", value ? *value : "");', fonte
        )
        self.assertIn("template <> std::optional<bool> Interpretar", fonte)
        self.assertNotIn("std::optional<std::int32_t> Interpretar", fonte)


if __name__ == "__main__":
    unittest.main()
