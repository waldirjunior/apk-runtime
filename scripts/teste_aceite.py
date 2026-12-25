# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários do que o aceite da Primeira entrega usa para medir e conferir
(tests/degrau-6-primeira-entrega/acompanhar_uso.py e aceite.py), sem app nenhum."""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

TESTES = Path(__file__).resolve().parent.parent / "tests"
sys.path.insert(0, str(TESTES / "degrau-6-primeira-entrega"))

import aceite  # noqa: E402
import acompanhar_uso as uso  # noqa: E402


def lido(pegada_mb: float, instrucoes: float, cpu: float = 0.0) -> dict[str, float]:
    return {"pegada": pegada_mb * uso.MB, "instrucoes": instrucoes, "cpu": cpu}


class AcompanharOUso(unittest.TestCase):
    def acompanhar(self, *leituras: dict[int, dict[str, float]]) -> uso.Acompanhamento:
        """Uma leitura por segundo, a primeira no começo."""
        with (
            mock.patch.object(uso.Acompanhamento, "ler", side_effect=leituras),
            mock.patch.object(uso, "papel", side_effect=lambda pid: f"processo-{pid}"),
            mock.patch.object(uso.time, "monotonic", side_effect=range(len(leituras))),
        ):
            medida = uso.Acompanhamento(list)
            self.abertos = [medida.amostrar() for _ in leituras[1:]]
        return medida

    def test_soma_o_auxiliar_que_nasce_e_o_que_acaba_no_meio(self) -> None:
        medida = self.acompanhar(
            {1: lido(100, 5e6)},
            {1: lido(150, 7e6), 2: lido(300, 1e6)},
            {1: lido(120, 10e6)},
        )
        self.assertEqual(self.abertos, [True, True])
        self.assertEqual(medida.memorias, [450, 120])
        self.assertEqual(medida.instrucoes, 6e6)
        self.assertEqual(medida.descrever_o_pico(), "processo-2 300 MB, processo-1 150 MB")
        self.assertIn("2 s, memória de 120 a 450 MB", medida.resumo())
        self.assertIn(" 3 milhões de instruções por segundo", medida.resumo())

    def test_o_app_que_fechou_nao_entra_na_conta(self) -> None:
        medida = self.acompanhar({1: lido(100, 1e6)}, {1: lido(200, 3e6)}, {})
        self.assertEqual(self.abertos, [True, False])
        self.assertEqual((medida.memoria, medida.ultima), (200, 1))

    def test_escolhe_o_app_aberto_e_pede_qual_quando_ha_mais(self) -> None:
        um = "11 /x/Orca Outro.app/Contents/MacOS/lancador\n"
        outro = "22 /y/system/bin/processo-do-app --uid 1\n"
        alheio = "33 /bin/bash -c /outro/lancador-de-algo\n"
        for saida, pid, escolhido in (
            (um + alheio, None, 11),
            (um + outro, 22, 22),
            (um + outro, None, None),
            (alheio, None, None),
            (um, 33, None),
        ):
            pronto = subprocess.CompletedProcess([], 0, saida, "")
            with (
                self.subTest(saida=saida, pid=pid),
                mock.patch.object(uso.subprocess, "run", return_value=pronto),
            ):
                if escolhido:
                    self.assertEqual(uso.escolher(pid), escolhido)
                else:
                    with self.assertRaises(SystemExit):
                        uso.escolher(pid)

    def test_le_os_contadores_deste_processo(self) -> None:
        medida = uso.Acompanhamento(lambda: [os.getpid()])
        self.assertTrue(medida.amostrar())
        self.assertGreater(medida.memoria, 0)
        self.assertGreater(medida.instrucoes, 0)
        self.assertIn("ython", medida.descrever_o_pico())


class SobrasNaBiblioteca(unittest.TestCase):
    def test_acha_pelo_identificador_em_qualquer_pasta(self) -> None:
        with tempfile.TemporaryDirectory() as casa:
            biblioteca = Path(casa) / "Library"
            sobras = {
                biblioteca / "Preferences" / f"{aceite.IDENTIFICADOR}.plist",
                biblioteca / "Saved Application State" / f"{aceite.IDENTIFICADOR}.savedState",
            }
            for sobra in (*sobras, biblioteca / "Preferences" / "outro.plist"):
                sobra.parent.mkdir(parents=True, exist_ok=True)
                sobra.touch()
            fechada = biblioteca / "Fechada"
            fechada.mkdir(mode=0)
            with mock.patch.object(aceite.Path, "home", return_value=Path(casa)):
                self.assertEqual(aceite.do_app_na_biblioteca(), sobras)
            fechada.chmod(0o700)


if __name__ == "__main__":
    unittest.main()
