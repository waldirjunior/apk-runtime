# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do JIT do ART no macOS (Degrau J), que vale com ele ligado ou desligado por padrão: o
compilador vai em todo pacote.

- No modo que compila tudo na primeira chamada, a lista fechada inteira
  (tests/degrau-j-java-mais-rapido/jit/conjunto.txt).
- No modo comum e com o coletor sob pressão, os testes do que só acontece ali ou depende da hora da
  coleta: a troca do método em execução (OSR), a volta ao interpretador, as suposições sobre
  classes, os cartões, o cache das chamadas e a memória do código.
- As referências no código gerado de alguns testes, instrução a instrução (codigo_do_jit.py).

Os programas do Degrau J rodam em teste_jit_programas.py. Que os dois percebem um compilador com
defeito, tests/degrau-j-java-mais-rapido/jit/defeitos.py prova: ele aponta
APK_RUNTIME_PACOTE_DO_JIT para um pacote estragado. Sem ela, vale saida/pacote.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from pathlib import Path

import codigo_do_jit
import run_tests_do_art as executor

PACOTE = Path(os.environ.get("APK_RUNTIME_PACOTE_DO_JIT", executor.RAIZ / "saida" / "pacote"))
BIBLIOTECAS = executor.base.CONSTRUCAO_NATIVA / "bibliotecas-de-teste"
PARTE = re.compile(
    r"-osr|deopt|\d-cha(?:-|$)|inline-cache|polymorphic-inlining"
    r"|heap-poisoning|write-barrier|jit-cache-churn"
)
COM_CODIGO_CONFERIDO = (
    "2231-checker-heap-poisoning",
    "2247-checker-write-barrier-elimination",
    "2272-checker-codegen-honor-write-barrier-kind",
    "570-checker-osr",
    "602-deoptimizeable",
    "616-cha-abstract",
    "652-deopt-intrinsic",
)
DETALHE = 1500


def parte(modo: str) -> list[str]:
    return [nome for nome in executor.itens_do_modo(modo) if PARTE.search(nome)]


def conferir_o_codigo(pacote: Path, nome: str) -> tuple[executor.base.Resultado, int, list[str]]:
    """O resultado do teste, quantas compilações ele fez e onde o código usa um endereço pela
    metade."""
    compilacoes = 0
    incompletos: list[str] = []

    def colher(pasta: Path) -> None:
        nonlocal compilacoes
        for despejo in pasta.glob("jit.cfg"):
            with despejo.open(encoding="utf-8", errors="replace") as linhas:
                for metodo, codigo in codigo_do_jit.metodos(linhas):
                    compilacoes += 1
                    incompletos.extend(f"{metodo}: {v}" for v in codigo_do_jit.violacoes(codigo))

    opcoes = ("-Xcompiler-option", f"--dump-cfg=/data/run-test/{nome}/jit.cfg")
    runtime = executor.Runtime(pacote, BIBLIOTECAS, "tudo", opcoes)
    return executor.rodar_teste(nome, runtime, colher), compilacoes, incompletos


class RunTestsNoJit(unittest.TestCase):
    def rodar(self, modo: str, nomes: list[str]) -> None:
        resultados = executor.rodar(nomes, executor.Runtime(PACOTE, BIBLIOTECAS, modo))
        self.assertEqual([r.nome for r in resultados], nomes)
        for resultado in resultados:
            with self.subTest(modo, teste=resultado.nome):
                self.assertTrue(resultado.passou, resultado.detalhe[-DETALHE:])

    def test_a_lista_inteira_compilando_tudo(self) -> None:
        self.rodar("tudo", executor.itens_do_modo("tudo"))

    def test_a_parte_que_depende_da_hora_da_compilacao(self) -> None:
        self.rodar("jit", parte("jit"))

    def test_a_parte_que_depende_da_hora_da_coleta(self) -> None:
        for modo in ("jit-gcstress", "tudo-gcstress"):
            self.rodar(modo, parte(modo))

    def test_o_codigo_gerado_completa_toda_referencia(self) -> None:
        with tempfile.TemporaryDirectory(dir=executor.RAIZ / "saida") as pasta:
            # O desmontador, que escreve o código no despejo, só existe no build: entra num clone.
            pacote = Path(pasta) / "pacote"
            subprocess.run(["/bin/cp", "-Rc", str(PACOTE), str(pacote)], check=True)
            shutil.copy(BIBLIOTECAS / "libart-disassembler.dylib", pacote / "system" / "lib64")
            with ThreadPoolExecutor(max(1, executor.base.nucleos() - 2)) as fila:
                conferidos = fila.map(partial(conferir_o_codigo, pacote), COM_CODIGO_CONFERIDO)
                for nome, (resultado, compilacoes, incompletos) in zip(
                    COM_CODIGO_CONFERIDO, conferidos
                ):
                    with self.subTest("endereços", teste=nome):
                        self.assertGreater(compilacoes, 0, "o compilador não escreveu código")
                        self.assertEqual(incompletos, [])
                    with self.subTest("execução", teste=nome):
                        self.assertTrue(resultado.passou, resultado.detalhe[-DETALHE:])


if __name__ == "__main__":
    unittest.main()
