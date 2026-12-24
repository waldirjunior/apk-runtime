# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes do executor do conjunto ampliado de run-tests do ART (scripts/run_tests_do_art.py): a
lista, as opções da VM e a conferência do resultado, sem rodar a VM."""

from __future__ import annotations

import re
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

import run_tests_do_art as executor
import subconjunto_art


class Conjunto(unittest.TestCase):
    def test_formato(self) -> None:
        itens = executor.ler_conjunto(
            "# comentário\nroda\t401-a\nfora\t402-b\tpede dex2oat\nfora:jit,tudo\t403-c\tdefeito\n"
        )
        self.assertEqual([i.nome for i in itens], ["401-a", "402-b", "403-c"])
        self.assertEqual(itens[0].fora, frozenset())
        self.assertEqual(itens[1].fora, frozenset(executor.MODOS))
        self.assertEqual(itens[2].fora, {"jit", "tudo"})

    def test_quem_fica_fora_tem_motivo(self) -> None:
        for linha in (
            "fora\t402-b",
            "fora\t402-b\t ",
            "fora:jite\t402-b\tx",
            "roda\t401-a\tx",
            "x\ty",
        ):
            with self.subTest(linha=linha), self.assertRaises(ValueError):
                executor.ler_conjunto(linha)

    def test_o_que_pede_heap_grande_fica_fora_do_gcstress(self) -> None:
        self.assertIn(subconjunto_art.SEM_GCSTRESS, executor.itens_do_modo("jit"))
        self.assertNotIn(subconjunto_art.SEM_GCSTRESS, executor.itens_do_modo("jit-gcstress"))

    def test_cada_teste_das_series_da_lista_esta_nela_uma_vez(self) -> None:
        nomes = [i.nome for i in executor.ler_conjunto(executor.CONJUNTO.read_text("utf-8"))]
        no_aosp = {p.name for p in subconjunto_art.TESTES_DO_ART.iterdir() if p.name[:3].isdigit()}
        series = {n for n in no_aosp if re.match(r"[4-8]\d\d-|2\d{3}-checker-", n)}
        self.assertEqual(len(nomes), len(set(nomes)))
        self.assertLessEqual(series, set(nomes))
        self.assertLessEqual(set(nomes), no_aosp)


class Execucao(unittest.TestCase):
    def setUp(self) -> None:
        temporario = tempfile.TemporaryDirectory()
        self.addCleanup(temporario.cleanup)
        self.pasta = Path(temporario.name) / "teste"
        self.pasta.mkdir()
        self.runtime = executor.Runtime(Path("/pacote"), Path("/bibliotecas"), "tudo")

    def _rodar(self, codigo: int = 0, erro: str = "", **mudancas: object) -> list[str]:
        contexto = executor.Contexto("570-osr", self.pasta, self.runtime)
        feito = mock.Mock(returncode=codigo, stdout="saida\n", stderr=erro)
        with mock.patch.object(subconjunto_art, "executar_com_prazo", return_value=feito) as rodar:
            contexto.default_run(contexto.argumentos(), **mudancas)
        return rodar.call_args.args[0]

    def test_opcoes_do_teste_valem_sobre_as_do_modo(self) -> None:
        comando = self._rodar(runtime_option=["-Xjitthreshold:1000"], profile=True)
        limiares = [o for o in comando if o.startswith("-Xjitthreshold")]
        self.assertEqual(limiares, ["-Xjitthreshold:0", "-Xjitthreshold:1000"])

    def test_modo_com_coleta_em_cada_alocacao_confere_os_cartoes(self) -> None:
        self.runtime = executor.Runtime(Path("/pacote"), Path("/bibliotecas"), "tudo-gcstress")
        comando = self._rodar()
        self.assertIn("-Xgc:gcstress,preverify", comando)
        self.assertIn("-Xjitthreshold:0", comando)

    def test_opcao_do_compilador_e_dex_secundario(self) -> None:
        comando = self._rodar(Xcompiler_option=["--debuggable"], secondary=True)
        self.assertEqual(comando[comando.index("--debuggable") - 1], "-Xcompiler-option")
        classpath = comando[comando.index("-cp") + 1]
        self.assertTrue(classpath.endswith(":/data/run-test/570-osr/570-osr-ex.jar"))

    def test_opcao_desconhecida_do_run_py_nao_passa_em_silencio(self) -> None:
        with self.assertRaises(AttributeError):
            self._rodar(opcao_nova=True)

    def test_codigo_de_saida_diferente_e_falha(self) -> None:
        with self.assertRaises(executor.FalhaDoTeste):
            self._rodar(codigo=134)
        self._rodar(codigo=1, expected_exit_code=1)

    def test_so_o_log_abaixo_de_erro_sai_da_saida_de_erro(self) -> None:
        self._rodar(
            erro="12-24 10:00:00.000  1  1 I dalvikvm: nada\n"
            "12-24 10:00:00.000  1  1 E dalvikvm: Could not create image space\nqueda\n"
        )
        self.assertEqual((self.pasta / "test-stderr.txt").read_text("utf-8"), "queda\n")

    def test_sed_do_gnu(self) -> None:
        arquivo = self.pasta / "x.txt"
        arquivo.write_text("fica\nsai\n", "utf-8")
        executor.Contexto("570-osr", self.pasta, self.runtime).run(f"sed -i '/^sai$/d' '{arquivo}'")
        self.assertEqual(arquivo.read_text("utf-8"), "fica\n")


class Zip(unittest.TestCase):
    def test_como_o_soong_zip(self) -> None:
        with tempfile.TemporaryDirectory() as nome:
            pasta = Path(nome)
            (pasta / "classes.dex").write_bytes(b"dex")
            destino = pasta / "a.jar"
            executor.zipar(["-o", destino, "-C", pasta, "-L", "0", "-f", pasta / "classes.dex"])
            with zipfile.ZipFile(destino) as pacote:
                self.assertEqual(pacote.namelist(), ["classes.dex"])
                self.assertEqual(pacote.infolist()[0].compress_type, zipfile.ZIP_STORED)
            with self.assertRaises(ValueError):
                executor.zipar(["-X", "y"])


if __name__ == "__main__":
    unittest.main()
