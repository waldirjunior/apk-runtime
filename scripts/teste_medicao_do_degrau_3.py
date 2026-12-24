# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários da medição do Degrau 3 (tests/degrau-3-react-native/medir_degrau_3.py): de um
log e de uma lista de quadros sintéticos, as fases da abertura, a fluidez e os cinco campos."""

from __future__ import annotations

import sys
import unittest
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tests" / "degrau-3-react-native"))

import medir_degrau_3 as medicao

INICIO = datetime(2026, 12, 23, 10, 0, 0).timestamp()
REGISTRO = {
    "pegada_mb": 136.4,
    "cpu_parado": 1.14,
    "milhoes_de_instrucoes": 25.1,
    "abertura_s": 0.85,
    "fps_rolagem": 58.2,
    "fps_animacao": 59.9,
    "residuais": 0,
}


def log_sintetico(hora: int = 10) -> str:
    linhas = [
        f"12-23 {hora}:00:0{n // 10}.{n % 10}00 1 1 I x: {marcador}"
        for n, (_, marcador) in enumerate(medicao.FASES, start=1)
    ]
    # O React Native escreve parte do log no formato do glog, com microssegundos e em GMT.
    em_gmt = datetime(2026, 12, 23, hora, 0, 0, 700_000).astimezone(timezone.utc)
    linhas[6] = f"W{em_gmt:%m%d %H:%M:%S.%f} 1 " + medicao.FASES[6][1]
    return "\n".join(["sem hora", *linhas])


class Medicao(unittest.TestCase):
    def test_fases_do_log(self) -> None:
        # Às 22h, em GMT já é o dia seguinte em toda a América.
        for hora in (22, 10):
            inicio = datetime(2026, 12, 23, hora, 0, 0).timestamp()
            tempos = medicao.fases_do_log(log_sintetico(hora), inicio)
            self.assertEqual([round(t, 3) for t in tempos], [n / 10 for n in range(1, 10)])
        self.assertAlmostEqual(medicao.primeiro_quadro(tempos), 0.9, places=3)
        linhas = medicao.descrever_fases([tempos, [t + 1 for t in tempos], [t + 9 for t in tempos]])
        self.assertIn("1100 ms  + 1100  lançador", linhas[0])
        self.assertIn("1900 ms  +  100  Fabric", linhas[-1])

    def test_marcador_ausente_falha_com_o_nome_da_fase(self) -> None:
        sem_quadro = log_sintetico().replace("RnTemplate: primeiro quadro", "")
        with self.assertRaisesRegex(SystemExit, "primeiro quadro"):
            medicao.fases_do_log(sem_quadro, INICIO)

    def test_fluidez(self) -> None:
        instantes = [n * 1000 / 60 for n in range(600)]
        fps, maior, perdidos = medicao.fluidez(instantes, 10_000)
        self.assertEqual((round(fps), round(maior), perdidos), (60, 17, 0))
        del instantes[100:103]
        fps, maior, perdidos = medicao.fluidez(instantes, 10_000)
        self.assertEqual((round(fps, 1), round(maior), perdidos), (59.7, 67, 1))
        self.assertEqual(medicao.fluidez([], 10_000), (0, 10_000, 0))

    def test_custo_dos_quadros(self) -> None:
        self.assertEqual(
            medicao.custo([(2.0, 1.0), (4.0, 1.0), (20.0, 3.0)]),
            "3 quadros: thread de interface 4.0 ms (percentil 95: 4.0; 1 acima do período), "
            "RenderThread 1.0 ms (percentil 95: 1.0; 0 acima do período)",
        )

    def test_atrasos_dos_temporizadores(self) -> None:
        log = "I x: temporizador 1: 1004 ms\nruído\nI x: temporizador 2: 1251 ms"
        self.assertEqual(medicao.atrasos(log), [4, 251])
        self.assertEqual(medicao.atrasos("sem temporizador"), [])

    def test_os_cinco_campos(self) -> None:
        campos = medicao.campos(REGISTRO)
        self.assertEqual(
            [(nome, valor, bate) for nome, valor, _, bate in campos],
            [
                ("Memória", "136 MB", True),
                (
                    "CPU parado",
                    "25.1 milhões de instruções por segundo (1.14% de um núcleo)",
                    False,
                ),
                ("Abertura a frio, por uma cópia nova", "0.85 s", True),
                ("Fluidez", "58.2 quadros por segundo", False),
                ("Processos residuais", "0", True),
            ],
        )
        self.assertTrue(medicao.campos({**REGISTRO, "fps_rolagem": 59.6})[3][3])


if __name__ == "__main__":
    unittest.main()
