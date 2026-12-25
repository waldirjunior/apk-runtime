# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Acompanha de fora o uso de um app aberto no Runtime: a memória, as instruções e a CPU do
processo do app e dos auxiliares dele, somadas. Só lê os contadores que o macOS já mantém, sem
tocar no app.

  acompanhar_uso.py [MINUTOS] [--pid PID]

Vai por 10 minutos, ou até o app fechar, com uma linha por minuto e, no fim, a memória de cada
processo na leitura mais alta. Com mais de um app aberto, --pid diz qual. Sai com erro se a mediana
da memória passar da meta de docs/plano.md, que é a do app estabilizado: um pico passa e aparece no
resumo. A meta de instruções é a do app parado na tela inicial, e não vale para o uso."""

from __future__ import annotations

import argparse
import re
import statistics
import subprocess
import sys
import time
from collections.abc import Callable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "desempenho-do-java"))

from comparar import MB, somar
from medir_custo_do_java import processos_do_app

MEMORIA_MB = 700
AMOSTRA_S = 5
LINHA_S = 60
# O programa do app: o do Lançador, aberto pelo Finder, ou o do pacote.
PROGRAMAS = r"(/Contents/MacOS/lancador|/system/bin/processo-do-app)( |$)"


class Acompanhamento:
    """As leituras dos processos que `pids` devolve. Um auxiliar pode nascer ou acabar no meio: o
    que cada um gasta entra enquanto ele vive."""

    def __init__(self, pids: Callable[[], list[int]]) -> None:
        self.pids = pids
        self.antes = self.ler()
        self.inicio = self.ultima = time.monotonic()
        self.memorias: list[float] = []
        self.pico: dict[int, float] = {}
        self.papeis: dict[int, str] = {}
        self.instrucoes = self.cpu = 0.0

    def ler(self) -> dict[int, dict[str, float]]:
        lidos = {}
        for pid in self.pids():
            try:
                lidos[pid] = somar([pid])
            except SystemExit:
                continue
        return lidos

    def amostrar(self) -> bool:
        """Lê uma vez; falso se o app já não está aberto."""
        agora = self.ler()
        if not agora:
            return False
        self.ultima = time.monotonic()
        pegadas = {pid: lido["pegada"] / MB for pid, lido in agora.items()}
        self.memorias.append(sum(pegadas.values()))
        if self.memorias[-1] == max(self.memorias):
            self.pico = pegadas
            self.papeis |= {pid: papel(pid) for pid in pegadas.keys() - self.papeis.keys()}
        for pid, lido in agora.items():
            antes = self.antes.get(pid, {"instrucoes": 0.0, "cpu": 0.0})
            self.instrucoes += lido["instrucoes"] - antes["instrucoes"]
            self.cpu += lido["cpu"] - antes["cpu"]
        self.antes = agora
        return True

    @property
    def memoria(self) -> float:
        return statistics.median(self.memorias)

    def resumo(self) -> str:
        durou = self.ultima - self.inicio
        return (
            f"{durou:.0f} s, memória de {min(self.memorias):.0f} a {max(self.memorias):.0f} MB, "
            f"com mediana de {self.memoria:.0f} e {self.memorias[-1]:.0f} no fim, "
            f"{self.instrucoes / durou / 1e6:.0f} milhões de instruções por segundo, "
            f"{self.cpu / durou / 1e7:.1f}% de um núcleo"
        )

    def descrever_o_pico(self) -> str:
        maiores = sorted(self.pico.items(), key=lambda item: -item[1])
        return ", ".join(f"{self.papeis[pid]} {mb:.0f} MB" for pid, mb in maiores)


def papel(pid: int) -> str:
    """O tipo do auxiliar do CEF, ou o nome do programa."""

    def ps(campo: str) -> str:
        comando = ["/bin/ps", "-ww", "-o", f"{campo}=", "-p", str(pid)]
        return subprocess.run(comando, capture_output=True, text=True, check=False).stdout.strip()

    if tipo := re.search(r"--type=(\S+)", ps("command")):
        return tipo[1]
    return Path(ps("comm")).name or "terminado"


def apps_abertos() -> dict[int, str]:
    """O processo de cada app aberto, com o programa dele."""
    r = subprocess.run(["pgrep", "-fl", PROGRAMAS], capture_output=True, text=True, check=False)
    abertos = {}
    for linha in r.stdout.splitlines():
        pid, _, comando = linha.partition(" ")
        # O apk-runtime executar também tem o programa do app entre os argumentos dele.
        if achado := re.match(rf"(.*?){PROGRAMAS}", comando):
            abertos[int(pid)] = achado[0].strip()
    return abertos


def escolher(pid: int | None) -> int:
    abertos = apps_abertos()
    if pid is not None:
        if pid not in abertos:
            raise SystemExit(f"o processo {pid} não é um app aberto no Runtime")
        return pid
    if len(abertos) != 1:
        lista = "".join(f"\n  {pid}  {programa}" for pid, programa in abertos.items())
        raise SystemExit(f"{len(abertos)} apps do Runtime abertos; com --pid, diga qual:{lista}")
    return next(iter(abertos))


def main() -> None:
    leitor = argparse.ArgumentParser()
    leitor.add_argument("minutos", nargs="?", type=float, default=10)
    leitor.add_argument("--pid", type=int)
    opcoes = leitor.parse_args()
    app = escolher(opcoes.pid)

    def pids() -> list[int]:
        return processos_do_app(app)

    tudo = Acompanhamento(pids)
    fim = tudo.inicio + 60 * opcoes.minutos
    aberto = True
    while aberto and time.monotonic() < fim:
        trecho = Acompanhamento(pids)
        limite = min(fim, trecho.inicio + LINHA_S)
        while aberto and time.monotonic() < limite:
            time.sleep(min(AMOSTRA_S, max(0.0, limite - time.monotonic())))
            aberto = trecho.amostrar() and tudo.amostrar()
        if trecho.memorias:
            print(trecho.resumo(), flush=True)
    if not tudo.memorias:
        raise SystemExit("o app fechou antes da primeira leitura")
    print(f"medida: no total, {tudo.resumo()}")
    print(f"medida: na leitura mais alta, {tudo.descrever_o_pico()}")
    if tudo.memoria > MEMORIA_MB:
        raise SystemExit(f"FALHA: a memória passou da meta de {MEMORIA_MB} MB")


if __name__ == "__main__":
    main()
