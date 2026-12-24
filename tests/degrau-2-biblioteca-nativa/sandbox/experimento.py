# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Experimento de sandbox da D2.9: as mesmas operações, e o mesmo app, sob App Sandbox e sob um
perfil próprio aplicado na inicialização (o do Runtime), com hardened runtime. Chamado por
experimento.sh, que guarda a saída; as conclusões estão em docs/pesquisa/sandbox-no-macos.md.

Tudo o que ele cria fica numa pasta de trabalho, menos o container que o macOS faz para cada
Lançador de teste com App Sandbox, em ~/Library/Containers, e um item sintético no chaveiro de
login, os dois apagados no fim. A sonda usa o Keychain com a interação desligada: nada abre
diálogo."""

from __future__ import annotations

import argparse
import os
import plistlib
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parent.parent.parent
PERFIL = RAIZ / "crates/host/src/sandbox/perfil.sb"
REFERENCIAS = RAIZ / "tests/degrau-1-app-kotlin-em-janela/referencias"
PREFIXO = "dev.apkruntime.sonda."
CONTAINERS = Path.home() / "Library/Containers"
# O app, o pacote dele e os programas de teste que o usam.
APPS = (
    ("hello-kotlin", "apkruntime.hello", ("RoteiroDoUsuario", "TestesDasFontes")),
    ("hello-jni", "apkruntime.hellojni", ("RoteiroDoHelloJni",)),
)
DIREITO = "com.apple.security."
EXCECAO = DIREITO + "temporary-exception."
REGRA_DO_CEF = (
    '(allow mach-register mach-lookup (global-name-regex #"MachPortRendezvousServer\\.[0-9]+$"))'
)
PASTAS_DE_DADOS = ("dados", "dados-de-aparelho")
PRAZO_S = 60


def rodar(*comando: str | Path, **opcoes) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(c) for c in comando],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=opcoes.pop("stderr", subprocess.STDOUT),
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=PRAZO_S,
        check=False,
        **opcoes,
    )


def assinar(alvo: Path, direitos: dict | None = None) -> None:
    """Assinatura ad hoc com hardened runtime."""
    comando = ["codesign", "--force", "--sign", "-", "--options", "runtime"]
    with tempfile.NamedTemporaryFile(suffix=".plist") as arquivo:
        if direitos:
            plistlib.dump(direitos, arquivo)
            arquivo.flush()
            comando += ["--entitlements", arquivo.name]
        subprocess.run([*comando, str(alvo)], check=True, capture_output=True)


class Bancada:
    """A pasta de trabalho: a sonda compilada, os Lançadores de teste e duas Instalações."""

    def __init__(self, pasta: Path) -> None:
        self.pasta = pasta
        self.runtime = pasta / "runtime"
        self.instalacoes = {n: pasta / "instalacoes" / n for n in "ab"}
        self.temporaria = pasta / "tmp"
        self.fora = pasta / "fora"
        dados = [i / nome for i in self.instalacoes.values() for nome in PASTAS_DE_DADOS]
        for criar in (self.runtime, self.temporaria, self.fora, *dados):
            criar.mkdir(parents=True)
        self.sonda = pasta / "sonda"
        subprocess.run(
            [
                *("clang", "-O1", "-Wall", "-Wextra", "-Werror", "-o", str(self.sonda)),
                *(str(AQUI / "sonda.c"), "-framework", "Security", "-framework", "CoreFoundation"),
            ],
            check=True,
        )
        shutil.copy(self.sonda, self.runtime / "auxiliar")
        (self.runtime / "arquivo").write_text("x", encoding="utf-8")
        for instalacao in self.instalacoes.values():
            for nome in ("base.apk", "instalacao.json", "dados/arquivo"):
                (instalacao / nome).write_text("x", encoding="utf-8")

    def lancador(self, nome: str, direitos: dict | None = None) -> Path:
        """Um .app de teste com a sonda, com identificador próprio."""
        app = self.pasta / "lancadores" / f"{nome}.app"
        executavel = app / "Contents/MacOS/sonda"
        executavel.parent.mkdir(parents=True)
        shutil.copy(self.sonda, executavel)
        with (app / "Contents/Info.plist").open("wb") as info:
            plistlib.dump(
                {
                    "CFBundleIdentifier": PREFIXO + nome,
                    "CFBundleExecutable": "sonda",
                    "CFBundlePackageType": "APPL",
                },
                info,
            )
        assinar(app, {DIREITO + "cs.allow-jit": True, **(direitos or {})})
        return executavel

    def perfil(
        self,
        executavel: Path,
        runtime: Path,
        instalacao: Path,
        temporaria: Path,
        regras_a_mais: str = "",
    ) -> list:
        """O comando que aplica o perfil a si mesmo antes das operações."""
        parametros = {
            "RUNTIME": runtime,
            "INSTALACAO": instalacao,
            "TEMPORARIA": temporaria,
            "LANCADOR": executavel.parent.parent.parent,
            "IDENTIFICADOR": "apkruntime.experimento",
        }
        opcoes = [f"{nome}={valor}" for nome, valor in parametros.items()]
        arquivo = PERFIL
        if regras_a_mais:
            texto = arquivo.read_text(encoding="utf-8")
            arquivo = self.pasta / "perfil-com-regras.sb"
            arquivo.write_text(f"{texto}\n{regras_a_mais}\n", encoding="utf-8")
        return [executavel, "--perfil", arquivo, *opcoes, "--"]


def app_sandbox(leitura: list[Path], escrita: list[Path], **mais) -> dict:
    direitos = {DIREITO + "app-sandbox": True, DIREITO + "network.client": True}
    for acesso, pastas in (("read-only", leitura), ("read-write", escrita)):
        if pastas:
            direitos[f"{EXCECAO}files.absolute-path.{acesso}"] = [f"{p}/" for p in pastas]
    return {**direitos, **mais}


def titulo(texto: str) -> None:
    print(f"\n== {texto}", flush=True)


def memoria_executavel(bancada: Bancada) -> None:
    titulo("Memória executável com hardened runtime, sem sandbox, por direito da assinatura")
    codigo = bancada.pasta / "codigo.bin"
    for direito in (
        None,
        "allow-jit",
        "allow-unsigned-executable-memory",
        "disable-library-validation",
    ):
        copia = bancada.pasta / "sonda-hardened"
        shutil.copy(bancada.sonda, copia)
        assinar(copia, {f"{DIREITO}cs.{direito}": True} if direito else None)
        saida = rodar(
            copia, f"grava-codigo={codigo}", "jit", "anonima-rx", f"arquivo-rx={codigo}"
        ).stdout
        print(f"{direito or 'nenhum direito'}:")
        print("\n".join(f"  {linha}" for linha in saida.splitlines()[2:]))


def operacoes(bancada: Bancada) -> None:
    titulo("Operações, com hardened runtime e o direito allow-jit")
    a, b = bancada.instalacoes["a"], bancada.instalacoes["b"]
    soquete = bancada.fora / "s"
    with (
        socket.create_server(("127.0.0.1", 0)) as servidor,
        socket.socket(socket.AF_UNIX) as local,
    ):
        local.bind(str(soquete))
        local.listen()
        porta = servidor.getsockname()[1]
        lista = [
            "jit",
            f"le={bancada.runtime}/arquivo",
            f"escreve={bancada.runtime}/arquivo",
            f"le={a}/base.apk",
            f"escreve={a}/base.apk",
            f"escreve={a}/instalacao.json",
            f"escreve={a}/novo",
            f"le={a}/dados/arquivo",
            f"escreve={a}/dados/arquivo",
            f"escreve={a}/dados-de-aparelho/novo",
            f"le={b}/base.apk",
            f"le={b}/dados/arquivo",
            f"escreve={b}/dados/arquivo",
            f"lista={b.parent}",
            f"existe={b}/base.apk",
            f"lista={Path.home()}",
            f"le={Path.home()}/.gitconfig",
            f"lista={Path.home()}/.ssh",
            "le=/etc/hosts",
            "lista=/Applications",
            "escreve=/private/tmp/apk-runtime-sonda",
            f"conecta={porta}",
            "resolve=localhost",
            f"conecta-local={soquete}",
            "conecta-local=ambiente:SSH_AUTH_SOCK",
            "escuta=127.0.0.1",
            "escuta=0.0.0.0",
            f"executa={bancada.runtime}/auxiliar",
            "executa=/bin/bash",
            "sandbox-por-cima",
            "procura-xpc=com.apple.WebKit.Networking",
            "le-preferencia=com.apple.finder",
            "registra-mach=dev.apkruntime.sonda.porta",
            f"registra-mach=apkruntime.experimento.MachPortRendezvousServer.{os.getpid()}",
            f"sinaliza={os.getpid()}",
        ]
        livre = bancada.lancador("livre")
        formas = {
            "App Sandbox": [bancada.lancador("puro", app_sandbox([], []))],
            "App Sandbox com exceções": [
                bancada.lancador("excecoes", app_sandbox([bancada.runtime], [a]))
            ],
            "Perfil próprio": bancada.perfil(livre, bancada.runtime, a, bancada.temporaria),
            "Sem sandbox": [livre],
        }
        respostas = {
            forma: dict(
                linha.split(": ", 1)
                for linha in rodar(*comando, *lista).stdout.splitlines()
                if ": " in linha
            )
            for forma, comando in formas.items()
        }
    Path("/private/tmp/apk-runtime-sonda").unlink(missing_ok=True)
    print("| Operação | " + " | ".join(formas) + " |")
    print("|---" * (len(formas) + 1) + "|")
    for operacao in lista:
        nome = operacao.replace(str(bancada.pasta), "").replace(f"{os.getpid()}", "PID")
        nome = nome.replace(f"conecta={porta}", "conecta=servidor local")
        celulas = [respostas[f].get(operacao, "sem resposta").split(": ")[-1] for f in formas]
        print(f"| `{nome}` | " + " | ".join(celulas) + " |")


def resposta(comando: list, operacao: str) -> str:
    """O que a sonda respondeu à última operação."""
    return rodar(*comando, operacao).stdout.splitlines()[-1].split(": ", 1)[1]


def pacote_com_versao(bancada: Bancada, app: str, versao: int, nome_depois: bool) -> Path:
    """O Lançador de um app numa versão. O nome, que muda com ela, entra no Info.plist assinado ou,
    com `nome_depois`, nos recursos postos depois da assinatura, como o Instalador faz."""
    pasta = bancada.pasta / "identidade" / f"{app}-{versao}-{nome_depois}.app"
    executavel = pasta / "Contents/MacOS/sonda"
    executavel.parent.mkdir(parents=True)
    shutil.copy(bancada.sonda, executavel)
    informacoes = {"CFBundleIdentifier": PREFIXO + app, "CFBundleExecutable": "sonda"}
    nome = {"CFBundleName": f"Nome {versao}"}
    with (pasta / "Contents/Info.plist").open("wb") as info:
        plistlib.dump(informacoes if nome_depois else {**informacoes, **nome}, info)
    assinar(pasta)
    if nome_depois:
        idioma = pasta / "Contents/Resources/en.lproj"
        idioma.mkdir(parents=True)
        with (idioma / "InfoPlist.strings").open("wb") as nomes:
            plistlib.dump(nome, nomes)
    return executavel


def identidade_no_chaveiro(bancada: Bancada) -> None:
    titulo("Keychain, num chaveiro de teste: quem lê o que o app A gravou")
    arquivo = bancada.pasta / "teste.keychain-db"
    subprocess.run(["security", "create-keychain", "-p", "teste", str(arquivo)], check=True)
    try:
        for nome_depois in (False, True):
            a, a_novo, b = (
                [pacote_com_versao(bancada, app, versao, nome_depois)]
                for app, versao in (("a", 1), ("a", 2), ("b", 1))
            )
            item = f"{arquivo}:item-{nome_depois}"
            print("Com o nome fora da assinatura:" if nome_depois else "Com o nome na assinatura:")
            for quem, comando, operacao in (
                ("A grava", a, "grava"),
                ("A lê", a, "le"),
                ("A atualizado lê", a_novo, "le"),
                ("B lê", b, "le"),
                ("B apaga, como o /usr/bin/security", b, "apaga"),
            ):
                print(f"  {quem}: {resposta(comando, f'chaveiro-{operacao}={item}')}")
    finally:
        subprocess.run(["security", "delete-keychain", str(arquivo)], check=True)


def chaveiro_de_login(bancada: Bancada) -> None:
    titulo("Keychain de login, com um item sintético: regras que o perfil precisaria ter")
    livre = [bancada.pasta / "lancadores/livre.app/Contents/MacOS/sonda"]
    item = "apk-runtime-sonda-sintetico"
    chaveiros = f'(subpath "{Path.home()}/Library/Keychains")'
    servicos = (
        '(allow mach-lookup (global-name "com.apple.SecurityServer")'
        ' (global-name "com.apple.securityd.xpc"))'
        ' (allow file-read* (subpath "/Library/Keychains") (subpath "/private/var/db/mds"))'
        " (allow ipc-posix-shm-read* ipc-posix-shm-write-data"
        ' (ipc-posix-name "com.apple.AppleDatabaseChanged"))'
    )
    leitura = (
        f"{servicos} (allow file-read* {chaveiros})"
        ' (allow user-preference-read (preference-domain "com.apple.security"))'
    )
    perfis = {
        "sem sandbox": None,
        "com o perfil": "",
        "mais o serviço do Keychain": servicos,
        "mais a leitura de ~/Library/Keychains": leitura,
        "mais a escrita de ~/Library/Keychains": f"{leitura} (allow file-write* {chaveiros})",
    }
    try:
        for nome, regras in perfis.items():
            comando = livre
            if regras is not None:
                comando = bancada.perfil(
                    livre[0], bancada.runtime, bancada.instalacoes["a"], bancada.temporaria, regras
                )
            respostas = [resposta(comando, f"login-{o}={item}") for o in ("grava", "le", "apaga")]
            print(f"{nome}: grava, {respostas[0]}; lê, {respostas[1]}; apaga, {respostas[2]}")
    finally:
        rodar(*livre, f"login-apaga={item}")
    print(f"Chaveiro de proteção de dados: {resposta(livre, 'chaveiro-de-dados=' + item)}")
    grupo = bancada.lancador("grupo", {"keychain-access-groups": [PREFIXO + "grupo"]})
    codigo = rodar(grupo).returncode
    print(f"Com keychain-access-groups e assinatura ad hoc, o processo termina com {codigo}")


def apps_dos_degraus(bancada: Bancada) -> None:
    runtime = bancada.pasta / "pacote"
    subprocess.run(["cp", "-cR", str(RAIZ / "saida/pacote"), str(runtime)], check=True)
    servicos = runtime / "servicos-de-teste"
    subprocess.run(["cp", "-cR", str(RAIZ / "saida/services/dex"), str(servicos)], check=True)
    subprocess.run(["cp", "-cR", str(REFERENCIAS), str(runtime / "referencias")], check=True)
    for biblioteca in (runtime / "system/lib64").glob("*.dylib"):
        assinar(biblioteca)
    # Sem Team ID, a assinatura ad hoc não passa na validação de bibliotecas do hardened runtime.
    direitos = {DIREITO + "cs.allow-jit": True, DIREITO + "cs.disable-library-validation": True}
    assinar(runtime / "system/bin/processo-do-app", direitos)
    # O lançador do Runtime é um script do bash, que o perfil não deixa executar: o experimento põe
    # o bash e as ferramentas dele numa cópia do Runtime.
    ferramentas = runtime / "ferramentas"
    ferramentas.mkdir()
    for ferramenta in ("/bin/bash", "/bin/rm", "/bin/mkdir", "/usr/bin/env", "/usr/bin/mktemp"):
        shutil.copy(ferramenta, ferramentas)
        assinar(ferramentas / Path(ferramenta).name)
    for nome, pacote, programas in APPS:
        titulo(f"{nome} inteiro (roteiro do Degrau dele), com o Runtime em hardened runtime")
        rodar_app(bancada, runtime, nome, pacote, programas)


def rodar_app(
    bancada: Bancada, runtime: Path, nome: str, pacote: str, programas: tuple[str, ...]
) -> None:
    raiz = bancada.pasta / "apps"
    apk = RAIZ / f"saida/apps/{nome}/{nome}.apk"
    subprocess.run(
        [str(runtime / "apk-runtime"), "--raiz", str(raiz), "instalar", str(apk)],
        check=True,
        capture_output=True,
    )
    instalacao = raiz / pacote
    livre = bancada.pasta / "lancadores/livre.app/Contents/MacOS/sonda"
    ferramentas, servicos = runtime / "ferramentas", runtime / "servicos-de-teste"
    executar = [ferramentas / "bash", runtime / "executar", "--instalacao", instalacao]
    executar += ["--framework", "--janela-de-teste"]
    executar += ["--raiz-leitura", f"/data/local/testes={servicos}"]
    executar += ["--raiz-leitura", f"/data/local/referencias={runtime / 'referencias'}"]
    executar += ["-Xmx128m", "-cp"]
    executar += ["/system/framework/servicos.jar:/data/local/testes/servicos-testes.jar"]
    argumentos = [f"/data/app/{pacote}/base.apk", "/data/local/referencias"]
    argumentos += [f"/data/data/{pacote}/cache/fotos"]
    formas = {
        "Sem sandbox": [],
        "App Sandbox com exceções": [
            bancada.lancador(nome, app_sandbox([runtime], [instalacao])),
            "--exec",
        ],
        "Perfil próprio": [
            *bancada.perfil(livre, runtime, instalacao, bancada.temporaria),
            "--exec",
        ],
    }
    for forma, prefixo in formas.items():
        for programa in programas:
            saida = rodar(
                *prefixo,
                *executar,
                f"apkruntime.servicos.{programa}",
                *argumentos,
                stderr=subprocess.PIPE,
                env={"PATH": str(ferramentas), "TMPDIR": str(bancada.temporaria)},
            )
            print(f"{forma}, {programa}: código {saida.returncode}")
            for linha in saida.stdout.splitlines() or saida.stderr.splitlines()[-4:]:
                print(f"  {linha}")


def cef(bancada: Bancada, experimento: Path) -> None:
    titulo("CEF: o experimento da frente WebView, com os processos auxiliares")
    pasta = bancada.pasta / "cef"
    pasta.mkdir()
    subprocess.run(["cp", "-cR", str(experimento / "bin"), str(pasta / "bin")], check=True)
    programa = pasta / "bin/exp"
    livre = bancada.pasta / "lancadores/livre.app/Contents/MacOS/sonda"
    perfil = [*bancada.perfil(livre, pasta / "bin", pasta, bancada.temporaria), "--exec"]
    sem_porta = bancada.lancador("cef-sem-porta", app_sandbox([], [pasta]))
    com_porta = bancada.lancador(
        "cef-com-porta", app_sandbox([], [pasta], **{EXCECAO + "sbpl": [REGRA_DO_CEF]})
    )
    for forma, prefixo, sem_a_do_chromium in (
        ("Sem sandbox nossa, com a do Chromium", [], False),
        ("Perfil próprio, com a do Chromium por cima", perfil, False),
        ("Perfil próprio, herdado pelos auxiliares", perfil, True),
        ("App Sandbox", [sem_porta, "--exec"], True),
        ("App Sandbox com a exceção sbpl da porta", [com_porta, "--exec"], True),
    ):
        ambiente = {
            **os.environ,
            "AQUI": str(pasta),
            "FW": str(pasta / "bin/cef/Chromium Embedded Framework.framework"),
            "PARADO": "1",
        }
        # Sob App Sandbox, a pasta temporária é a do container, que o macOS já indica.
        if prefixo == perfil:
            ambiente["MAC_CHROMIUM_TMPDIR"] = str(bancada.temporaria)
        if sem_a_do_chromium:
            ambiente["SEM_SANDBOX"] = "1"
        shutil.rmtree(pasta / "dados", ignore_errors=True)
        (pasta / "dados").mkdir()
        with subprocess.Popen(
            [str(c) for c in [*prefixo, programa]],
            env=ambiente,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            errors="replace",
            start_new_session=True,
        ) as processo:
            alarme = threading.Timer(25, os.killpg, (processo.pid, 9))
            alarme.start()
            assert processo.stdout
            saida = processo.stdout.read()
            alarme.cancel()
        print(f"{forma}: código {processo.returncode}")
        achados = {
            "página carregada": r"carregou 200",
            "quadro entregue pela GPU": r"quadro 1 ",
            "sandbox do Chromium recusada nos auxiliares": r"sandbox falhou",
            "porta de encontro recusada": r"MachPortRendezvousServer\S*: Permission denied",
        }
        for texto, padrao in achados.items():
            if re.search(padrao, saida):
                print(f"  {texto}")


def apagar_containers() -> None:
    for container in CONTAINERS.glob(PREFIXO + "*"):
        shutil.rmtree(container)


def main() -> int:
    argumentos = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    argumentos.add_argument("--cef", type=Path, help="pasta do experimento do CEF (bin/exp)")
    opcoes = argumentos.parse_args()
    # Sem acesso total ao disco, apagar um container de outro app abre um pedido de permissão.
    try:
        (Path.home() / "Library/Application Support/com.apple.TCC/TCC.db").open("rb").close()
    except PermissionError:
        sys.exit("o terminal precisa de Acesso Total ao Disco: sem ele, o macOS pede permissão")
    versao = rodar("sw_vers", "-productVersion").stdout.strip()
    print(f"macOS {versao}, {rodar('uname', '-m').stdout.strip()}, assinatura ad hoc")
    # O caminho curto cabe no nome de um soquete local (104 bytes).
    with tempfile.TemporaryDirectory(prefix="sb", dir="/private/tmp") as pasta:
        bancada = Bancada(Path(pasta))
        try:
            memoria_executavel(bancada)
            operacoes(bancada)
            identidade_no_chaveiro(bancada)
            chaveiro_de_login(bancada)
            apps_dos_degraus(bancada)
            if opcoes.cef:
                cef(bancada, opcoes.cef)
        finally:
            apagar_containers()
    return 0


if __name__ == "__main__":
    sys.exit(main())
