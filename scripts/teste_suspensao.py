# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários da suspensão do Mac nas verificações: a medida, o relato, o repouso segurado
(scripts/suspensao.py e scripts/lib/suspensao.sh) e a repetição do teste que a atravessou
(scripts/repetir_apos_suspensao.py). O Mac dos testes dorme quando eles somam segundos a um arquivo,
que o relógio trocado lê."""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
import time
import unittest
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import rodar_testes
from repositorio_de_teste import ComServidor, ambiente

SCRIPTS = Path(__file__).resolve().parent
RELOGIO = """import os, time
_real = time.clock_gettime
def clock_gettime(relogio):
    if relogio != time.CLOCK_MONOTONIC_RAW:
        return _real(relogio)
    with open(os.environ["SONO_DE_TESTE"]) as sono:
        return _real(relogio) + sum(map(float, sono))
time.clock_gettime = clock_gettime
"""
DORMIR = 'echo 1134 >>"$SONO_DE_TESTE"'
# O executor mede o sono ao ler cada linha, e com a máquina cheia ele lê depois. O Mac só dorme
# quando a linha marcada volta na saída dele: as anteriores já foram medidas.
DORMIR_DEPOIS_DE_LIDO = f"""dormir() {{
  local marca="lido até aqui, $$ $((++sonos))"
  echo "$marca"
  until grep -qxF "$marca" saida; do sleep 0.01; done
  {DORMIR}
}}
"""
TESTES = """import os, unittest
from pathlib import Path

def dormir():
    with open(os.environ["SONO_DE_TESTE"], "a") as sono:
        sono.write("1134\\n")

def vezes(nome):
    with open(nome, "a") as arquivo:
        arquivo.write("x")
    return Path(nome).stat().st_size

