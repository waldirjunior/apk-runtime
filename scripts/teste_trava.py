# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários da trava comum a todas as árvores (scripts/lib/trava.sh)."""

from __future__ import annotations

import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from repositorio_de_teste import ComRepositorio


class Trava(ComRepositorio):
    def setUp(self) -> None:
        super().setUp()
        self.trava = self.principal / ".git/trabalho-pesado.trava"

    def script(self, corpo: str, **extras: str) -> subprocess.CompletedProcess[str]:
        return self.rodar(
            "/bin/bash",
            "-c",
            f"set -euo pipefail; source scripts/lib/ambiente.sh; {corpo}",
            **extras,
        )

    def test_a_trava_fica_no_diretorio_comum_do_git_e_vale_durante_o_comando(self) -> None:
        tentativa = f'lockf -s -t 0 -k "{self.trava}" true || echo ocupada'
        saida = self.script(f"limitado /bin/bash -c '{tentativa}'")
        self.assertEqual((saida.returncode, saida.stdout), (0, "ocupada\n"))
        self.assertFalse(self.ocupada(self.trava))

    def test_o_codigo_de_saida_e_o_do_comando(self) -> None:
        for funcao in ("limitado", "leve", "pesado"):
            self.assertEqual(self.script(f"{funcao} /bin/bash -c 'exit 7'").returncode, 7, funcao)

    def test_quem_espera_mostra_quem_tem_a_trava_e_segue_quando_ela_e_solta(self) -> None:
        corpo = "source scripts/lib/ambiente.sh; limitado echo rodou >saida.txt 2>&1; cat saida.txt"
        codigo, linhas = self.esperar_a_trava(self.trava, "/bin/bash", "-c", corpo)
        self.assertEqual(codigo, 0, linhas)
        self.assertRegex(
            linhas[0],
            rf"^esperando a trava trabalho-pesado: está com {self.principal} há \S+, em: "
            r"/bin/sleep 120$",
        )
        self.assertEqual(linhas[1:], ["trava trabalho-pesado obtida", "rodou"])

    def test_leve_e_quem_ja_tem_a_trava_nao_esperam(self) -> None:
        self.ocupar(self.trava)
        self.assertEqual(self.script("leve echo leve").stdout, "leve\n")
        dentro = self.script("limitado echo dentro", APK_RUNTIME_TRAVA_PESADA="1")
        self.assertEqual(dentro.stdout, "dentro\n")

    def test_a_trava_tomada_a_mao_sem_a_variavel_nao_trava_consigo_mesma(self) -> None:
        corpo = "source scripts/lib/ambiente.sh; limitado printenv APK_RUNTIME_TRAVA_PESADA"
        saida = self.rodar("/usr/bin/lockf", "-k", str(self.trava), "/bin/bash", "-c", corpo)
        self.assertEqual((saida.returncode, saida.stdout), (0, "1\n"))

    def test_o_script_que_segura_a_trava_recomeca_uma_vez_com_os_argumentos(self) -> None:
        self.escrever(
            self.frente,
            "scripts/medir",
            '#!/usr/bin/env bash\nset -euo pipefail\nsource "$(dirname "$0")/lib/ambiente.sh"\n'
            'segurar_trava_pesada "$0" "$@"\n'
            'printf "%s|" "$APK_RUNTIME_TRAVA_PESADA" "$@"\nexit 3\n',
        )
        (self.frente / "scripts/medir").chmod(0o755)
        saida = self.rodar("scripts/medir", "um dois", "três")
        self.assertEqual((saida.returncode, saida.stdout), (3, "1|um dois|três|"))


if __name__ == "__main__":
    unittest.main()
