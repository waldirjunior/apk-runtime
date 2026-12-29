# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medição do que uma página perde ao fechar o app e de quanto o processo vive depois disso
(docs/medicoes/degrau-4.md), com o hello-webview instalado e o RoteiroDoFimDaPagina.

Em cada volta, grava no localStorage, num cookie e no IndexedDB, espera a pausa, fecha pela janela,
abre de novo e lê. As voltas rodam JUNTOS por vez: com 1, o tempo de fechar é o do Mac calmo; com 6
ou mais, o do Mac ocupado, e a perda sai mais depressa.

  medir_fechamento.py [--voltas 5] [--pausas 0,1,3,10] [--juntos 6] [--jeito JANELA]
                      [--pacote PASTA]"""

from __future__ import annotations

import argparse
import os
import statistics
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

import teste_instalador
from teste_fim_da_pagina import JEITOS, NaInstalacao

GUARDADOS = ("localStorage", "cookie", "IndexedDB")


def volta(jeito: str, numero: int, pausa: float) -> tuple[float, float, dict[str, bool]]:
    """A pausa, quanto levou até não haver processo e, por lugar, se tudo o que se gravou ficou."""
    with tempfile.TemporaryDirectory() as pasta:
        app = NaInstalacao(Path(pasta).resolve())
        fim = app.gravar_e_fechar(jeito, f"v{numero}", pausa)
        lidos = app.ler(JEITOS[jeito])
    ficou = {onde: all(lido[onde] == f"v{numero}" for lido in lidos) for onde in GUARDADOS}
    return pausa, fim.durou_s, ficou


def main() -> None:
    leitor = argparse.ArgumentParser()
    leitor.add_argument("--voltas", type=int, default=5)
    leitor.add_argument(
        "--pausas", type=lambda t: [float(p) for p in t.split(",")], default=[0, 1, 3, 10]
    )
    leitor.add_argument("--juntos", type=int, default=6)
    leitor.add_argument("--jeito", default="JANELA", choices=JEITOS)
    leitor.add_argument("--pacote", type=Path, help="outro pacote do Runtime, para comparar")
    opcoes = leitor.parse_args()
    if opcoes.pacote:
        teste_instalador.COMANDO = opcoes.pacote.resolve() / teste_instalador.COMANDO.name
    pausas = [pausa for _ in range(opcoes.voltas) for pausa in opcoes.pausas]
    carga = os.getloadavg()[0]
    with ThreadPoolExecutor(opcoes.juntos) as juntos:
        feitas = list(juntos.map(volta, [opcoes.jeito] * len(pausas), range(len(pausas)), pausas))
    for pausa in sorted(opcoes.pausas):
        desta = [ficou for p, _, ficou in feitas if p == pausa]
        print(
            f"gravado {pausa:g} s antes de fechar por {opcoes.jeito}, em {len(desta)}: "
            + ", ".join(f"{onde} ficou em {sum(f[onde] for f in desta)}" for onde in GUARDADOS)
        )
    duraram = sorted(durou for _, durou, _ in feitas)
    print(
        f"todos os processos fora, {opcoes.juntos} por vez: mediana "
        f"{statistics.median(duraram):.2f} s, pior {duraram[-1]:.2f} s, em {len(duraram)} "
        f"(carga do Mac no começo: {carga:.1f})"
    )


if __name__ == "__main__":
    main()
