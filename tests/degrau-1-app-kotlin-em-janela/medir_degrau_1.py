# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medições do Degrau 1 (medir-degrau-1.sh): o hello-kotlin pelo lançador do pacote do Runtime, com
o processo-do-app, programa services/src/testeNoRuntime/.../MedicaoDaJanela.kt. Por execução: da
linha de comando até o primeiro quadro entregue à janela (o momento em que o marcador aparece na
saída lida pelo script); o tempo do primeiro quadro e o mediano de cinco redesenhos da janela
inteira, separados em desenho no Skia e entrega à janela (FrameMetrics do framework); e, depois de
REPOUSO_S segundos parado, a pegada física do processo, que é a medida de memória do projeto, e o
pico dela, a CPU em JANELA_DA_CPU_S segundos e, como informação, a memória residente
(proc_pid_rusage) e o pico dela (do /usr/bin/time -l). Recebe o número de execuções, o prefixo do
comando (o /usr/bin/time com a prioridade de `limitado`) e, depois de "--", o lançador e as opções
dele. Imprime cada execução e a mediana."""

from __future__ import annotations

import os
import re
import select
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from memoria_e_repouso import uso
from teste_janela import pids_do_grupo, segundos_de_cpu

PRIMEIRO = b"primeiro quadro entregue"
PARADO = b"ok parado no Looper da thread principal"
QUADRO = re.compile(
    r"ok (primeiro quadro|redesenho da janela inteira, mediano de \d+): desenho no Skia "
    r"([\d.]+) ms, entrega à janela ([\d.]+) ms"
)
REPOUSO_S = 20.0
JANELA_DA_CPU_S = 10.0
PRAZO_S = 120


def executar(comando: list[str]) -> dict[str, float]:
    inicio = time.monotonic()
    processo = subprocess.Popen(
        comando,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        start_new_session=True,
    )
    assert processo.stdin and processo.stdout and processo.stderr
    lidos = {processo.stdout.fileno(): b"", processo.stderr.fileno(): b""}
    marcas: dict[str, float] = {}
    prazo = inicio + PRAZO_S
    while "parado" not in marcas:
        restante = prazo - time.monotonic()
        if restante <= 0 or processo.poll() is not None:
            processo.kill()
            erros = lidos[processo.stderr.fileno()][-2000:]
            raise SystemExit(f"FALHA: sem '{PARADO.decode()}' (stderr: {erros!r})")
        prontos, _, _ = select.select(list(lidos), [], [], restante)
        for descritor in prontos:
            lidos[descritor] += os.read(descritor, 65536)
        agora = time.monotonic() - inicio
        if "primeiro" not in marcas and PRIMEIRO in lidos[processo.stdout.fileno()]:
            marcas["primeiro"] = agora
        if PARADO in lidos[processo.stdout.fileno()]:
            marcas["parado"] = agora
    quadros = {
        m[0]: (float(m[1]), float(m[2]))
        for m in QUADRO.findall(lidos[processo.stdout.fileno()].decode())
    }
    time.sleep(REPOUSO_S)
    cpu_antes = segundos_de_cpu(processo.pid)
    time.sleep(JANELA_DA_CPU_S)
    cpu = (segundos_de_cpu(processo.pid) - cpu_antes) / JANELA_DA_CPU_S
    residente, pegada, pico_da_pegada = max(
        (uso(p) for p in pids_do_grupo(processo.pid)), key=lambda u: u[1]
    )
    _, erros = processo.communicate(b"encerrar\n", timeout=PRAZO_S)
    if processo.returncode != 0:
        raise SystemExit(f"FALHA: código de saída {processo.returncode}")
    pico = re.search(rb"(\d+)\s+maximum resident set size", erros)
    if pico is None:
        raise SystemExit("FALHA: sem a memória de pico do /usr/bin/time")
    redesenho = next(v for k, v in quadros.items() if k.startswith("redesenho"))
    return {
        "primeiro": marcas["primeiro"],
        "skia_primeiro": quadros["primeiro quadro"][0],
        "entrega_primeiro": quadros["primeiro quadro"][1],
        "skia_redesenho": redesenho[0],
        "entrega_redesenho": redesenho[1],
        "pico_mb": int(pico.group(1)) / 1048576,
        "residente_mb": residente,
        "pegada_mb": pegada,
        "pico_da_pegada_mb": pico_da_pegada,
        "cpu": cpu,
    }


def descrever(m: dict[str, float]) -> str:
    return (
        f"primeiro quadro na janela em {m['primeiro']:.2f} s (desenho no Skia "
        f"{m['skia_primeiro']:.1f} ms, entrega {m['entrega_primeiro']:.1f} ms); redesenho da "
        f"janela inteira: Skia {m['skia_redesenho']:.1f} ms, entrega {m['entrega_redesenho']:.1f} "
        f"ms; pegada física parada de {m['pegada_mb']:.1f} MB, pico de "
        f"{m['pico_da_pegada_mb']:.1f} MB; {m['cpu']:.2%} de CPU parado; residente: "
        f"{m['residente_mb']:.1f} MB parado, pico de {m['pico_mb']:.1f} MB"
    )


def main() -> None:
    execucoes = int(sys.argv[1])
    separador = sys.argv.index("--")
    comando = [*sys.argv[2:separador], *sys.argv[separador + 1 :]]
    medidas = []
    for i in range(1, execucoes + 1):
        medidas.append(executar(comando))
        print(f"  execução {i}: {descrever(medidas[-1])}", flush=True)
    mediana = {k: statistics.median(m[k] for m in medidas) for k in medidas[0]}
    print(f"  mediana: {descrever(mediana)}")


if __name__ == "__main__":
    main()
