# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste das versões novas na janela do APK Runtime (metas DI.7 e DI.8 do Degrau I): ligar um app a
um endereço, baixar, cancelar e atualizar, e o mesmo com o próprio APK Runtime.

A janela é a de teste_painel.py, com a rede do sistema e um servidor deste computador no lugar do
GitHub, que anota cada pedido. O que cada recusa diz está em teste_origem.py e em teste_versoes.py,
pelo comando."""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import apk_de_teste
from chaveiro_de_teste import criar_chaveiro
from teste_instalador import COMANDO, PACOTE
from teste_janela import APK
from teste_lancador import runtime_de_teste
from teste_origem import REPOSITORIO, Servidor
from teste_painel import CITADO, NOME, ComJanela, JanelaDeTeste, Tela, compilar_janela
from teste_runtime import sem_preparo
from teste_versoes import PRAZO_S, ComVersoes

COLADO = "https://github.com/dono/repo/releases/tag/app-v1.0"
LIGAR = f"menu {NOME};Ligar a um endereço do GitHub…"
BAIXAR = f"Baixar a versão 2.0 de {NOME}"
PROCURAR_RUNTIME = "programa Procurar versão nova do APK Runtime"
CONSERTAR_RUNTIME = "programa Conferir e consertar o APK Runtime"
VOLTAR_RUNTIME = "programa Voltar à 0.1.0"


def ocupada(tela: Tela) -> bool:
    return tela.botao("Cancelar") is not None


class DoApp(ComJanela):
    def setUp(self) -> None:
        super().setUp()
        runtime = runtime_de_teste(self.pasta)
        sem_preparo(runtime)
        # Instalar por este Runtime faz o macOS conferir o código dele antes de a janela abrir.
        self.apk_runtime = runtime / COMANDO.name
        (self.runtimes / "atual").symlink_to(runtime)
        self.instalacao = self.raiz / PACOTE
        self.certo("instalar", APK)
        self.servidor = Servidor()
        self.addCleanup(self.servidor.fechar)
        self.servidor.publicar("app-v1.0", {"app-1.0.apk": APK.read_bytes()})

    def abrir(self) -> JanelaDeTeste:
        janela = JanelaDeTeste(self, self.programa, "--github", self.servidor.endereco)
        janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "o app na lista")
        return janela

    def publicar_a_nova(self) -> Path:
        apk = apk_de_teste.assinar(
            apk_de_teste.montar(self.pasta, NOME, 2),
            self.pasta / "hello-kotlin-2.apk",
            apk_de_teste.chave_de_depuracao(),
        )
        self.servidor.publicar("app-v2.0", {"app-2.0.apk": apk.read_bytes()})
        self.servidor.tags("app-v1.0", "app-v2.0")
        return apk

    def test_do_endereco_colado_a_versao_nova(self) -> None:
        nova = self.publicar_a_nova()
        janela = self.abrir()
        self.assertEqual(self.servidor.caminhos(), [], "sem endereço, nenhuma conexão")

        janela.fazer(LIGAR)
        janela.esperar(lambda t: t.ligado("Continuar"), "a folha do endereço")
        janela.fazer("tecla esc")
        janela.esperar(lambda t: t.folha is None, "a folha fechada pela Esc")

        # O que não é uma versão deixa a folha aberta, com o que a pessoa escreveu.
        janela.fazer(LIGAR)
        janela.esperar(lambda t: t.ligado("Continuar"), "a folha do endereço")
        janela.fotografar("6-endereco")
        janela.fazer("colar https://github.com/dono/repo")
        janela.fazer("clicar Continuar")
        janela.esperar(lambda t: t.diz("O endereço não é o de uma versão."), "o motivo")
        self.assertEqual(self.servidor.caminhos(), [])
        janela.fazer(f"colar {COLADO}")
        janela.fazer("tecla return")
        folha = janela.esperar(lambda t: t.ligado("Ligar"), "o que foi entendido")
        self.assertTrue(folha.diz(f"Ligar {CITADO} a este endereço?"))
        self.assertTrue(folha.diz("As versões saem em github.com/dono/repo."))
        self.assertFalse((self.instalacao / "origem.json").exists())
        janela.fotografar("7-ligar")

        # Ligar procura, e não baixa nada.
        janela.fazer("clicar Ligar")
        lista = janela.esperar(lambda t: t.ligado(BAIXAR), "o sinal da versão nova")
        self.assertTrue(lista.diz(f"{CITADO} ligado a github.com/dono/repo. Saiu a versão 2.0"))
        procura = [
            f"{REPOSITORIO}/git/matching-refs/tags/app-v",
            f"{REPOSITORIO}/releases/tags/app-v2.0",
        ]
        do_endereco = f"{REPOSITORIO}/releases/tags/app-v1.0"
        self.assertEqual(self.servidor.caminhos(), [do_endereco, *procura])
        janela.fazer("clicar Fechar")
        janela.fotografar("8-versao-nova")

        # Cancelar no meio do download deixa tudo como estava.
        guardado = self.servidor.respostas["/guardado/app-v2.0/app-2.0.apk"]
        guardado.segura = threading.Event()
        janela.fazer("anuncios")
        janela.fazer(f"clicar {BAIXAR}")
        baixando = f"Baixando a versão 2.0 de {CITADO}…"
        janela.esperar(lambda t: t.diz(baixando), "o andamento")
        janela.fotografar("9-baixando")
        self.assertEqual(janela.fazer("anuncios").count(baixando), 1, "dito uma vez só")
        janela.fazer("clicar Cancelar")
        janela.esperar(lambda t: not ocupada(t), "o download cancelado")
        self.assertEqual(self.certo("listar"), f"{PACOTE}\t1.0\t{NOME}\n")
        guardado.segura.set()

        # O que chega é mostrado antes, e só entra depois da confirmação.
        janela.fazer(f"clicar {BAIXAR}")
        folha = janela.esperar(lambda t: t.ligado("Atualizar"), "a folha da versão baixada")
        self.assertTrue(folha.diz("Da versão 1.0 para a 2.0, com os dados do app mantidos."))
        self.assertTrue(folha.diz("Baixado de github.com/dono/repo."))
        self.assertEqual(self.certo("listar"), f"{PACOTE}\t1.0\t{NOME}\n")
        time.sleep(3)  # O ícone vem depois, da VM, e a folha não diz que ele chegou.
        janela.fotografar("10-conferir-baixado")
        janela.fazer("clicar Atualizar")
        lista = janela.esperar(lambda t: t.diz("atualizado da versão 1.0"), "a versão nova")
        self.assertIsNone(lista.botao(BAIXAR))
        self.assertEqual((self.instalacao / "base.apk").read_bytes(), nova.read_bytes())

        # A pedido, a procura diz que não há outra. Desligado, o app não procura mais.
        janela.fazer(f"menu {NOME};Procurar versão nova")
        janela.esperar(lambda t: t.diz(f"Não há versão mais nova de {CITADO}"), "a resposta")
        janela.fazer(f"menu {NOME};Desligar do endereço do GitHub…")
        janela.esperar(lambda t: t.ligado("Desligar"), "a folha de desligar")
        janela.fazer("clicar Desligar")
        janela.esperar(lambda t: t.diz("desligado do endereço de versões."), "o app desligado")
        self.assertFalse((self.instalacao / "origem.json").exists())
        item = "Procurar versão nova"
        self.assertEqual(janela.pedir(f"menu {NOME};{item}"), {"erro": f"{item} não está no menu"})

    def test_a_janela_procura_sozinha_uma_vez_por_dia(self) -> None:
        self.certo("--github", self.servidor.endereco, "origem", "ligar", PACOTE, COLADO)
        self.publicar_a_nova()
        self.servidor.caminhos()
        janela = self.abrir()
        janela.esperar(lambda t: t.ligado(BAIXAR), "o sinal da versão nova")
        procura = self.servidor.caminhos()
        self.assertEqual(len(procura), 2, procura)
        self.assertFalse(any("/download/" in caminho for caminho in procura))
        self.assertEqual(janela.fazer("anuncios"), [], "ninguém pediu, e nada é dito")

        # De volta para a frente no mesmo dia, ela não procura. No dia seguinte, sim.
        janela.fazer("recarregar")
        guardada = self.instalacao / "origem.json"
        dita = json.loads(guardada.read_text(encoding="utf-8"))
        self.assertEqual(self.servidor.caminhos(), [])
        dita["procurada_em"] -= 24 * 60 * 60
        guardada.write_text(json.dumps(dita), encoding="utf-8")
        janela.fazer("recarregar")
        janela.esperar(lambda _: len(self.servidor.pedidos) == len(procura), "a procura do dia")


class DoRuntime(ComVersoes):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name).resolve()
        self.casa = self.pasta / "casa"
        self.runtimes = self.casa / "Library/Application Support/APK Runtime/Runtime"
        self.raiz, self.lancadores = self.pasta / "Instalacoes", self.pasta / "Lancadores"
        self.chaveiro = self.pasta / "teste.keychain-db"
        criar_chaveiro(self, self.chaveiro)
        (self.pasta / "programa").mkdir()
        self.programa = compilar_janela(self.pasta / "programa/janela", "-DJANELA_DE_TESTE")
        self.servidor = Servidor()
        self.addCleanup(self.servidor.fechar)
        self.rodar(self.velha, "runtime", "instalar")
        self.rodar(self.velha, "instalar", APK)

    def rodar(self, pacote: Path, *comando: str | Path) -> None:
        """O comando de um pacote, nos lugares do teste."""
        lugares = ("--raiz", self.raiz, "--lancadores", self.lancadores)
        lugares += ("--chaveiro", self.chaveiro, "--runtimes", self.runtimes)
        subprocess.run(
            [str(parte) for parte in (pacote / "apk-runtime", *lugares, *comando)],
            stdout=subprocess.DEVNULL,
            check=True,
            timeout=PRAZO_S,
        )

    def em_vigor(self) -> str:
        return (self.runtimes / "atual/versao").read_text(encoding="utf-8").strip()

    def test_a_versao_nova_do_apk_runtime_entra_a_pedido(self) -> None:
        self.publicar()
        janela = JanelaDeTeste(self, self.programa, "--github", self.servidor.endereco)
        saiu = "Saiu a versão 0.2.0 do APK Runtime."
        janela.esperar(lambda t: t.diz(saiu) and t.ligado("Atualizar"), "a versão nova")
        self.assertEqual(
            self.servidor.caminhos(),
            self.pedidos_da_procura(),
            "sem pedido, só a lista é baixada",
        )
        janela.fotografar("11-runtime-novo")

        parte = self.servidor.respostas[f"/guardado/{self.nossa.name}"]
        parte.segura = threading.Event()
        janela.fazer("clicar Atualizar")
        baixando = "Baixando a versão 0.2.0 do APK Runtime…"
        janela.esperar(lambda t: t.diz(baixando), "o andamento")
        janela.fotografar("12-runtime-baixando")
        janela.fazer("clicar Cancelar")
        janela.esperar(lambda t: not ocupada(t), "o download cancelado")
        self.assertEqual(self.em_vigor(), "0.1.0")
        self.assertEqual(list(self.runtimes.glob(".temporaria-*")), [])
        parte.segura.set()

        janela.fazer("clicar Atualizar")
        pronta = janela.esperar(
            lambda t: t.diz("APK Runtime atualizado para a versão 0.2.0."), "a versão nova em vigor"
        )
        self.assertFalse(pronta.diz(saiu))
        self.assertEqual(self.em_vigor(), "0.2.0")
        janela.fotografar("13-runtime-atualizado")
        janela.fazer(PROCURAR_RUNTIME)
        dito = "O APK Runtime já está na versão mais nova, 0.2.0."
        janela.esperar(lambda t: t.diz(dito), "a procura pelo menu")

        framework = self.runtimes / "atual/system/framework/framework.jar"
        inteiro = framework.read_bytes()
        framework.write_bytes(b"")
        self.servidor.caminhos()
        janela.fazer(CONSERTAR_RUNTIME)
        dito = "APK Runtime consertado, na mesma versão, 0.2.0."
        janela.esperar(lambda t: t.diz(dito), "o conserto")
        self.assertEqual(framework.read_bytes(), inteiro)
        self.assertEqual(self.baixadas(), [], "o arquivo está na versão guardada")
        janela.fazer(CONSERTAR_RUNTIME)
        dito = "O APK Runtime está inteiro, como foi instalado."
        janela.esperar(lambda t: t.diz(dito), "a conferência")
        self.voltar_pelo_menu(janela)

    def voltar_pelo_menu(self, janela: JanelaDeTeste) -> None:
        """A versão que a pessoa escolheu ao voltar, e que um conserto trocou, volta pelo menu com o
        app dela. A 0.1.0 não está no GitHub."""
        fora_do_menu = {"erro": f"{VOLTAR_RUNTIME.removeprefix('programa ')} não está no menu"}
        janela.terminar()
        self.rodar(self.velha, "runtime", "voltar")
        (self.runtimes / "atual/AVISOS.txt").write_text("mudou", encoding="utf-8")
        janela = JanelaDeTeste(self, self.programa, "--github", self.servidor.endereco)
        janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "o app na lista")
        self.assertEqual(janela.pedir(VOLTAR_RUNTIME), fora_do_menu)
        janela.fazer(CONSERTAR_RUNTIME)
        dito = "APK Runtime consertado com a versão 0.2.0, a de que você tinha voltado"
        janela.esperar(lambda t: t.diz(dito), "o conserto com a outra versão")
        self.assertEqual(janela.pedir(VOLTAR_RUNTIME), fora_do_menu)

        janela.terminar()
        do_programa = self.programa.parent / "Runtime"
        subprocess.run(["cp", "-cR", str(self.velha), str(do_programa)], check=True)
        janela = JanelaDeTeste(self, self.programa, "--github", self.servidor.endereco)
        janela.esperar(lambda t: t.ligado("Voltar à 0.1.0"), "a que pode voltar")
        self.assertEqual(self.em_vigor(), "0.2.0", "sem o clique, nada muda")
        self.servidor.caminhos()
        janela.fazer(PROCURAR_RUNTIME)
        janela.esperar(
            lambda t: self.servidor.pedidos and t.ligado("Voltar à 0.1.0"),
            "o fim da procura, com a outra ainda à mão",
        )
        janela.fazer(VOLTAR_RUNTIME)
        dito = "APK Runtime de volta à versão 0.1.0, a que você usava."
        janela.esperar(lambda t: t.diz(dito), "a volta")
        self.assertEqual(self.em_vigor(), "0.1.0")
        self.assertEqual(self.baixadas(), [], "ela veio do app")
        self.assertEqual(janela.pedir(VOLTAR_RUNTIME), fora_do_menu)

    def test_sem_a_chave_o_menu_diz_que_nao_sabe(self) -> None:
        shutil.rmtree(self.runtimes)
        self.rodar(self.com_as_chaves("# nenhuma\n"), "runtime", "instalar")
        self.publicar()
        janela = JanelaDeTeste(self, self.programa, "--github", self.servidor.endereco)
        janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "o app na lista")
        item = PROCURAR_RUNTIME.removeprefix("programa ")
        self.assertEqual(janela.pedir(PROCURAR_RUNTIME), {"erro": f"{item} está desligado"})
        self.assertEqual(self.servidor.caminhos(), [])


if __name__ == "__main__":
    unittest.main()
