# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do idioma e do formato de hora do app pelos do sistema hospedeiro (Degrau 5).

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDoIdioma.kt sobre o
hello-kotlin.apk, sem janela e com a janela nativa de teste do macOS, aberto em inglês e em
português. Os do Mac não contam: são sintéticos e só do processo do teste. Quem lê os do Mac, o
preferencias-do-mac do pacote, roda aqui sobre uma pasta de preferências falsa, com as mudanças que
os Ajustes do Sistema fariam."""

from __future__ import annotations

import plistlib
import re
import select
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste
from teste_janela import RAIZ

CRIADA = re.compile(r"HelloKotlin.*: Activity\.onCreate")
PROGRAMA = RAIZ / "saida/pacote/system/bin/preferencias-do-mac"
PRAZO_S = 10
MUDANCAS = [
    r"ok de-DE-u-fw-sun,pt-BR \| 1\.234,5 \| domingo \| 13:05 \| LOCALE_CHANGED \| 0",
    r"ok de-DE-u-fw-sun,pt-BR \| 1\.234,5 \| domingo \| 1:05 PM \| TIME_SET 0 \| 1",
    r"ok en-US-u-fw-mon \| 1,234\.5 \| segunda \| 13:05 \| LOCALE_CHANGED, TIME_SET 1 \| 1",
    r"ok en-US-u-fw-mon \| 1,234\.5 \| segunda \| 1:05 PM \| TIME_SET 2 \| 1",
]


class Idioma(unittest.TestCase):
    def rodar(self, modo: str) -> None:
        for argumentos, inicial in (
            ([], r"ok en-US \| 1,234\.5 \| domingo \| 1:05 PM"),
            (["PORTUGUES"], r"ok pt-BR,en-US \| 1\.234,5 \| domingo \| 13:05"),
        ):
            with self.subTest(argumentos=argumentos):
                log = app_em_teste.rodar(
                    self, modo, "TestesDoIdioma", argumentos, [inicial, *MUDANCAS]
                )
                self.assertEqual(len(CRIADA.findall(log)), 3, log[-3000:])

    def test_sem_janela(self) -> None:
        self.rodar(app_em_teste.SEM_JANELA)

    def test_janela_nativa(self) -> None:
        self.rodar(app_em_teste.JANELA_NATIVA)

    def test_as_preferencias_do_mac(self) -> None:
        with tempfile.TemporaryDirectory() as nome:
            pasta = Path(nome) / "Preferences"
            pasta.mkdir()

            def gravar(preferencias: dict[str, object]) -> None:
                # Como o macOS: um arquivo novo no lugar do outro.
                novo = Path(nome) / "novo"
                novo.write_bytes(plistlib.dumps(preferencias, fmt=plistlib.FMT_BINARY))
                novo.rename(pasta / ".GlobalPreferences.plist")

            with subprocess.Popen(
                [PROGRAMA, pasta], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
            ) as processo:
                self.addCleanup(processo.kill)
                assert processo.stdin and processo.stdout

                def linha() -> str:
                    pronta, _, _ = select.select([processo.stdout], [], [], PRAZO_S)
                    self.assertTrue(pronta, "nenhuma linha")
                    return processo.stdout.readline()

                self.assertEqual(linha(), "\t0\n")
                gravar({"AppleLanguages": ["en", "pt-BR"], "AppleLocale": "en_BR"})
                self.assertEqual(linha(), "en-BR,pt-BR\t0\n")
                # O que não é idioma nem hora não vira linha.
                gravar({"AppleLanguages": ["en", "pt-BR"], "AppleLocale": "en_BR", "Outra": "x"})
                gravar(
                    {
                        "AppleLanguages": ["pt-BR"],
                        "AppleICUForce12HourTime": True,
                        "AppleFirstWeekday": {"gregorian": 2},
                    }
                )
                self.assertEqual(linha(), "pt-BR-u-fw-mon\t12\n")
                gravar(
                    {"AppleLanguages": ["zh-Hans-CN", "es-419"], "AppleICUForce24HourTime": True}
                )
                self.assertEqual(linha(), "zh-Hans-CN,es-419\t24\n")
                processo.stdin.close()
                self.assertEqual(processo.wait(PRAZO_S), 0)


if __name__ == "__main__":
    unittest.main()
