# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Memória e repouso do processo do app (medir-memoria-e-repouso.sh): de onde vem a memória
residente e quem acorda o processo parado. Por execução, da VM (o processo do grupo com a maior
pegada física): a memória residente e a pegada física quando o programa para no Looper e no fim do
repouso, e o pico da pegada na vida do processo, pelo proc_pid_rusage; e o tempo de CPU de cada
thread no repouso, amostrado a cada segundo pelo proc_pidinfo (resolução de 1 us), com o segundo em
que cada uma rodou. Na última execução, os arquivos mapeados residentes, pelo vmmap. Recebe o número
de execuções, os segundos de repouso e, depois de "--", o comando."""

from __future__ import annotations

import ctypes
import os
import re
import select
import statistics
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

from teste_janela import pids_do_grupo

PARADO = b"ok parado no Looper da thread principal"
PRAZO_S = 120
MB = 1048576
LISTAR_THREADS = 6
INFORMAR_THREAD = 5
# Índices dos campos de 64 bits do rusage_info_v4, depois do uuid (sys/resource.h).
RESIDENTE = 6
PEGADA = 7
PICO_DA_PEGADA = 28
INSTRUCOES = 29


class UsoV4(ctypes.Structure):
    _fields_ = [("uuid", ctypes.c_uint8 * 16), ("campos", ctypes.c_uint64 * 35)]


class InformacaoDaThread(ctypes.Structure):
    _fields_ = [
        ("usuario_ns", ctypes.c_uint64),
        ("sistema_ns", ctypes.c_uint64),
        ("resto", ctypes.c_int32 * 8),
        ("nome", ctypes.c_char * 64),
    ]


LIBC = ctypes.CDLL("/usr/lib/libSystem.B.dylib")


def uso(pid: int) -> tuple[float, float, float]:
    """Residente, pegada física e pico da pegada, em MB."""
    lido = UsoV4()
    if LIBC.proc_pid_rusage(pid, 4, ctypes.byref(lido)) != 0:
        return 0.0, 0.0, 0.0
    c = lido.campos
    return c[RESIDENTE] / MB, c[PEGADA] / MB, c[PICO_DA_PEGADA] / MB


def instrucoes(pids: set[int]) -> int:
    """As instruções que os processos executaram desde o início de cada um. Ao contrário do tempo de
    CPU, não mudam com a frequência do núcleo."""
    total = 0
    for pid in pids:
        lido = UsoV4()
        if LIBC.proc_pid_rusage(pid, 4, ctypes.byref(lido)) == 0:
            total += lido.campos[INSTRUCOES]
    return total


def cpu_por_thread(pid: int) -> dict[tuple[int, str], int]:
    """Tempo de CPU em ns de cada thread, pela identificação e pelo nome dela. A primeira da lista é
    a principal do processo; as outras sem nome são as que o libdispatch cria."""
    identificadores = (ctypes.c_uint64 * 256)()
    bytes_lidos = LIBC.proc_pidinfo(
        pid, LISTAR_THREADS, ctypes.c_uint64(0), identificadores, ctypes.sizeof(identificadores)
    )
    tempos = {}
    for posicao, identificador in enumerate(identificadores[: bytes_lidos // 8]):
        info = InformacaoDaThread()
        tamanho = ctypes.sizeof(info)
        lido = LIBC.proc_pidinfo(
            pid, INFORMAR_THREAD, ctypes.c_uint64(identificador), ctypes.byref(info), tamanho
        )
        if lido == tamanho:
            sem_nome = "(principal)" if posicao == 0 else "(libdispatch)"
            nome = info.nome.decode("utf-8", "replace") or sem_nome
            tempos[identificador, nome] = info.usuario_ns + info.sistema_ns
    return tempos


def esperar_parar(processo: subprocess.Popen) -> None:
    assert processo.stdout
    lido = b""
    prazo = time.monotonic() + PRAZO_S
    while PARADO not in lido:
        prontos, _, _ = select.select([processo.stdout], [], [], prazo - time.monotonic())
        bloco = os.read(processo.stdout.fileno(), 65536) if prontos else b""
        if not bloco:
            processo.kill()
            raise SystemExit(f"FALHA: sem '{PARADO.decode()}'")
        lido += bloco


def observar_repouso(pid: int, repouso_s: int) -> tuple[dict[str, list[tuple[int, float]]], float]:
    """Por nome de thread, os segundos em que ela rodou e os ms de CPU; e o total em ms."""
    rodaram: dict[str, list[tuple[int, float]]] = defaultdict(list)
    antes = cpu_por_thread(pid)
    total = 0.0
    inicio = time.monotonic()
    for segundo in range(1, repouso_s + 1):
        time.sleep(max(0.0, inicio + segundo - time.monotonic()))
        agora = cpu_por_thread(pid)
        for (identificador, nome), tempo in agora.items():
            gasto = (tempo - antes.get((identificador, nome), 0)) / 1e6
            if gasto > 0:
                rodaram[nome].append((segundo, gasto))
                total += gasto
        antes = agora
    return rodaram, total


def arquivos_mapeados(pid: int) -> list[tuple[float, str]]:
    """Residente em MB por arquivo mapeado, do maior ao menor, pelo vmmap."""
    unidade = {"K": 1 / 1024, "M": 1.0, "G": 1024.0}
    saida = subprocess.run(["vmmap", str(pid)], capture_output=True, text=True, check=True).stdout
    por_arquivo: dict[str, float] = defaultdict(float)
    regiao = re.compile(r"^mapped file .*?\[\s*\S+\s+([\d.]+)([KMG])\s.*?(/\S.*)$", re.M)
    for tamanho, letra, caminho in regiao.findall(saida):
        por_arquivo[Path(caminho).name] += float(tamanho) * unidade[letra]
    return sorted(((mb, nome) for nome, mb in por_arquivo.items() if mb >= 0.1), reverse=True)


def executar(comando: list[str], repouso_s: int, com_arquivos: bool) -> dict[str, float]:
    with subprocess.Popen(
        comando,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    ) as processo:
        esperar_parar(processo)
        pid = max(pids_do_grupo(processo.pid), key=lambda p: uso(p)[1])
        residente, pegada, _ = uso(pid)
        rodaram, total = observar_repouso(pid, repouso_s)
        residente_no_fim, pegada_no_fim, pico = uso(pid)
        print(
            f"  ao parar: {residente:.1f} MB residentes, {pegada:.1f} MB de pegada; depois de "
            f"{repouso_s} s: {residente_no_fim:.1f} e {pegada_no_fim:.1f} MB; pico da pegada "
            f"{pico:.1f} MB; CPU no repouso {total:.1f} ms"
        )
        for nome, vezes in sorted(rodaram.items(), key=lambda x: -sum(ms for _, ms in x[1])):
            quando = ", ".join(f"{s} s: {ms:.2f}" for s, ms in vezes[:12])
            resto = f" e mais {len(vezes) - 12} s" if len(vezes) > 12 else ""
            print(f"    {nome}: {sum(ms for _, ms in vezes):.2f} ms ({quando}{resto})")
        if com_arquivos:
            for mb, nome in arquivos_mapeados(pid):
                print(f"    mapeado residente: {mb:.1f} MB de {nome}")
        processo.communicate(b"encerrar\n", timeout=PRAZO_S)
    return {
        "residente ao parar": residente,
        "pegada ao parar": pegada,
        "residente no fim": residente_no_fim,
        "pegada no fim": pegada_no_fim,
        "pico da pegada": pico,
    }


def main() -> None:
    execucoes, repouso_s = int(sys.argv[1]), int(sys.argv[2])
    comando = sys.argv[sys.argv.index("--") + 1 :]
    medidas = [executar(comando, repouso_s, i == execucoes - 1) for i in range(execucoes)]
    mediana = {k: statistics.median(m[k] for m in medidas) for k in medidas[0]}
    print("  mediana: " + "; ".join(f"{k} {v:.1f} MB" for k, v in mediana.items()), flush=True)


if __name__ == "__main__":
    main()
