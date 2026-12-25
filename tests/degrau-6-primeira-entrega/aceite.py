# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Os passos do aceite da Primeira entrega que um programa faz sozinho (aceite.sh;
docs/roadmap/aceite-da-primeira-entrega.md), com o Orca Mobile oficial e o servidor de teste
isolado.

  aceite.py rede        a rede cai e volta, e dá lugar a outra com outro endereço, como com uma
                        VPN: o terminal responde de novo, na mesma sessão
  aceite.py reabrir     fecha sem deixar processo e abre ainda pareado, na mesma sessão
  aceite.py atualizar   recusa o APK de outro app, atualiza da versão de referência para a mais
                        recente e volta, pareado a cada passo
  aceite.py remover     remove o app pareado: nada dele fica nas pastas, no chaveiro nem nos
                        processos
  aceite.py uso [--minutos 1]
                        usa o terminal sem parar e mede a memória e a CPU; precisa da máquina quieta

Cada passo tem a própria Instalação, o próprio chaveiro e o próprio servidor, em pastas temporárias,
e pode rodar junto com os outros, menos `uso`, que mede. O que o usuário tem instalado não é
tocado."""

from __future__ import annotations

import argparse
import subprocess
import time
from pathlib import Path

import pareamento
from acompanhar_uso import MEMORIA_MB, Acompanhamento
from chaveiro_de_teste import security
from orca_mobile import PACOTE, RECENTE, REFERENCIA, apk
from teste_janela import APK, pids_do_grupo

IDENTIFICADOR = f"apkruntime.app.{PACOTE}"
# A memória da meta é a de 30 s depois de a tela estabilizar (docs/qualidade.md).
ESTABILIZAR_S = 30
SAIDA_DO_USO = """\
for my $n (1 .. 400) { printf "\\e[3%dmlinha %05d de saída\\e[0m\\n", 1 + $n % 6, $n }
"""


def do_app_na_biblioteca() -> set[Path]:
    """O que o macOS guarda por app na Biblioteca do usuário, pelo identificador."""
    return set((Path.home() / "Library").glob(f"*/*{IDENTIFICADOR}*"))


class Aceite(pareamento.ComServidor):
    def rede(self) -> None:
        app, _ = self.abrir_e_parear(RECENTE)
        self.marcar_a_sessao(app)
        self.mostrar_as_voltas(self.cair_e_trocar_a_rede(app))
        self.conferir_a_sessao(app)
        print("ok a rede caiu, voltou e trocou: a mesma sessão de terminal", flush=True)
        app.fechar()

    def reabrir(self) -> None:
        app, segredo = self.abrir_e_parear(RECENTE)
        self.marcar_a_sessao(app)
        for vez in (2, 3):
            app.fechar()
            print("ok fechado: nenhum processo do app nem dos auxiliares", flush=True)
            app = self.abrir_pareado(vez)
            print("ok aberto: ainda pareado, na mesma sessão de terminal", flush=True)
        app.fechar()
        self.conferir_segredo(segredo)

    def atualizar(self) -> None:
        app, _ = self.abrir_e_parear(REFERENCIA)
        self.marcar_a_sessao(app)
        app.fechar()
        for argumentos in (("atualizar", PACOTE, str(APK)), ("voltar", PACOTE)):
            r = subprocess.run(
                [*self.runtime, *argumentos], capture_output=True, text=True, check=False
            )
            self.assertEqual(r.returncode, 1, r.stdout)
            print(f"ok {argumentos[0]} recusado: {r.stderr.strip()}", flush=True)
        for vez, (versao, *comando) in enumerate(
            (
                (REFERENCIA,),
                (RECENTE, "atualizar", PACOTE, str(apk(RECENTE))),
                (REFERENCIA, "voltar", PACOTE),
            ),
            2,
        ):
            if comando:
                self.comando(*comando)
            self.assertIn(f"\t{versao}\t", self.listar())
            self.abrir_pareado(vez).fechar()
            print(f"ok na {versao}: ainda pareado, na mesma sessão de terminal", flush=True)

    def listar(self) -> str:
        return subprocess.run(
            [*self.runtime, "listar"], capture_output=True, text=True, check=True
        ).stdout

    def remover_tudo(self) -> None:
        antes = do_app_na_biblioteca()
        app, _ = self.abrir_e_parear(RECENTE)
        app.fechar()
        busca = ("find-generic-password", "-s", IDENTIFICADOR)
        self.assertEqual(
            security(*busca, chaveiro=self.chaveiro, check=False).returncode, 0, "sem credencial"
        )
        self.remover()
        self.assertEqual(list(self.lancadores.iterdir()), [], "o Lançador ficou")
        self.assertNotEqual(
            security(*busca, chaveiro=self.chaveiro, check=False).returncode,
            0,
            "a credencial ficou no chaveiro",
        )
        self.assertEqual(pids_do_grupo(app.grupo), set(), "processo vivo")
        self.assertEqual(do_app_na_biblioteca() - antes, set(), "o macOS guardou algo do app")
        print("ok removido: sem Instalação, Lançador, credencial, processo nem sobra", flush=True)

    def uso(self) -> None:
        app, _ = self.abrir_e_parear(RECENTE)
        (self.orca.projeto / "uso.pl").write_text(SAIDA_DO_USO, encoding="utf-8")
        medida = Acompanhamento(lambda: sorted(pids_do_grupo(app.grupo)))
        fim, voltas = time.monotonic() + 60 * OPCOES.minutos, 0
        while time.monotonic() < fim:
            for largura in (1000, 360):
                app.fazer(f"tamanho {largura}x700")
                time.sleep(1)
                self.esperar_terminal(app, 65 if largura == 1000 else 50)
                self.assertEqual(self.rodar(app, "echo ação"), "ação")
                app.fazer("digitar perl uso.pl", "tecla enter")
                time.sleep(1)
                self.assertTrue(medida.amostrar())
            voltas += 1
        print(f"medida: {voltas} voltas de uso, {medida.resumo()}", flush=True)
        print(f"medida: na leitura mais alta, {medida.descrever_o_pico()}", flush=True)
        time.sleep(ESTABILIZAR_S)
        medida.amostrar()
        print(f"medida: {medida.memorias[-1]:.0f} MB {ESTABILIZAR_S} s depois do uso", flush=True)
        self.assertLessEqual(medida.memorias[-1], MEMORIA_MB)
        app.fechar()
        print("ok fechado: nenhum processo do app nem dos auxiliares", flush=True)


PASSOS = {
    "rede": "rede",
    "reabrir": "reabrir",
    "atualizar": "atualizar",
    "remover": "remover_tudo",
    "uso": "uso",
}

if __name__ == "__main__":
    leitor = argparse.ArgumentParser()
    leitor.add_argument("passo", choices=PASSOS)
    leitor.add_argument("--minutos", type=float, default=1)
    OPCOES = leitor.parse_args()
    comeco = time.monotonic()
    resultado = Aceite(PASSOS[OPCOES.passo]).run()
    for _, erro in (*resultado.failures, *resultado.errors, *resultado.skipped):
        raise SystemExit(erro)
    print(f"ok {OPCOES.passo}, em {time.monotonic() - comeco:.0f} s")
