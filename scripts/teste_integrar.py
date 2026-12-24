# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários de scripts/integrar, com o repositório do projeto numa pasta desta máquina
e um gh que só anota como foi chamado."""

from __future__ import annotations

import json
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from repositorio_de_teste import VERIFICAR, ComServidor

GH = """#!/usr/bin/python3
import json, os, sys
from pathlib import Path
pasta = Path(__file__).parent
argumentos = sys.argv[1:]
if argumentos[:2] == ["auth", "token"]:
    print("de " + argumentos[argumentos.index("--user") + 1])
    raise SystemExit
corpo = argumentos[argumentos.index("--body-file") + 1] if "--body-file" in argumentos else None
with (pasta / "chamadas").open("a") as saida:
    print(json.dumps({
        "argumentos": argumentos,
        "conta": os.environ["GH_TOKEN"],
        "repositorio": os.environ["GH_REPO"],
        "corpo": corpo and Path(corpo).read_text(encoding="utf-8"),
    }), file=saida)
if argumentos[:2] == ["pr", "list"] and (pasta / "aberto").exists():
    print((pasta / "aberto").read_text())
"""


class Integrar(ComServidor):
    SAIDA = "saida/integracao/frente.log"

    def setUp(self) -> None:
        super().setUp()
        self.programas = self.base / "homebrew/bin"
        self.escrever(self.programas, "gh", GH)
        (self.programas / "gh").chmod(0o755)

    def integrar(self, *argumentos: str, **extras: str) -> subprocess.CompletedProcess[str]:
        # A pasta do Homebrew vem antes de qualquer outra: o gh desta máquina não é chamado.
        homebrew = str(self.programas.parent)
        return self.rodar("scripts/integrar", *argumentos, APK_RUNTIME_HOMEBREW=homebrew, **extras)

    def ponta(self) -> str:
        return self.git(self.frente, "rev-parse", "frente")

    def no_servidor(self, branch: str = "frente") -> str:
        return self.git(
            self.servidor, "for-each-ref", "--format=%(objectname)", f"refs/heads/{branch}"
        )

    def chamadas(self) -> list[dict]:
        anotadas = self.programas / "chamadas"
        linhas = anotadas.read_text(encoding="utf-8").splitlines() if anotadas.exists() else []
        return [json.loads(linha) for linha in linhas]

    def recusada(self, motivo: str, **extras: str) -> str:
        antes = self.ponta()
        saida = self.integrar(**extras)
        self.assertNotEqual(saida.returncode, 0, saida.stdout)
        self.assertIn(motivo, saida.stdout)
        self.assertEqual((self.ponta(), self.no_servidor()), (antes, ""))
        self.assertEqual(self.chamadas(), [])
        return saida.stdout

    def main_anda(self, nome: str = "do-main.txt") -> str:
        """Um commit que entrou no main do servidor por outra frente."""
        self.escrever(self.principal, nome, "de outra frente")
        commit = self.commit(self.principal, "outra frente")
        self.git(self.principal, "push", "--quiet", str(self.servidor), "main")
        return commit

    def mudar(self, nome: str = "novo.txt", conteudo: str = "da frente") -> None:
        self.escrever(self.frente, nome, conteudo)
        self.commit(self.frente, "O app faz uma coisa nova")

    def test_verifica_sobre_o_main_do_servidor_envia_e_abre_o_pull_request(self) -> None:
        do_main = self.main_anda()
        self.mudar()
        saida = self.integrar()
        self.assertEqual(saida.returncode, 0, saida.stdout)
        ponta = self.ponta()
        self.assertEqual(self.git(self.frente, "rev-parse", "frente~1"), do_main)
        self.assertEqual((self.no_servidor(), self.no_servidor("main")), (ponta, do_main))
        self.assertEqual(
            (self.frente / self.SAIDA).read_text(), f"verificação completa de {ponta}\n"
        )
        lista, criado = self.chamadas()
        self.assertEqual(lista["argumentos"][:4], ["pr", "list", "--head", "frente"])
        self.assertEqual(
            criado["argumentos"][:6], ["pr", "create", "--base", "main", "--head", "frente"]
        )
        self.assertEqual(criado["argumentos"][-2:], ["--title", "O app faz uma coisa nova"])
        self.assertEqual((criado["conta"], criado["repositorio"]), ("de fulana", "fulana/projeto"))
        self.assertIn(f"Verde, completa, no commit {ponta}.", criado["corpo"])
        self.assertIn("- O app faz uma coisa nova", criado["corpo"])
        self.assertEqual(self.git(self.frente, "status", "--porcelain"), "")

    def test_rodar_de_novo_atualiza_o_pull_request_aberto(self) -> None:
        self.mudar()
        self.assertEqual(self.integrar("O título").returncode, 0)
        self.assertEqual(self.chamadas()[-1]["argumentos"][-1], "O título")
        self.escrever(self.programas, "aberto", "7")
        self.main_anda()
        self.assertEqual(self.integrar().returncode, 0)
        self.assertEqual(self.chamadas()[-1]["argumentos"][:3], ["pr", "edit", "7"])
        self.assertEqual(self.no_servidor(), self.ponta())

    def test_so_documentacao_pede_a_verificacao_rapida(self) -> None:
        for pagina in ("docs/a.md", "README.md", "README.pt-BR.md", "AGENTS.md"):
            self.escrever(self.frente, pagina, "texto")
        self.commit(self.frente, "documentação")
        self.assertEqual(self.integrar().returncode, 0)
        self.assertIn("verificação rapida", (self.frente / self.SAIDA).read_text())

    def test_readme_fora_da_raiz_pede_a_verificacao_completa(self) -> None:
        self.mudar("apps/README.md")
        self.assertEqual(self.integrar().returncode, 0)
        self.assertIn("verificação completa", (self.frente / self.SAIDA).read_text())

    def test_fontes_json_que_muda_no_rebase_prepara_a_arvore_antes_de_verificar(self) -> None:
        self.escrever(
            self.principal,
            "scripts/preparar-arvore",
            "#!/bin/bash\necho preparada com: $(<fontes.json)\n",
        )
        self.main_anda("fontes.json")
        self.mudar()
        saida = self.integrar()
        self.assertEqual(saida.returncode, 0, saida.stdout)
        self.assertRegex(saida.stdout, r"(?s)preparada com: de outra frente.*\./verificar")

    def test_recusa_arvore_suja_main_e_nada_a_integrar(self) -> None:
        self.recusada("não tem commit para integrar")
        self.escrever(self.frente, "sem-commit.txt", "x")
        self.recusada("mudanças sem commit")
        (self.frente / "sem-commit.txt").unlink()
        self.git(self.frente, "switch", "--quiet", "--detach")
        self.assertIn("não está em um branch", self.integrar().stdout)
        self.git(self.principal, "switch", "--quiet", "--detach")
        self.git(self.frente, "switch", "--quiet", "main")
        self.assertIn("main só recebe por pull request", self.integrar().stdout)

    def test_recusa_noutro_clone_e_quem_ja_segura_a_trava_pesada(self) -> None:
        self.mudar()
        self.recusada("sem a trava de trabalho pesado", APK_RUNTIME_TRAVA_PESADA="1")
        self.git(self.principal, "config", "--unset", "apkruntime.conta")
        self.recusada("só no clone de quem mantém o projeto")

    def test_conflito_no_rebase_deixa_tudo_como_estava(self) -> None:
        self.main_anda("mesmo.txt")
        self.mudar("mesmo.txt")
        self.recusada("tem conflito")
        self.assertEqual(self.git(self.frente, "status", "--porcelain"), "")
        self.assertEqual((self.frente / "mesmo.txt").read_text(), "da frente")

    def test_verificacao_vermelha_desfaz_o_rebase_e_guarda_a_saida(self) -> None:
        self.main_anda()
        self.mudar("defeito")
        self.recusada("verificação está vermelha")
        self.assertIn("verificação completa", (self.frente / self.SAIDA).read_text())

    def test_verificacao_morta_por_sinal_nao_e_dada_como_vermelha(self) -> None:
        self.mudar("verificar", "#!/bin/bash\nkill -KILL $$\n")
        saida = self.recusada("interrompida pelo sinal 9")
        self.assertNotIn("vermelha", saida)
        self.assertIn("Nada foi enviado", saida)

    def test_edicao_na_arvore_durante_a_verificacao_nao_se_perde(self) -> None:
        self.mudar()
        self.escrever(self.frente, "saida/durante.sh", "echo editado >novo.txt\n")
        self.recusada("a árvore mudou durante a verificação")
        self.assertEqual((self.frente / "novo.txt").read_text(), "editado\n")

    def test_dado_pessoal_no_resultado_nao_vai_para_o_pull_request(self) -> None:
        self.mudar("verificar", VERIFICAR.replace("verificação %s", "ok    na Empresa Secreta, %s"))
        self.recusada("o texto do pull request não pode sair")

    def test_envio_que_o_gancho_recusa_nao_abre_pull_request(self) -> None:
        self.mudar()
        self.escrever(self.base, "ganchos/pre-push", "#!/bin/bash\necho conta errada >&2\nexit 1\n")
        (self.base / "ganchos/pre-push").chmod(0o755)
        self.git(self.principal, "config", "core.hooksPath", str(self.base / "ganchos"))
        self.assertIn("conta errada", self.recusada("o branch não foi enviado"))

    def test_uma_integracao_por_vez(self) -> None:
        self.mudar()
        trava = self.principal / ".git/integracao.trava"
        homebrew = str(self.programas.parent)
        codigo, linhas = self.esperar_a_trava(
            trava, "scripts/integrar", APK_RUNTIME_HOMEBREW=homebrew
        )
        self.assertEqual(codigo, 0, linhas)
        self.assertIn("trava integracao obtida", linhas)
        self.assertEqual(self.no_servidor(), self.ponta())


if __name__ == "__main__":
    unittest.main()
