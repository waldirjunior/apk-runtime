# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Roda testes e repete, uma vez, só os que falharam depois de atravessar uma suspensão do Mac.

  repetir_apos_suspensao.py TESTE...               testes do unittest: módulo, classe ou teste
  repetir_apos_suspensao.py --comando COMANDO...   cargo test, ctest ou gradle test, inteiro

As duas execuções ficam na saída. O teste que falha sem que o Mac tenha dormido enquanto ele rodava
não se repete, e a execução falha.

No unittest, a medida é por teste. Num comando, ela vem das linhas da saída: a falha só conta como
atravessada se o Mac dormiu entre o começo do executável do cargo, ou do último teste do ctest, e a
linha da falha; o Gradle não mostra o começo a tempo, e nele a medida é do comando. O comando só se
repete se todas as falhas atravessaram, e um erro de compilação não se repete."""

from __future__ import annotations

import os
import re
import subprocess
import sys
import unittest
from unittest.util import strclass

import suspensao

COMECOU = re.compile(r"^\s*(Running |Doc-tests |Start +\d+: )")
FALHOU = re.compile(
    r"^test .+ FAILED$|^error: test failed|^\S.* > .+ FAILED$"
    r"|\*\*\*(Failed|Timeout|Exception|Not Run)"
)
CLASSE_OU_MODULO = re.compile(r"\((.+)\)$")


class Resultado(unittest.TextTestResult):
    def __init__(self, *argumentos: object) -> None:
        super().__init__(*argumentos)
        self.marco = suspensao.segundos_suspensos()
        self.falhas = 0
        self.rodados: set[str] = set()
        self.a_repetir: list[str] = []
        self.sem_suspensao: list[str] = []

    def concluir(self, nome: str) -> None:
        atravessou = suspensao.atravessou(self.marco)
        falhas = len(self.failures) + len(self.errors) + len(self.unexpectedSuccesses)
        if atravessou:
            suspensao.anotar(nome)
        if falhas > self.falhas:
            (self.a_repetir if atravessou else self.sem_suspensao).append(nome)
        self.falhas = falhas
        self.marco = suspensao.segundos_suspensos()

    def startTest(self, test: unittest.TestCase) -> None:
        self.concluir(f"preparação de {strclass(type(test))}")
        self.rodados.add(test.id())
        super().startTest(test)

    def stopTest(self, test: unittest.TestCase) -> None:
        super().stopTest(test)
        self.concluir(test.id())

    def addError(self, test: unittest.TestCase, err: tuple) -> None:
        super().addError(test, err)
        # A falha de setUpClass e a de setUpModule chegam fora de um teste.
        if not isinstance(test, unittest.TestCase):
            self.concluir(CLASSE_OU_MODULO.search(test.id())[1])


def rodar_testes(nomes: list[str]) -> int:
    def executar(nomes: list[str]) -> Resultado:
        testes = unittest.defaultTestLoader.loadTestsFromNames(nomes)
        return unittest.TextTestRunner(resultclass=Resultado).run(testes)

    primeira = executar(nomes)
    if not primeira.a_repetir:
        return int(not primeira.wasSuccessful())
    a_repetir = list(dict.fromkeys(primeira.a_repetir))
    print(
        f"\nO Mac dormiu enquanto estes testes rodavam, e eles falharam: {', '.join(a_repetir)}.\n"
        "Rodam de novo, uma vez:\n",
        file=sys.stderr,
    )
    segunda = executar(a_repetir)
    print(
        f"Com a repetição, rodaram {len(primeira.rodados | segunda.rodados)} testes",
        file=sys.stderr,
    )
    return int(bool(primeira.sem_suspensao) or not segunda.wasSuccessful())


def executar_comando(comando: list[str]) -> tuple[int, bool]:
    """O código de saída, e se há falha de teste e todas atravessaram a suspensão."""
    rodando = f"{comando[0]}, antes do primeiro teste"
    marco = suspensao.segundos_suspensos()
    falhas = []
    with subprocess.Popen(
        comando,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
    ) as processo:
        assert processo.stdout
        for linha in processo.stdout:
            sys.stdout.write(linha)
            sys.stdout.flush()
            if FALHOU.search(linha):
                falhas.append(suspensao.atravessou(marco))
            elif COMECOU.search(linha):
                if suspensao.atravessou(marco):
                    suspensao.anotar(rodando)
                rodando = linha.strip()
                marco = suspensao.segundos_suspensos()
    if suspensao.atravessou(marco):
        suspensao.anotar(rodando)
    codigo = processo.returncode
    return codigo if codigo >= 0 else 128 - codigo, bool(falhas) and all(falhas)


def rodar_comando(comando: list[str]) -> int:
    codigo, atravessou = executar_comando(comando)
    if codigo == 0 or not atravessou:
        return codigo
    print("\nO Mac dormiu enquanto os testes que falharam rodavam. Rodam de novo, uma vez:\n")
    return executar_comando(comando)[0]


def main(argumentos: list[str]) -> int:
    if argumentos[0] == "--comando":
        return rodar_comando(argumentos[1:])
    sys.path.insert(0, os.getcwd())
    return rodar_testes(argumentos)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
