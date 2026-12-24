# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medições da meta B.6 (medir-b6.sh): o hello-kotlin pelo lançador do pacote do Runtime, da linha
de comando até Application.onCreate, até Activity.onResume e até a Activity ociosa com o layout
feito (o momento em que o marcador aparece na saída lida pelo script), a memória residente no
pico (do /usr/bin/time -l), a memória residente e o uso de CPU do processo parado no Looper depois
do onResume, e o encerramento pedido. Recebe o número de execuções, o prefixo do comando (o
/usr/bin/time com a prioridade de `limitado`) e, depois de "--", o lançador e as opções dele.
Imprime cada execução e a mediana."""

from __future__ import annotations

import os
import re
import select
import statistics
import subprocess
import sys
import time

PRONTA = b"ok Activity retomada e ociosa"
PARADO = b"ok parado no Looper da thread principal"
ON_CREATE_DO_APP = b"HelloKotlin: Application.onCreate"
ON_RESUME = b"HelloKotlin: Activity.onResume"
OCIOSO_S = 5.0
PRAZO_S = 120


def pids_do_grupo(grupo: int) -> list[str]:
    saida = subprocess.run(
        ["pgrep", "-g", str(grupo)], capture_output=True, text=True, check=False
    ).stdout
    return saida.split()


def segundos(tempo: str) -> float:
    dias, _, horario = tempo.rpartition("-")
    total = 0.0
    for parte in horario.split(":"):
        total = total * 60 + float(parte)
    return float(dias or 0) * 86400 + total


def cpu_e_residente(grupo: int) -> tuple[float, int]:
    """Tempo de CPU (s) somado e a maior memória residente (KB) dos processos do grupo."""
    pids = pids_do_grupo(grupo)
    linhas = subprocess.run(
        ["ps", "-o", "time=,rss=", "-p", ",".join(pids)], capture_output=True, text=True, check=True
    ).stdout.splitlines()
    cpu = 0.0
    residente = 0
    for linha in linhas:
        tempo, rss = linha.split()
        cpu += segundos(tempo)
        residente = max(residente, int(rss))
    return cpu, residente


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
        if "aplicacao" not in marcas and ON_CREATE_DO_APP in lidos[processo.stderr.fileno()]:
            marcas["aplicacao"] = agora
        if "onResume" not in marcas and ON_RESUME in lidos[processo.stderr.fileno()]:
            marcas["onResume"] = agora
        if "pronta" not in marcas and PRONTA in lidos[processo.stdout.fileno()]:
            marcas["pronta"] = agora
        if PARADO in lidos[processo.stdout.fileno()]:
            marcas["parado"] = agora
    cpu_antes, _ = cpu_e_residente(processo.pid)
    time.sleep(OCIOSO_S)
    cpu_depois, residente = cpu_e_residente(processo.pid)
    _, erros = processo.communicate(b"encerrar\n", timeout=PRAZO_S)
    if processo.returncode != 0:
        raise SystemExit(f"FALHA: código de saída {processo.returncode}")
    pico = re.search(rb"(\d+)\s+maximum resident set size", erros)
    if pico is None:
        raise SystemExit("FALHA: sem a memória de pico do /usr/bin/time")
    return {
        "aplicacao": marcas["aplicacao"],
        "onResume": marcas["onResume"],
        "pronta": marcas["pronta"],
        "pico_mb": int(pico.group(1)) / 1048576,
        "residente_mb": residente / 1024,
        "cpu": (cpu_depois - cpu_antes) / OCIOSO_S,
    }


def main() -> None:
    execucoes = int(sys.argv[1])
    separador = sys.argv.index("--")
    comando = [*sys.argv[2:separador], *sys.argv[separador + 1 :]]
    medidas = []
    for i in range(1, execucoes + 1):
        m = executar(comando)
        medidas.append(m)
        print(
            f"  execução {i}: Application.onCreate em {m['aplicacao']:.2f} s; onResume em "
            f"{m['onResume']:.2f} s; ociosa com o layout feito em "
            f"{m['pronta']:.2f} s; pico de {m['pico_mb']:.1f} MB; parada: "
            f"{m['residente_mb']:.1f} MB residentes e {m['cpu']:.2%} de CPU em {OCIOSO_S:.0f} s"
        )

    def mediana(chave: str) -> float:
        return statistics.median(m[chave] for m in medidas)

    print(
        f"  mediana: Application.onCreate em {mediana('aplicacao'):.2f} s; onResume em "
        f"{mediana('onResume'):.2f} s; ociosa com o layout feito em "
        f"{mediana('pronta'):.2f} s; pico de {mediana('pico_mb'):.1f} MB; parada: "
        f"{mediana('residente_mb'):.1f} MB residentes e {mediana('cpu'):.2%} de CPU"
    )


if __name__ == "__main__":
    main()
