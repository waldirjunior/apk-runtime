# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da janela do APK Runtime (metas DI.5 e DI.6 do Degrau I): cada ação pela janela,
e o resultado no disco.

A janela é a do pacote, aberta pelo programa do APK Runtime.app compilado com JANELA_DE_TESTE, que o
pacote não leva: ela não aparece, não toma o foco e obedece à entrada padrão. Os cliques e as teclas
são eventos criados dentro do processo dela, e as fotos são ela mesma se desenhando na memória
(crates/host/src/painel/macos/teste.rs). Tudo o que ela lê e escreve é de uma pasta temporária.

Dois pedaços não rodam aqui, porque apareceriam na tela: a escolha de arquivo do macOS, que o teste
responde no lugar da pessoa, e o menu Mais ações aberto, de que o teste aciona os itens."""

from __future__ import annotations

import json
import os
import select
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from collections.abc import Callable, Iterator
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import apk_de_teste
from chaveiro_de_teste import criar_chaveiro
from teste_instalador import COMANDO, PACOTE
from teste_janela import APK, RAIZ, app_em_primeiro_plano, pids_do_grupo
from teste_lancador import PRAZO_S, ComInstalador, runtime_de_teste

FOTOS = RAIZ / "saida" / "painel"
NOME = "Hello Kotlin"
# No meio de uma frase da janela, o nome que o app se dá vem entre aspas.
CITADO = f"“{NOME}”"
ESPERA_S = 30
BOTAO = "AXButton"
TEXTO = "AXStaticText"
TITULO = "Teste do APK Runtime: APK Runtime"
CAIXAS = {
    "",
    "AXWindow",
    "AXSheet",
    "AXScrollArea",
    "AXRow",
    "AXCell",
    "AXColumn",
    "AXToolbar",
    "AXGroup",
}
DA_JANELA = {"AXCloseButton", "AXMinimizeButton", "AXFullScreenButton", "AXZoomButton"}


def compilar_janela(destino: Path, *opcoes: str) -> Path:
    subprocess.run(
        [
            *("clang", "-O1", "-Wall", "-Wextra", "-Werror", *opcoes),
            *("-I", str(RAIZ / "crates/host/include"), "-framework", "CoreFoundation"),
            *("-framework", "Security", "-o", str(destino)),
            str(RAIZ / "glue/processo/janela.c"),
        ],
        check=True,
    )
    return destino


def elementos(raiz: dict | None) -> Iterator[dict]:
    if raiz is not None:
        yield raiz
        for filho in raiz["filhos"]:
            yield from elementos(filho)


class Tela:
    """O que a janela conta à acessibilidade: a da frente é a folha, se há uma."""

    def __init__(self, lida: dict) -> None:
        self.folha = lida["folha"]
        self.frente = list(elementos(lida["folha"] or lida["janela"]))
        self.tudo = [*elementos(lida["janela"]), *elementos(lida["folha"])]

    def textos(self) -> list[str]:
        return [e["nome"] for e in self.frente if e["papel"] == TEXTO and e["nome"]]

    def diz(self, trecho: str) -> bool:
        return any(trecho in texto for texto in self.textos())

    def botao(self, nome: str) -> dict | None:
        botoes = (e for e in self.frente if e["papel"] == BOTAO and e["nome"] == nome)
        return next(botoes, None)

    def ligado(self, nome: str) -> bool:
        botao = self.botao(nome)
        return botao is not None and botao["ligado"]


class JanelaDeTeste:
    """Sem um servidor do teste em `opcoes`, o GitHub é um endereço deste computador que ninguém
    atende: com uma chave no pacote, a janela procura sozinha uma versão nova do APK Runtime."""

    def __init__(self, caso: ComJanela, programa: Path, *opcoes: str) -> None:
        if "--github" not in opcoes:
            opcoes += ("--github", "http://127.0.0.1:1")
        self.caso = caso
        lugares = ("--raiz", caso.raiz, "--lancadores", caso.lancadores)
        lugares += ("--chaveiro", caso.chaveiro, "--runtimes", caso.runtimes)
        self.processo = subprocess.Popen(
            [str(programa), *map(str, lugares), *opcoes],
            env={**os.environ, "HOME": str(caso.casa)},
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            start_new_session=True,
        )
        caso.addCleanup(self.terminar)

    def terminar(self) -> None:
        for pid in pids_do_grupo(self.processo.pid):
            os.kill(pid, signal.SIGKILL)
        self.processo.wait(timeout=PRAZO_S)
        self.processo.stdin.close()
        self.processo.stdout.close()

    def pedir(self, comando: str) -> dict:
        self.processo.stdin.write(f"{comando}\n")
        self.processo.stdin.flush()
        pronta, _, _ = select.select([self.processo.stdout], [], [], ESPERA_S)
        self.caso.assertTrue(pronta, f"a janela não respondeu a {comando!r}")
        resposta = self.processo.stdout.readline()
        self.caso.assertTrue(resposta, f"a janela terminou em {comando!r}")
        return json.loads(resposta)

    def fazer(self, comando: str) -> object:
        resposta = self.pedir(comando)
        self.caso.assertIn("certo", resposta, comando)
        return resposta["certo"]

    def ler(self) -> Tela:
        return Tela(self.fazer("ler"))

    def esperar(self, condicao: Callable[[Tela], bool], o_que: str) -> Tela:
        limite = time.monotonic() + ESPERA_S
        while not condicao(tela := self.ler()):
            self.caso.assertLess(time.monotonic(), limite, f"{o_que}: {tela.frente}")
            time.sleep(0.05)
        return tela

    def fotografar(self, nome: str) -> None:
        """A janela e, se há uma, a folha, no claro e no escuro."""
        FOTOS.mkdir(parents=True, exist_ok=True)
        quais = ["janela", "folha"] if self.ler().folha else ["janela"]
        for aparencia in ("clara", "escura"):
            self.fazer(f"aparencia {aparencia}")
            # O AppKit troca as cores na volta seguinte do laço dele.
            time.sleep(0.3)
            for qual in quais:
                arquivo = FOTOS / f"{nome}-{qual}-{aparencia}.png"
                self.fazer(f"foto {qual} {arquivo}")
                self.caso.assertEqual(arquivo.read_bytes()[:8], b"\x89PNG\r\n\x1a\n")
        self.fazer("aparencia clara")


class ComJanela(ComInstalador):
    def setUp(self) -> None:
        super().setUp()
        self.casa = self.pasta / "casa"
        self.runtimes = self.casa / "Library/Application Support/APK Runtime/Runtime"
        self.runtimes.mkdir(parents=True)
        # Numa pasta só dele: um Runtime ao lado seria o que vem com o programa.
        (self.pasta / "programa").mkdir()
        self.programa = compilar_janela(self.pasta / "programa/janela", "-DJANELA_DE_TESTE")
        criar_chaveiro(self, self.chaveiro)

    def fechar_o_app(self, janela: JanelaDeTeste) -> None:
        for pid in pids_do_grupo(janela.processo.pid) - {janela.processo.pid}:
            os.kill(pid, signal.SIGTERM)
        limite = time.monotonic() + PRAZO_S
        while pids_do_grupo(janela.processo.pid) != {janela.processo.pid}:
            self.assertLess(time.monotonic(), limite, "o app não terminou")
            time.sleep(0.05)

    def abrir_o_app(self, janela: JanelaDeTeste, comando: str) -> None:
        """Abre pela janela. Com o app aberto, só Abrir continua ligado."""
        janela.fazer(comando)
        limite = time.monotonic() + PRAZO_S
        while not (self.raiz / PACOTE / "dados/shared_prefs/hello.xml").is_file():
            self.assertLess(time.monotonic(), limite, "o app não abriu")
            time.sleep(0.05)
        janela.fazer("recarregar")
        janela.esperar(lambda t: "Versão 1.0, aberto" in t.textos(), "o app aberto na lista")
        for acao in ("Atualizar…", "Remover…"):
            self.assertEqual(
                janela.pedir(f"menu {NOME};{acao}"), {"erro": f"{acao} está desligado"}
            )
        self.fechar_o_app(janela)
        janela.fazer("recarregar")
        janela.esperar(lambda t: "Versão 1.0" in t.textos(), "o app fechado na lista")


class Painel(ComJanela):
    def setUp(self) -> None:
        super().setUp()
        self.runtime = runtime_de_teste(self.pasta)
        self.apk_runtime = self.runtime / COMANDO.name
        (self.runtimes / "atual").symlink_to(self.runtime)

    def abrir(self) -> JanelaDeTeste:
        return JanelaDeTeste(self, self.programa)

    def nova_versao(self) -> Path:
        return apk_de_teste.assinar(
            apk_de_teste.montar(self.pasta, NOME, 2),
            self.pasta / "hello-kotlin-2.apk",
            apk_de_teste.chave_de_depuracao(),
        )

    def instalados(self) -> str:
        return self.certo("listar")

    def test_cada_acao_pela_janela(self) -> None:
        janela = self.abrir()
        vazia = janela.esperar(lambda t: t.diz("Nenhum app instalado"), "a lista vazia")
        self.assertTrue(vazia.ligado("Escolher APK…"))
        janela.fotografar("1-vazia")

        # Escolher, conferir e desistir: nada muda.
        janela.fazer(f"escolher {APK}")
        janela.fazer("clicar Escolher APK…")
        folha = janela.esperar(lambda t: t.ligado("Instalar"), "a folha do APK")
        self.assertIn("Versão 1.0.", folha.textos())
        self.assertIn("Instale só se você confia em quem fez este arquivo.", folha.textos())
        janela.fazer("clicar Cancelar")
        janela.esperar(lambda t: t.folha is None, "a folha fechada")
        self.assertEqual(self.instalados(), "")

        # Arrastar: só um APK serve. Com ele, instalar.
        outro = self.pasta / "leia-me.txt"
        outro.write_text("não é um APK", encoding="utf-8")
        self.assertFalse(janela.fazer(f"arrastar {outro}"))
        self.assertTrue(janela.fazer(f"sobre {APK}"))
        janela.fotografar("2-arrastando")
        self.assertTrue(janela.fazer(f"arrastar {APK}"))
        janela.esperar(lambda t: t.ligado("Instalar"), "a folha do APK arrastado")
        time.sleep(3)  # O ícone vem depois, da VM, e a folha não diz que ele chegou.
        self.assertNotIn(PACOTE, janela.ler().textos())
        janela.fotografar("3-conferir")
        janela.fazer("clicar Mostrar detalhes")
        janela.esperar(lambda t: PACOTE in t.textos(), "os detalhes")
        self.assertEqual(self.instalados(), "")
        janela.fazer("clicar Instalar")
        lista = janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "o app na lista")
        self.assertTrue(lista.diz(f"{CITADO} instalado."))
        self.assertIn("Versão 1.0", lista.textos())
        self.assertEqual(self.instalados(), f"{PACOTE}\t1.0\t{NOME}\n")
        app = self.lancadores / f"{NOME}.app"
        self.assertTrue(app.is_dir())
        janela.fotografar("4-lista")
        janela.fazer("clicar Fechar")
        janela.esperar(lambda t: not t.diz("instalado."), "o aviso fechado")

        self.abrir_o_app(janela, f"clicar Abrir {NOME}")

        # Atualizar por arquivo, a partir do app, e voltar.
        janela.fazer(f"escolher {self.nova_versao()}")
        janela.fazer(f"menu {NOME};Atualizar…")
        folha = janela.esperar(lambda t: t.ligado("Atualizar"), "a folha da versão nova")
        self.assertTrue(folha.diz("Da versão 1.0 para a 2.0, com os dados do app mantidos."))
        janela.fazer("clicar Atualizar")
        janela.esperar(lambda t: t.diz("atualizado da versão 1.0 para a 2.0"), "a versão nova")
        self.assertEqual(self.instalados(), f"{PACOTE}\t2.0\t{NOME}\n")
        dados = self.raiz / PACOTE / "dados/shared_prefs/hello.xml"
        self.assertTrue(dados.is_file(), "os dados do app sumiram")
        janela.fazer(f"menu {NOME};Voltar…")
        folha = janela.esperar(lambda t: t.ligado("Voltar"), "a folha da volta")
        self.assertTrue(folha.diz(f"Voltar {CITADO} para a versão 1.0?"))
        janela.fazer("clicar Voltar")
        janela.esperar(lambda t: t.diz("voltou da versão 2.0 para a 1.0"), "a versão de antes")
        self.assertEqual(self.instalados(), f"{PACOTE}\t1.0\t{NOME}\n")
        self.assertTrue(dados.is_file(), "os dados do app sumiram")

        # Remover pede confirmação, e cancelar não remove.
        janela.fazer(f"menu {NOME};Remover…")
        folha = janela.esperar(lambda t: t.ligado("Remover"), "a folha da remoção")
        self.assertTrue(folha.diz("Não dá para desfazer."))
        janela.fotografar("5-remover")
        janela.fazer("clicar Cancelar")
        janela.esperar(lambda t: t.folha is None, "a folha fechada")
        self.assertTrue(app.is_dir())
        janela.fazer(f"menu {NOME};Remover…")
        janela.esperar(lambda t: t.ligado("Remover"), "a folha da remoção")
        janela.fazer("clicar Remover")
        janela.esperar(lambda t: t.diz("Nenhum app instalado"), "a lista vazia de novo")
        self.assertEqual(list(self.raiz.iterdir()), [])
        self.assertEqual(list(self.lancadores.iterdir()), [])

        # As licenças e os avisos do que o Runtime leva, no menu do programa.
        avisos = (self.runtime / "AVISOS.txt").read_text(encoding="utf-8")
        self.assertEqual(janela.fazer("licencas"), avisos)

        # Fechar a janela termina o programa.
        self.assertNotIn(app_em_primeiro_plano(), pids_do_grupo(janela.processo.pid))
        janela.processo.stdin.write("fechar\n")
        janela.processo.stdin.flush()
        self.assertEqual(janela.processo.wait(timeout=PRAZO_S), 0)
        self.assertEqual(pids_do_grupo(janela.processo.pid), set())

    def test_encerrar_no_meio_da_instalacao_nao_deixa_metade(self) -> None:
        """Enquanto o ícone é desenhado, a instalação para. Depois, ela vai até o fim."""
        janela = self.abrir()
        janela.esperar(lambda t: t.diz("Nenhum app instalado"), "a lista vazia")
        self.assertTrue(janela.fazer(f"arrastar {APK}"))
        janela.esperar(lambda t: t.ligado("Instalar"), "a folha do APK")
        janela.fazer("clicar Instalar")
        janela.esperar(lambda t: t.diz(f"Instalando {CITADO}…"), "a instalação começada")
        inicio = time.monotonic()
        janela.fazer("encerrar")
        self.assertEqual(janela.processo.wait(timeout=PRAZO_S), 0)
        self.assertLess(time.monotonic() - inicio, 5)
        instalado = self.instalados()
        self.assertIn(instalado, ("", f"{PACOTE}\t1.0\t{NOME}\n"))
        self.assertEqual((self.lancadores / f"{NOME}.app").is_dir(), instalado != "")
        self.assertEqual(pids_do_grupo(janela.processo.pid), set())

    def test_encerrar_no_meio_de_uma_remocao_que_falha_deixa_ler_o_motivo(self) -> None:
        self.certo("instalar", APK)
        janela = self.abrir()
        janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "o app na lista")
        # O security espera quem escreva no chaveiro, e a remoção, por ele.
        guardado = self.chaveiro.with_suffix(".guardado")
        self.chaveiro.rename(guardado)
        os.mkfifo(self.chaveiro)
        self.addCleanup(guardado.rename, self.chaveiro)
        janela.fazer(f"menu {NOME};Remover…")
        janela.esperar(lambda t: t.ligado("Remover"), "a folha da remoção")
        janela.fazer("clicar Remover")
        preso = self.security_da(janela)
        janela.fazer("encerrar")
        janela.esperar(lambda t: t.folha is None, "a folha fechada")
        os.kill(preso, signal.SIGTERM)
        falhou = f"{CITADO} não foi removido: as credenciais"
        janela.esperar(lambda t: t.diz(falhou), "o motivo, com a janela ainda aberta")
        self.assertIsNone(janela.processo.poll())
        self.assertEqual(self.instalados(), f"{PACOTE}\t1.0\t{NOME}\n")
        janela.fazer("encerrar")
        self.assertEqual(janela.processo.wait(timeout=PRAZO_S), 0)

    def security_da(self, janela: JanelaDeTeste) -> int:
        """O security que a janela chamou, já em curso."""
        limite = time.monotonic() + PRAZO_S
        procurar = ("pgrep", "-g", str(janela.processo.pid), "-x", "security")
        while not (achado := subprocess.run(procurar, capture_output=True, check=False).stdout):
            self.assertLess(time.monotonic(), limite, "a remoção não chamou o security")
            time.sleep(0.05)
        return int(achado)

    def test_cancelar_no_meio_da_instalacao(self) -> None:
        janela = self.abrir()
        janela.esperar(lambda t: t.diz("Nenhum app instalado"), "a lista vazia")
        self.assertTrue(janela.fazer(f"arrastar {APK}"))
        janela.esperar(lambda t: t.ligado("Instalar"), "a folha do APK")
        janela.fazer("clicar Instalar")
        janela.esperar(lambda t: t.diz(f"Instalando {CITADO}…"), "a instalação começada")
        janela.fazer("clicar Cancelar")
        janela.esperar(lambda t: t.folha is None, "a folha fechada")
        self.assertEqual(self.instalados(), "")
        self.assertEqual(list(self.raiz.glob("*")), [])

    def test_a_folha_tem_altura_maxima_com_os_botoes_a_vista(self) -> None:
        """O texto é de quem fez o APK. Com o dobro dele, a folha tem a mesma altura."""
        janela = self.abrir()
        janela.esperar(lambda t: t.diz("Nenhum app instalado"), "a lista vazia")
        alturas = []
        for versao, letras in ((2, 40), (3, 78)):
            nomes = (f"{chr(ord('A') + n)}{'W' * letras}" for n in range(5))
            pedidas = "".join(f'<uses-library android:name="{nome}" />' for nome in nomes)
            montado = apk_de_teste.montar(self.pasta, "W" * 80, versao, na_aplicacao=pedidas)
            apk = self.pasta / f"alto-{versao}.apk"
            apk_de_teste.assinar(montado, apk, apk_de_teste.chave_de_depuracao())
            self.assertTrue(janela.fazer(f"arrastar {apk}"))
            janela.esperar(lambda t: t.ligado("Fechar"), "a folha do APK")
            # O botão deles pode estar mais abaixo do que se vê. O atalho os traz para a área.
            janela.fazer("tecla cmd+i")
            janela.esperar(lambda t: PACOTE in t.textos(), "os detalhes")
            foto = self.pasta / "folha.png"
            janela.fazer(f"foto folha {foto}")
            # A foto tem dois pontos de imagem para cada um da janela.
            alturas.append(int.from_bytes(foto.read_bytes()[20:24], "big") / 2)
            janela.fazer("clicar Fechar")
            janela.esperar(lambda t: t.folha is None, "a folha fechada")
        self.assertEqual(alturas[0], alturas[1])
        self.assertLess(alturas[0], 450)

    def test_a_biblioteca_mudada_da_lugar_a_do_programa(self) -> None:
        """O macOS mata, sem dizer nada, o processo que lê uma página diferente da assinada."""
        do_programa = self.programa.parent / "Runtime"
        subprocess.run(["cp", "-cR", str(self.runtime), str(do_programa)], check=True)
        nome = "system/lib64/libjanela.dylib"
        listar = ("nm", "-g", str(self.runtime / nome))
        simbolos = subprocess.run(listar, capture_output=True, text=True, check=True).stdout
        entrada = next(
            s for s in simbolos.splitlines() if s.endswith(" _janela_do_programa_no_teste")
        )
        onde = int(entrada.split()[0], 16) + 8
        with (self.runtime / nome).open("r+b") as biblioteca:
            biblioteca.seek(onde)
            byte = biblioteca.read(1)[0]
            biblioteca.seek(onde)
            biblioteca.write(bytes([byte ^ 1]))
        janela = self.abrir()
        janela.esperar(lambda t: t.diz("Nenhum app instalado"), "a janela do programa")

    def test_a_janela_de_teste_nunca_procura_no_github_de_verdade(self) -> None:
        argumentos = self.abrir().processo.args
        self.assertIn("--github", argumentos)
        endereco = argumentos[argumentos.index("--github") + 1]
        self.assertTrue(endereco.startswith("http://127.0.0.1:"), endereco)

    def test_so_com_o_teclado(self) -> None:
        janela = self.abrir()
        janela.esperar(lambda t: t.diz("Nenhum app instalado"), "a lista vazia")
        for atalho in ("return", "cmd+o"):
            janela.fazer(f"escolher {APK}")
            janela.fazer(f"tecla {atalho}")
            janela.esperar(lambda t: t.ligado("Instalar"), f"a folha por {atalho}")
            janela.fazer("tecla esc")
            janela.esperar(lambda t: t.folha is None, "a folha fechada pela Esc")
        self.assertEqual(self.instalados(), "")
        janela.fazer(f"escolher {APK}")
        janela.fazer("tecla cmd+o")
        janela.esperar(lambda t: t.ligado("Instalar"), "a folha do APK")
        janela.fazer("tecla cmd+i")
        janela.esperar(lambda t: PACOTE in t.textos(), "os detalhes")
        janela.fazer("tecla return")
        janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "o app instalado")
        janela.fazer("tecla esc")
        janela.esperar(lambda t: not t.diz("instalado."), "o aviso fechado pela Esc")

        janela.fazer("tecla baixo")
        self.abrir_o_app(janela, "tecla return")

        # Na folha de um botão só, a Esc também sai. Um APK mais antigo que o instalado não segue.
        self.certo("atualizar", PACOTE, self.nova_versao())
        self.assertTrue(janela.fazer(f"arrastar {APK}"))
        folha = janela.esperar(lambda t: t.ligado("Fechar"), "a folha do APK mais antigo")
        self.assertTrue(folha.diz("A versão instalada, 2.0, é mais nova."))
        janela.fazer("tecla esc")
        janela.esperar(lambda t: t.folha is None, "a folha fechada pela Esc")

        # Return não apaga nada: remover pede o atalho dele duas vezes.
        janela.fazer("tecla cmd+apagar")
        janela.esperar(lambda t: t.ligado("Remover"), "a folha da remoção")
        janela.fazer("tecla return")
        time.sleep(0.5)
        self.assertTrue(janela.ler().ligado("Remover"))
        janela.fazer("tecla esc")
        janela.esperar(lambda t: t.folha is None, "a folha fechada")
        self.assertEqual(self.instalados(), f"{PACOTE}\t2.0\t{NOME}\n")
        janela.fazer("tecla cmd+apagar")
        janela.esperar(lambda t: t.ligado("Remover"), "a folha da remoção")
        janela.fazer("tecla cmd+apagar")
        janela.esperar(lambda t: t.diz("Nenhum app instalado"), "a lista vazia")
        self.assertEqual(self.instalados(), "")

    def test_o_que_o_voiceover_le(self) -> None:
        janela = self.abrir()
        vazia = janela.esperar(lambda t: t.diz("Nenhum app instalado"), "a lista vazia")
        self.assertEqual(
            self.lidos(vazia),
            [
                (TEXTO, "Nenhum app instalado"),
                (TEXTO, "Escolha um APK deste computador ou arraste-o para cá."),
                (BOTAO, "Escolher APK…"),
            ],
        )
        self.assertTrue(janela.fazer(f"arrastar {APK}"))
        folha = janela.esperar(lambda t: t.ligado("Instalar"), "a folha do APK")
        self.assertEqual((folha.folha["papel"], folha.folha["nome"]), ("AXSheet", NOME))
        self.assertEqual(
            self.lidos(folha),
            [
                (TEXTO, NOME),
                (TEXTO, "Versão 1.0."),
                (TEXTO, "As próximas versões precisam vir do mesmo autor."),
                (TEXTO, "Instale só se você confia em quem fez este arquivo."),
                (BOTAO, "Mostrar detalhes"),
                (BOTAO, "Cancelar"),
                (BOTAO, "Instalar"),
            ],
        )
        janela.fazer("clicar Instalar")
        lista = janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "o app na lista")
        self.assertEqual(
            self.lidos(lista),
            [
                ("AXTable", "Apps instalados"),
                (TEXTO, NOME),
                (TEXTO, "Versão 1.0"),
                (BOTAO, f"Abrir {NOME}"),
                ("AXMenuButton", f"Mais ações para {NOME}"),
                ("AXImage", "Pronto"),
                (TEXTO, f"{CITADO} instalado."),
                (BOTAO, "Fechar"),
                (BOTAO, "Escolher APK…"),
            ],
        )
        # O que passa rápido demais para aparecer na janela também não é dito.
        *andamento, fim = janela.fazer("anuncios")
        self.assertEqual(fim, f"{CITADO} instalado.")
        self.assertIn(f"Instalando {CITADO}…", andamento)
        espera = "Esperando outro trabalho do APK Runtime terminar…"
        self.assertLessEqual(set(andamento), {"Conferindo o APK…", espera, f"Instalando {CITADO}…"})
        janela.fazer(f"menu {NOME};Remover…")
        folha = janela.esperar(lambda t: t.ligado("Remover"), "a folha da remoção")
        self.assertEqual(folha.folha["nome"], f"Remover {CITADO}?")
        self.assertEqual(
            self.lidos(folha),
            [
                (TEXTO, f"Remover {CITADO}?"),
                ("AXImage", "Atenção"),
                (
                    TEXTO,
                    "O app, os dados e as senhas que ele guardou saem deste computador. "
                    "Não dá para desfazer.",
                ),
                (BOTAO, "Cancelar"),
                (BOTAO, "Remover"),
            ],
        )

    def lidos(self, tela: Tela) -> list[tuple[str, str]]:
        """O papel e o nome do que se lê e se aciona, na ordem. Os botões e o título da janela são
        do macOS, e as caixas em volta não têm o que dizer."""
        return [
            (e["papel"], e["nome"])
            for e in tela.frente
            if e["papel"] not in CAIXAS and e["tipo"] not in DA_JANELA and TITULO not in e["nome"]
        ]


class SemRuntime(unittest.TestCase):
    def test_sem_o_runtime_o_programa_diz_onde_ele_devia_estar(self) -> None:
        with tempfile.TemporaryDirectory() as pasta:
            r = subprocess.run(
                [str(COMANDO.parent / "system/bin/janela")],
                env={"HOME": pasta},
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                check=False,
                timeout=PRAZO_S,
            )
        lugar = f"{pasta}/Library/Application Support/APK Runtime/Runtime/atual"
        motivo = f"APK Runtime: o Runtime não está em {lugar} ou está incompleto.\n"
        self.assertEqual(r.returncode, 1)
        self.assertTrue(r.stderr.endswith(motivo), r.stderr)


if __name__ == "__main__":
    unittest.main()
