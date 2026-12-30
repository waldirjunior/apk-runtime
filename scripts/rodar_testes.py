# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Roda os testes de scripts/ (teste_*.py) em paralelo, dentro do limite de núcleos do G3.

  rodar_testes.py              roda todos e imprime, por unidade, o tempo de parede e o de CPU
  rodar_testes.py --em-serie   um de cada vez, para medir cada unidade sozinha
  rodar_testes.py MODULO...    só os módulos dados

A unidade é o módulo de teste, num processo do unittest; os módulos de `POR_TESTE` são divididos por
teste, porque passam a maior parte do tempo esperando. A soma dos núcleos das que rodam juntas não
passa do limite. Cada unidade conta um, que nenhuma passa na média medida com --em-serie, menos as
de `NUCLEOS`: a que roda em paralelo por dentro conta os núcleos que recebe em NUCLEOS_MAX, e a que
só espera (os repousos da janela, 0,1 núcleo) não conta. As que abrem janela nativa, que têm
janela_nativa no nome, rodam uma de cada vez, e as que demoram mais começam antes. A saída de uma
unidade que falha sai inteira quando ela termina; das que passam, só as linhas que começam com
"medida: ". Falha se uma unidade falhar ou se rodar menos testes do que tem. O teste que falha
depois de atravessar uma suspensão do Mac roda de novo, uma vez, e então a saída da unidade sai
inteira."""

from __future__ import annotations

import argparse
import os
import re
import resource
import subprocess
import sys
import threading
import time
import unittest
from dataclasses import dataclass, field
from pathlib import Path

import suspensao

EXECUTOR = Path(__file__).resolve().with_name("repetir_apos_suspensao.py")
PASTA = Path(__file__).resolve().parent
PRAZO_S = 900
POR_TESTE = (
    "teste_janela",
    "teste_entrada",
    "teste_tamanho",
    "teste_texto",
    "teste_fechamento",
    "teste_fim_da_pagina",
    "teste_janelas_filhas",
    "teste_cef",
    "teste_webview",
    "teste_servicos_do_app",
    "teste_cofre",
    "teste_rede",
    "teste_aparencia",
    "teste_area_redesenhada",
    "teste_fuso",
    "teste_idioma",
    "teste_runtime",
    "teste_dmg",
    "teste_instalar_sh",
)
NUCLEOS = {
    "teste_jit": 4,
    "teste_subconjunto_art": 4,
    "teste_fim_da_pagina": 4,
    "teste_janela": 0,
}
# Tempo de parede aproximado, em segundos, das unidades demoradas: começam antes das outras.
DURACAO = {
    "teste_jit": 285,
    "teste_subconjunto_art": 150,
    "teste_area_redesenhada": 115,
    "teste_nterp": 60,
    "teste_jit_programas": 60,
    "teste_nativos_do_framework": 38,
    "teste_janela": 25,
    "teste_pacote": 16,
    "teste_entrada": 15,
    "teste_tamanho": 15,
    "teste_fechamento": 10,
    "teste_instalador": 8,
    "teste_fontes": 8,
    "teste_janelas_filhas": 22,
    "teste_lancador": 30,
    "teste_painel": 140,
    "teste_fim_da_pagina": 60,
    "teste_painel_versoes": 90,
    "teste_cofre": 15,
    "teste_runtime": 25,
    "teste_dmg": 60,
    "teste_instalar_sh": 30,
    "teste_conferir_versao": 40,
    "teste_montar_versao": 480,
    "teste_versoes": 90,
    "teste_rede": 15,
    "teste_integrar": 15,
    "teste_preparar_arvore": 15,
    "teste_texto": 20,
    "teste_atividade": 10,
    "teste_cef": 10,
    "teste_webview": 20,
    "teste_inventario_de_servicos": 9,
}
REPETIU = "Com a repetição, rodaram"
RODOU = re.compile(rf"^(?:Ran|{REPETIU}) (\d+) test", re.M)


@dataclass
class Unidade:
    nome: str
    testes: int
    parede_s: float = 0.0
    cpu_s: float = 0.0
    saida: str = ""
    passou: bool = False
    rodados: int = 0

    @property
    def modulo(self) -> str:
        return self.nome.split(".")[0]

    @property
    def nucleos(self) -> int:
        return NUCLEOS.get(self.modulo, 1)

    @property
    def abre_janela(self) -> bool:
        return "janela_nativa" in self.nome


@dataclass
class Vagas:
    """Os núcleos livres e a tela, que as unidades tomam antes de rodar."""

    nucleos: int
    tela: bool = True
    mudou: threading.Condition = field(default_factory=threading.Condition)

    def cabe(self, unidade: Unidade) -> bool:
        return unidade.nucleos <= self.nucleos and (self.tela or not unidade.abre_janela)

    def tomar(self, unidade: Unidade) -> None:
        self.nucleos -= unidade.nucleos
        self.tela = self.tela and not unidade.abre_janela

    def soltar(self, unidade: Unidade) -> None:
        with self.mudou:
            self.nucleos += unidade.nucleos
            self.tela = self.tela or unidade.abre_janela
            self.mudou.notify_all()


def limite_de_nucleos() -> int:
    return int(os.environ["NUCLEOS_MAX"])


def testes_da(suite: unittest.TestSuite) -> list[str]:
    nomes = []
    for item in suite:
        nomes += testes_da(item) if isinstance(item, unittest.TestSuite) else [item.id()]
    return nomes


def descobrir(modulos: list[str]) -> list[Unidade]:
    sys.path.insert(0, str(PASTA))
    unidades = []
    for modulo in modulos or sorted(p.stem for p in PASTA.glob("teste_*.py")):
        nomes = testes_da(unittest.defaultTestLoader.loadTestsFromName(modulo))
        if modulo in POR_TESTE:
            unidades += [Unidade(nome, 1) for nome in nomes]
        else:
            unidades.append(Unidade(modulo, len(nomes)))
    return sorted(unidades, key=lambda u: -DURACAO.get(u.modulo, 0))


def rodar(unidade: Unidade) -> None:
    inicio = time.monotonic()
    suspenso = suspensao.segundos_suspensos()
    with subprocess.Popen(
        [sys.executable, str(EXECUTOR), unidade.nome],
        cwd=PASTA,
        env={**os.environ, "NUCLEOS_MAX": str(NUCLEOS.get(unidade.modulo) or limite_de_nucleos())},
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
    ) as processo:
        alarme = threading.Timer(PRAZO_S, processo.kill)
        alarme.start()
        assert processo.stdout
        unidade.saida = processo.stdout.read()
        _, estado, uso = os.wait4(processo.pid, 0)
        processo.returncode = os.waitstatus_to_exitcode(estado)
        alarme.cancel()
    unidade.parede_s = time.monotonic() - inicio
    unidade.cpu_s = uso.ru_utime + uso.ru_stime
    rodou = RODOU.findall(unidade.saida)
    unidade.rodados = int(rodou[-1]) if rodou else 0
    if not rodou and suspensao.atravessou(suspenso):
        suspensao.anotar(f"{unidade.nome}, que terminou sem resultado")
    unidade.passou = processo.returncode == 0 and unidade.rodados == unidade.testes > 0


def rodar_todas(unidades: list[Unidade], nucleos: int) -> None:
    vagas = Vagas(nucleos)
    esperando = list(unidades)
    linhas = []

    def uma(unidade: Unidade) -> None:
        try:
            rodar(unidade)
        finally:
            mostrar(unidade)
            vagas.soltar(unidade)

    while esperando:
        with vagas.mudou:
            proxima = next((u for u in esperando if vagas.cabe(u)), None)
            if proxima is None:
                vagas.mudou.wait()
                continue
            vagas.tomar(proxima)
        esperando.remove(proxima)
        linhas.append(threading.Thread(target=uma, args=(proxima,)))
        linhas[-1].start()
    for linha in linhas:
        linha.join()


IMPRESSAO = threading.Lock()


def mostrar(unidade: Unidade) -> None:
    media = unidade.cpu_s / unidade.parede_s if unidade.parede_s else 0.0
    with IMPRESSAO:
        print(
            f"{'ok   ' if unidade.passou else 'FALHA'} {unidade.nome}: {unidade.rodados} de "
            f"{unidade.testes} testes em {unidade.parede_s:.1f} s, {unidade.cpu_s:.1f} s de CPU "
            f"({media:.1f} núcleos)"
        )
        if not unidade.passou or REPETIU in unidade.saida:
            print(unidade.saida)
        else:
            for linha in unidade.saida.splitlines():
                if linha.startswith("medida: "):
                    print(f"      {linha}")
        sys.stdout.flush()


def main() -> int:
    argumentos = argparse.ArgumentParser(description=__doc__)
    argumentos.add_argument("--em-serie", action="store_true")
    argumentos.add_argument("modulos", nargs="*")
    opcoes = argumentos.parse_args()
    unidades = descobrir(opcoes.modulos)
    inicio = time.monotonic()
    if opcoes.em_serie:
        for unidade in unidades:
            rodar(unidade)
            mostrar(unidade)
    else:
        rodar_todas(unidades, limite_de_nucleos())
    parede = time.monotonic() - inicio
    filhos = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = filhos.ru_utime + filhos.ru_stime
    falharam = [u.nome for u in unidades if not u.passou]
    total = sum(u.rodados for u in unidades)
    print(
        f"Testes de scripts: {total} em {parede:.1f} s, {cpu:.1f} s de CPU, média de "
        f"{cpu / parede:.1f} núcleos"
    )
    if falharam:
        print(f"FALHA: {', '.join(falharam)}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
