# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A abertura e a memória do hello-kotlin e do Orca Mobile com dois pacotes do Runtime que só
diferem no framework.jar (DI.11). As aberturas são alternadas, para a carga da máquina pesar igual
nos dois. A janela é a de teste, que não aparece, e as Instalações são temporárias.

  medir_framework.py ANTES DEPOIS ABERTURAS_QUENTES ABERTURAS_DE_COPIA_NOVA RODADAS_DE_MEMORIA

A abertura quente é a de um pacote que já abriu. A de cópia nova é a primeira de uma cópia do pacote
e da Instalação, que o macOS ainda não conferiu. A memória é a pegada física de todos os processos
do app, 30 s depois da tela completa."""

from __future__ import annotations

import os
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "degrau-5-orca-tela-inicial"))

import medir_degrau_5
from teste_janela import APK

medicao = medir_degrau_5.medicao
HELLO = medicao.App(
    APK,
    "apkruntime.hello",
    [("VM", "setting boot class path"), ("tela", "Activity.onResume")],
    "a Activity retomada",
)
APPS = {"hello-kotlin": HELLO, "Orca Mobile 0.0.78": medir_degrau_5.ORCA_MOBILE}
LADOS = ("antes", "depois")


def resumo(valores: list[float], unidade: str) -> str:
    casas = 2 if unidade == "s" else 1
    return (
        f"mediana {statistics.median(valores):.{casas}f} {unidade} "
        f"({min(valores):.{casas}f} a {max(valores):.{casas}f}, {len(valores)} vezes)"
    )


def mostrar(titulo: str, medidas: dict[str, list[float]], unidade: str) -> None:
    print(titulo)
    for lado in LADOS:
        print(f"  {lado:7}{resumo(medidas[lado], unidade)}")
    antes, depois = (statistics.median(medidas[lado]) for lado in LADOS)
    print(f"  diferença das medianas: {100 * (depois / antes - 1):+.1f}%", flush=True)


def alternados(vezes: int) -> list[str]:
    return [lado for vez in range(vezes) for lado in (LADOS if vez % 2 else LADOS[::-1])]


def quente(app: medicao.App, pacotes: dict[str, Path], pasta: Path, vezes: int) -> dict:
    medidas: dict[str, list[float]] = {lado: [] for lado in LADOS}
    for lado in LADOS:
        medicao.instalar(app, pacotes[lado], pasta / lado)
        medicao.abrir(app, pacotes[lado], pasta / lado, pasta / "log.txt")
    for lado in alternados(vezes):
        fases = medicao.abrir(app, pacotes[lado], pasta / lado, pasta / "log.txt")
        medidas[lado].append(fases[-1])
    return medidas


def de_copia_nova(app: medicao.App, pacotes: dict[str, Path], pasta: Path, vezes: int) -> dict:
    medidas: dict[str, list[float]] = {lado: [] for lado in LADOS}
    for vez, lado in enumerate(alternados(vezes)):
        copia, raiz = pasta / f"pacote-{vez}", pasta / f"nova-{vez}"
        subprocess.run(["cp", "-cR", str(pacotes[lado]), str(copia)], check=True)
        medicao.instalar(app, copia, raiz)
        medidas[lado].append(medicao.abrir(app, copia, raiz, pasta / "log.txt")[-1])
        shutil.rmtree(copia)
    return medidas


def memoria(pacotes: dict[str, Path], pasta: Path, vezes: int) -> dict:
    """Os quatro casos ao mesmo tempo: a pegada de um processo não depende dos outros."""
    medidas = {nome: {lado: [] for lado in LADOS} for nome in APPS}
    for _ in range(vezes):
        abertos = []
        for nome, app in APPS.items():
            for lado in LADOS:
                medicao.PACOTE_DO_RUNTIME = pacotes[lado]
                log = pasta / f"{lado}-{app.pacote}.txt"
                processo = medicao.lancar(app, pasta / lado, log, *app.opcoes)
                abertos.append((nome, lado, app, log, processo))
        limite = time.monotonic() + medicao.PRAZO_S
        for nome, lado, app, log, _ in abertos:
            while app.fases[-1][1] not in log.read_text(encoding="utf-8", errors="replace"):
                if time.monotonic() > limite:
                    raise SystemExit(f"FALHA: {nome} ({lado}) não abriu")
                time.sleep(0.1)
        time.sleep(medicao.ESTABILIZAR_S)
        for nome, lado, _, _, processo in abertos:
            pids = medicao.pids_do_grupo(processo.pid)
            medidas[nome][lado].append(sum(medicao.uso(pid)[1] for pid in pids))
            os.kill(medicao.processo_do_app(processo.pid), signal.SIGTERM)
        for *_, processo in abertos:
            processo.communicate(timeout=medicao.PRAZO_S)
    return medidas


def main() -> None:
    pacotes = dict(zip(LADOS, (Path(p).resolve() for p in sys.argv[1:3])))
    quentes, novas, rodadas = map(int, sys.argv[3:6])
    for lado in LADOS:
        jar = pacotes[lado] / "system/framework/framework.jar"
        print(f"{lado}: framework.jar de {jar.stat().st_size} bytes")
    print(f"carga antes: {os.getloadavg()[0]:.1f}", flush=True)
    with tempfile.TemporaryDirectory() as nome_da_pasta:
        pasta = Path(nome_da_pasta).resolve()
        for nome, app in APPS.items():
            medidas = quente(app, pacotes, pasta, quentes)
            mostrar(f"{nome}, abertura quente até {app.tela_completa}", medidas, "s")
        for nome, app in APPS.items():
            medidas = de_copia_nova(app, pacotes, pasta, novas)
            mostrar(f"{nome}, primeira abertura de uma cópia nova", medidas, "s")
        for nome, medidas in memoria(pacotes, pasta, rodadas).items():
            mostrar(f"{nome}, pegada física 30 s depois", medidas, "MB")
    print(f"carga depois: {os.getloadavg()[0]:.1f}")


if __name__ == "__main__":
    main()
