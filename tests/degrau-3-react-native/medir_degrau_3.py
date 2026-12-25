# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medições do Degrau 3 (medir-degrau-3.sh, medir-abertura-a-frio.sh): os cinco campos de
docs/qualidade.md com o rn-template, na janela nativa de teste.

  medir_degrau_3.py abertura EXECUCOES [--copia-nova | --raiz PASTA]   da linha de comando ao
      primeiro quadro com o React Native, com o tempo de cada fase, pelo caminho do produto, sem
      código de teste no processo; com --copia-nova, cada execução é a primeira de uma cópia do
      pacote e da Instalação, cujos arquivos o sistema ainda não leu nem conferiu; com --raiz, a
      Instalação fica em PASTA, e instalar não aquece a execução seguinte
  medir_degrau_3.py uso     só a fluidez, e a CPU e os temporizadores com a janela coberta
  medir_degrau_3.py tudo    a abertura dos dois jeitos, a memória, a CPU parado (à vista e com a
      janela coberta), a fluidez e os processos residuais. A abertura do campo é a da cópia nova: a
      de depois de reiniciar a máquina é do medir-abertura-a-frio.sh

O marcador "primeiro quadro" é o do app, no quadro que mostra a tela do React Native: o teste de
integração confere por imagem que é ele, e não o primeiro da janela."""

from __future__ import annotations

import re
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "degrau-1-app-kotlin-em-janela"))

from memoria_e_repouso import instrucoes, observar_repouso, uso
from teste_janela import RAIZ, pids_do_grupo
from teste_vm_art import servicos_no_android

PACOTE_DO_RUNTIME = RAIZ / "saida" / "pacote"
MODO = "--janela-de-teste"
PRAZO_S = 90
ESTABILIZAR_S = 30
PARADO_S = 60
RESIDUAIS_S = 5
PERIODO_MS = 1000 / 60


@dataclass(frozen=True)
class App:
    """O app medido. Cada fase da abertura termina na linha do log que tem o texto dela, e a última
    é a da tela completa. `opcoes` são as da linha de comando, se o marcador dela é de um
    programa."""

    apk: Path
    pacote: str
    fases: list[tuple[str, str]]
    tela_completa: str
    opcoes: tuple[str, ...] = ()


FASES = [
    ("lançador e opções da VM", "setting boot class path"),
    ("VM criada", "Application private directory"),
    ("serviços falsos e leitura do APK", "Preloading /system/fonts"),
    ("Application até o SoLoader", "Initializing SoLoader"),
    ("bibliotecas do React Native e onCreate", "MainApplication.onCreate: fim"),
    ("Activity até pedir a tela", "startSurface(surfaceId = 0): Schedule"),
    ("ReactInstance e Hermes", "evaluateJavaScript()"),
    ("bundle", 'Running "RnTemplate"'),
    ("Fabric, layout e desenho: primeiro quadro", "RnTemplate: primeiro quadro"),
]
RN_TEMPLATE = App(
    RAIZ / "saida" / "apps" / "rn-template" / "rn-template.apk",
    "apkruntime.rntemplate",
    FASES,
    "o primeiro quadro com o React Native",
)
TEMPORIZADOR = re.compile(r"temporizador \d+: (\d+) ms")
TEMPORIZADOR_MS = 1000
HORA = re.compile(r"\d\d:\d\d:\d\d\.\d{3,6}")
# O glog das bibliotecas do app escreve a hora do app, que nos testes está em GMT (ADR 0041).
DO_GLOG = re.compile(r"[IWEF]\d{4} ")


def fases_do_log(log: str, inicio: float, fases: list[tuple[str, str]] = FASES) -> list[float]:
    """Os segundos de `inicio` (instante do relógio) ao fim de cada fase. O log só tem a hora: a
    data é a do começo, no fuso de quem escreveu a linha."""
    tempos = []
    for nome, marcador in fases:
        linha = next((linha for linha in log.splitlines() if marcador in linha), None)
        hora = linha and HORA.search(linha)
        if not hora:
            raise SystemExit(f"FALHA: sem o marcador de '{nome}': {marcador}")
        dia = datetime.fromtimestamp(inicio, timezone.utc if DO_GLOG.match(linha) else None)
        instante = datetime.combine(
            dia, datetime.strptime(hora[0], "%H:%M:%S.%f").time(), tzinfo=dia.tzinfo
        )
        tempos.append(instante.timestamp() - inicio)
    return tempos


def descrever_fases(
    execucoes: list[list[float]], fases: list[tuple[str, str]] = FASES
) -> list[str]:
    """A mediana do fim de cada fase e quanto ela acrescenta."""
    medianas = [statistics.median(fim) for fim in zip(*execucoes)]
    linhas = []
    for (nome, _), fim, antes in zip(fases, medianas, [0.0, *medianas]):
        linhas.append(f"  {fim * 1000:6.0f} ms  +{(fim - antes) * 1000:5.0f}  {nome}")
    return linhas


def primeiro_quadro(execucao: list[float]) -> float:
    return execucao[-1]


def fluidez(instantes_ms: list[float], duracao_ms: float) -> tuple[float, float, int]:
    """De uma lista com o instante de cada quadro entregue: quadros por segundo, o maior intervalo
    em ms e quantos intervalos passaram de um período e meio, que são quadros perdidos."""
    intervalos = [b - a for a, b in zip(instantes_ms, instantes_ms[1:])]
    perdidos = sum(1 for i in intervalos if i > 1.5 * PERIODO_MS)
    return len(instantes_ms) * 1000 / duracao_ms, max(intervalos, default=duracao_ms), perdidos


def custo(partes: list[tuple[float, float]]) -> str:
    """De uma lista com os ms de cada quadro na thread de interface e no RenderThread: a mediana e o
    percentil 95 de cada uma, e em quantos quadros cada uma passou do período da tela."""
    descricoes = []
    for nome, tempos in zip(("thread de interface", "RenderThread"), zip(*partes)):
        ordenados = sorted(tempos)
        p95 = ordenados[int(0.95 * (len(ordenados) - 1))]
        acima = sum(1 for tempo in tempos if tempo > PERIODO_MS)
        descricoes.append(
            f"{nome} {statistics.median(ordenados):.1f} ms (percentil 95: {p95:.1f}; "
            f"{acima} acima do período)"
        )
    return f"{len(partes)} quadros: {', '.join(descricoes)}"


def atrasos(log: str) -> list[int]:
    """Quanto cada temporizador do app passou do pedido, em ms."""
    return [int(ms) - TEMPORIZADOR_MS for ms in TEMPORIZADOR.findall(log)]


def campos(registro: dict[str, float]) -> list[tuple[str, str, str, bool]]:
    """Os cinco campos de docs/qualidade.md: nome, valor, meta e se bate."""
    fps = min(registro["fps_rolagem"], registro["fps_animacao"])
    return [
        ("Memória", f"{registro['pegada_mb']:.0f} MB", "até 700 MB", registro["pegada_mb"] <= 700),
        (
            "CPU parado",
            f"{registro['milhoes_de_instrucoes']:.1f} milhões de instruções por segundo "
            f"({registro['cpu_parado']:.2f}% de um núcleo)",
            "até 25 milhões",
            registro["milhoes_de_instrucoes"] <= 25,
        ),
        (
            "Abertura a frio, por uma cópia nova",
            f"{registro['abertura_s']:.2f} s",
            "até 3 s",
            registro["abertura_s"] <= 3,
        ),
        ("Fluidez", f"{fps:.1f} quadros por segundo", "60", round(fps) >= 60),
        ("Processos residuais", f"{registro['residuais']:.0f}", "0", registro["residuais"] == 0),
    ]


def comando_do_runtime(pacote: Path, raiz: Path, *argumentos: str) -> list[str]:
    return [str(pacote / "apk-runtime"), "--raiz", str(raiz), *argumentos]


def instalar(app: App, pacote: Path, raiz: Path) -> None:
    subprocess.run(
        comando_do_runtime(pacote, raiz, "instalar", str(app.apk)), check=True, capture_output=True
    )


def processo_do_app(grupo: int) -> int:
    """A VM, que é o processo do grupo com a maior pegada."""
    return max(pids_do_grupo(grupo), key=lambda pid: uso(pid)[1])


def abrir(app: App, pacote: Path, raiz: Path, log: Path) -> list[float]:
    with log.open("w", encoding="utf-8") as saida:
        inicio = time.time()
        with subprocess.Popen(
            comando_do_runtime(pacote, raiz, "executar", app.pacote, MODO, *app.opcoes),
            stdin=subprocess.DEVNULL,
            stdout=saida,
            stderr=saida,
            start_new_session=True,
        ) as processo:
            while app.fases[-1][1] not in log.read_text(encoding="utf-8", errors="replace"):
                if time.time() - inicio > PRAZO_S or processo.poll() is not None:
                    raise SystemExit(f"FALHA: o app não abriu:\n{log.read_text()[-3000:]}")
                time.sleep(0.02)
            subprocess.run(["kill", "-TERM", str(processo_do_app(processo.pid))], check=True)
            processo.wait(timeout=PRAZO_S)
    return fases_do_log(log.read_text(encoding="utf-8", errors="replace"), inicio, app.fases)


def medir_abertura(
    app: App, execucoes: int, copia_nova: bool, instalacoes: Path | None = None
) -> float:
    medidas = []
    with tempfile.TemporaryDirectory() as pasta:
        for vez in range(1, execucoes + 1):
            pacote, raiz = PACOTE_DO_RUNTIME, instalacoes or Path(pasta) / "Instalacoes"
            if copia_nova:
                pacote, raiz = Path(pasta) / f"pacote-{vez}", Path(pasta) / f"instalacoes-{vez}"
                subprocess.run(["cp", "-cR", str(PACOTE_DO_RUNTIME), str(pacote)], check=True)
            if not (raiz / app.pacote).exists():
                instalar(app, pacote, raiz)
            medidas.append(abrir(app, pacote, raiz, Path(pasta) / "log.txt"))
            print(f"  execução {vez}: {primeiro_quadro(medidas[-1]):.2f} s", flush=True)
            if copia_nova:
                shutil.rmtree(pacote)
    print("\n".join(descrever_fases(medidas, app.fases)))
    mediana = statistics.median(map(primeiro_quadro, medidas))
    print(f"  mediana até {app.tela_completa}: {mediana:.2f} s")
    return mediana


def lancar(app: App, raiz: Path, log: Path, *opcoes: str) -> subprocess.Popen[str]:
    with log.open("w", encoding="utf-8") as erros:
        return subprocess.Popen(
            comando_do_runtime(PACOTE_DO_RUNTIME, raiz, "executar", app.pacote, MODO, *opcoes),
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=erros,
            text=True,
            encoding="utf-8",
            start_new_session=True,
        )


def medir_parado(app: App, raiz: Path, log: Path) -> dict[str, float]:
    """A memória e a CPU com o app à vista, aberto como na abertura, e os processos que sobram."""
    processo = lancar(app, raiz, log, *app.opcoes)
    limite = time.monotonic() + PRAZO_S
    while app.fases[-1][1] not in log.read_text(encoding="utf-8", errors="replace"):
        if time.monotonic() > limite:
            raise SystemExit("FALHA: o app não abriu")
        time.sleep(0.1)
    vm = processo_do_app(processo.pid)
    time.sleep(ESTABILIZAR_S)
    pegada = sum(uso(pid)[1] for pid in pids_do_grupo(processo.pid))
    pids = pids_do_grupo(processo.pid)
    antes = instrucoes(pids)
    threads, total_ms = observar_repouso(vm, PARADO_S)
    executadas = instrucoes(pids) - antes
    subprocess.run(["kill", "-TERM", str(vm)], check=True)
    processo.wait(timeout=PRAZO_S)
    time.sleep(RESIDUAIS_S)
    por_thread = {nome: sum(ms for _, ms in rodou) for nome, rodou in threads.items()}
    maior = max(por_thread, key=por_thread.__getitem__, default="nenhuma")
    print(
        f"  CPU à vista por thread: {maior} com {por_thread.get(maior, 0):.0f} de {total_ms:.0f} ms"
    )
    return {
        "pegada_mb": pegada,
        "cpu_parado": total_ms / PARADO_S / 10,
        "milhoes_de_instrucoes": executadas / PARADO_S / 1e6,
        "residuais": len(pids_do_grupo(processo.pid)),
    }


def medir_em_uso(raiz: Path, log: Path) -> dict[str, float]:
    """A fluidez e a CPU com a janela coberta, com o programa MedicaoDoRnTemplate.kt."""
    servicos, classpath = servicos_no_android()
    processo = lancar(
        RN_TEMPLATE,
        raiz,
        log,
        *(*servicos, "--", "-cp", classpath, "apkruntime.servicos.MedicaoDoRnTemplate"),
        f"/data/app/{RN_TEMPLATE.pacote}/base.apk",
    )
    registro: dict[str, float] = {}
    assert processo.stdout
    for linha in processo.stdout:
        nome, _, valores = linha.strip().partition(": ")
        if nome in ("rolagem", "animacao"):
            duracao, *instantes = map(float, valores.split())
            fps, maior, perdidos = fluidez(instantes, duracao)
            registro[f"fps_{nome}"] = fps
            print(
                f"  {nome}: {fps:.1f} quadros por segundo em {duracao / 1000:.0f} s, maior "
                f"intervalo de {maior:.0f} ms, {perdidos} de mais de um período e meio",
                flush=True,
            )
        elif nome.startswith("custo_"):
            partes = [par.split("/") for par in valores.split()]
            print(f"    {custo([(float(ui), float(render)) for ui, render in partes])}", flush=True)
        elif nome == "coberta":
            _, total_ms = observar_repouso(processo_do_app(processo.pid), PARADO_S)
            registro["cpu_coberta"] = total_ms / PARADO_S / 10
    if processo.wait(timeout=PRAZO_S) != 0:
        raise SystemExit(f"FALHA: o programa saiu com erro:\n{log.read_text()[-3000:]}")
    atraso = atrasos(log.read_text(encoding="utf-8", errors="replace"))
    if not atraso:
        raise SystemExit("FALHA: nenhum temporizador disparou com a janela coberta")
    print(
        f"  temporizador de {TEMPORIZADOR_MS} ms com a janela coberta, {len(atraso)} vezes: atraso "
        f"mediano de {statistics.median(atraso):.0f} ms, de {min(atraso)} a {max(atraso)} ms"
    )
    return registro


def medir_tudo(app: App, em_uso: Callable[[Path, Path], dict[str, float]]) -> None:
    print("Abertura com os arquivos na memória do sistema, 5 execuções:")
    quente = medir_abertura(app, 5, copia_nova=False)
    print("Primeira execução de uma cópia nova do Runtime e da Instalação, 3 execuções:")
    fria = medir_abertura(app, 3, copia_nova=True)
    with tempfile.TemporaryDirectory() as pasta:
        raiz, log = Path(pasta) / "Instalacoes", Path(pasta) / "log.txt"
        instalar(app, PACOTE_DO_RUNTIME, raiz)
        print("Parado, à vista:", flush=True)
        registro = medir_parado(app, raiz, log)
        print("Em uso, e parado com a janela coberta:", flush=True)
        registro |= em_uso(raiz, log)
    registro["abertura_s"] = fria
    print(f"  CPU parado com a janela coberta: {registro['cpu_coberta']:.2f}% de um núcleo")
    print(f"  abertura quente: {quente:.2f} s")
    print("Campos (docs/qualidade.md):")
    for nome, valor, meta, bate in campos(registro):
        print(f"  {nome}: {valor} (meta: {meta}; {'bate' if bate else 'NÃO BATE'})")


def principal(app: App, em_uso: Callable[[Path, Path], dict[str, float]], ajuda: str) -> None:
    signal.signal(signal.SIGQUIT, signal.SIG_DFL)
    if len(sys.argv) >= 3 and sys.argv[1] == "abertura":
        raiz = Path(sys.argv[4]).resolve() if sys.argv[3:4] == ["--raiz"] else None
        medir_abertura(app, int(sys.argv[2]), "--copia-nova" in sys.argv, raiz)
    elif sys.argv[1:] == ["tudo"]:
        medir_tudo(app, em_uso)
    elif sys.argv[1:] == ["uso"]:
        with tempfile.TemporaryDirectory() as pasta:
            instalar(app, PACOTE_DO_RUNTIME, Path(pasta) / "Instalacoes")
            uso_medido = em_uso(Path(pasta) / "Instalacoes", Path(pasta) / "log.txt")
        print(f"  CPU parado com a janela coberta: {uso_medido['cpu_coberta']:.2f}% de um núcleo")
    else:
        raise SystemExit(ajuda)


if __name__ == "__main__":
    principal(RN_TEMPLATE, medir_em_uso, __doc__ or "")
