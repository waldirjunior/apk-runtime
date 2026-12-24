# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""O mesmo app em VMs diferentes, na janela de teste: a abertura, a memória, o gasto parado, a
rolagem e as trocas de página. As rodadas se alternam entre as VMs, para a máquina pesar igual em
todas.

  comparar.py APP ETAPA VEZES NOME=PACOTE_DO_RUNTIME[,OPCAO_DA_VM...]...

APP: rn ou orca. ETAPA: abertura, parado, rolagem ou, só no orca, trocas.

abertura: do comando à tela completa, em tempo e em instruções. parado: 60 s depois de 20 s de tela
completa, somando todos os processos do app, em instruções, energia, despertares e CPU, e a pegada.
rolagem e trocas: os quadros por segundo e o custo de cada quadro."""

from __future__ import annotations

import ctypes
import statistics
import subprocess
import sys
import tempfile
import time
from collections import defaultdict
from pathlib import Path

for pasta in ("scripts", "tests/degrau-1-app-kotlin-em-janela", "tests/degrau-5-orca-tela-inicial"):
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / pasta))

import medir_degrau_5 as orca  # noqa: E402
from medir_custo_do_java import processo_da_vm, processos_do_app  # noqa: E402
from memoria_e_repouso import LIBC  # noqa: E402

rn = orca.medicao
PROGRAMA = ("-cp", "/system/framework/servicos.jar", "apkruntime.servicos.ProcessoDoApp")
PRAZO_S = 90
EM_MOVIMENTO = ("rolagem", "trocas")
ESTABILIZAR_S = 20
PARADO_S = 60
MB = 1048576
# O rusage conta a CPU em tiques do relógio do Apple Silicon, de 24 MHz.
NS_POR_TIQUE = 125 / 3


class UsoV6(ctypes.Structure):
    _fields_ = [("uuid", ctypes.c_uint8 * 16), ("campos", ctypes.c_uint64 * 56)]


def ler(pid: int) -> dict[str, float]:
    """CPU em ns, despertares, pegada em bytes, instruções, ciclos e energia em nJ (rusage v6)."""
    lido = UsoV6()
    if LIBC.proc_pid_rusage(pid, 6, ctypes.byref(lido)) != 0:
        raise SystemExit(f"FALHA: o processo {pid} terminou")
    c = lido.campos
    return {
        "cpu": (c[0] + c[1]) * NS_POR_TIQUE,
        "despertares": c[3],
        "pegada": c[7],
        "instrucoes": c[29],
        "ciclos": c[30],
        "energia": c[40],
    }


def somar(pids: list[int]) -> dict[str, float]:
    lidos = [ler(pid) for pid in pids]
    return {campo: sum(lido[campo] for lido in lidos) for campo in lidos[0]}


def opcoes(nome: str, vm: list[str], etapa: str) -> tuple[str, ...]:
    """O que vem depois do modo no comando: o programa do Runtime ou o que mede, com as opções."""
    if nome == "orca":
        fixas = list(orca.PROGRAMA)
        corte = fixas.index("--") + 1
        fixas[corte:corte] = vm
        extra = ("abertura", orca.REFERENCIAS) if etapa not in EM_MOVIMENTO else ("uso",)
        return (*fixas, *extra)
    base = f"/data/app/{rn.RN_TEMPLATE.pacote}/base.apk"
    if etapa not in EM_MOVIMENTO:
        return ("--", *vm, *PROGRAMA, base)
    programa = "apkruntime.servicos.MedicaoDoRnTemplate"
    return (*orca.SERVICOS, "--", *vm, "-cp", orca.CLASSPATH, programa, base)


def rodar(
    nome: str, etapa: str, pacote: Path, vm: list[str], medidas: dict[str, list[float]]
) -> None:
    app = orca.ORCA_MOBILE if nome == "orca" else rn.RN_TEMPLATE
    with tempfile.TemporaryDirectory() as pasta:
        raiz, log = Path(pasta) / "Instalacoes", Path(pasta) / "log.txt"
        rn.instalar(app, pacote, raiz)
        with log.open("w", encoding="utf-8") as erros:
            inicio = time.time()
            processo = subprocess.Popen(
                rn.comando_do_runtime(
                    pacote, raiz, "executar", app.pacote, rn.MODO, *opcoes(nome, vm, etapa)
                ),
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE if etapa in EM_MOVIMENTO else erros,
                stderr=erros,
                text=True,
                start_new_session=True,
            )
        pid = 0
        try:
            if etapa == "rolagem":
                rolar(processo, medidas)
            elif etapa == "trocas":
                trocar_de_pagina(processo, medidas)
            else:
                marcador = app.fases[-1][1]
                while marcador not in log.read_text(encoding="utf-8", errors="replace"):
                    if time.time() - inicio > PRAZO_S or processo.poll() is not None:
                        raise SystemExit(f"FALHA: o app não abriu:\n{log.read_text()[-3000:]}")
                    time.sleep(0.01)
                pid = processo_da_vm(processo.pid)
                antes = ler(pid)
                texto = log.read_text(encoding="utf-8", errors="replace")
                if etapa == "abertura":
                    medidas["segundos"].append(rn.fases_do_log(texto, inicio, app.fases)[-1])
                    medidas["bilhões de instruções"].append(antes["instrucoes"] / 1e9)
                    return
                time.sleep(ESTABILIZAR_S)
                pids = processos_do_app(processo.pid)
                antes, relogio = somar(pids), time.perf_counter()
                time.sleep(PARADO_S)
                depois, durou = somar(pids), time.perf_counter() - relogio
                gasto = {campo: (depois[campo] - antes[campo]) / durou for campo in antes}
                medidas["milhões de instruções/s"].append(gasto["instrucoes"] / 1e6)
                medidas["mW"].append(gasto["energia"] / 1e6)
                medidas["despertares/s"].append(gasto["despertares"])
                medidas["% de um núcleo"].append(gasto["cpu"] / 1e7)
                medidas["pegada em MB"].append(depois["pegada"] / MB)
        finally:
            subprocess.run(["kill", "-TERM", str(pid or processo_da_vm(processo.pid))], check=False)
            processo.wait(timeout=30)


def rolar(processo: subprocess.Popen[str], medidas: dict[str, list[float]]) -> None:
    assert processo.stdout
    for linha in processo.stdout:
        etapa, _, valores = linha.strip().partition(": ")
        if etapa == "rolagem":
            duracao, *instantes = map(float, valores.split())
            fps, _, longos = rn.fluidez(instantes, duracao)
            medidas["quadros por segundo"].append(fps)
            medidas["intervalos longos"].append(longos)
            buracos = [
                f"{a:.0f}+{b - a:.0f}" for a, b in zip(instantes, instantes[1:]) if b - a > 25
            ]
            print("  buracos (ms + duração): " + " ".join(buracos), flush=True)
        elif etapa == "custo_rolagem":
            anotar_custos([valores], medidas)
            return
    raise SystemExit("FALHA: o programa saiu sem rolar")


def trocar_de_pagina(processo: subprocess.Popen[str], medidas: dict[str, list[float]]) -> None:
    assert processo.stdout
    transicoes: list[list[float]] = []
    custos: list[str] = []
    for linha in processo.stdout:
        etapa, _, valores = linha.strip().partition(": ")
        if etapa == "transicao":
            transicoes.append([float(instante) for instante in valores.split()[1:]])
        elif etapa == "custo_transicao":
            custos.append(valores)
        elif etapa == "coberta":
            fps, _, longos = orca.fluidez_das_transicoes(transicoes)
            medidas["quadros por segundo"].append(fps)
            medidas["intervalos longos"].append(longos)
            anotar_custos(custos, medidas)
            return
    raise SystemExit("FALHA: o programa saiu sem trocar de página")


def anotar_custos(custos: list[str], medidas: dict[str, list[float]]) -> None:
    partes = [tuple(map(float, par.split("/"))) for custo in custos for par in custo.split()]
    for posicao, thread in enumerate(("interface", "RenderThread")):
        tempos = sorted(parte[posicao] for parte in partes)
        medidas[f"ms na {thread}, mediana"].append(statistics.median(tempos))
        medidas[f"ms na {thread}, p95"].append(tempos[int(0.95 * (len(tempos) - 1))])


def main() -> None:
    nome, etapa, vezes, *vms = sys.argv[1:]
    medidas: dict[str, dict[str, list[float]]] = {vm: defaultdict(list) for vm in vms}
    for _ in range(int(vezes)):
        for vm in vms:
            pacote, *opcoes_da_vm = vm.partition("=")[2].split(",")
            rodar(nome, etapa, Path(pacote).resolve(), opcoes_da_vm, medidas[vm])
    for vm, valores in medidas.items():
        print(f"{nome}, {etapa}, {vm.partition('=')[0]}:")
        for medida, lidos in valores.items():
            todas = " ".join(f"{v:.2f}" for v in lidos)
            print(f"  {statistics.median(lidos):8.2f} {medida} ({todas})", flush=True)


if __name__ == "__main__":
    main()
