# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Repositório de teste dos scripts que trabalham entre árvores do git (teste_trava,
teste_integrar e teste_preparar_arvore): uma árvore principal e a de uma frente. As travas deles
ficam no diretório comum do git desse repositório, e não no do projeto."""

from __future__ import annotations

import os
import shutil
import signal
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
IDENTIDADE = {
    "GIT_AUTHOR_NAME": "Teste",
    "GIT_AUTHOR_EMAIL": "teste@exemplo.invalid",
    "GIT_COMMITTER_NAME": "Teste",
    "GIT_COMMITTER_EMAIL": "teste@exemplo.invalid",
    "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_CONFIG_NOSYSTEM": "1",
}
COAUTOR = "Co-Authored-By: Agente <agente@exemplo.invalid>"
VERIFICAR = """#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
modo=completa
[[ $1 != --rapida ]] || { modo=rapida; shift; }
printf 'verificação %s de %s\\n' "$modo" "$(git rev-parse HEAD)" >"$2"
[[ ! -e saida/durante.sh ]] || source saida/durante.sh
[[ ! -e defeito ]]
"""


def ambiente(**extras: str) -> dict[str, str]:
    base = {k: v for k, v in os.environ.items() if not k.startswith(("APK_RUNTIME_", "GIT_"))}
    return {**base, **IDENTIDADE, **extras}


class ComRepositorio(unittest.TestCase):
    """Uma árvore principal em main e a de uma frente, com os scripts deste projeto."""

    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.base = Path(pasta.name).resolve()
        self.principal = self.base / "principal"
        self.frente = self.base / "frente"
        scripts = self.principal / "scripts"
        shutil.copytree(RAIZ / "scripts/lib", scripts / "lib")
        for nome in (
            "integrar",
            "conferir_envio.py",
            "gh-do-projeto",
            "preparar-arvore",
            "sincronizar_pasta.py",
            "suspensao.py",
            *(p.name for p in RAIZ.glob("scripts/baixar-*")),
        ):
            shutil.copy(RAIZ / "scripts" / nome, scripts / nome)
        self.escrever(self.principal, "verificar", VERIFICAR)
        (self.principal / "verificar").chmod(0o755)
        self.escrever(self.principal, ".gitignore", "/fontes/\n/saida/\n")
        self.preparar_principal()
        self.git(self.principal, "init", "--quiet", "--initial-branch=main")
        self.commit(self.principal, "início")
        self.git(self.principal, "worktree", "add", "--quiet", "-b", "frente", str(self.frente))

    def preparar_principal(self) -> None:
        """O que o teste acrescenta à árvore principal antes do primeiro commit."""

    def escrever(self, arvore: Path, nome: str, conteudo: str) -> None:
        (arvore / nome).parent.mkdir(parents=True, exist_ok=True)
        (arvore / nome).write_text(conteudo, encoding="utf-8")

    def git(self, arvore: Path, *argumentos: str) -> str:
        return subprocess.run(
            ["git", "-C", str(arvore), *argumentos],
            check=True,
            capture_output=True,
            text=True,
            env=ambiente(),
        ).stdout.strip()

    def commit(self, arvore: Path, mensagem: str) -> str:
        self.git(arvore, "add", "--all")
        self.git(arvore, "commit", "--quiet", "-m", f"{mensagem}\n\n{COAUTOR}")
        return self.git(arvore, "rev-parse", "HEAD")

    def rodar(self, *comando: str, **extras: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            comando,
            cwd=self.frente,
            env=ambiente(**extras),
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            timeout=60,
            check=False,
        )

    def esperar_a_trava(self, trava: Path, *comando: str, **extras: str) -> tuple[int, list[str]]:
        """Roda COMANDO na frente com a trava ocupada por um lockf à mão na árvore principal, solta
        a trava quando ele mostra quem a tem e devolve o código de saída e as linhas da saída."""
        dono = self.ocupar(trava)
        with subprocess.Popen(
            comando,
            cwd=self.frente,
            env=ambiente(**extras),
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
        ) as processo:
            assert processo.stdout
            linhas = []
            for linha in processo.stdout:
                linhas.append(linha.rstrip("\n"))
                if linha.startswith("esperando a trava"):
                    self.liberar(dono)
        return processo.returncode, linhas

    def ocupar(self, trava: Path) -> subprocess.Popen[bytes]:
        """Toma a trava como quem ainda não usa os scripts: lockf à mão."""
        dono = subprocess.Popen(
            ["/usr/bin/lockf", "-k", str(trava), "/bin/sleep", "120"],
            cwd=self.principal,
            start_new_session=True,
        )
        self.addCleanup(self.liberar, dono)
        limite = time.monotonic() + 30
        while not self.ocupada(trava):
            self.assertLess(time.monotonic(), limite, "o lockf não tomou a trava")
            time.sleep(0.02)
        return dono

    def liberar(self, dono: subprocess.Popen[bytes]) -> None:
        if dono.poll() is None:
            os.killpg(dono.pid, signal.SIGKILL)
            dono.wait()

    def ocupada(self, trava: Path) -> bool:
        tentativa = ["/usr/bin/lockf", "-s", "-n", "-t", "0", "-k", str(trava), "/usr/bin/true"]
        return subprocess.run(tentativa, check=False).returncode == os.EX_TEMPFAIL


class ComServidor(ComRepositorio):
    """O clone de quem mantém o projeto, com o repositório oficial numa pasta desta máquina."""

    def setUp(self) -> None:
        super().setUp()
        self.servidor = self.base / "fulana/projeto.git"
        self.servidor.parent.mkdir()
        self.git(self.base, "clone", "--quiet", "--bare", str(self.principal), str(self.servidor))
        self.git(self.servidor, "branch", "--quiet", "-D", "frente")
        self.escrever(self.base, "proibidos", "empresa secreta\n")
        for nome, valor in (
            ("remote.origin.url", str(self.servidor)),
            ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
            ("apkruntime.conta", "fulana"),
            ("apkruntime.remoto", f"git@servidor:{self.servidor.relative_to(self.base)}"),
            ("apkruntime.proibidos", str(self.base / "proibidos")),
        ):
            self.git(self.principal, "config", nome, valor)
