# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes de scripts/conferir_envio.py, por um git push de verdade para uma pasta desta máquina. O
programa de SSH é de mentira: responde como o GitHub e leva o git à pasta do servidor."""

from __future__ import annotations

import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from repositorio_de_teste import RAIZ, ambiente

QUEM = ("Fulana", "1+fulana@users.noreply.github.com")
ENDERECO = "git@servidor-de-teste:fulana/projeto.git"
COAUTOR = "Co-Authored" + "-By: Agente <agente@exemplo.invalid>"


class Envio(unittest.TestCase):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.base = Path(pasta.name).resolve()
        self.clone = self.base / "clone"
        self.servidor = self.base / "servidor.git"
        self.git(self.base, "init", "--quiet", "--bare", str(self.servidor))
        self.git(self.base, "init", "--quiet", "--initial-branch=main", str(self.clone))
        (self.clone / "scripts").mkdir()
        shutil.copy(RAIZ / "scripts/conferir_envio.py", self.clone / "scripts")
        shutil.copytree(RAIZ / ".githooks", self.clone / ".githooks")
        (self.base / "proibidos").write_text("empresa secreta\n/Users/[a-z]\n", encoding="utf-8")
        self.responder_por("fulana")
        for nome, valor in (
            ("user.name", QUEM[0]),
            ("user.email", QUEM[1]),
            ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
            ("core.sshCommand", str(self.base / "ssh")),
            ("apkruntime.remoto", ENDERECO),
            ("apkruntime.proibidos", str(self.base / "proibidos")),
            ("apkruntime.conta", "fulana"),
        ):
            self.git(self.clone, "config", nome, valor)
        self.apontar(ENDERECO)
        # O que já está no servidor entrou antes do gancho.
        self.commit("início")
        self.git(self.clone, "push", "--quiet", "origin", "main")
        self.git(self.clone, "config", "core.hooksPath", ".githooks")
        self.git(self.clone, "switch", "--quiet", "--create", "frente")

    def git(self, onde: Path, *argumentos: str) -> str:
        sem_identidade = {
            k: v for k, v in ambiente().items() if "AUTHOR" not in k and "COMM" not in k
        }
        return subprocess.run(
            ["git", "-C", str(onde), *argumentos],
            check=True,
            capture_output=True,
            text=True,
            env=sem_identidade,
        ).stdout.strip()

    def apontar(self, endereco: str) -> None:
        self.git(self.clone, "config", "remote.origin.url", endereco)

    def responder_por(self, conta: str) -> None:
        """Um ssh que se apresenta como o GitHub na conferência e leva o git à pasta do servidor."""
        ssh = self.base / "ssh"
        ssh.write_text(
            "#!/bin/bash\n"
            "if [[ $1 == -T ]]; then\n"
            f'  echo "Hi {conta}! You\'ve successfully authenticated, but" >&2; exit 1\n'
            "fi\n"
            f"exec git receive-pack '{self.servidor}'\n",
            encoding="utf-8",
        )
        ssh.chmod(0o755)

    def commit(self, mensagem: str, conteudo: str = "texto") -> None:
        (self.clone / "a.txt").write_text(conteudo, encoding="utf-8")
        self.git(self.clone, "add", "--all")
        self.git(self.clone, "commit", "--quiet", "--no-verify", "--allow-empty", "-m", mensagem)

    def enviar(self, *argumentos: str) -> str:
        """A saída de um envio recusado, ou nada se ele passou."""
        r = subprocess.run(
            ["git", "-C", str(self.clone), "push", "origin", *(argumentos or ("frente",))],
            capture_output=True,
            text=True,
            check=False,
            env=ambiente(),
        )
        return "" if r.returncode == 0 else r.stderr

    def no_servidor(self) -> str:
        return self.git(self.servidor, "branch", "--format=%(refname:short)")

    def test_o_branch_certo_passa(self) -> None:
        self.commit("uma mudança", "outro")
        self.assertEqual(self.enviar(), "")
        self.assertEqual(self.no_servidor().split(), ["frente", "main"])

    def test_main_e_tag_sao_recusados(self) -> None:
        self.commit("uma mudança", "outro")
        self.assertIn("main só recebe por pull request", self.enviar("frente:main"))
        self.assertIn("main só recebe por pull request", self.enviar(":main"))
        self.git(self.clone, "tag", "v1")
        self.assertIn("só branches são enviados", self.enviar("v1"))
        self.assertEqual(self.no_servidor(), "main")

    def test_outro_endereco_e_outra_conta_sao_recusados(self) -> None:
        self.commit("uma mudança", "outro")
        self.responder_por("de-trabalho")
        self.assertIn("a chave responde por outra conta: de-trabalho", self.enviar())
        self.responder_por("fulana")
        self.apontar("git@servidor-de-teste:outra/projeto.git")
        self.assertIn("o endereço não é o do repositório do projeto", self.enviar())
        self.assertEqual(self.no_servidor(), "main")

    def test_outro_autor_e_recusado(self) -> None:
        self.git(self.clone, "config", "user.email", "fulana@" + "trabalho.invalid")
        self.commit("com o e-mail de trabalho", "outro")
        self.git(self.clone, "config", "user.email", QUEM[1])
        self.assertIn("o autor ou quem fez o commit não é o deste clone", self.enviar())

    def test_coautor_e_recusado(self) -> None:
        self.commit(f"uma mudança\n\n{COAUTOR}", "outro")
        self.assertIn("tem uma linha Co-Authored-By", self.enviar())

    def test_dado_pessoal_num_commit_do_meio_e_recusado(self) -> None:
        self.commit("anota", "em /Users/" + "fulana")
        self.commit("apaga", "nada")
        self.assertIn("dado pessoal na parte: conteúdo", self.enviar())
        self.git(self.clone, "reset", "--quiet", "--hard", "main")
        self.commit("feito na Empresa Secreta", "outro")
        saida = self.enviar()
        self.assertIn("dado pessoal na parte: mensagem", saida)
        self.assertNotIn("Empresa Secreta", saida)

    def test_configuracao_pela_metade_recusa(self) -> None:
        self.commit("uma mudança", "outro")
        self.git(self.clone, "config", "--unset", "apkruntime.proibidos")
        self.assertIn("falta apkruntime.proibidos", self.enviar())

    def test_dado_pessoal_no_nome_do_branch_e_recusado(self) -> None:
        self.commit("uma mudança", "outro")
        self.git(self.clone, "config", "apkruntime.proibidos", str(self.base / "nomes"))
        (self.base / "nomes").write_text("^refs/heads/fulana_\n", encoding="utf-8")
        self.assertIn("no nome do branch", self.enviar("frente:fulana_empresa/frente"))
        self.assertEqual(self.enviar("frente"), "")

    def test_clone_de_quem_colabora_nao_e_conferido(self) -> None:
        self.git(self.clone, "config", "--unset", "apkruntime.conta")
        self.commit(f"uma mudança\n\n{COAUTOR}", "outro")
        self.assertEqual(self.enviar(), "")


if __name__ == "__main__":
    unittest.main()
