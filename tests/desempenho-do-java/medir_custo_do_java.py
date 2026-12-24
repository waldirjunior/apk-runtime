# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Quantas instruções da máquina custa cada operação do Java no Runtime (CustoDoJava.kt), num app
parado, sem janela. As instruções vêm do proc_pid_rusage: não mudam com a frequência do processador
nem com a carga da máquina, e a porcentagem de CPU muda.

  medir_custo_do_java.py [PACOTE_DO_RUNTIME] [OPCAO_DA_VM...]"""

from __future__ import annotations

import ctypes
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "degrau-1-app-kotlin-em-janela"))

from memoria_e_repouso import LIBC, UsoV4
from teste_janela import RAIZ
from teste_vm_art import servicos_no_android

APK = RAIZ / "saida/apps/hello-kotlin/hello-kotlin.apk"
PACOTE = "apkruntime.hello"
INSTRUCOES = 29
CICLOS = 30
LEITURA_S = 0.2


def contadores(pid: int) -> tuple[int, int]:
    """Instruções e ciclos do processo até agora."""
    lido = UsoV4()
    if LIBC.proc_pid_rusage(pid, 4, ctypes.byref(lido)) != 0:
        raise SystemExit(f"FALHA: o processo {pid} terminou")
    return lido.campos[INSTRUCOES], lido.campos[CICLOS]


def processos_do_app(lancado: int) -> list[int]:
    """O comando e os descendentes dele."""
    pids, novos = [lancado], [lancado]
    while novos:
        filhos = subprocess.run(
            ["pgrep", "-P", ",".join(map(str, novos))], capture_output=True, text=True, check=False
        ).stdout
        novos = [int(pid) for pid in filhos.split()]
        pids += novos
    return pids


def processo_da_vm(lancado: int) -> int:
    """O processo do app que mais executou instruções: a VM."""
    return max(processos_do_app(lancado), key=lambda pid: contadores(pid)[0])


def main() -> None:
    pacote = Path(sys.argv[1]) if len(sys.argv) > 1 else RAIZ / "saida/pacote"
    comando = str(pacote / "apk-runtime")
    servicos, classpath = servicos_no_android()
    with tempfile.TemporaryDirectory() as pasta:
        subprocess.run(
            [comando, "--raiz", pasta, "instalar", str(APK)], check=True, capture_output=True
        )
        log = (Path(pasta) / "log.txt").open("w+", encoding="utf-8")
        processo = subprocess.Popen(
            [
                *(comando, "--raiz", pasta, "executar", PACOTE, "--sem-janela", *servicos),
                *("--", *sys.argv[2:], "-cp", classpath, "apkruntime.servicos.CustoDoJava"),
                f"/data/app/{PACOTE}/base.apk",
            ],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=log,
            text=True,
            start_new_session=True,
        )
        assert processo.stdout
        vm, antes, inicio = 0, (0, 0), 0.0
        print(f"{'operação':12} {'vezes':>9} {'instruções':>11} {'ciclos':>8} {'ns':>8}  por vez")
        for linha in processo.stdout:
            evento, nome, *vezes = linha.split()
            if evento == "inicio":
                vm = vm or processo_da_vm(processo.pid)
                antes, inicio = contadores(vm), time.perf_counter()
            else:
                depois, durou = contadores(vm), time.perf_counter() - inicio
                n = int(vezes[0])
                instrucoes, ciclos = (b - a for a, b in zip(antes, depois))
                print(
                    f"{nome:12} {n:9d} {instrucoes / n:11.0f} {ciclos / n:8.0f} "
                    f"{(durou - LEITURA_S) / n * 1e9:8.1f}",
                    flush=True,
                )
        if processo.wait(timeout=30) != 0:
            log.seek(0)
            raise SystemExit(f"FALHA: o programa saiu com erro:\n{log.read()[-3000:]}")


if __name__ == "__main__":
    main()
