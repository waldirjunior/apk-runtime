# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""O hello-webview parado e no fim, visto de fora (Degrau 4, D4.10): a memória e a CPU do processo
do app e dos auxiliares do CEF, e quanto tempo eles levam para acabar depois que a janela fecha.

  processos_do_webview.py EXECUCOES REPOUSO_S ARQUIVO_DE_ERROS PEDIDO -- COMANDO...

O comando abre o RoteiroDoWebView, que fecha a janela quando o arquivo PEDIDO aparece na pasta de
dados do app. A memória é a pegada física, a medida do projeto, com a residente ao lado como
informação; a CPU é a de todos os processos no repouso, depois de 5 s de folga para a limpeza que o
Chromium faz ao fim de uma carga.
"""

from __future__ import annotations

import ctypes
import re
import statistics
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

from teste_janela import cpu_por_processo, pids_do_grupo

FOLGA_S = 5
PRAZO_DO_FIM_S = 5
MB = 1048576
# Índices dos campos de 64 bits do rusage_info_v4, depois do uuid (sys/resource.h).
RESIDENTE, PEGADA, PICO_DA_PEGADA = 6, 7, 28


class UsoV4(ctypes.Structure):
    _fields_ = [("uuid", ctypes.c_uint8 * 16), ("campos", ctypes.c_uint64 * 35)]


LIBC = ctypes.CDLL("/usr/lib/libSystem.B.dylib")


@dataclass
class Memoria:
    residente: float
    pegada: float
    pico: float


def memoria(pid: int) -> Memoria:
    lido = UsoV4()
    if LIBC.proc_pid_rusage(pid, 4, ctypes.byref(lido)) != 0:
        raise ProcessLookupError(pid)
    return Memoria(*(lido.campos[i] / MB for i in (RESIDENTE, PEGADA, PICO_DA_PEGADA)))


def papeis(grupo: int) -> dict[int, str]:
    """O papel de cada processo do grupo; o que não é do app nem do CEF vem com o comando."""
    achados = {}
    for linha in subprocess.run(
        ["ps", "-ww", "-o", "pid=,command=", "-g", str(grupo)],
        capture_output=True,
        text=True,
        check=False,
    ).stdout.splitlines():
        pid, comando = linha.split(maxsplit=1)
        executavel = comando.split(maxsplit=1)[0].rpartition("/")[2]
        tipo = re.search(r"--(?:utility-sub-type|type)=(?!utility)(\S+)", comando)
        if executavel == "processo-do-app":
            achados[int(pid)] = "processo do app"
        elif tipo is not None:
            achados[int(pid)] = f"auxiliar {tipo[1].rpartition('.')[2]}"
        else:
            achados[int(pid)] = comando
    return achados


@dataclass
class Execucao:
    # Por papel, o processo no fim do repouso.
    processos: dict[str, Memoria]
    cpu: float
    fim_s: float


def executar(comando: list[str], repouso_s: int, erros: Path, pedido: Path) -> Execucao:
    """Roda o comando até a janela fechar; falha se ele falhar ou se sobrar processo."""
    pedido.unlink(missing_ok=True)
    with (
        erros.open("w", encoding="utf-8") as saida_de_erros,
        subprocess.Popen(
            comando,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=saida_de_erros,
            text=True,
            encoding="utf-8",
            start_new_session=True,
        ) as processo,
    ):
        assert processo.stdout
        for linha in processo.stdout:
            if linha == "ok parado\n":
                break
        else:
            raise SystemExit(f"FALHA: o app não ficou pronto\n{erros.read_text('utf-8')[-4000:]}")
        time.sleep(FOLGA_S)
        antes, inicio = cpu_por_processo(processo.pid), time.monotonic()
        time.sleep(repouso_s)
        depois, duracao = cpu_por_processo(processo.pid), time.monotonic() - inicio
        cpu = sum(t - antes.get(pid, 0) for pid, t in depois.items()) / duracao
        nomes = papeis(processo.pid)
        # O lançador é um processo de shell que só espera o do app.
        processos = {
            nomes.get(pid, f"processo {pid}, já fora"): m
            for pid in depois
            if (m := memoria(pid)).pegada > 5
        }
        pedido.touch()
        if processo.stdout.readline() != "ok fechando a janela\n":
            raise SystemExit(f"FALHA: o app parou antes\n{erros.read_text('utf-8')[-4000:]}")
        fechou = time.monotonic()
        while pids_do_grupo(processo.pid):
            processo.poll()
            if time.monotonic() - fechou > PRAZO_DO_FIM_S:
                sobra = sorted(papeis(processo.pid).values())
                raise SystemExit(f"FALHA: vivos {PRAZO_DO_FIM_S} s depois de fechar: {sobra}")
            time.sleep(0.02)
        fim_s = time.monotonic() - fechou
        if (codigo := processo.wait()) != 0:
            raise SystemExit(f"FALHA: código {codigo}\n{erros.read_text('utf-8')[-4000:]}")
    return Execucao(processos, cpu, fim_s)


def main() -> None:
    execucoes, repouso_s = int(sys.argv[1]), int(sys.argv[2])
    comando = sys.argv[sys.argv.index("--") + 1 :]
    erros, pedido = Path(sys.argv[3]), Path(sys.argv[4])
    feitas = [executar(comando, repouso_s, erros, pedido) for _ in range(execucoes)]
    for n, e in enumerate(feitas, 1):
        print(f"execução {n}: CPU parado {e.cpu:.2%}; todos os processos fora em {e.fim_s:.2f} s")
        for nome, m in sorted(e.processos.items(), key=lambda item: -item[1].pegada):
            print(
                f"  {nome}: {m.pegada:.1f} MB de pegada (pico {m.pico:.1f}), "
                f"{m.residente:.1f} MB residentes"
            )
    total = statistics.median(sum(m.pegada for m in e.processos.values()) for e in feitas)
    pico = statistics.median(sum(m.pico for m in e.processos.values()) for e in feitas)
    cpu = statistics.median(e.cpu for e in feitas)
    fim = statistics.median(e.fim_s for e in feitas)
    print(
        f"mediana: {total:.1f} MB de pegada somada, {pico:.1f} MB na soma dos picos, CPU parado "
        f"{cpu:.2%}, fim em {fim:.2f} s"
    )


if __name__ == "__main__":
    main()
