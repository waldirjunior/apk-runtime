# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Uso longo do Orca Mobile com o JIT (DJ.10): pareado com o servidor de teste do Degrau 6, o
terminal recebe saída sem parar, e a cada ciclo a janela muda de tamanho e o app responde a um
comando.

  uso_longo.py MINUTOS [OPCAO_DA_VM...]

A cada ciclo sai uma linha com a memória do código do JIT, que a VM escreve no log ao receber um
SIGQUIT, a pegada do processo e o gasto desde o ciclo anterior. Falha se o app cai, deixa de
responder ou passa do teto da memória do código."""

from __future__ import annotations

import re
import subprocess
import sys
import time
import unittest
from pathlib import Path

for pasta in ("tests/degrau-6-primeira-entrega", "tests/desempenho-do-java"):
    sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / pasta))

import pareamento  # noqa: E402
from comparar import MB, ler  # noqa: E402
from medir_custo_do_java import processo_da_vm  # noqa: E402

CICLO_S = 60
RESPOSTA_DO_SINAL_S = 10
TETO_DO_CODIGO_KB = 64 * 1024
MEDIDAS = {
    "código": re.compile(r"JIT code cache size \(used / resident\): (\d+)KB"),
    "dados": re.compile(r"JIT data cache size \(used / resident\): (\d+)KB"),
    "métodos": re.compile(r"number of JIT code cache entries: (\d+)"),
    "limpezas": re.compile(r"number of JIT code cache collections: (\d+)"),
}
# Uma linha numerada a cada 25 ms, por ARGV[0] segundos; no fim, quantas foram.
SAIDA = """\
use Time::HiRes qw(time sleep);
$| = 1;
my ($fim, $n) = (time + $ARGV[0], 0);
while (time < $fim) { $n++; printf "\\e[3%dmlinha %07d\\e[0m\\n", 1 + $n % 6, $n; sleep 0.025 }
print "fim $n\\n";
open my $f, ">", "linhas"; print $f $n;
"""


class UsoLongo(pareamento.Pareamento):
    minutos = 60

    def test_do_pareamento_ao_remover(self) -> None:
        self.orca.subir()
        self.assertEqual(self.orca.conferir(), [], "o servidor de teste não está isolado")
        self.orca.orca("repo", "add", "--path", self.orca.projeto)
        self.comando("instalar", str(pareamento.APK))
        app = self.abrir(1)
        segredo = self.parear(app)
        app.fazer("esperar-na-pagina projeto")
        app.fazer("tocar-na-pagina main", "tocar-na-pagina New tab", "tocar-na-pagina Terminal")
        self.esperar_terminal(app)
        (self.orca.projeto / "saida.pl").write_text(SAIDA, encoding="utf-8")

        vm = processo_da_vm(app.processo.pid)
        antes, relogio = ler(vm), time.monotonic()
        fim = relogio + 60 * self.minutos
        ciclo = linhas = 0
        while time.monotonic() < fim:
            ciclo += 1
            app.fazer(f"digitar perl saida.pl {CICLO_S}", "tecla enter")
            escritas = self.esperar_arquivo("linhas", CICLO_S + pareamento.PRAZO_S)
            self.assertIsNotNone(escritas, "a saída não terminou")
            linhas += int(escritas or 0)
            app.fazer(f"tamanho {360 if ciclo % 2 else 1000}x640")
            self.esperar_terminal(app)
            self.assertEqual(self.rodar(app, f"echo ciclo {ciclo}"), f"ciclo {ciclo}")
            depois, agora = ler(vm), time.monotonic()
            jit = self.memoria_do_jit(app, vm)
            gasto = (depois["instrucoes"] - antes["instrucoes"]) / (agora - relogio) / 1e6
            print(
                f"ciclo {ciclo}: {jit}, pegada {depois['pegada'] / MB:.0f} MB, "
                f"{gasto:.0f} milhões de instruções/s, {linhas} linhas",
                flush=True,
            )
            antes, relogio = depois, agora
        app.fechar()
        self.conferir_segredo(segredo)
        registro = app.log.read_text("utf-8")
        self.assertEqual(pareamento.PROIBIDOS.findall(registro), [])

    def memoria_do_jit(self, app: pareamento.App, vm: int) -> str:
        """Pede o estado à VM e lê o tamanho do código. Com o JIT desligado, a VM não o escreve."""
        if "-Xusejit:true" not in self.OPCOES_DA_VM:
            return "sem JIT"
        lido = app.log.stat().st_size
        subprocess.run(["kill", "-QUIT", str(vm)], check=True)
        limite = time.monotonic() + RESPOSTA_DO_SINAL_S
        while time.monotonic() < limite:
            with app.log.open("rb") as registro:
                registro.seek(lido)
                texto = registro.read().decode("utf-8", "replace")
            achados = {nome: padrao.search(texto) for nome, padrao in MEDIDAS.items()}
            if all(achados.values()):
                valores = {nome: int(achado[1]) for nome, achado in achados.items() if achado}
                self.assertLessEqual(valores["código"] + valores["dados"], TETO_DO_CODIGO_KB)
                return ", ".join(f"{nome} {valor}" for nome, valor in valores.items())
            time.sleep(0.1)
        self.fail("a VM não escreveu o estado do JIT")


if __name__ == "__main__":
    UsoLongo.minutos = float(sys.argv[1])
    UsoLongo.OPCOES_DA_VM = tuple(sys.argv[2:])
    unittest.main(argv=sys.argv[:1], defaultTest="UsoLongo")
