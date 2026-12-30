#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Uma versão do APK Runtime num Mac que nunca teve o projeto: a linha do Terminal, a primeira
abertura da janela e um app instalado e aberto. Quem o chama é .github/workflows/mac-limpo.yml, numa
máquina do GitHub, antes e depois de publicar (docs/guias/publicar-uma-versao.md).

  mac_limpo.py baixar VERSAO PASTA         os arquivos do rascunho, conferidos com o INDICE.txt
  mac_limpo.py rascunho VERSAO PASTA APK   instala deles, por um servidor no lugar do GitHub
  mac_limpo.py publicada VERSAO APK        instala do GitHub, com a linha que a pessoa copia

Os dois últimos instalam de verdade em /Applications e na pasta pessoal, e abrem janelas. Por isso
só rodam numa máquina do GitHub, que é apagada depois. O que cada passo deu, e o que uma máquina
dessas não prova, vai para o resumo da execução."""

from __future__ import annotations

import ctypes
import functools
import getpass
import http.server
import json
import os
import plistlib
import re
import shlex
import signal
import subprocess
import sys
import tempfile
import threading
import time
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from conferir_versao import APP, DMG, INDICE, LISTA, retrato, retratos_em
from juntar_fontes import sha256_de

RAIZ = Path(__file__).resolve().parent.parent
GUIA = RAIZ / "docs/guias/instalar-e-abrir.md"
A_LINHA = re.compile(
    r"^curl --proto '=https' -fsSL (https://github\.com/\S+)/latest/download/instalar\.sh \| bash$",
    re.MULTILINE,
)
NUMERO = re.compile(r"\d+\.\d+\.\d+")
PACOTE = "apkruntime.hello"
NOME = "Hello Kotlin"
SO_DO_SISTEMA = "/usr/bin:/bin:/usr/sbin:/sbin"
PRAZO_DE_INSTALAR_S = 900
PRAZO_S = 300
GRAFICOS = "/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics"
FUNDACAO = "/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation"
NA_TELA = 1  # kCGWindowListOptionOnScreenOnly
PLIST_BINARIO = 200  # kCFPropertyListBinaryFormat_v1_0
MENOR_LADO = 100

SEM_PROVA = """
**O que uma máquina destas não prova**

- **O que o macOS diz a uma pessoa.** {seguranca} O que a linha instala não tem quarentena, e sem
  ela o macOS não pergunta nada. Se uma das duas está desligada, isso não foi provado com ela.
- **O Terminal.** A linha rodou no zsh do macOS, sem a janela do Terminal. Se o macOS pede licença
  para ele trocar um app já instalado, não aparece aqui.
- **A escolha do APK na janela.** Ninguém clica: o app de teste entra pelo comando `apk-runtime`,
  que usa o mesmo Instalador.
- **O que está desenhado.** O teste vê que cada programa pôs uma janela na tela, e não o que há
  nela.
- **Um Mac sem ferramentas de desenvolvedor.** A máquina as tem. A instalação e os programas abertos
  só veem as pastas do sistema, e nelas os atalhos do Xcode falham.
- **O macOS mais antigo que o APK Runtime aceita,** o 14.4, e a regra de uma empresa que o proíba.
"""
SO_NO_RASCUNHO = """- **O caminho até o GitHub.** O script e o DMG vieram de um servidor desta
  máquina, por HTTP. É o modo `publicada` que passa por lá.
