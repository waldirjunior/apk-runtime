# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários de compilacao/ferramentas/montagem_macho.py e simbolos_macho.py."""

from __future__ import annotations

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import montagem_macho as m
import nterp_macho as n
import simbolos_macho as s


class RotulosLocais(unittest.TestCase):
    def test_converte_so_rotulos_locais_do_elf(self) -> None:
        origem = "ENTRY f\n.Lvolta:\n    b.ne .Lvolta\n    adr x0, x.Ly\n    .long 0\n$.Lz\n"
        esperado = "ENTRY f\nLvolta:\n    b.ne Lvolta\n    adr x0, x.Ly\n    .long 0\n$.Lz\n"
        self.assertEqual(m.para_macho(origem), esperado)

    def test_espelho_converte_s_copia_h_e_preserva_o_que_nao_mudou(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        origem, destino = pasta / "origem", pasta / "destino"
        (origem / "arch").mkdir(parents=True)
        (origem / "arch" / "a.S").write_text('#include "b.h"\n.Lx:\n')
        (origem / "arch" / "b.h").write_text("#define B .Lnao_muda\n")
        (origem / "c.cc").write_text("int c;\n")
        escritos = m.espelhar(origem, destino)
        self.assertEqual(
            sorted(p.relative_to(destino).as_posix() for p in escritos), ["arch/a.S", "arch/b.h"]
        )
        self.assertEqual((destino / "arch" / "a.S").read_text(), '#include "b.h"\nLx:\n')
        self.assertEqual((destino / "arch" / "b.h").read_text(), "#define B .Lnao_muda\n")
        self.assertFalse((destino / "c.cc").exists())
        os.utime(destino / "arch" / "a.S", (1, 1))
        m.espelhar(origem, destino)
        self.assertEqual((destino / "arch" / "a.S").stat().st_mtime, 1)

    def test_programa_toca_o_carimbo(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        (pasta / "o").mkdir()
        (pasta / "o" / "a.S").write_text(".La:\n")
        carimbo = pasta / "c" / "carimbo"
        self.assertEqual(m.main([str(pasta / "o"), str(pasta / "d"), str(carimbo)]), 0)
        self.assertTrue(carimbo.is_file())
        with contextlib.redirect_stderr(io.StringIO()) as erro:
            self.assertEqual(m.main([]), 2)
        self.assertIn("Uso: montagem_macho.py", erro.getvalue())


MACROS_DO_NTERP = """.macro OAT_ENTRY name
    .p2align 4
    .global \\name
\\name:
.endm
.macro SIZE name
    .size \\name, .-\\name
.endm
.macro NAME_START name
    .hidden \\name
\\name:
.endm
.macro NAME_END name
    .size \\name, .-\\name
.endm
"""
NTERP = f"""{MACROS_DO_NTERP}OAT_ENTRY ExecuteNterpImpl
    b.ne op_nop
    cbz w0, .Lvolta
    b art_quick_fora
.Lvolta:
    adr x1, comeco
    SIZE ExecuteNterpImpl
    .type comeco, #object
    .hidden comeco
    .global comeco
comeco = .
    NAME_START op_nop
    ret
    NAME_END op_nop
ENTRY ajuda
    ret
END ajuda
"""


class Nterp(unittest.TestCase):
    def test_os_simbolos_viram_rotulos_de_um_bloco_so(self) -> None:
        texto = n.para_macho(NTERP)
        corpo = texto[texto.index(".text") :]
        self.assertEqual(
            corpo,
            """.text
    .balign 16
nterp_macho:
OAT_ENTRY LExecuteNterpImpl
    b.ne Lop_nop
    cbz w0, Lvolta
    b art_quick_fora
Lvolta:
    adr x1, Lcomeco
    SIZE LExecuteNterpImpl
Lcomeco = .
    NAME_START Lop_nop
    ret
    NAME_END Lop_nop
LOCAL_ENTRY Lajuda
    ret
LOCAL_END Lajuda

    .private_extern comeco
    .globl comeco
    .set comeco, Lcomeco
    .private_extern ExecuteNterpImpl
    .globl ExecuteNterpImpl
    .set ExecuteNterpImpl, LExecuteNterpImpl
""",
        )

    def test_a_montagem_que_mudou_de_forma_e_recusada(self) -> None:
        casos = {
            "macro SIZE name": NTERP.replace(".macro SIZE name", ".macro SIZE nome"),
            "exportados sem definição": NTERP + "    .global sumiu\n",
            "nenhum nome exportado": MACROS_DO_NTERP + "um:\n    ret\n",
            "nenhum OAT_ENTRY": MACROS_DO_NTERP + "    .global um\num:\n    ret\n",
            "rótulos que abririam outro bloco": NTERP + "    rotulo_recuado:\n",
        }
        for erro, texto in casos.items():
            with self.subTest(erro), self.assertRaisesRegex(n.ErroDeConversao, erro):
                n.para_macho(texto)


class Apelidos(unittest.TestCase):
    def test_definidos_ganham_sublinhado_e_externos_sem_sublinhado_apontam_para_o_c(self) -> None:
        opcoes = s.opcoes_de_apelido({"artFoo", "__memcmp16"}, {"artBar", "__ZN3art1xE"})
        self.assertEqual(
            opcoes,
            [
                "-Wl,-alias,__memcmp16,___memcmp16",
                "-Wl,-alias,artFoo,_artFoo",
                "-Wl,-alias,_artBar,artBar",
            ],
        )

    def test_programa_le_objeto_e_so_regrava_quando_muda(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        montagem = pasta / "a.S"
        montagem.write_text(".globl art_f\nart_f:\n    bl artChamada\n    ret\n")
        objeto = pasta / "a.o"
        subprocess.run(
            ["/usr/bin/clang", "-c", "-arch", "arm64", str(montagem), "-o", str(objeto)], check=True
        )
        saida = pasta / "apelidos.rsp"
        self.assertEqual(s.main([str(saida), str(objeto)]), 0)
        self.assertEqual(
            saida.read_text(),
            "-Wl,-alias,art_f,_art_f\n-Wl,-alias,_artChamada,artChamada\n",
        )
        os.utime(saida, (1, 1))
        self.assertEqual(s.main([str(saida), str(objeto)]), 0)
        self.assertEqual(saida.stat().st_mtime, 1)
        with contextlib.redirect_stderr(io.StringIO()) as erro:
            self.assertEqual(s.main([str(saida)]), 2)
        self.assertIn("Uso: simbolos_macho.py", erro.getvalue())


if __name__ == "__main__":
    unittest.main()
