# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste das metas D1.3 a D1.5 do Degrau 1: a janela do app com o rótulo e o ícone do APK, a
hierarquia de Views desenhada pelo Skia na CPU e entregue à janela, e quadros só quando algo muda.

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDaJanelaNativa.kt sobre o
hello-kotlin.apk de scripts/compilar-hello-kotlin, numa Instalação nova, pelo lançador do pacote
(scripts/executar-art), com o processo-do-app: sem janela (a implementação da camada de hospedeiro
para os testes, buffers em memória comum) e com a janela nativa de teste do macOS (atrás das outras,
sem tomar o foco). Confere: a janela com o título "Hello Kotlin" e o ícone do APK; o que a janela
mostra, fotografado das camadas dela sem permissão nenhuma, contra a referência versionada do
tamanho dele em tests/degrau-1-app-kotlin-em-janela/referencias/ (720 x 1280 sem janela, o da tela
de escala 2; com a janela nativa, o tamanho segue a escala da tela principal do macOS: 360 x 640 em
escala 1, 720 x 1280 em escala 2), com a tolerância declarada no teste do Runtime; o texto, o botão
e o campo onde o layout os mediu; nenhum quadro com o app parado e a CPU do processo nesse repouso;
uma invalidação, um quadro; três no mesmo intervalo, um quadro; o encerramento com código 0. Com a
janela nativa, confere também que nenhum processo do teste vem para o primeiro plano (o usuário pode
trocar de app durante o teste). Sem sessão gráfica, o teste da janela nativa falha dizendo isso.
"""

from __future__ import annotations

import ctypes
import os
import re
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_vm_art import instalacao_de_teste, servicos_no_android

RAIZ = Path(__file__).resolve().parent.parent
APK = RAIZ / "saida" / "apps" / "hello-kotlin" / "hello-kotlin.apk"
REFERENCIAS = RAIZ / "tests" / "degrau-1-app-kotlin-em-janela" / "referencias"
PRAZO_S = 120
PARADO = "ok parado no Looper da thread principal"
INICIO_DO_REPOUSO = "repouso: início"
FIM_DO_REPOUSO = "repouso: fim"
# A CPU do processo nos últimos JANELA_DA_CPU_S segundos do repouso, pelo proc_pid_rusage do macOS
# (o ps arredonda o tempo de CPU a 10 ms, e um tique a mais em 5 s dava 0,20%). Parado, o processo
# não tem trabalho periódico: medido por thread, segundo a segundo, por 60 s
# (docs/medicoes/degrau-1.md), só há trabalho de uma vez só da abertura. O limite de 0,1% em 10 s
# pega qualquer trabalho periódico de 1 ms por segundo ou mais e tolera um desses despertares; o
# Monitor de Atividade mostra 0,0%. O repouso é de 20 s sem janela e de 25 s com a janela nativa,
# e a CPU é medida no fim dele, por causa do que roda no começo: com a janela nativa, o macOS mede
# a abertura do app (libapp_launch_measurement) num temporizador da fila principal nos primeiros 10
# a 12 s depois de o processo abrir a janela, enquanto o app não fica ativo, que é o caso da janela
# de teste; nos dois casos, a limpeza do heap que o ART agenda depois de uma coleta
# (Heap::HeapTrimTask, no HeapTaskDaemon) e a saída da thread de reserva do AsyncTask, 3 s depois do
# último trabalho.
CPU_EM_REPOUSO_MAXIMA = 0.001
JANELA_DA_CPU_S = 10


def saida_esperada(janela: str, repouso_s: int) -> list[str]:
    return [
        re.escape("ok Activity retomada e ociosa: apkruntime.hello.MainActivity"),
        janela,
        r"ok o que a janela mostra: (\d+x\d+), igual à referência hello-kotlin-\1\.png "
        r"\(\d+ pixels além de 2 níveis, maior diferença \d+\)",
        r'ok texto "Olá do APK Runtime" desenhado na caixa medida \d+x\d+: tinta em toda a linha, '
        r"\d+% dos pixels",
        r"ok botão desenhado na caixa do layout \d+x\d+",
        r"ok campo desenhado na caixa do layout \d+x\d+",
        re.escape("ok abaixo das Views, só o fundo da janela"),
        re.escape(INICIO_DO_REPOUSO),
        re.escape(FIM_DO_REPOUSO),
        re.escape(f"ok parado {repouso_s} s: nenhum quadro novo"),
        re.escape("ok uma invalidação, um quadro"),
        re.escape("ok três invalidações no mesmo intervalo, um quadro"),
        "ok quadro que não sai: aplicadas as transações até ele, e as seguintes esperam",
        re.escape(PARADO),
        re.escape("ok encerrando a pedido do teste: encerrar"),
    ]


def app_em_primeiro_plano() -> int | None:
    """O pid do app em primeiro plano, pelo lsappinfo do macOS (sem permissão de privacidade).
    Nenhum está quando o da frente acaba de sair ou a sessão está no fim: o lsappinfo responde
    [ NULL ], ou nada."""
    frente = subprocess.run(
        ["lsappinfo", "front"], capture_output=True, text=True, check=True
    ).stdout.strip()
    pid = subprocess.run(
        ["lsappinfo", "info", "-only", "pid", frente], capture_output=True, text=True, check=True
    ).stdout.strip()
    numero = pid.rpartition("=")[2]
    return int(numero) if numero.isdigit() else None


class _UsoV0(ctypes.Structure):
    _fields_ = [
        ("uuid", ctypes.c_uint8 * 16),
        ("tempo_de_usuario", ctypes.c_uint64),
        ("tempo_de_sistema", ctypes.c_uint64),
        ("resto", ctypes.c_uint64 * 8),
    ]


class _BaseDeTempo(ctypes.Structure):
    _fields_ = [("numerador", ctypes.c_uint32), ("denominador", ctypes.c_uint32)]


_LIBC = ctypes.CDLL("/usr/lib/libSystem.B.dylib")
_BASE = _BaseDeTempo()
_LIBC.mach_timebase_info(ctypes.byref(_BASE))


def cpu_por_processo(grupo: int) -> dict[int, float]:
    """O tempo de CPU de cada processo do grupo, em segundos, pelo proc_pid_rusage (as unidades do
    relógio absoluto do Mach, convertidas pela base de tempo)."""
    tempos = {}
    for pid in pids_do_grupo(grupo):
        uso = _UsoV0()
        if _LIBC.proc_pid_rusage(pid, 0, ctypes.byref(uso)) == 0:
            total = uso.tempo_de_usuario + uso.tempo_de_sistema
            tempos[pid] = total * _BASE.numerador / _BASE.denominador / 1e9
    return tempos


def segundos_de_cpu(grupo: int) -> float:
    """O tempo de CPU somado dos processos do grupo."""
    return sum(cpu_por_processo(grupo).values())


def pids_do_grupo(grupo: int) -> set[int]:
    saida = subprocess.run(
        ["pgrep", "-g", str(grupo)], capture_output=True, text=True, check=False
    ).stdout
    return {int(pid) for pid in saida.split()}


class Execucao:
    def __init__(
        self,
        codigo: int,
        linhas: list[str],
        cpu_em_repouso: float,
        cpu_no_fim_do_repouso: float,
        frentes: set[int],
    ):
        self.codigo = codigo
        self.linhas = linhas
        self.cpu_em_repouso = cpu_em_repouso
        self.cpu_no_fim_do_repouso = cpu_no_fim_do_repouso
        self.frentes = frentes


def fracao(inicio: tuple[float, float], fim: tuple[float, float]) -> float:
    (t0, c0), (t1, c1) = inicio, fim
    return (c1 - c0) / (t1 - t0)


def executar(argumentos: list[str], erros: Path, repouso_s: int) -> Execucao:
    """Roda scripts/executar-art até o teste parar no Looper, mede a CPU do grupo de processos no
    repouso inteiro e nos últimos JANELA_DA_CPU_S segundos dele, anota a cada linha se o app em
    primeiro plano é um processo do teste, pede o encerramento e devolve o resultado."""
    with (
        erros.open("w", encoding="utf-8") as saida_de_erros,
        subprocess.Popen(
            [str(RAIZ / "scripts" / "executar-art"), *argumentos],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=saida_de_erros,
            start_new_session=True,
        ) as processo,
    ):
        assert processo.stdin is not None and processo.stdout is not None
        linhas: list[str] = []
        frentes: set[int] = set()
        cpu = {}
        medir_em = None
        prazo = time.monotonic() + PRAZO_S
        pendente = b""
        try:
            while PARADO not in linhas:
                agora = time.monotonic()
                restante = prazo - agora
                if restante <= 0:
                    raise TimeoutError(f"prazo de {PRAZO_S} s vencido antes de: {PARADO}")
                if medir_em is not None and agora >= medir_em:
                    cpu["fim do repouso"] = (agora, segundos_de_cpu(processo.pid))
                    medir_em = None
                espera = restante if medir_em is None else min(restante, medir_em - agora)
                prontos, _, _ = select.select([processo.stdout], [], [], espera)
                if not prontos:
                    continue
                bloco = os.read(processo.stdout.fileno(), 65536)
                if not bloco:
                    break
                pendente += bloco
                *completas, pendente = pendente.split(b"\n")
                for linha in (c.decode("utf-8") for c in completas):
                    linhas.append(linha)
                    if linha in (INICIO_DO_REPOUSO, FIM_DO_REPOUSO):
                        cpu[linha] = (time.monotonic(), segundos_de_cpu(processo.pid))
                    if linha == FIM_DO_REPOUSO:
                        processo.stdin.write(b"medido\n")
                        processo.stdin.flush()
                    if linha == INICIO_DO_REPOUSO:
                        medir_em = cpu[linha][0] + repouso_s - JANELA_DA_CPU_S
                if (frente := app_em_primeiro_plano()) in pids_do_grupo(processo.pid):
                    frentes.add(frente)
            if PARADO in linhas:
                processo.stdin.write(b"encerrar\n")
                processo.stdin.flush()
            processo.stdin.close()
            resto = processo.stdout.read()
            codigo = processo.wait(timeout=PRAZO_S)
        except (TimeoutError, subprocess.TimeoutExpired):
            os.killpg(processo.pid, signal.SIGKILL)
            processo.wait()
            raise
        linhas += (pendente + resto).decode("utf-8").splitlines()
        inteiro = fim = float("nan")
        if INICIO_DO_REPOUSO in cpu and FIM_DO_REPOUSO in cpu:
            inteiro = fracao(cpu[INICIO_DO_REPOUSO], cpu[FIM_DO_REPOUSO])
            if "fim do repouso" in cpu:
                fim = fracao(cpu["fim do repouso"], cpu[FIM_DO_REPOUSO])
        return Execucao(codigo, linhas, inteiro, fim, frentes)


class Janela(unittest.TestCase):
    def rodar(self, modo: str, repouso_s: int) -> tuple[Execucao, str, Path]:
        if not APK.is_file():
            self.fail(f"{APK} ausente: rode scripts/compilar-hello-kotlin")
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        raizes, classpath = servicos_no_android()
        quadro = pasta / "saida"
        quadro.mkdir()
        execucao = executar(
            [
                *raizes,
                "--raiz-leitura",
                f"/data/local/tmp/referencias={REFERENCIAS}",
                "--raiz",
                f"/data/local/tmp/saida={quadro}",
                *instalacao_de_teste(pasta / "instalacao", APK),
                "--framework",
                modo,
                "-Xmx128m",
                "-cp",
                classpath,
                "apkruntime.servicos.TestesDaJanelaNativa",
                "/data/app/apkruntime.hello/base.apk",
                "/data/local/tmp/referencias",
                "/data/local/tmp/saida",
                str(repouso_s),
            ],
            pasta / "erros.txt",
            repouso_s,
        )
        return execucao, (pasta / "erros.txt").read_text(encoding="utf-8"), quadro

    def conferir(self, execucao: Execucao, log: str, esperado: list[str]) -> None:
        contexto = "\n".join(execucao.linhas) + "\n" + log[-3000:]
        self.assertEqual(execucao.codigo, 0, contexto)
        self.assertEqual(len(execucao.linhas), len(esperado), contexto)
        for linha, padrao in zip(execucao.linhas, esperado):
            self.assertRegex(linha, f"^{padrao}$", contexto)
        self.assertLessEqual(
            execucao.cpu_no_fim_do_repouso,
            CPU_EM_REPOUSO_MAXIMA,
            f"CPU nos últimos {JANELA_DA_CPU_S} s do repouso: {execucao.cpu_no_fim_do_repouso:.2%}",
        )

    def test_sem_janela(self) -> None:
        execucao, log, _ = self.rodar("--sem-janela", 20)
        self.conferir(
            execucao,
            log,
            saida_esperada(
                r'ok janela: sem janela: título "Hello Kotlin", ícone de \d+ bytes, conteúdo de '
                r"360x640 pontos, escala 2, fundo #ff[0-9a-f]{6}, visível",
                20,
            ),
        )
        print(
            f"medida: CPU sem janela: {execucao.cpu_em_repouso:.2%} no repouso de 20 s, "
            f"{execucao.cpu_no_fim_do_repouso:.2%} nos últimos {JANELA_DA_CPU_S} s",
            file=sys.stderr,
        )

    def test_janela_nativa_de_teste(self) -> None:
        execucao, log, _ = self.rodar("--janela-de-teste", 25)
        if any("a sessão não tem interface gráfica" in linha for linha in log.splitlines()):
            self.fail("sessão sem interface gráfica: o teste da janela nativa não roda aqui")
        self.conferir(
            execucao,
            log,
            saida_esperada(
                r'ok janela: janela do macOS: título "Teste do APK Runtime: Hello Kotlin", '
                r"ícone de 256x256 pontos, conteúdo de 360x640 pontos \(mínimo de 240x320\), "
                r"escala \d+(\.\d+)?, fundo #ff[0-9a-f]{6}, visível, opacidade 0, "
                r"sem o mouse do usuário",
                25,
            ),
        )
        self.assertEqual(
            execucao.frentes,
            set(),
            "um processo do teste veio para o primeiro plano: a janela tomou o foco",
        )
        print(
            f"medida: CPU com a janela nativa: {execucao.cpu_em_repouso:.2%} no repouso de 25 s, "
            f"{execucao.cpu_no_fim_do_repouso:.2%} nos últimos {JANELA_DA_CPU_S} s",
            file=sys.stderr,
        )


if __name__ == "__main__":
    unittest.main()