"""


class ComSono(unittest.TestCase):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name).resolve()
        self.extras = mac_que_dorme(self.pasta)
        self.anotados = self.pasta / "atravessaram"

    def rodar(self, *comando: str) -> tuple[int, str]:
        with (self.pasta / "saida").open("w", encoding="utf-8") as saida:
            r = subprocess.run(
                comando,
                cwd=self.pasta,
                env=ambiente(**self.extras, APK_RUNTIME_ATRAVESSARAM=str(self.anotados)),
                stdin=subprocess.DEVNULL,
                stdout=saida,
                stderr=subprocess.STDOUT,
                timeout=60,
                check=False,
            )
        return r.returncode, (self.pasta / "saida").read_text(encoding="utf-8")

    def atravessaram(self) -> list[str]:
        return self.anotados.read_text().splitlines() if self.anotados.exists() else []

    def vezes(self, nome: str) -> int:
        return (self.pasta / nome).stat().st_size


def mac_que_dorme(pasta: Path) -> dict[str, str]:
    relogio = pasta / "relogio"
    relogio.mkdir()
    (relogio / "sitecustomize.py").write_text(RELOGIO, encoding="utf-8")
    (pasta / "sono").touch()
    return {"PYTHONPATH": str(relogio), "SONO_DE_TESTE": str(pasta / "sono")}


class TestesDoUnittest(ComSono):
    def unittest(self, corpo: str) -> tuple[int, str]:
        (self.pasta / "teste_x.py").write_text(TESTES + corpo, encoding="utf-8")
        executor = str(SCRIPTS / "repetir_apos_suspensao.py")
        return self.rodar("/usr/bin/python3", executor, "teste_x")

    def test_o_que_atravessou_e_falhou_roda_de_novo_uma_vez(self) -> None:
        codigo, saida = self.unittest(
            "class X(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        if vezes('a') == 1:\n"
            "            dormir()\n"
            "            self.fail('o prazo venceu')\n"
            "    def test_b(self): vezes('b')\n"
        )
        self.assertEqual(codigo, 0, saida)
        self.assertEqual((self.vezes("a"), self.vezes("b")), (2, 1))
        self.assertIn("o prazo venceu", saida)
        self.assertIn("Com a repetição, rodaram 2 testes", saida)
        self.assertEqual(self.atravessaram(), ["teste_x.X.test_a"])

    def test_o_que_falha_de_novo_fica_vermelho_sem_terceira_vez(self) -> None:
        codigo, saida = self.unittest(
            "class X(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        dormir()\n"
            "        self.fail(f'vez {vezes(\"a\")}')\n"
        )
        self.assertEqual((codigo, self.vezes("a")), (1, 2), saida)
        self.assertIn("vez 1", saida)
        self.assertIn("vez 2", saida)

    def test_falha_sem_suspensao_nao_se_repete_nem_com_o_sono_em_outro_teste(self) -> None:
        for sono in ("pass", "dormir()"):
            with self.subTest(sono=sono):
                (self.pasta / "a").unlink(missing_ok=True)
                codigo, saida = self.unittest(
                    "class X(unittest.TestCase):\n"
                    f"    def test_0(self): {sono}\n"
                    "    def test_a(self): self.assertEqual(vezes('a'), 2)\n"
                    f"    def test_b(self): {sono}\n"
                )
                self.assertEqual((codigo, self.vezes("a")), (1, 1), saida)
                self.assertNotIn("Rodam de novo", saida)

    def test_falha_sem_suspensao_continua_vermelha_quando_outro_se_repete(self) -> None:
        codigo, saida = self.unittest(
            "class X(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        if vezes('a') == 1:\n"
            "            dormir()\n"
            "            self.fail()\n"
            "    def test_b(self): self.assertEqual(vezes('b'), 2)\n"
        )
        self.assertEqual((codigo, self.vezes("a"), self.vezes("b")), (1, 2, 1), saida)

    def test_subteste_e_preparacao_da_classe_se_repetem(self) -> None:
        codigo, saida = self.unittest(
            "class X(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        with self.subTest(caso=1):\n"
            "            if vezes('a') == 1:\n"
            "                dormir()\n"
            "                self.fail()\n"
            "class Y(unittest.TestCase):\n"
            "    @classmethod\n"
            "    def setUpClass(cls):\n"
            "        if vezes('y') == 1:\n"
            "            dormir()\n"
            "            raise OSError('sem conexão')\n"
            "    def test_c(self): vezes('c')\n"
        )
        self.assertEqual(codigo, 0, saida)
        self.assertEqual((self.vezes("a"), self.vezes("y"), self.vezes("c")), (2, 2, 1))
        self.assertIn("Com a repetição, rodaram 2 testes", saida)

    def test_no_executor_dos_scripts_a_unidade_passa_e_mostra_as_duas_execucoes(self) -> None:
        (self.pasta / "teste_x.py").write_text(
            TESTES + "class X(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        if vezes('a') == 1:\n"
            "            dormir()\n"
            "            self.fail('o prazo venceu')\n"
            "    def test_b(self): pass\n",
            encoding="utf-8",
        )
        unidade = rodar_testes.Unidade("teste_x", 2)
        with (
            mock.patch.object(rodar_testes, "PASTA", self.pasta),
            mock.patch.dict(os.environ, {**self.extras, "NUCLEOS_MAX": "6"}),
            redirect_stdout(StringIO()) as saida,
        ):
            rodar_testes.rodar(unidade)
            rodar_testes.mostrar(unidade)
        self.assertEqual((unidade.passou, unidade.rodados), (True, 2), unidade.saida)
        self.assertIn("ok    teste_x: 2 de 2 testes", saida.getvalue())
        self.assertIn("o prazo venceu", saida.getvalue())


class Comandos(ComSono):
    def comando(self, corpo: str) -> tuple[int, str]:
        executor = str(SCRIPTS / "repetir_apos_suspensao.py")
        primeira = "echo x >>vezes\nprimeira() { (($(wc -l <vezes) == 1)); }\n"
        corpo = f"{primeira}{DORMIR_DEPOIS_DE_LIDO}{corpo}"
        return self.rodar("/usr/bin/python3", executor, "--comando", "/bin/bash", "-c", corpo)

    def execucoes(self) -> int:
        return len((self.pasta / "vezes").read_text().splitlines())

    def test_falha_que_atravessou_repete_o_comando(self) -> None:
        for comecou, falhou in (
            ("     Running unittests src/lib.rs (deps/host-1)", "test cofre::abre ... FAILED"),
            ("     Running tests/x.rs (deps/x-1)", "error: test failed, to rerun pass `-p host`"),
            ("      Start  7: binder", "1/9 Test  #7: binder ......***Failed    0.03 sec"),
            ("> Task :test", "CofreTest > abre() FAILED"),
        ):
            with self.subTest(falhou=falhou):
                (self.pasta / "vezes").unlink(missing_ok=True)
                codigo, saida = self.comando(
                    f"echo '{comecou}'\nprimeira || exit 0\ndormir\necho '{falhou}'\nexit 101"
                )
                self.assertEqual((codigo, self.execucoes()), (0, 2), saida)
                self.assertIn(falhou, saida)
        self.assertEqual(self.atravessaram()[0], "Running unittests src/lib.rs (deps/host-1)")

    def test_nao_repete_falha_sem_suspensao_nem_erro_de_compilacao(self) -> None:
        falha = "echo 'test a ... FAILED'"
        comeco = "echo '     Running unittests src/lib.rs'"
        for nome, corpo in (
            ("sem sono", f"{comeco}\n{falha}"),
            ("sono antes do executável", f"dormir\n{comeco}\n{falha}"),
            ("sono depois da falha", f"{comeco}\n{falha}\ndormir"),
            ("uma de cada", f"{comeco}\n{falha}\ndormir\n{falha}"),
            ("compilação", "dormir\necho 'error[E0308]: mismatched types'"),
        ):
            with self.subTest(nome):
                (self.pasta / "vezes").unlink(missing_ok=True)
                codigo, saida = self.comando(f"{corpo}\nexit 101")
                self.assertEqual((codigo, self.execucoes()), (101, 1), saida)


class NaIntegracao(ComServidor):
    def test_relata_o_sono_so_se_a_verificacao_falhou_e_o_mac_dormiu(self) -> None:
        extras = mac_que_dorme(self.base)
        self.escrever(self.frente, "defeito", "")
        self.commit(self.frente, "com defeito")
        saida = self.rodar("scripts/integrar", **extras).stdout
        self.assertIn("vermelha", saida)
        self.assertNotIn("dormiu", saida)
        self.escrever(self.frente, "saida/durante.sh", DORMIR)
        saida = self.rodar("scripts/integrar", **extras).stdout
        self.assertRegex(saida, r"(?s)dormiu durante a execução, por 18 min 54 s.*vermelha")

    def test_segura_o_repouso_so_enquanto_roda_e_relata_os_testes(self) -> None:
        extras = mac_que_dorme(self.base)
        corpo = f"""
source scripts/lib/ambiente.sh
source scripts/lib/suspensao.sh
vigiar_suspensao
relatar_suspensao nenhum
segurado="pid $!(caffeinate).*PreventUserIdleSystemSleep"
until pmset -g assertions | grep -q "$segurado"; do sleep 0.05; done
echo "vigia $!"
{DORMIR}
relatar_suspensao nenhum
echo teste_x.X.test_a >saida.txt
relatar_suspensao saida.txt
"""
        r = self.rodar("/bin/bash", "-c", corpo, **extras)
        vigia, _, relato = r.stdout.partition("\n")
        self.assertRegex(vigia, r"^vigia \d+$", r.stdout)
        dormiu = "O Mac dormiu durante a execução, por 18 min 54 s ao todo.\n"
        self.assertEqual(
            relato,
            f"{dormiu}Nenhum teste estava rodando.\n{dormiu}Estavam rodando:\n  teste_x.X.test_a\n",
        )
        limite = time.monotonic() + 30
        with self.assertRaises(ProcessLookupError):
            while time.monotonic() < limite:
                os.kill(int(vigia.split()[1]), 0)
                time.sleep(0.02)


if __name__ == "__main__":
    unittest.main()