"""


class Falha(Exception):
    pass


# ------------------------------------------------------------------------------------- os arquivos


def baixar(numero: str, pasta: Path) -> None:
    """Todos os do rascunho. Quem dá o token ao gh é o ambiente, e só neste comando."""
    repositorio = os.environ["GITHUB_REPOSITORY"]
    comando = [
        "gh",
        "release",
        "download",
        f"v{numero}",
        "--repo",
        repositorio,
        "--dir",
        str(pasta),
    ]
    if subprocess.run(comando, check=False).returncode:
        raise Falha(f"o gh não baixou o rascunho v{numero}")
    print(f"{conferir_com_o_indice(numero, pasta)} arquivos, iguais ao {INDICE}")


def conferir_com_o_indice(numero: str, pasta: Path) -> int:
    """Quantos são, se nenhum falta, sobra ou está diferente do que o índice diz."""
    indice = pasta / INDICE
    if not indice.is_file():
        raise Falha(f"falta o {INDICE}")
    titulo, _, *linhas = indice.read_text(encoding="utf-8").splitlines()
    if not titulo.startswith(f"APK Runtime {numero}, "):
        raise Falha(f"o {INDICE} é de outra versão: {titulo}")
    ditos = {nome: (int(tamanho), resumo) for nome, tamanho, resumo in map(str.split, linhas)}
    achados = {item.name for item in pasta.iterdir()} - {INDICE}
    if diferentes := sorted(achados ^ ditos.keys()):
        raise Falha(f"falta ou sobra: {', '.join(diferentes)}")
    for nome, dito in ditos.items():
        arquivo = pasta / nome
        if (arquivo.stat().st_size, sha256_de(arquivo)) != dito:
            raise Falha(f"{nome} não é o que o {INDICE} diz")
    return len(ditos)


# ------------------------------------------------------------------------------------------- o Mac


class Mac:
    """O Mac da máquina. O teste põe no lugar dele um com pastas temporárias e sem nada na tela."""

    casa = Path.home()
    aplicativos = Path("/Applications")
    # Com os programas que o instalar.sh acha antes dos do macOS.
    ferramentas: Path | None = None
    opcoes: tuple[str, ...] = ()
    quais_janelas = NA_TELA

    @property
    def app(self) -> Path:
        return self.aplicativos / APP

    @property
    def do_runtime(self) -> Path:
        return self.casa / "Library/Application Support/APK Runtime"

    @property
    def em_vigor(self) -> Path:
        return self.do_runtime / "Runtime/atual"

    @property
    def dados(self) -> Path:
        return self.do_runtime / "Instalacoes" / PACOTE / "dados/shared_prefs/hello.xml"

    @property
    def lancador(self) -> Path:
        return self.casa / "Applications" / f"{NOME}.app"

    def ambiente(self) -> dict[str, str]:
        """O de um Terminal novo. O DEVELOPER_DIR que não existe faz falhar os atalhos do Xcode, e o
        open passa tudo isto ao que ele abre."""
        conta = getpass.getuser()
        return {
            "USER": conta,
            "LOGNAME": conta,
            "TMPDIR": tempfile.gettempdir(),
            "HOME": str(self.casa),
            "SHELL": "/bin/zsh",
            "TERM": "xterm-256color",
            "PATH": SO_DO_SISTEMA,
            "DEVELOPER_DIR": "/sem-ferramentas-de-desenvolvedor",
        }

    def rodar(self, *comando: str | Path, prazo: int = PRAZO_S) -> str:
        """O que o comando disse, que também vai para o registro. Erro se ele não sai com 0."""
        try:
            feito = subprocess.run(
                [str(parte) for parte in comando],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                encoding="utf-8",
                errors="replace",
                env=self.ambiente(),
                timeout=prazo,
                check=False,
            )
        except subprocess.TimeoutExpired as erro:
            raise Falha(f"{comando[0]} não terminou em {prazo} s") from erro
        print(feito.stdout, end="", flush=True)
        if feito.returncode:
            raise Falha(f"{comando[0]} saiu com {feito.returncode}: {feito.stdout[-1500:]}")
        return feito.stdout

    def abrir(self, app: Path) -> None:
        self.rodar("/usr/bin/open", app)

    def instalar(self, apk: Path) -> None:
        self.rodar(self.em_vigor / "apk-runtime", *self.opcoes, "instalar", apk)

    def processos_de(self, programa: Path) -> list[int]:
        # Sem um idioma em UTF-8, o ps troca os acentos por códigos.
        comando = ["/bin/ps", "-axww", "-o", "pid=,command="]
        ambiente = {**self.ambiente(), "LC_ALL": "en_US.UTF-8"}
        ditos = subprocess.check_output(comando, env=ambiente, text=True, encoding="utf-8")
        pares = (linha.split(None, 1) for linha in ditos.splitlines())
        return [int(pid) for pid, *resto in pares if resto and resto[0].startswith(str(programa))]

    def tem_janela(self, programa: Path) -> bool:
        donos = {
            janela["kCGWindowOwnerPID"]
            for janela in janelas(self.quais_janelas)
            if min(janela["kCGWindowBounds"][lado] for lado in ("Width", "Height")) >= MENOR_LADO
        }
        return not donos.isdisjoint(self.processos_de(programa))

    def vestigios(self) -> str:
        """Para entender uma falha pelo registro: de quem são as janelas e o que caiu."""
        donos = (f"{j.get('kCGWindowOwnerName')} {j['kCGWindowBounds']}" for j in janelas(NA_TELA))
        quedas = sorted((self.casa / "Library/Logs/DiagnosticReports").glob("*.ips"))
        ditas = (f"{q.name}\n{q.read_text(encoding='utf-8')[:4000]}" for q in quedas)
        return "\n".join(["janelas na tela:", *donos, "quedas:", *ditas])

    def seguranca(self) -> str:
        """Como estão o Gatekeeper e a proteção do sistema: a imagem da máquina pode desligá-los."""
        ditos = (("/usr/sbin/spctl", "--status"), ("/usr/bin/csrutil", "status"))
        saidas = [subprocess.run(c, capture_output=True, text=True, check=False) for c in ditos]
        gatekeeper, sistema = (" ".join((s.stdout + s.stderr).split()) for s in saidas)
        return f"Aqui, o Gatekeeper responde “{gatekeeper}”, e a proteção do sistema, “{sistema}”."


def janelas(quais: int) -> list[dict]:
    """As da sessão, com o dono e o tamanho. O macOS conta isso sem licença; o título, não."""
    graficos, fundacao = ctypes.CDLL(GRAFICOS), ctypes.CDLL(FUNDACAO)
    graficos.CGWindowListCopyWindowInfo.restype = ctypes.c_void_p
    graficos.CGWindowListCopyWindowInfo.argtypes = [ctypes.c_uint32, ctypes.c_uint32]
    fundacao.CFPropertyListCreateData.restype = ctypes.c_void_p
    fundacao.CFPropertyListCreateData.argtypes = [
        *(ctypes.c_void_p, ctypes.c_void_p, ctypes.c_long, ctypes.c_ulong, ctypes.c_void_p)
    ]
    fundacao.CFDataGetLength.restype = ctypes.c_long
    fundacao.CFDataGetLength.argtypes = [ctypes.c_void_p]
    fundacao.CFDataGetBytePtr.restype = ctypes.c_void_p
    fundacao.CFDataGetBytePtr.argtypes = [ctypes.c_void_p]
    fundacao.CFRelease.argtypes = [ctypes.c_void_p]
    achadas = graficos.CGWindowListCopyWindowInfo(quais, 0)
    if not achadas:
        raise Falha("não há uma sessão com tela nesta máquina")
    dados = fundacao.CFPropertyListCreateData(None, achadas, PLIST_BINARIO, 0, None)
    lidas = ctypes.string_at(fundacao.CFDataGetBytePtr(dados), fundacao.CFDataGetLength(dados))
    fundacao.CFRelease(dados)
    fundacao.CFRelease(achadas)
    return plistlib.loads(lidas)


def esperar(condicao: Callable[[], object], o_que: str, prazo: int = PRAZO_S) -> None:
    limite = time.monotonic() + prazo
    while not condicao():
        if time.monotonic() > limite:
            raise Falha(f"em {prazo} s, {o_que}")
        time.sleep(0.2)


# --------------------------------------------------------------------------------------- os passos


class Roteiro:
    """Os passos em ordem. O que falha para os seguintes, e o resumo diz quais não rodaram."""

    def __init__(self, mac: Mac, numero: str, apk: Path) -> None:
        self.mac, self.numero, self.apk = mac, numero, apk
        self.linha, self.repositorio = a_linha()
        self.instalar_de = "do GitHub"
        self.ler_a_lista = self.lista_publicada
        self.feitos: list[tuple[str, str]] = []

    def passos(self) -> list[tuple[str, Callable[[], str]]]:
        return [
            ("O Mac nunca teve o APK Runtime", self.conferir_que_nunca_teve),
            (
                f"A linha do Terminal instala a {self.numero}, {self.instalar_de}",
                self.rodar_a_linha,
            ),
            ("A assinatura do app confere, e não há quarentena", self.conferir_o_app),
            ("A janela abre", self.esperar_a_janela),
            ("O Runtime entra, igual à lista", self.conferir_o_runtime),
            ("Um app de teste instala", self.instalar_o_app),
            ("O app abre a janela dele, grava e fecha", self.usar_o_app),
        ]

    def rodar(self) -> bool:
        falhou = False
        for nome, passo in self.passos():
            if falhou:
                self.feitos.append((nome, "não rodou"))
                continue
            print(f"\n==> {nome}", flush=True)
            inicio = time.monotonic()
            try:
                dito = passo()
            except (Falha, OSError, ValueError, subprocess.SubprocessError) as erro:
                falhou = True
                self.feitos.append((nome, f"**FALHOU:** {erro}"))
                print(f"FALHOU: {erro}\n{self.mac.vestigios()}", flush=True)
            else:
                segundos = f"{time.monotonic() - inicio:.0f} s"
                self.feitos.append((nome, "; ".join(filter(None, (f"certo, {segundos}", dito)))))
        return not falhou

    def resumo(self) -> str:
        do_macos = subprocess.check_output(["/usr/bin/sw_vers", "-productVersion"], text=True)
        linhas = [f"## APK Runtime {self.numero} no macOS {do_macos.strip()}", ""]
        linhas += ["| Passo | Resultado |", "|---|---|"]
        linhas += [f"| {nome} | {numa_celula(dito)} |" for nome, dito in self.feitos]
        return "\n".join(linhas) + "\n" + SEM_PROVA.format(seguranca=self.mac.seguranca())

    def conferir_que_nunca_teve(self) -> str:
        for lugar in (self.mac.app, self.mac.casa / "Applications" / APP, self.mac.do_runtime):
            if lugar.exists():
                raise Falha(f"já há {lugar}")
        return ""

    def rodar_a_linha(self) -> str:
        # O código é o do bash, que sai com 0 quando o curl falha e não lhe entrega nada.
        self.mac.rodar("/bin/zsh", "-f", "-c", self.linha, prazo=PRAZO_DE_INSTALAR_S)
        versao = self.mac.app / "Contents/Resources/Runtime/versao"
        if not versao.is_file():
            raise Falha(f"a linha terminou, e não há {self.mac.app}")
        if (instalada := versao.read_text(encoding="utf-8").strip()) != self.numero:
            raise Falha(f"a linha instalou a {instalada}, e não a {self.numero}")
        return ""

    def conferir_o_app(self) -> str:
        app = self.mac.app
        self.mac.rodar("/usr/bin/codesign", "--verify", "--strict", "--deep", app)
        self.sem_quarentena(app)
        return ""

    def sem_quarentena(self, pasta: Path) -> None:
        comando = ["/usr/bin/xattr", "-r", str(pasta)]
        ditos = subprocess.run(comando, capture_output=True, check=True).stdout
        if b"com.apple.quarantine" in ditos:
            raise Falha(f"há quarentena em {pasta}")

    def esperar_a_janela(self) -> str:
        programa = self.mac.app / "Contents/MacOS/janela"
        esperar(lambda: self.mac.tem_janela(programa), "a janela do APK Runtime não apareceu")
        return ""

    def conferir_o_runtime(self) -> str:
        em_vigor = self.mac.em_vigor
        esperar(em_vigor.exists, "o Runtime não entrou em vigor")
        partes = json.loads(self.ler_a_lista().split("\n", 1)[1])["partes"]
        da_lista = {
            arquivo["nome"]: retrato(arquivo["sha256"], arquivo["executavel"])
            for parte in partes
            for arquivo in parte["arquivos"]
        }
        instalados = retratos_em(em_vigor.resolve())
        if diferentes := sorted({nome for nome, _ in da_lista.items() ^ instalados.items()}):
            raise Falha(f"não é o da lista: {', '.join(diferentes[:5])}")
        return f"{len(da_lista)} arquivos"

    def lista_publicada(self) -> str:
        """O curl do macOS, sem token: é um arquivo público."""
        endereco = f"{self.repositorio}/download/v{self.numero}/{LISTA.format(numero=self.numero)}"
        comando = ["/usr/bin/curl", "--proto", "=https", "-fsSL", endereco]
        return subprocess.run(comando, capture_output=True, text=True, check=True).stdout

    def instalar_o_app(self) -> str:
        self.mac.instalar(self.apk)
        if not self.mac.lancador.is_dir():
            raise Falha(f"não há {self.mac.lancador}")
        self.sem_quarentena(self.mac.lancador)
        return ""

    def usar_o_app(self) -> str:
        programa = self.mac.lancador / "Contents/MacOS/lancador"
        self.mac.abrir(self.mac.lancador)
        esperar(lambda: self.mac.tem_janela(programa), "a janela do app não apareceu")
        esperar(self.mac.dados.is_file, "o app não gravou nada")
        for pid in self.mac.processos_de(programa):
            os.kill(pid, signal.SIGTERM)
        esperar(lambda: not self.mac.processos_de(programa), "o app não fechou")
        # Ele grava isto ao sair da tela.
        if 'name="parou" value="true"' not in self.mac.dados.read_text(encoding="utf-8"):
            raise Falha("o app fechou sem gravar")
        return ""


def a_linha() -> tuple[str, str]:
    """A que a pessoa copia do guia, letra por letra, e a página das versões que há nela."""
    achadas = list(A_LINHA.finditer(GUIA.read_text(encoding="utf-8")))
    if len(achadas) != 1:
        raise Falha(f"{GUIA.name} não tem a linha do Terminal, ou tem mais de uma")
    return achadas[0][0], achadas[0][1]


def numa_celula(texto: str) -> str:
    return " ".join(texto.split()).replace("|", "\\|")


@contextmanager
def servindo(pasta: Path) -> Iterator[str]:
    """O endereço de um servidor só deste Mac com os arquivos da pasta."""

    class Tratador(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *_: object) -> None:
            pass

    tratador = functools.partial(Tratador, directory=str(pasta))
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), tratador) as servidor:
        thread = threading.Thread(target=servidor.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{servidor.server_port}"
        finally:
            servidor.shutdown()
            thread.join()


@contextmanager
def do_rascunho(roteiro: Roteiro, versao: Path) -> Iterator[None]:
    """A mesma linha, com o servidor no lugar do GitHub. A pasta Aplicativos que o instalar.sh
    recebe para os testes é uma ligação para a do Mac: o app vai para onde a pessoa o teria."""
    lista = versao / LISTA.format(numero=roteiro.numero)
    if not (versao / DMG.format(numero=roteiro.numero)).is_file():
        raise Falha(f"{versao} não tem o DMG da {roteiro.numero}")
    with tempfile.TemporaryDirectory() as pasta, servindo(versao) as endereco:
        lugares = Path(pasta).resolve()
        (lugares / "Aplicativos").symlink_to(roteiro.mac.aplicativos)
        if roteiro.mac.ferramentas:
            (lugares / "ferramentas").symlink_to(roteiro.mac.ferramentas)
        roteiro.linha = (
            f"curl -fsSL {endereco}/instalar.sh | "
            f"bash -s -- --de-teste {shlex.quote(str(lugares))} {endereco}"
        )
        roteiro.instalar_de = "do rascunho"
        roteiro.ler_a_lista = functools.partial(lista.read_text, encoding="utf-8")
        yield


def exigir_maquina_do_github() -> None:
    dito = (os.environ.get("GITHUB_ACTIONS"), os.environ.get("RUNNER_ENVIRONMENT"))
    if dito != ("true", "github-hosted"):
        raise Falha(
            "isto instala em /Applications e abre janelas: só roda numa máquina do GitHub, pelo "
            "mac-limpo.yml"
        )


def provar(mac: Mac, numero: str, apk: Path, versao: Path | None = None) -> bool:
    """Com a pasta de uma versão, instala dela; sem, do GitHub."""
    roteiro = Roteiro(mac, numero, apk.resolve())
    if versao:
        with do_rascunho(roteiro, versao):
            certo = roteiro.rodar()
    else:
        certo = roteiro.rodar()
    resumo = roteiro.resumo() + (SO_NO_RASCUNHO if versao else "")
    print(f"\n{resumo}")
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as arquivo:
        arquivo.write(resumo)
    return certo


def main(argumentos: list[str]) -> int:
    pedidos = {"baixar": 2, "rascunho": 3, "publicada": 2}
    comando, *resto = argumentos or [""]
    if len(resto) != pedidos.get(comando):
        print(__doc__, file=sys.stderr)
        return 2
    numero, *caminhos = resto[0], *map(Path, resto[1:])
    try:
        if not NUMERO.fullmatch(numero):
            raise Falha(f"{numero!r} não é o número de uma versão, como 0.1.0")
        if comando == "baixar":
            baixar(numero, caminhos[0])
            return 0
        exigir_maquina_do_github()
        return 0 if provar(Mac(), numero, caminhos[-1], *caminhos[:-1]) else 1
    except Falha as erro:
        print(f"mac_limpo.py: {erro}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
