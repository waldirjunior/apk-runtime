# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medição da resposta do hello-kotlin ao usuário (medir-degrau-1.sh), programa
services/src/testeNoRuntime/.../MedicaoDaInteracao.kt: do clique ao quadro com o efeito, da tecla ao
quadro com a letra e quantos quadros por segundo saem com a borda da janela arrastada. Recebe o
número de execuções e, depois de "--", o comando. Imprime cada execução e a mediana delas."""

from __future__ import annotations

import os
import re
import signal
import statistics
import subprocess
import sys

PRAZO_S = 180
MEDIDAS = {
    "do clique ao quadro": r"medida: do clique ao quadro: mediana ([\d.]+) ms",
    "da tecla ao quadro": r"medida: da tecla ao quadro: mediana ([\d.]+) ms",
    "arrasto da borda": r"medida: arrasto da borda: ([\d.]+) quadros por segundo",
}


def executar(comando: list[str]) -> dict[str, float]:
    with subprocess.Popen(
        comando,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        start_new_session=True,
    ) as processo:
        try:
            saida, erros = processo.communicate(timeout=PRAZO_S)
        except subprocess.TimeoutExpired:
            os.killpg(processo.pid, signal.SIGKILL)
            raise SystemExit(f"FALHA: a medição passou de {PRAZO_S} s") from None
    if processo.returncode != 0:
        raise SystemExit(f"FALHA: código de saída {processo.returncode}\n{saida}{erros[-3000:]}")
    achadas = {nome: re.search(padrao, saida) for nome, padrao in MEDIDAS.items()}
    if not all(achadas.values()):
        raise SystemExit(f"FALHA: medida ausente na saída\n{saida}")
    return {nome: float(achada[1]) for nome, achada in achadas.items() if achada}


def descrever(m: dict[str, float]) -> str:
    return (
        f"do clique ao quadro {m['do clique ao quadro']:.1f} ms; da tecla ao quadro "
        f"{m['da tecla ao quadro']:.1f} ms; arrasto da borda a {m['arrasto da borda']:.1f} "
        "quadros por segundo"
    )


def main() -> None:
    execucoes = int(sys.argv[1])
    comando = sys.argv[sys.argv.index("--") + 1 :]
    medidas = []
    for i in range(1, execucoes + 1):
        medidas.append(executar(comando))
        print(f"  execução {i}: {descrever(medidas[-1])}", flush=True)
    print(f"  mediana: {descrever({n: statistics.median(m[n] for m in medidas) for n in MEDIDAS})}")


if __name__ == "__main__":
    main()
