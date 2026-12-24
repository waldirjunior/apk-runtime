# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários de scripts/integrar."""

from __future__ import annotations

import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from repositorio_de_teste import COAUTOR, VERIFICAR, ComRepositorio, ambiente


class Integrar(ComRepositorio):
    EVIDENCIA = "evidencias/degrau-x/meta.log"

    def integrar(self, **extras: str) -> subprocess.CompletedProcess[str]:
        return self.rodar("scripts/integrar", self.EVIDENCIA, **extras)

    def pontas(self) -> tuple[str, str]:
        return self.git(self.frente, "rev-parse", "frente"), self.git(
            self.frente, "rev-parse", "main"
        )

    def recusada(self, motivo: str, antes: tuple[str, str], **extras: str) -> str:
        saida = self.integrar(**extras)
        self.assertNotEqual(saida.returncode, 0, saida.stdout)
        self.assertIn(motivo, saida.stdout)
        self.assertEqual(self.pontas(), antes)
        self.assertFalse((self.frente / self.EVIDENCIA).exists())
        self.assertFalse((self.principal / self.EVIDENCIA).exists())
        return saida.stdout

    def test_integra_com_a_verificacao_completa_e_a_evidencia(self) -> None:
        self.escrever(self.principal, "do-main.txt", "main andou")
        do_main = self.commit(self.principal, "outra frente")
        self.escrever(self.frente, "novo.txt", "da frente")
        self.commit(self.frente, "meta")
        saida = self.integrar()
        self.assertEqual(saida.returncode, 0, saida.stdout)
        ponta = self.git(self.principal, "rev-parse", "main")
        self.assertEqual(self.pontas(), (ponta, ponta))
        self.assertEqual(self.git(self.principal, "rev-parse", "main~2"), do_main)
        self.assertEqual((self.principal / "novo.txt").read_text(), "da frente")
        verificado = self.git(self.principal, "rev-parse", "main~1")
        self.assertEqual(
            (self.principal / self.EVIDENCIA).read_text(), f"verificação completa de {verificado}\n"
        )
        mensagem = self.git(self.principal, "log", "-1", "--format=%B")
        self.assertIn(self.EVIDENCIA, mensagem)
        self.assertTrue(mensagem.endswith(COAUTOR), mensagem)
        self.assertEqual(self.git(self.frente, "status", "--porcelain"), "")

    def test_fontes_json_que_muda_no_rebase_prepara_a_arvore_antes_de_verificar(self) -> None:
        self.escrever(
            self.principal,
            "scripts/preparar-arvore",
            "#!/bin/bash\necho preparada com: $(<fontes.json)\n",
        )
        self.escrever(self.principal, "fontes.json", "registro novo")
        self.commit(self.principal, "fontes de outra frente")
        self.escrever(self.frente, "novo.txt", "da frente")
        self.commit(self.frente, "meta")
        saida = self.integrar()
        self.assertEqual(saida.returncode, 0, saida.stdout)
        self.assertRegex(saida.stdout, r"(?s)preparada com: registro novo.*\./verificar")

    def test_so_documentacao_pede_a_verificacao_rapida(self) -> None:
        for pagina in ("docs/a.md", "README.md", "README.pt-BR.md"):
            self.escrever(self.frente, pagina, "texto")
        self.commit(self.frente, "documentação")
        self.assertEqual(self.integrar().returncode, 0)
        self.assertIn("verificação rapida", (self.principal / self.EVIDENCIA).read_text())

    def test_readme_fora_da_raiz_pede_a_verificacao_completa(self) -> None:
        self.escrever(self.frente, "apps/README.md", "texto")
        self.commit(self.frente, "página dos apps")
        self.assertEqual(self.integrar().returncode, 0)
        self.assertIn("verificação completa", (self.principal / self.EVIDENCIA).read_text())

    def test_recusa_arvore_suja_main_e_nada_a_integrar(self) -> None:
        self.recusada("não tem commit para integrar", self.pontas())
        self.escrever(self.frente, "sem-commit.txt", "x")
        self.recusada("mudanças sem commit", self.pontas())
        saida = subprocess.run(
            ["scripts/integrar", self.EVIDENCIA],
            cwd=self.principal,
            env=ambiente(),
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertNotEqual(saida.returncode, 0)
        self.assertIn("main não se integra em main", saida.stderr)

    def test_recusa_quem_ja_segura_a_trava_pesada_e_evidencia_fora_da_pasta(self) -> None:
        self.recusada("sem a trava de trabalho pesado", self.pontas(), APK_RUNTIME_TRAVA_PESADA="1")
        self.assertNotEqual(self.rodar("scripts/integrar", "docs/x.log").returncode, 0)
        self.assertNotEqual(self.rodar("scripts/integrar", "evidencias/a/../../x").returncode, 0)

    def test_conflito_no_rebase_deixa_tudo_como_estava(self) -> None:
        for arvore in (self.principal, self.frente):
            self.escrever(arvore, "mesmo.txt", arvore.name)
            self.commit(arvore, "conflito")
        self.recusada("tem conflito", self.pontas())
        self.assertEqual(self.git(self.frente, "status", "--porcelain"), "")
        self.assertEqual((self.frente / "mesmo.txt").read_text(), "frente")

    def test_verificacao_vermelha_desfaz_o_rebase_e_guarda_a_saida(self) -> None:
        self.escrever(self.principal, "do-main.txt", "main andou")
        self.commit(self.principal, "outra frente")
        self.escrever(self.frente, "defeito", "")
        self.commit(self.frente, "com defeito")
        self.recusada("verificação está vermelha", self.pontas())
        guardada = self.frente / "saida/integracao/meta.log"
        self.assertIn("verificação completa", guardada.read_text())

    def test_verificacao_morta_por_sinal_nao_e_dada_como_vermelha(self) -> None:
        self.escrever(self.frente, "verificar", "#!/bin/bash\nkill -KILL $$\n")
        self.commit(self.frente, "verificação que morre")
        saida = self.recusada("interrompida pelo sinal 9", self.pontas())
        self.assertNotIn("vermelha", saida)
        self.assertIn("Nada foi integrado", saida)

    def test_arquivo_alterado_no_principal_e_recusado_antes_da_verificacao(self) -> None:
        self.escrever(self.frente, "verificar", VERIFICAR + "# mudou\n")
        self.commit(self.frente, "muda o verificar")
        self.escrever(self.principal, "verificar", "em edição")
        saida = self.recusada("mudança sem commit em: verificar", self.pontas())
        self.assertNotIn("./verificar", saida)
        self.assertEqual((self.principal / "verificar").read_text(), "em edição")

    def test_main_que_anda_durante_a_verificacao_nao_e_forcado(self) -> None:
        self.escrever(self.frente, "novo.txt", "da frente")
        self.commit(self.frente, "meta")
        frente = self.pontas()[0]
        self.escrever(
            self.frente,
            "saida/durante.sh",
            f'git -C "{self.principal}" commit --quiet --allow-empty -m "do principal"\n',
        )
        saida = self.integrar()
        self.assertNotEqual(saida.returncode, 0)
        self.assertIn("recusou avançar o main", saida.stdout)
        self.assertEqual(self.pontas()[0], frente)
        self.assertEqual(self.git(self.principal, "log", "-1", "--format=%s"), "do principal")
        self.assertFalse((self.principal / "novo.txt").exists())

    def test_edicao_na_arvore_durante_a_verificacao_nao_se_perde(self) -> None:
        self.escrever(self.frente, "novo.txt", "da frente")
        self.commit(self.frente, "meta")
        self.escrever(self.frente, "saida/durante.sh", "echo editado >novo.txt\n")
        self.recusada("a árvore mudou durante a verificação", self.pontas())
        self.assertEqual((self.frente / "novo.txt").read_text(), "editado\n")

    def test_uma_integracao_por_vez(self) -> None:
        self.escrever(self.frente, "novo.txt", "da frente")
        self.commit(self.frente, "meta")
        trava = self.principal / ".git/integracao.trava"
        codigo, linhas = self.esperar_a_trava(trava, "scripts/integrar", self.EVIDENCIA)
        self.assertEqual(codigo, 0, linhas)
        self.assertIn("trava integracao obtida", linhas)


if __name__ == "__main__":
    unittest.main()
