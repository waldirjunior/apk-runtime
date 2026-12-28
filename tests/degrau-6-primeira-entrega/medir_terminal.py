# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medição do terminal do Orca Mobile com uma sessão de agente (docs/medicoes/degrau-6.md): o que
cada atualização pequena da tela custa em CPU, em instruções e em quadros, e a pegada.

Pareia com o servidor de teste, abre o terminal e mede o app parado e com um programa que faz o
que um agente trabalhando faz: um indicador que gira e um contador que muda, na mesma linha, oito
vezes por segundo. Os quadros são contados em cada camada: os que a página pede, os entregues à
janela e as vezes em que as Views se desenharam. Leva cerca de dois minutos, e precisa da máquina
quieta.

  medir_terminal.py [VERSAO] [--janela 1200x800] [--escala 2] [--amostra ARQUIVO]
                    [--vm=OPCAO_DA_VM]..."""

from __future__ import annotations

import argparse
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "desempenho-do-java"))

import pareamento
from comparar import MB, ler
from memoria_e_repouso import cpu_por_thread
from orca_mobile import REFERENCIA, VERSOES, apk
from teste_janela import pids_do_grupo

ESTABILIZAR_S = 4
# Nos primeiros 30 s da página, uma thread de fundo do Chromium gasta até 600 milhões de instruções
# de uma vez, uma ou duas vezes, sem nada mudar na tela.
AQUECER_S = 30
MEDIR_S = 15
POR_SEGUNDO = 8
# Numa janela larga o app põe a lista à esquerda do terminal.
MEIO_DO_TERMINAL = 65
AGENTE = f"""\
use Time::HiRes qw(sleep);
$| = 1;
my @giro = map {{ chr }} 0x280b, 0x2819, 0x2839, 0x2838, 0x283c, 0x2834, 0x2826, 0x2827;
binmode STDOUT, ":utf8";
for my $n (0 .. $ARGV[0] * {POR_SEGUNDO}) {{
    my $s = $n / {POR_SEGUNDO};
    printf "\\r\\e[2K\\e[35m%s Trabalhando\\e[0m (%ds, %d tokens)", $giro[$n % 8], $s, $n * 13;
    sleep 1 / {POR_SEGUNDO};
}}
print "\\n";
"""
CONTAR_PEDIDOS = """\
window.pedidos = 0;
window.pedirQuadro ??= window.requestAnimationFrame;
window.requestAnimationFrame = (f) => { window.pedidos++; return window.pedirQuadro(f); };
document.getAnimations().map((a) => a.animationName ?? a.transitionProperty).join(",")"""
PEDIDOS = "window.pedidos"


def papel(pid: int) -> str:
    """O tipo do auxiliar do CEF, ou o começo do nome do executável."""
    linha = subprocess.run(
        ["/bin/ps", "-o", "command=", "-p", str(pid)], capture_output=True, text=True, check=True
    ).stdout
    if "--type=" in linha:
        return linha.partition("--type=")[2].split()[0]
    return Path(linha.partition(" --")[0].strip()).name


def medir(app: pareamento.App, oque: str, amostra: Path | None) -> None:
    app.script(CONTAR_PEDIDOS)
    pids = {pid: papel(pid) for pid in sorted(pids_do_grupo(app.grupo))}
    do_app = max(pids, key=lambda pid: ler(pid)["instrucoes"])
    quadros = [int(n) for n in app.fazer("quadros").split()]
    antes, antes_threads = {pid: ler(pid) for pid in pids}, cpu_por_thread(do_app)
    inicio = time.perf_counter()
    if amostra:
        subprocess.run(
            ["/usr/bin/sample", str(do_app), str(MEDIR_S - 3), "-file", str(amostra)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=True,
        )
    time.sleep(max(0.0, MEDIR_S - (time.perf_counter() - inicio)))
    durou = time.perf_counter() - inicio
    depois, depois_threads = {pid: ler(pid) for pid in pids}, cpu_por_thread(do_app)
    entregues, desenhos, _ = (
        (int(n) - m) / durou for n, m in zip(app.fazer("quadros").split(), quadros)
    )
    pedidos = int(app.script(PEDIDOS)) / durou
    print(
        f"\n{oque}: {pedidos:.1f} quadros pedidos pela página, {entregues:.1f} entregues à janela "
        f"e {desenhos:.1f} desenhos das Views por segundo; animações: {app.script(CONTAR_PEDIDOS)}"
    )
    for pid, nome in pids.items():
        gasto = {campo: depois[pid][campo] - antes[pid][campo] for campo in antes[pid]}
        cpu, milhoes = gasto["cpu"] / durou / 1e7, gasto["instrucoes"] / durou / 1e6
        ghz = gasto["ciclos"] / max(gasto["cpu"], 1)
        print(
            f"  {nome:14} {cpu:5.1f}% a {ghz:.2f} GHz, {milhoes:6.1f} milhões de instruções/s, "
            f"pegada {depois[pid]['pegada'] / MB:.0f} MB"
        )
    por_thread = [
        (100 * (cpu - antes_threads.get(chave, 0)) / durou / 1e9, chave[1])
        for chave, cpu in depois_threads.items()
    ]
    for cpu, nome in sorted(por_thread, reverse=True)[:9]:
        print(f"    {cpu:5.2f}% {nome}", flush=True)


class Medicao(pareamento.ComServidor):
    def rodar_medicao(self, versao: str, amostra: Path | None) -> None:
        self.orca.subir()
        self.orca.orca("repo", "add", "--path", self.orca.projeto)
        self.comando("instalar", str(apk(versao)))
        app = self.abrir(1)
        self.parear(app)
        app.fazer("esperar-na-pagina projeto", "tocar-na-pagina main")
        app.fazer("tocar-na-pagina New tab", "tocar-na-pagina Terminal")
        self.esperar_terminal(app)
        app.fazer(f"escala {OPCOES.escala}", f"tamanho {OPCOES.janela}")
        time.sleep(ESTABILIZAR_S)
        self.esperar_terminal(app, MEIO_DO_TERMINAL)
        time.sleep(AQUECER_S)
        medir(app, "parado", None)
        (self.orca.projeto / "agente.pl").write_text(AGENTE, encoding="utf-8")
        app.fazer(f"digitar clear; perl agente.pl {4 * MEDIR_S}", "tecla enter")
        time.sleep(ESTABILIZAR_S)
        medir(app, f"agente, {POR_SEGUNDO} atualizações por segundo", amostra)
        app.fazer("foto agente.png")
        pareamento.FOTOS.mkdir(parents=True, exist_ok=True)
        (pareamento.FOTOS / "agente.png").write_bytes((app.pasta / "agente.png").read_bytes())
        app.fazer("ctrl c")
        app.fechar()

    def runTest(self) -> None:
        self.rodar_medicao(OPCOES.versao, OPCOES.amostra)


if __name__ == "__main__":
    leitor = argparse.ArgumentParser()
    leitor.add_argument("versao", nargs="?", default=REFERENCIA, choices=VERSOES)
    leitor.add_argument("--janela", default="1200x800")
    leitor.add_argument("--escala", type=int, default=2)
    leitor.add_argument("--amostra", type=Path)
    leitor.add_argument("--vm", action="append", default=[], help="opção da VM; pode repetir")
    OPCOES = leitor.parse_args()
    Medicao.OPCOES_DA_VM = tuple(OPCOES.vm)
    resultado = Medicao().run()
    for _, erro in (*resultado.failures, *resultado.errors, *resultado.skipped):
        raise SystemExit(erro)
