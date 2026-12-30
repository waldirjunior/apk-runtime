# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários do executor paralelo dos testes de scripts/ (scripts/rodar_testes.py)."""

from __future__ import annotations

import ast
import os
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import rodar_testes as rt

ABRE_JANELA_NATIVA = re.compile(r"\bJANELA_NATIVA\b|'--janela-de-teste'")


class VagasDoExecutor(unittest.TestCase):
    def test_a_soma_dos_nucleos_nao_passa_do_limite(self) -> None:
        vagas = rt.Vagas(6)
        subconjunto = rt.Unidade("teste_subconjunto_art", 1)
        comum = rt.Unidade("teste_apk", 1)
        self.assertEqual((subconjunto.nucleos, comum.nucleos), (4, 1))
        for unidade in (subconjunto, comum, comum):
            self.assertTrue(vagas.cabe(unidade))
            vagas.tomar(unidade)
        self.assertFalse(vagas.cabe(comum))
        vagas.soltar(subconjunto)
        self.assertTrue(vagas.cabe(subconjunto))

    def test_a_espera_nao_ocupa_nucleo_e_a_janela_nativa_e_uma_por_vez(self) -> None:
        vagas = rt.Vagas(0)
        nativa = rt.Unidade("teste_janela.Janela.test_janela_nativa_de_teste", 1)
        sem_janela = rt.Unidade("teste_janela.Janela.test_sem_janela", 1)
        vagas.tomar(nativa)
        self.assertFalse(vagas.cabe(nativa))
        self.assertTrue(vagas.cabe(sem_janela))
        vagas.soltar(nativa)
        self.assertTrue(vagas.cabe(nativa))


class ExecucaoDaUnidade(unittest.TestCase):
    def rodar(self, corpo: str, testes: int = 1) -> rt.Unidade:
        with tempfile.TemporaryDirectory() as pasta:
            Path(pasta, "teste_x.py").write_text(
                "import unittest\n\n\nclass X(unittest.TestCase):\n" + corpo, encoding="utf-8"
            )
            unidade = rt.Unidade("teste_x", testes)
            with (
                mock.patch.object(rt, "PASTA", Path(pasta)),
                mock.patch.dict(os.environ, {"NUCLEOS_MAX": "6"}),
            ):
                rt.rodar(unidade)
            return unidade

    def test_passa_falha_e_conta_os_testes(self) -> None:
        self.assertTrue(self.rodar("    def test_a(self): pass\n").passou)
        falhou = self.rodar("    def test_a(self): self.fail('motivo')\n")
        self.assertFalse(falhou.passou)
        self.assertIn("motivo", falhou.saida)

    def test_rodar_menos_testes_do_que_tem_e_falha(self) -> None:
        unidade = self.rodar("    def test_a(self): pass\n", testes=2)
        self.assertEqual((unidade.rodados, unidade.passou), (1, False))
        self.assertFalse(self.rodar("    pass\n", testes=0).passou)


class Descoberta(unittest.TestCase):
    def test_todos_os_modulos_entram_e_a_janela_vai_por_teste(self) -> None:
        unidades = rt.descobrir([])
        modulos = {p.stem for p in rt.PASTA.glob("teste_*.py")}
        self.assertEqual({u.modulo for u in unidades}, modulos)
        self.assertTrue(all(u.testes for u in unidades))
        # Os mais demorados começam antes dos outros.
        demorados = ["teste_montar_versao", "teste_jit", "teste_subconjunto_art"]
        self.assertEqual([u.modulo for u in unidades[:3]], demorados)
        da_janela = [u for u in unidades if u.modulo == "teste_janela"]
        self.assertGreater(len(da_janela), 1)
        self.assertEqual(sum(u.abre_janela for u in da_janela), 1)

    def test_todo_teste_que_abre_janela_nativa_toma_a_vaga_da_tela(self) -> None:
        nativos = set()
        for caminho in rt.PASTA.glob("teste_*.py"):
            for classe in ast.parse(caminho.read_text(encoding="utf-8")).body:
                for metodo in classe.body if isinstance(classe, ast.ClassDef) else []:
                    nome = getattr(metodo, "name", "")
                    corpo = ast.unparse(metodo)
                    if nome.startswith("test_") and ABRE_JANELA_NATIVA.search(corpo):
                        nativos.add(f"{caminho.stem}.{classe.name}.{nome}")
        self.assertGreater(len(nativos), 5)
        tomam = {u.nome for u in rt.descobrir([]) if u.abre_janela}
        self.assertEqual(nativos - tomam, set())


if __name__ == "__main__":
    unittest.main()
