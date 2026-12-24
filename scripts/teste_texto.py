# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D1.7 do Degrau 1: o teclado chega ao app como teclas e texto, com acentos.

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDoTexto.kt sobre o hello-kotlin.apk,
sem janela e com a janela nativa de teste do macOS. As teclas são feitas pelo próprio processo e
entregues à janela dele, sem permissão de privacidade e sem tomar o foco: com a janela nativa,
passam pelo sistema de entrada de texto do macOS, inclusive uma tecla morta do layout em uso seguida
da letra. Confere o texto com acentos no campo, as teclas que não são texto, os atalhos com Ctrl, o
texto também no marcador do próprio app, a letra como tecla quando nenhum editor tem o foco, e o
campo focado e parado, com só o cursor piscando, em até dois quadros por segundo e com a CPU do
processo medida."""

from __future__ import annotations

import ctypes
import re
import sys
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste
from teste_janela import segundos_de_cpu

SEGUNDOS_DO_CURSOR = 10
# A CPU do processo com o cursor piscando: dois quadros por segundo de uma área pequena, com a
# medida, o layout e o desenho do campo no interpretador.
CPU_DO_CURSOR_MAXIMA = 0.05
TEXTO = "ação é útil"
# O que o próprio app diz que o campo tem, a cada letra.
MARCADOR = re.compile(r"I HelloKotlin: campo: (.*)$", re.M)
SHIFT = 1
ALT = 4


def tecla_morta() -> tuple[int, int, str] | None:
    """Uma tecla morta do layout em uso: o código virtual, as modificadoras (HOST_MODIFICADORA_*) e
    o texto que ela dá com a tecla de código 0 (o A do teclado americano); nula se não há
    nenhuma."""
    carbon = ctypes.CDLL("/System/Library/Frameworks/Carbon.framework/Carbon")
    fundacao = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
    carbon.TISCopyCurrentKeyboardLayoutInputSource.restype = ctypes.c_void_p
    carbon.TISGetInputSourceProperty.restype = ctypes.c_void_p
    carbon.TISGetInputSourceProperty.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
    fundacao.CFDataGetBytePtr.restype = ctypes.c_void_p
    fundacao.CFDataGetBytePtr.argtypes = [ctypes.c_void_p]
    propriedade = ctypes.c_void_p.in_dll(carbon, "kTISPropertyUnicodeKeyLayoutData")
    dados = carbon.TISGetInputSourceProperty(
        carbon.TISCopyCurrentKeyboardLayoutInputSource(), propriedade
    )
    if not dados:
        return None
    layout = fundacao.CFDataGetBytePtr(dados)
    teclado = carbon.LMGetKbdType()

    def traduzir(codigo: int, modificadoras: int, morta: ctypes.c_uint32) -> str:
        texto = (ctypes.c_uint16 * 8)()
        tamanho = ctypes.c_ulong()
        carbon.UCKeyTranslate(
            ctypes.c_void_p(layout),
            ctypes.c_uint16(codigo),
            ctypes.c_uint16(0),
            ctypes.c_uint32(modificadoras),
            ctypes.c_uint32(teclado),
            ctypes.c_uint32(0),
            ctypes.byref(morta),
            ctypes.c_ulong(8),
            ctypes.byref(tamanho),
            texto,
        )
        return bytes(texto)[: 2 * tamanho.value].decode("utf-16-le")

    # As modificadoras do Carbon são os bits altos de shiftKey (0x200) e optionKey (0x800).
    for modificadoras, do_carbon in ((0, 0), (ALT, 0x08), (SHIFT, 0x02)):
        for codigo in range(0x33):
            morta = ctypes.c_uint32()
            traduzir(codigo, do_carbon, morta)
            if morta.value:
                composto = traduzir(0, 0, morta)
                if len(composto) == 1 and not composto.isascii():
                    return codigo, modificadoras, composto
    return None


class Texto(unittest.TestCase):
    def rodar(self, modo: str, morta: tuple[int, int, str] | None) -> None:
        esperado = [
            "ok clique no campo: o campo com o foco",
            'ok texto no campo: "ação é útil", sem nenhuma tecla junto',
            "ok Backspace e setas: teclas para o app, com o cursor e o texto no lugar",
            r"ok Ctrl\+A, Ctrl\+C e Ctrl\+V: o texto do campo copiado e colado",
            "ok Esc e Enter: teclas para o app",
            "ok Shift e setas: selecionam, e o texto digitado toma o lugar da seleção",
            "ok o mesmo atalho duas vezes: a letra é solta mesmo sem o aviso da soltura",
            "ok texto pronto, como o do painel de emoji: 👍🏽 no campo",
            "ok texto digitado logo depois de o app limpar o campo: nada se perde, em 5 vezes",
            *(
                [
                    f"ok tecla morta e letra: {morta[2]}",
                    "ok tecla morta e Enter, Tab, seta ou Backspace: o acento no campo, e depois a "
                    "tecla",
                ]
                if morta
                else []
            ),
            "cursor: início",
            "cursor: fim",
            "ok campo focado e parado: só o cursor muda, em até dois quadros por segundo",
            rf"medida: cursor piscando: \d+ quadros em {SEGUNDOS_DO_CURSOR} s, área de \d+x\d+ "
            "pixels",
            "ok sem editor com o foco: a letra chega como KeyEvent, com o caractere",
        ]
        cpu: dict[str, tuple[float, float]] = {}

        def medir(linha: str, grupo: int) -> None:
            if linha.startswith("cursor: "):
                cpu[linha] = (time.monotonic(), segundos_de_cpu(grupo))

        argumentos = [str(SEGUNDOS_DO_CURSOR), *(map(str, morta) if morta else ())]
        log = app_em_teste.rodar(
            self, modo, "TestesDoTexto", argumentos, esperado, a_cada_linha=medir
        )
        no_app = MARCADOR.findall(log)[: len(TEXTO)]
        self.assertEqual(no_app, [TEXTO[:n] for n in range(1, len(TEXTO) + 1)])
        (t0, c0), (t1, c1) = cpu["cursor: início"], cpu["cursor: fim"]
        fracao = (c1 - c0) / (t1 - t0)
        print(f"medida: CPU com o cursor piscando: {fracao:.2%}", file=sys.stderr)
        self.assertLessEqual(fracao, CPU_DO_CURSOR_MAXIMA)

    def test_sem_janela(self) -> None:
        self.rodar(app_em_teste.SEM_JANELA, None)

    def test_janela_nativa(self) -> None:
        self.rodar(app_em_teste.JANELA_NATIVA, tecla_morta())


if __name__ == "__main__":
    unittest.main()
