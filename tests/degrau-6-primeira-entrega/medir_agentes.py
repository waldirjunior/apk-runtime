# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medição do Orca Mobile parado numa lista com agentes trabalhando (docs/medicoes/degrau-6.md):
cada agente tem um indicador que gira, e a janela se redesenha a cada batida da tela.

Pareia com o servidor de teste, em que cada agente é um terminal que se declara trabalhando pelo
protocolo do Orca (OSC 7501), sem nenhum agente de verdade. Fecha, abre já pareado e mede o Feed sem
agentes e, com eles, o Feed e a lista de agentes: instruções, CPU, quadros por segundo, desenhos das
Views, pixels repintados por quadro e a pegada, a do processo do app e a soma com os auxiliares.
Leva cerca de um minuto e meio, e precisa da máquina quieta.

  medir_agentes.py [VERSAO] [--agentes 10] [--janela 1200x800] [--escala 2] [--pacote PASTA]
                   [--vm=OPCAO_DA_VM]..."""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "desempenho-do-java"))

import pareamento
import teste_lancador
from comparar import MB, ler, somar
from memoria_e_repouso import cpu_por_thread
from orca_mobile import RECENTE, REFERENCIA, VERSOES, apk
from teste_janela import pids_do_grupo

ESTABILIZAR_S = 3
MEDIR_S = 8
THREADS = 4
LISTA_DE_AGENTES = {REFERENCIA: "Agents", RECENTE: "Sessions"}
# Só se declara trabalhando quando o app já abriu: com a janela sempre em movimento, o teste não
# saberia quando ele ficou pronto.
AGENTE = """\
until [ -e trabalhar ]; do sleep 0.2; done
printf '\\033]0;Claude Code\\007\\033]7501;state=working:app=claude\\033\\\\'
exec sleep 1000
"""


def medir(app: pareamento.App, onde: str) -> None:
    vm = max(pids_do_grupo(app.grupo), key=lambda pid: ler(pid)["instrucoes"])
    quadros = [int(n) for n in app.fazer("quadros").split()]
    antes, threads = ler(vm), cpu_por_thread(vm)
    inicio = time.perf_counter()
    time.sleep(MEDIR_S)
    durou = time.perf_counter() - inicio
    depois, threads_depois = ler(vm), cpu_por_thread(vm)
    entregues, desenhos, pixels = (
        int(n) - m for n, m in zip(app.fazer("quadros").split(), quadros)
    )
    gasto = {campo: (depois[campo] - antes[campo]) / durou for campo in antes}
    total = somar(sorted(pids_do_grupo(app.grupo)))["pegada"]
    maiores = sorted(
        ((cpu - threads.get(t, 0)) / durou / 1e7, t[1]) for t, cpu in threads_depois.items()
    )
    print(
        f"{onde}: {gasto['instrucoes'] / 1e6:.0f} milhões de instruções/s, "
        f"{gasto['cpu'] / 1e7:.1f}% de um núcleo; {entregues / durou:.0f} quadros e "
        f"{desenhos / durou:.0f} desenhos das Views por segundo, "
        f"{pixels / max(entregues, 1) / 1000:.0f} mil pixels por quadro; "
        f"pegada {depois['pegada'] / MB:.0f} MB, {total / MB:.0f} MB com os auxiliares; "
        + ", ".join(f"{nome} {cpu:.1f}%" for cpu, nome in maiores[: -THREADS - 1 : -1]),
        flush=True,
    )


class Medicao(pareamento.ComServidor):
    def runTest(self) -> None:
        projeto = self.orca.projeto
        self.orca.subir()
        self.orca.orca("repo", "add", "--path", projeto)
        (projeto / "agente.sh").write_text(AGENTE, encoding="utf-8")
        for _ in range(OPCOES.agentes):
            self.orca.orca(
                *("terminal", "create", "--worktree", f"path:{projeto}"),
                *("--command", "sh agente.sh"),
            )
        self.comando("instalar", str(apk(OPCOES.versao)))
        app = self.abrir(1)
        self.parear(app)
        app.fazer("esperar-na-pagina projeto")
        app.fechar()

        app = self.abrir(2)
        app.fazer("esperar Computers", f"escala {OPCOES.escala}", f"tamanho {OPCOES.janela}")
        time.sleep(ESTABILIZAR_S)
        medir(app, "Feed, sem agentes")
        (projeto / "trabalhar").touch()
        for aba in ("Feed", LISTA_DE_AGENTES[OPCOES.versao]):
            app.fazer(f"tocar-animada {aba}")
            time.sleep(ESTABILIZAR_S)
            medir(app, f"{aba}, com {OPCOES.agentes} agentes")
        app.fazer("foto agentes.png")
        pareamento.FOTOS.mkdir(parents=True, exist_ok=True)
        (pareamento.FOTOS / "agentes.png").write_bytes((app.pasta / "agentes.png").read_bytes())
        app.fechar()


if __name__ == "__main__":
    leitor = argparse.ArgumentParser()
    leitor.add_argument("versao", nargs="?", default=REFERENCIA, choices=VERSOES)
    leitor.add_argument("--agentes", type=int, default=10)
    leitor.add_argument("--janela", default="1200x800")
    leitor.add_argument("--escala", type=int, default=2)
    leitor.add_argument("--pacote", type=Path, help="outro pacote do Runtime, para comparar")
    leitor.add_argument("--vm", action="append", default=[], help="opção da VM; pode repetir")
    OPCOES = leitor.parse_args()
    Medicao.OPCOES_DA_VM = tuple(OPCOES.vm)
    if OPCOES.pacote:
        teste_lancador.COMANDO = OPCOES.pacote.resolve() / teste_lancador.COMANDO.name
    resultado = Medicao().run()
    for _, erro in (*resultado.failures, *resultado.errors, *resultado.skipped):
        raise SystemExit(erro)
