# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários dos geradores que o Input.cpp do libinput pede (Degrau 1, D1.6):
compilacao/ferramentas/constantes_aidl.py e compilacao/ferramentas/rotulos_de_entrada.py."""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import constantes_aidl as ca
import rotulos_de_entrada as rotulos

RAIZ = Path(__file__).resolve().parent.parent

INTERFACE = """\
/* aviso */
package android.os;

/** Constantes. */
interface IInputConstants
{
    // comentário com = e ;
    const int INVALID_INPUT_DEVICE_ID = -2;
    const int INPUT_EVENT_FLAG_TAINTED = 0x80000000;
}
"""
ENUMERACAO = """\
package android.os;

import android.os.IInputConstants;

@Backing(type="int")
enum MotionEventFlag {
    WINDOW_IS_OBSCURED = 0x1,
    TAINTED =
        IInputConstants.INPUT_EVENT_FLAG_TAINTED,
}
"""


class ConstantesDoAidl(unittest.TestCase):
    def setUp(self) -> None:
        temporaria = tempfile.TemporaryDirectory()
        self.addCleanup(temporaria.cleanup)
        self.pasta = Path(temporaria.name)

    def ler(self, nome: str, texto: str) -> ca.Constantes:
        (self.pasta / nome).write_text(texto, encoding="utf-8")
        return ca.ler(self.pasta / nome)

    def test_interface_vira_classe_de_constantes_com_sinal(self) -> None:
        lida = self.ler("IInputConstants.aidl", INTERFACE)
        self.assertEqual(
            lida.valores, {"INVALID_INPUT_DEVICE_ID": -2, "INPUT_EVENT_FLAG_TAINTED": -(2**31)}
        )
        texto = ca.cabecalho(lida, "IInputConstants.aidl")
        self.assertIn("namespace android::os {", texto)
        self.assertIn("  static constexpr int32_t INVALID_INPUT_DEVICE_ID = -2;", texto)
        self.assertIn("INPUT_EVENT_FLAG_TAINTED = -2147483647 - 1;", texto)

    def test_enumeracao_cita_a_constante_da_interface(self) -> None:
        self.ler("IInputConstants.aidl", INTERFACE)
        lida = self.ler("MotionEventFlag.aidl", ENUMERACAO)
        self.assertEqual(lida.valores, {"WINDOW_IS_OBSCURED": 1, "TAINTED": -(2**31)})
        texto = ca.cabecalho(lida, "MotionEventFlag.aidl")
        self.assertIn("enum class MotionEventFlag : int32_t {", texto)

    def test_o_que_nao_e_constante_falha_com_o_trecho(self) -> None:
        self.ler("IInputConstants.aidl", INTERFACE)
        com_base = '@Backing(type="int") enum E'
        for texto, trecho in (
            ("package a; interface I { void metodo(int x); }", "void metodo"),
            (f"package a; {com_base} {{ A = 1 << 2, }}", "A = 1 << 2"),
            ("package a; enum E { A = 1, }", "sem @Backing"),
            ("package a; parcelable P { int x; }", "não é interface"),
            (f"package a; {com_base} {{ A = IInputConstants.NADA }}", "NADA"),
            (f"package a; {com_base} {{ A = 0x100000000 }}", "32 bits"),
        ):
            with self.subTest(texto=texto), self.assertRaisesRegex(ca.ErroDeAidl, trecho):
                self.ler("X.aidl", texto)


class RotulosDaEntrada(unittest.TestCase):
    def test_nomes_na_posicao_do_valor(self) -> None:
        texto = "/** AKEYCODE_B = 9 */\n    AKEYCODE_A = 0,\n    AKEYCODE_C        = 2,\n"
        self.assertEqual(rotulos.ler_constantes(texto, "AKEYCODE_"), ["A", "", "C"])

    def test_valor_repetido_e_prefixo_ausente_falham(self) -> None:
        with self.assertRaisesRegex(rotulos.ErroDeRotulos, "valem 1"):
            rotulos.ler_constantes("AKEYCODE_A = 1,\nAKEYCODE_B = 1,\n", "AKEYCODE_")
        with self.assertRaisesRegex(rotulos.ErroDeRotulos, "nenhuma constante"):
            rotulos.ler_constantes("AKEYCODE_A = 1,\n", "AMOTION_EVENT_AXIS_")

    def test_tecla_vaga_sem_rotulo_e_eixo_vago_reservado(self) -> None:
        texto = rotulos.fonte(["A", "", "C"], ["X", "", "Z"])
        self.assertIn('kTeclas[] = {\n    "A",\n    nullptr,\n    "C",\n};', texto)
        self.assertIn('kEixos[] = {\n    "X",\n    "RESERVED_1",\n    "Z",\n};', texto)

    def test_tabelas_do_ndk(self) -> None:
        ndk = RAIZ / "fontes" / "aosp" / "frameworks" / "native" / "include" / "android"
        texto = (ndk / "keycodes.h").read_text(encoding="utf-8")
        teclas = rotulos.ler_constantes(texto, "AKEYCODE_")
        self.assertEqual((teclas[0], teclas[29], teclas[66]), ("UNKNOWN", "A", "ENTER"))
        self.assertNotIn("", teclas)
        texto = (ndk / "input.h").read_text(encoding="utf-8")
        eixos = rotulos.ler_constantes(texto, "AMOTION_EVENT_AXIS_")
        self.assertEqual((eixos[0], eixos[1], eixos[9]), ("X", "Y", "VSCROLL"))
        self.assertEqual([i for i, nome in enumerate(eixos) if not nome], [29, 30, 31])


if __name__ == "__main__":
    unittest.main()
