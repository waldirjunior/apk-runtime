# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Um servidor do Orca só para teste, com o Orca instalado neste Mac e isolado do que o usuário usa.

O servidor é o do próprio Orca.app (o orcad, sem Electron), clonado para uma pasta temporária junto
com a página que ele manda ao celular. Tem HOME, dados e projeto próprios, escuta em 127.0.0.1 e
roda sob isolamento.sb: o kernel recusa os arquivos do usuário, o chaveiro, o launchd, os outros
processos e qualquer conexão que não seja à porta dele, onde o Orca em uso não está. `conferir`
prova isso com sondas e com o que os processos têm aberto.

O código de pareamento só passa por um arquivo que o usuário lê, e nunca por argumento ou saída."""

from __future__ import annotations

import contextlib
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import tempfile
import time
from pathlib import Path

AQUI = Path(__file__).resolve().parent
ORCA = Path("/Applications/Orca.app/Contents")
NODE = ORCA / "Helpers/Orca Agents.app/Contents/MacOS/Orca Agents"
SERVIDOR = ORCA / "Resources/orcad-template"
PAGINA = ORCA / "Resources/app.asar.unpacked/out/mobile-web"
PRAZO_S = 60
FALTA = [str(p) for p in (NODE, SERVIDOR / "orcad.js", PAGINA / "manifest.json") if not p.exists()]
# O que um processo de fora do usuário pode ter aberto sem alcançar nada dele.
DO_SISTEMA = re.compile(
    r"/$|/dev/|/usr/|/bin/|/System/|/Library/Preferences/Logging/|/private/var/db/(dyld|timezone|icu)|"
    r"/private/etc/|/Applications/Orca\.app/"
)


def porta_livre() -> int:
    with socket.create_server(("127.0.0.1", 0)) as s:
        return s.getsockname()[1]


class ServidorDeTeste:
    def __init__(self) -> None:
        # Um soquete Unix tem caminho de até 104 bytes: a pasta temporária do usuário não cabe.
        self.pasta = Path(tempfile.mkdtemp(prefix="orca-teste.", dir="/private/tmp"))
        self.porta = porta_livre()
        self.processo: subprocess.Popen | None = None
        self.projeto = self.pasta / "projeto"
        self.codigo = self.pasta / "codigo"
        for nome in ("casa", "tmp", "dados", "projeto"):
            (self.pasta / nome).mkdir(mode=0o700)
        subprocess.run(["cp", "-cR", str(SERVIDOR), str(self.pasta / "servidor")], check=True)
        pagina = self.pasta / "servidor/out/mobile-web"
        subprocess.run(["cp", "-cR", str(PAGINA), str(pagina)], check=True)
        (self.pasta / "casa/.zshrc").write_text(
            "PROMPT='teste %% '\nunsetopt BEEP\n", encoding="utf-8"
        )
        self.dentro("/usr/bin/git", "init", "-q", "-b", "main")
        autor = ("-c", "user.name=Teste", "-c", "user.email=teste@invalid")
        self.dentro("/usr/bin/git", *autor, "commit", "-q", "--allow-empty", "-m", "vazio")

    def comando(self, *argumentos: str | Path) -> list[str]:
        ambiente = {
            "HOME": self.pasta / "casa",
            "TMPDIR": self.pasta / "tmp",
            "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
            "SHELL": "/bin/zsh",
            "USER": "teste",
            "LOGNAME": "teste",
            "LANG": "en_US.UTF-8",
            "TERM": "xterm-256color",
            "ORCA_USER_DATA": self.pasta / "dados",
            "ORCA_USER_DATA_PATH": self.pasta / "dados",
        }
        return [
            *("/usr/bin/env", "-i", *(f"{nome}={valor}" for nome, valor in ambiente.items())),
            *("/usr/bin/sandbox-exec", "-D", f"PASTA={self.pasta}"),
            *("-D", f"ENDERECO=localhost:{self.porta}", "-f", str(AQUI / "isolamento.sb")),
            *map(str, argumentos),
        ]

    def dentro(self, *argumentos: str | Path, check: bool = True) -> subprocess.CompletedProcess:
        return subprocess.run(
            self.comando(*argumentos),
            cwd=self.projeto,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=check,
            timeout=PRAZO_S,
        )

    def orca(self, *argumentos: str | Path) -> dict:
        """O comando orca, que fala com este servidor pelo soquete na pasta de dados dele."""
        cli = self.pasta / "servidor/out/cli/index.js"
        resposta = json.loads(self.dentro(NODE, cli, *argumentos, "--json").stdout)
        assert resposta["ok"], f"orca {argumentos[0]} recusado"
        return resposta["result"]

    def subir(self) -> None:
        pronto = self.pasta / "tmp/pronto.json"
        opcoes = ("--bind", "127.0.0.1", "--port", str(self.porta), "--no-pairing", "--json")
        with pronto.open("wb") as saida, (self.pasta / "tmp/erros.txt").open("ab") as erros:
            self.processo = subprocess.Popen(
                self.comando(NODE, self.pasta / "servidor/orcad.js", *opcoes),
                cwd=self.projeto,
                stdin=subprocess.DEVNULL,
                stdout=saida,
                stderr=erros,
                start_new_session=True,
            )
        limite = time.monotonic() + PRAZO_S
        while b"orca_server_ready" not in pronto.read_bytes():
            if time.monotonic() > limite:
                raise TimeoutError((self.pasta / "tmp/erros.txt").read_text("utf-8")[-3000:])
            time.sleep(0.1)

    def parear(self) -> None:
        """Pede o código de um celular e o deixa em `codigo`, que só o usuário lê."""
        oferta = self.orca("pair", "--mobile", "--address", f"127.0.0.1:{self.porta}")
        descritor = os.open(self.codigo, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(descritor, "w", encoding="utf-8") as arquivo:
            arquivo.write(oferta["pairingUrl"])

    def processos(self) -> set[int]:
        """O servidor, o anfitrião dos terminais e os filhos deles."""
        tabela = subprocess.check_output(["ps", "-axo", "pid=,ppid=,command="], text=True)
        pais, nossos = {}, set()
        for linha in tabela.splitlines():
            pid, pai, comando = linha.split(None, 2)
            pais[int(pid)] = int(pai)
            if str(self.pasta) in comando and int(pid) != os.getpid():
                nossos.add(int(pid))
        while novos := {pid for pid, pai in pais.items() if pai in nossos} - nossos:
            nossos |= novos
        return nossos

    def cair(self) -> None:
        """O servidor morre sem se despedir. Os terminais são de outro processo e continuam."""
        assert self.processo
        self.processo.kill()
        self.processo.wait()

    def parar(self) -> None:
        """Encerra tudo o que o servidor abriu, com os terminais."""
        for sinal in (signal.SIGTERM, signal.SIGKILL):
            for pid in self.processos():
                with contextlib.suppress(ProcessLookupError):
                    os.kill(pid, sinal)
            limite = time.monotonic() + 5
            while self.processos() and time.monotonic() < limite:
                time.sleep(0.1)
        assert not self.processos(), "o servidor de teste não terminou"
        if self.processo:
            self.processo.wait()

    def apagar(self) -> None:
        self.parar()
        shutil.rmtree(self.pasta)

    def conferir(self) -> list[str]:
        """O que há de errado no isolamento, vazio se nada."""
        errado = []
        casa = Path.home()
        with (
            tempfile.TemporaryDirectory() as fora,
            socket.create_server(("127.0.0.1", 0)) as outra,
        ):
            porta = str(outra.getsockname()[1])
            for oque, *sonda in (
                ("lê a pasta do usuário", "/bin/ls", casa),
                ("lê os dados do Orca", "/bin/ls", casa / "Library/Application Support/orca"),
                ("lê os chaveiros", "/bin/ls", casa / "Library/Keychains"),
                ("vê o que o usuário instalou", "/bin/ls", "/usr/local"),
                ("escreve fora da pasta", "/usr/bin/touch", f"{fora}/arquivo"),
                ("usa o security", "/usr/bin/security", "list-keychains"),
                ("usa o launchctl", "/bin/launchctl", "list"),
                ("alcança outra porta", "/usr/bin/nc", "-z", "-w", "2", "127.0.0.1", porta),
                ("sinaliza outro processo", "/bin/kill", "-0", str(os.getpid())),
            ):
                if self.dentro(*sonda, check=False).returncode == 0:
                    errado.append(f"{oque}: {sonda[0]}")
                # A mesma sonda fora do sandbox tem de dar certo, ou a recusa não prova nada.
                if subprocess.run(
                    list(map(str, sonda)), capture_output=True, check=False
                ).returncode:
                    errado.append(f"a sonda não funciona nem sem o sandbox: {oque}")
        pids = ",".join(map(str, self.processos()))
        abertos = subprocess.run(
            ["lsof", "-nP", "-Ftn", "-p", pids], capture_output=True, text=True, check=False
        ).stdout
        tipo, portas = "", set()
        for campo, valor in ((linha[0], linha[1:]) for linha in abertos.splitlines()):
            if campo == "t":
                tipo = valor
            elif campo == "n" and tipo.startswith("IPv"):
                portas.add(valor)
                if not re.match(r"127\.0\.0\.1:\d+(->127\.0\.0\.1:\d+)?$", valor):
                    errado.append(f"rede fora do loopback: {valor}")
            elif (
                campo == "n"
                and valor.startswith("/")
                and not valor.startswith(f"{self.pasta}/")
                and not DO_SISTEMA.match(valor)
            ):
                errado.append(f"aberto fora da pasta: {valor}")
        if f"127.0.0.1:{self.porta}" not in portas:
            errado.append("a porta do servidor não aparece aberta: nada foi conferido")
        return errado
