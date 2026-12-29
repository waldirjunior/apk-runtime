# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste das metas D6.3 a D6.6 (pareamento.sh): o Orca Mobile oficial, sem modificação, pareado com
um servidor do Orca de teste, isolado do que o usuário usa (orca/servidor.py).

Instala o APK da versão mais recente, abre pelo Lançador com a janela de teste do macOS, pareia
colando o código, abre um terminal e confere, nos arquivos que os comandos digitados deixam do
lado do servidor: digitação com acento, teclas de controle, colagem, um programa de tela cheia e o
número de colunas em três larguras da janela e nas duas escalas de tela. Confere também a cor que
o terminal desenha, que a saída contínua chega ao fim, e que o terminal volta depois de a rede cair,
de o servidor reiniciar e de os dois ficarem parados. Fecha, abre sem parear de novo e remove.
Noutra Instalação, faz o mesmo com a versão de referência e a atualiza para a mais recente, que
abre pareada, na mesma sessão de terminal. A credencial não aparece no log nem em claro na
Instalação, e nada fica rodando.

Sem o Orca instalado neste Mac, o teste é pulado: o que ele prova fica para o roteiro manual."""

from __future__ import annotations

import base64
import json
import os
import re
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "orca"))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

import servidor
from chaveiro_de_teste import criar_chaveiro
from orca_mobile import PACOTE, RECENTE, REFERENCIA, apk
from teste_instalador import COMANDO
from teste_janela import RAIZ, app_em_primeiro_plano, pids_do_grupo
from teste_lancador import runtime_de_teste
from teste_vm_art import servicos_no_android

FOTOS = RAIZ / "saida/integracao-degrau-6"
PRAZO_S = 60
PARADO_S = 20
FIM_DOS_AUXILIARES_S = 3
SEGUNDOS_DE_SAIDA = 10
ROXO = "ff8000ff"
PROIBIDOS = re.compile(
    r"FATAL EXCEPTION|No implementation found|dlopen failed|cannot locate symbol"
)
SAIDA_CONTINUA = """\
use Time::HiRes qw(time sleep);
$| = 1;
my ($fim, $n) = (time + $ARGV[0], 0);
while (time < $fim) {
    for (1 .. 40) { $n++; printf "\\e[3%dmlinha %07d de saída\\e[0m\\n", 1 + $n % 6, $n }
    sleep 0.02;
}
open my $f, ">", "linhas"; print $f $n;
"""
# As linhas que o app escreve no diário de conexões dele quando baixa, abre ou remonta a página.
DIARIO_DA_PAGINA = re.compile(
    rb'"ts":(\d+),"level":"(\w+)","code":"[^"]*",'
    rb'"message":"(Web shell: [^"]*)"(?:,"detail":"([^"]*)")?'
)


def nome_do_servidor() -> str:
    """O nome com que o servidor de teste aparece na lista do app: o deste Mac."""
    return socket.gethostname().partition(".")[0]


class App:
    """O app aberto pelo Lançador com o AppPorComandos no lugar do programa dele."""

    def __init__(self, teste: ComServidor, vez: int) -> None:
        self.teste = teste
        self.pasta = teste.raiz / PACOTE / "dados/cache/teste"
        self.pasta.mkdir(parents=True, exist_ok=True)
        # Aberto dos dois lados: esta ponta não espera o app, e ele não vê o fim entre comandos.
        caminho = self.pasta / "comandos"
        caminho.unlink(missing_ok=True)
        os.mkfifo(caminho, 0o600)
        self.comandos = os.open(caminho, os.O_RDWR)
        teste.addCleanup(os.close, self.comandos)
        self.log = teste.pasta / f"log-{vez}.txt"
        servicos, classpath = servicos_no_android()
        with self.log.open("w", encoding="utf-8") as erros:
            self.processo = subprocess.Popen(
                [
                    *(*teste.runtime, "executar", PACOTE, "--janela-de-teste", "--rede-de-teste"),
                    *("--chaveiro", str(teste.chaveiro), *servicos),
                    *("--", *teste.OPCOES_DA_VM, "-cp", classpath),
                    *("apkruntime.servicos.AppPorComandos", f"/data/app/{PACOTE}/base.apk"),
                    f"/data/data/{PACOTE}/cache/teste",
                ],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=erros,
                text=True,
                encoding="utf-8",
                start_new_session=True,
            )
        self.grupo = self.processo.pid
        self.ler()

    def ler(self) -> str:
        assert self.processo.stdout
        linha = self.processo.stdout.readline().rstrip("\n")
        self.teste.assertTrue(linha.startswith("ok"), linha + self.log.read_text("utf-8")[-4000:])
        self.teste.assertNotIn(app_em_primeiro_plano(), pids_do_grupo(self.grupo))
        return linha[len("ok ") :]

    def fazer(self, *comandos: str) -> str:
        resposta = ""
        for comando in comandos:
            os.write(self.comandos, f"{comando}\n".encode())
            resposta = self.ler()
        return resposta

    def script(self, texto: str) -> str:
        (self.pasta / "script.js").write_text(texto, encoding="utf-8")
        return self.fazer("script script.js")

    def copiar(self, texto: str) -> None:
        arquivo = self.pasta / "copiado"
        arquivo.write_text(texto, encoding="utf-8")
        self.fazer("copiar copiado")
        arquivo.unlink()

    def fechar(self) -> None:
        self.fazer("fechar")
        self.teste.assertEqual(self.processo.wait(timeout=PRAZO_S), 0)
        # Os auxiliares do CEF saem ao ver que o app acabou.
        limite = time.monotonic() + FIM_DOS_AUXILIARES_S
        while (vivos := pids_do_grupo(self.grupo)) and time.monotonic() < limite:
            time.sleep(0.05)
        self.teste.assertEqual(vivos, set(), "processo vivo depois do fim")

    def encerrar(self) -> None:
        for pid in pids_do_grupo(self.grupo):
            subprocess.run(["kill", "-KILL", str(pid)], check=False)
        self.processo.communicate()


@unittest.skipIf(
    servidor.FALTA,
    "PULADO: o pareamento e o terminal precisam do Orca instalado neste Mac, e falta "
    + ", ".join(servidor.FALTA),
)
class ComServidor(unittest.TestCase):
    """O Orca Mobile oficial e um servidor do Orca, isolado, com os passos que os testes e as
    medidas fazem com os dois."""

    OPCOES_DA_VM: tuple[str, ...] = ()

    def setUp(self) -> None:
        temporaria = tempfile.TemporaryDirectory()
        self.addCleanup(temporaria.cleanup)
        self.pasta = Path(temporaria.name).resolve()
        self.raiz = self.pasta / "Instalacoes"
        self.chaveiro = self.pasta / "teste.keychain-db"
        criar_chaveiro(self, self.chaveiro)
        self.lancadores = self.pasta / "Lancadores"
        runtime = runtime_de_teste(self.pasta)
        # Como o `runtime instalar`: o macOS confere cada arquivo de código novo antes de o app
        # abrir. Com os passos do aceite juntos, o app passava mais de dez segundos parado nisso.
        subprocess.run([str(runtime / "system/bin/preparar-codigo"), str(runtime)], check=True)
        self.runtime = [
            *(str(runtime / COMANDO.name), "--raiz", str(self.raiz)),
            *("--lancadores", str(self.lancadores), "--chaveiro", str(self.chaveiro)),
        ]
        self.orca = servidor.ServidorDeTeste()
        self.addCleanup(self.orca.apagar)

    def comando(self, *argumentos: str) -> None:
        r = subprocess.run(
            [*self.runtime, *argumentos], capture_output=True, text=True, check=False
        )
        self.assertEqual(r.returncode, 0, r.stderr)

    def abrir(self, vez: int) -> App:
        app = App(self, vez)
        self.addCleanup(app.encerrar)
        return app

    # O terminal, visto pelo que os comandos deixam na pasta do projeto.

    def esperar_arquivo(self, nome: str, prazo_s: float = PRAZO_S) -> str | None:
        limite = time.monotonic() + prazo_s
        while time.monotonic() < limite:
            arquivo = self.orca.projeto / nome
            if arquivo.exists() and (texto := arquivo.read_text(encoding="utf-8")):
                arquivo.unlink()
                return texto.strip()
            time.sleep(0.05)
        return None

    def rodar(self, app: App, comando: str) -> str | None:
        """Digita o comando com a saída num arquivo, que só fica pronto quando ele termina."""
        app.fazer(f"digitar {{ {comando}; }} > parte; mv parte resposta", "tecla enter")
        return self.esperar_arquivo("resposta")

    def esperar_terminal(self, app: App, x: int = 50) -> float:
        """Toca no terminal e digita até ele responder; devolve quantos segundos levou."""
        inicio = time.monotonic()
        while time.monotonic() < inicio + PRAZO_S:
            app.fazer(f"tocar-no-meio {x}", "ctrl c", "digitar echo vivo > vivo", "tecla enter")
            if self.esperar_arquivo("vivo", 1) == "vivo":
                return time.monotonic() - inicio
        app.fazer("foto falha.png")
        FOTOS.mkdir(parents=True, exist_ok=True)
        shutil.copy(app.pasta / "falha.png", FOTOS)
        shutil.copy(app.log, FOTOS / "falha-app.txt")
        shutil.copy(self.orca.pasta / "tmp/erros.txt", FOTOS / "falha-servidor.txt")
        banco = self.raiz / PACOTE / "dados/databases/RKStorage"
        diario = DIARIO_DA_PAGINA.findall(banco.read_bytes())
        linhas = sorted(b" ".join(linha) for linha in set(diario))
        (FOTOS / "falha-pagina.txt").write_bytes(b"\n".join(linhas))
        self.fail(f"o terminal não respondeu; a tela e os logs estão em {FOTOS}")

    # Os passos.

    def parear(self, app: App) -> str:
        self.orca.parear()
        codigo = self.orca.codigo.read_text(encoding="utf-8")
        app.fazer("tocar Paste code", "esperar Paste pairing code", "tocar-no-campo")
        app.copiar(codigo)
        self.orca.codigo.unlink()
        app.fazer("comando v", "tocar Save", "esperar How should sessions open?")
        app.fazer("tocar Open sessions in the terminal", "tocar Skip notifications for now")
        oferta = json.loads(base64.urlsafe_b64decode(codigo.partition("code=")[2] + "=="))
        return oferta["deviceToken"]

    @staticmethod
    def abrir_o_projeto(app: App) -> None:
        """Toca no projeto com a lista já inteira: a página mostra os projetos antes de o servidor
        dizer que não há bots, e essa resposta põe a seção deles em cima e empurra o resto."""
        app.fazer("esperar-na-pagina No bots yet.", "tocar-na-pagina main")

    def digitar(self, app: App) -> None:
        self.assertEqual(self.rodar(app, "echo ação, ç e €"), "ação, ç e €")
        app.fazer("digitar sleep 100", "tecla enter")
        time.sleep(1)
        app.fazer("ctrl c")
        self.assertEqual(self.rodar(app, "echo $?"), "130")
        app.fazer("digitar echo errado > teclass", "tecla backspace", "tecla enter")
        self.assertEqual(self.esperar_arquivo("teclas"), "errado")
        app.fazer("tecla cima", "tecla enter")
        self.assertEqual(self.esperar_arquivo("teclas"), "errado", "a seta não trouxe o comando")
        (self.orca.projeto / "alvo-com-nome-longo").write_text("alvo", encoding="utf-8")
        app.fazer("digitar cp alvo-com", "tecla tab", "digitar copia", "tecla enter")
        self.assertEqual(self.esperar_arquivo("copia"), "alvo", "o Tab não completou")

    def colar(self, app: App) -> None:
        app.copiar("echo 'colado: ção' > colado")
        app.fazer("comando v")
        time.sleep(1)
        app.fazer("tecla enter")
        self.assertEqual(self.esperar_arquivo("colado"), "colado: ção")
        # O botão de colar do app manda o texto em bloco, com as quebras de linha.
        app.copiar("echo um > linhas-coladas\necho dois >> linhas-coladas")
        app.fazer("tocar-na-pagina Paste from clipboard")
        time.sleep(1)
        app.fazer("tecla enter")
        time.sleep(1)
        self.assertEqual(self.esperar_arquivo("linhas-coladas"), "um\ndois")

    def tela_cheia(self, app: App) -> None:
        app.fazer("digitar vim -u NONE nota", "tecla enter")
        time.sleep(1)
        app.fazer("digitar iprimeira ção", "tecla enter", "digitar segunda", "tecla esc")
        app.fazer("digitar :wq", "tecla enter")
        self.assertEqual(self.esperar_arquivo("nota"), "primeira ção\nsegunda")

    def desenhar(self, app: App) -> None:
        self.assertEqual(app.fazer(f"pixels {ROXO}"), "0")
        app.fazer("digitar printf '\\e[48;2;128;0;255m%20s\\e[0m\\n' ''", "tecla enter")
        limite = time.monotonic() + PRAZO_S
        while (pixels := int(app.fazer(f"pixels {ROXO}"))) < 1000:
            self.assertLess(time.monotonic(), limite, f"o terminal não desenhou: {pixels} pixels")

    def saida_continua(self, app: App) -> None:
        """Só o comportamento: as linhas saem todas, e o terminal volta a responder. Os quadros por
        segundo são do medir-saida-continua.sh."""
        self.comecar_a_saida_continua(app)
        linhas = self.esperar_arquivo("linhas", SEGUNDOS_DE_SAIDA + PRAZO_S)
        self.assertIsNotNone(linhas, "a saída contínua não terminou")
        print(f"medida: {linhas} linhas de saída", flush=True)
        self.esperar_terminal(app)

    def comecar_a_saida_continua(self, app: App) -> None:
        (self.orca.projeto / "continua.pl").write_text(SAIDA_CONTINUA, encoding="utf-8")
        app.fazer(f"digitar perl continua.pl {SEGUNDOS_DE_SAIDA + 1}", "tecla enter")

    def redimensionar(self, app: App) -> None:
        colunas = {}
        for largura, altura, meio in (
            (360, 640, 50),
            (1000, 700, 65),
            (1200, 700, 65),
            (360, 640, 50),
        ):
            app.fazer(f"tamanho {largura}x{altura}")
            time.sleep(2)
            self.esperar_terminal(app, meio)
            colunas.setdefault(largura, []).append(int(self.rodar(app, "tput cols") or 0))
        print(f"medida: colunas por largura da janela: {colunas}", flush=True)
        self.assertEqual(*colunas[360])
        self.assertLess(colunas[360][0], colunas[1000][0])
        self.assertLess(colunas[1000][0], colunas[1200][0])

    def retina(self, app: App) -> None:
        """A mesma janela em 1x e em 2x: as mesmas colunas, com o dobro de pixels de cada lado."""
        colunas, larguras = [], []
        for escala in (1, 2):
            app.fazer(f"escala {escala}")
            time.sleep(1)
            self.esperar_terminal(app)
            colunas.append(self.rodar(app, "tput cols"))
            app.fazer("foto escala.png")
            larguras.append(struct.unpack(">I", (app.pasta / "escala.png").read_bytes()[16:20])[0])
        self.assertEqual(*colunas)
        self.assertEqual(larguras[1], 2 * larguras[0])

    def marcar_a_sessao(self, app: App) -> None:
        self.assertEqual(self.rodar(app, "MARCA=ficou; echo 1"), "1")

    def conferir_a_sessao(self, app: App) -> None:
        self.assertEqual(self.rodar(app, "echo $MARCA"), "ficou", "a sessão não é a mesma")

    def cair_e_trocar_a_rede(self, app: App) -> dict[str, float]:
        """Em quantos segundos o terminal responde de novo depois de cada mudança."""
        voltas = {}
        app.fazer("rede cai")
        time.sleep(PARADO_S / 4)
        app.fazer("digitar echo perdido > perdido", "tecla enter")
        self.assertIsNone(self.esperar_arquivo("perdido", 2), "o terminal respondeu sem rede")
        app.fazer("rede volta")
        voltas["a rede cair e voltar"] = self.esperar_terminal(app)
        app.fazer("rede troca")
        voltas["a rede dar lugar a outra"] = self.esperar_terminal(app)
        return voltas

    def reconectar(self, app: App) -> None:
        self.marcar_a_sessao(app)
        voltas = self.cair_e_trocar_a_rede(app)
        self.orca.cair()
        self.orca.subir()
        voltas["o servidor reiniciar"] = self.esperar_terminal(app)
        self.conferir_a_sessao(app)
        for quem, pids in (
            ("o servidor", self.orca.processos()),
            ("o app", pids_do_grupo(app.grupo)),
        ):
            self.sinalizar(pids, signal.SIGSTOP)
            time.sleep(PARADO_S)
            self.sinalizar(pids, signal.SIGCONT)
            voltas[f"{quem} ficar parado {PARADO_S} s"] = self.esperar_terminal(app)
        self.mostrar_as_voltas(voltas)

    @staticmethod
    def mostrar_as_voltas(voltas: dict[str, float]) -> None:
        for oque, segundos in voltas.items():
            print(f"medida: terminal de volta depois de {oque}: {segundos:.1f} s", flush=True)

    @staticmethod
    def sinalizar(pids: set[int], sinal: signal.Signals) -> None:
        subprocess.run(["kill", f"-{sinal.name[3:]}", *map(str, pids)], check=True)

    def conferir_segredo(self, segredo: str) -> None:
        arquivos = [p for p in self.raiz.rglob("*") if p.is_file() and not p.is_symlink()]
        for caminho in (*arquivos, *self.pasta.glob("log-*.txt")):
            self.assertNotIn(segredo.encode(), caminho.read_bytes(), caminho)

    def usar(self, app: App) -> None:
        for passo in (
            self.digitar,
            self.colar,
            self.tela_cheia,
            self.desenhar,
            self.saida_continua,
            self.redimensionar,
            self.retina,
            self.reconectar,
        ):
            passo(app)
            print(f"ok {passo.__name__.replace('_', ' ')}", flush=True)

    def abrir_pareado(self, vez: int) -> App:
        """Abre sem parear de novo e volta à sessão de terminal que ficou aberta."""
        app = self.abrir(vez)
        app.fazer("esperar Computers")
        app.fazer(f"tocar Open {nome_do_servidor()}")
        self.abrir_o_projeto(app)
        self.esperar_terminal(app)
        self.conferir_a_sessao(app)
        return app

    def abrir_e_parear(self, versao: str) -> tuple[App, str]:
        """Instala, abre, pareia e abre um terminal; devolve o app e a credencial."""
        self.orca.subir()
        self.assertEqual(self.orca.conferir(), [], "o servidor de teste não está isolado")
        self.orca.orca("repo", "add", "--path", self.orca.projeto)
        self.comando("instalar", str(apk(versao)))

        app = self.abrir(1)
        segredo = self.parear(app)
        app.fazer("esperar-na-pagina projeto")
        print("ok pareado colando o código, e a página do servidor no WebView", flush=True)
        self.abrir_o_projeto(app)
        app.fazer("tocar-na-pagina New tab", "tocar-na-pagina Terminal")
        self.esperar_terminal(app)
        print("ok terminal aberto", flush=True)
        return app, segredo

    def do_pareamento_ao_uso(self, versao: str) -> str:
        """Instala, pareia, usa o terminal, fecha e abre de novo; devolve a credencial."""
        app, segredo = self.abrir_e_parear(versao)
        self.usar(app)
        app.fechar()
        self.conferir_segredo(segredo)

        self.abrir_pareado(2).fechar()
        self.conferir_segredo(segredo)
        print("ok fechado e aberto: ainda pareado, na mesma sessão de terminal", flush=True)
        return segredo

    def remover(self) -> None:
        for log in self.pasta.glob("log-*.txt"):
            self.assertEqual(PROIBIDOS.findall(log.read_text("utf-8")), [], log.name)
        self.comando("remover", PACOTE)
        self.assertEqual(list(self.raiz.iterdir()), [])


class Pareamento(ComServidor):
    def test_do_pareamento_ao_remover(self) -> None:
        self.do_pareamento_ao_uso(RECENTE)
        self.remover()

    def test_pareado_antes_de_atualizar(self) -> None:
        segredo = self.do_pareamento_ao_uso(REFERENCIA)
        self.comando("atualizar", PACOTE, str(apk(RECENTE)))
        app = self.abrir_pareado(3)
        print(f"ok atualizado de {REFERENCIA} para {RECENTE}: ainda pareado", flush=True)
        self.usar(app)
        app.fechar()
        self.conferir_segredo(segredo)
        self.remover()


if __name__ == "__main__":
    unittest.main()
