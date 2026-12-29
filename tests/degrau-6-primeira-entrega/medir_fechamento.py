# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medição do que o Orca Mobile perde ao fechar e de quanto o processo vive depois disso
(docs/medicoes/degrau-6.md).

Pareia com o servidor de teste e, em cada volta, grava um cookie e um valor no IndexedDB pela página
do servidor, espera a pausa da volta, fecha a janela e procura os dois no disco. Diz também o que a
própria página do Orca tem guardado, só pelos nomes, e em que endereço ela está. O endereço é
sorteado a cada abertura, e a página não tem localStorage (o app a abre com domStorageEnabled
desligado): nada do que ela guarda volta na abertura seguinte, e por isso a procura é no disco. Leva
cerca de quinze segundos por volta, e o tempo de fechar precisa da máquina quieta.

  medir_fechamento.py [--versao VERSAO] [--voltas 5] [--pausas 0,1,3,10] [--pacote PASTA]"""

from __future__ import annotations

import argparse
import json
import sqlite3
import statistics
import sys
import time
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

import pareamento
import teste_lancador
from orca_mobile import PACOTE, RECENTE, VERSOES, apk
from teste_janela import pids_do_grupo

PRAZO_DO_FIM_S = 60
GUARDADOS = ("cookies", "IndexedDB")
DO_APP = """
({
  endereco: location.origin,
  localStorage: window.localStorage ? Object.keys(localStorage) : 'a página não tem',
  cookies: document.cookie.split('; ').map((c) => c.split('=')[0]).filter((n) => n),
})"""
GRAVAR = """
(function (nome) {
  document.cookie = nome + '=1; max-age=86400; path=/';
  const pedido = indexedDB.open('do-teste', 1);
  pedido.onupgradeneeded = () => pedido.result.createObjectStore('valores');
  pedido.onsuccess = () => {
    const troca = pedido.result.transaction('valores', 'readwrite');
    troca.objectStore('valores').put(1, nome);
    troca.oncomplete = () => { window.gravouNoTeste = true; };
  };
})"""


class Medicao(pareamento.ComServidor):
    def fechar(self, app: pareamento.App) -> float:
        """Fecha a janela e devolve em quantos segundos não havia mais processo nenhum."""
        app.fazer("fechar")
        inicio = time.monotonic()
        while pids_do_grupo(app.grupo):
            app.processo.poll()
            self.assertLess(time.monotonic() - inicio, PRAZO_DO_FIM_S, "processo vivo")
            time.sleep(0.01)
        durou = time.monotonic() - inicio
        self.assertEqual(app.processo.wait(), 0, app.log.read_text("utf-8")[-3000:])
        return durou

    def guardado(self, nome: str) -> set[str]:
        """Onde o nome está, no que o motor da página deixou no disco."""
        perfil = self.raiz / PACOTE / "dados/app_webview/Default"
        with sqlite3.connect(f"file:{perfil}/Cookies?mode=ro", uri=True) as banco:
            [(cookies,)] = banco.execute("select count(*) from cookies where name = ?", (nome,))
        # O Chromium escreve a chave do IndexedDB em UTF-16, com o byte alto na frente.
        chave = nome.encode("utf-16-be")
        arquivos = [p for p in (perfil / "IndexedDB").rglob("*") if p.is_file()]
        achados = {"cookies"} if cookies else set()
        if any(chave in arquivo.read_bytes() for arquivo in arquivos):
            achados.add("IndexedDB")
        return achados

    def runTest(self) -> None:
        self.orca.subir()
        self.orca.orca("repo", "add", "--path", self.orca.projeto)
        self.comando("instalar", str(apk(OPCOES.versao)))
        app = self.abrir(1)
        self.parear(app)
        app.fazer("esperar-na-pagina projeto")
        self.fechar(app)
        ficou: dict[float, dict[str, int]] = defaultdict(lambda: dict.fromkeys(GUARDADOS, 0))
        tempos = []
        voltas = [pausa for _ in range(OPCOES.voltas) for pausa in OPCOES.pausas]
        for volta, pausa in enumerate(voltas, 1):
            app = self.abrir(volta + 1)
            app.fazer("esperar Computers", f"tocar Open {pareamento.nome_do_servidor()}")
            app.fazer("esperar-na-pagina projeto")
            do_app = json.loads(app.script(DO_APP))
            nome = f"do-teste-{volta:03}"
            app.script(f"{GRAVAR}({nome!r})")
            limite = time.monotonic() + pareamento.PRAZO_S
            while app.script("window.gravouNoTeste === true") != "true":
                self.assertLess(time.monotonic(), limite, "a página não gravou")
            time.sleep(pausa)
            tempos.append(self.fechar(app))
            guardado = self.guardado(nome)
            for onde in guardado:
                ficou[pausa][onde] += 1
            print(
                f"volta {volta}: {pausa:g} s, fim em {tempos[-1]:.2f} s, no disco: "
                f"{', '.join(sorted(guardado)) or 'nada'}; da página do Orca: {do_app}",
                flush=True,
            )
        for pausa in sorted(OPCOES.pausas):
            print(
                f"gravado {pausa:g} s antes de fechar, em {OPCOES.voltas}: "
                + ", ".join(f"{onde} ficou em {ficou[pausa][onde]}" for onde in GUARDADOS)
            )
        print(
            f"todos os processos fora: mediana {statistics.median(tempos):.2f} s, pior "
            f"{max(tempos):.2f} s, em {len(tempos)}"
        )


if __name__ == "__main__":
    leitor = argparse.ArgumentParser()
    leitor.add_argument("--versao", default=RECENTE, choices=VERSOES)
    leitor.add_argument("--voltas", type=int, default=5)
    leitor.add_argument(
        "--pausas", type=lambda t: [float(p) for p in t.split(",")], default=[0, 1, 3, 10]
    )
    leitor.add_argument("--pacote", type=Path, help="outro pacote do Runtime, para comparar")
    OPCOES = leitor.parse_args()
    if OPCOES.pacote:
        teste_lancador.COMANDO = OPCOES.pacote.resolve() / teste_lancador.COMANDO.name
    resultado = Medicao().run()
    for _, erro in (*resultado.failures, *resultado.errors, *resultado.skipped):
        raise SystemExit(erro)
