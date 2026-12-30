# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do que scripts/mac_limpo.py recusa e do que o mac-limpo.yml pode fazer no GitHub. O roteiro
inteiro, com uma versão montada e pastas temporárias, está em teste_montar_versao.py."""

from __future__ import annotations

import contextlib
import hashlib
import io
import os
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import mac_limpo
from mac_limpo import RAIZ, Falha, Mac, Roteiro, conferir_com_o_indice

WORKFLOWS = RAIZ / ".github/workflows"
TEXTO = (WORKFLOWS / "mac-limpo.yml").read_text(encoding="utf-8")
README_DO_DIA = ("docs/guias/publicar-uma-versao.md", "docs/en/guides/publicar-uma-versao.md")


def rodar(*argumentos: str) -> tuple[int, str]:
    erros = io.StringIO()
    with contextlib.redirect_stderr(erros):
        return mac_limpo.main(list(argumentos)), erros.getvalue()


class OQueRecusa(unittest.TestCase):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name)

    def test_nao_instala_nada_fora_de_uma_maquina_do_github(self) -> None:
        for ambiente in (
            {},
            {"GITHUB_ACTIONS": "true"},
            {"GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "self-hosted"},
        ):
            with (
                self.subTest(ambiente),
                mock.patch.dict(os.environ, ambiente, clear=True),
                mock.patch.object(mac_limpo, "provar") as provar,
            ):
                for argumentos in (("rascunho", "0.1.0", "p", "a"), ("publicada", "0.1.0", "a")):
                    codigo, erro = rodar(*argumentos)
                    self.assertEqual(codigo, 1)
                    self.assertIn("só roda numa máquina do GitHub", erro)
                provar.assert_not_called()

    def test_o_numero_e_so_um_numero(self) -> None:
        for numero in ("", "v0.1.0", "0.1", "0.1.0;ls", "0.1.0\n", "../0.1.0", "--help"):
            with self.subTest(numero):
                codigo, erro = rodar("baixar", numero, str(self.pasta))
                self.assertEqual(codigo, 1)
                self.assertIn("não é o número de uma versão", erro)
        self.assertEqual(rodar("baixar", "0.1.0")[0], 2)
        self.assertEqual(rodar()[0], 2)

    def test_os_arquivos_sao_os_do_indice(self) -> None:
        dados = {"instalar.sh": b"um", "APK-Runtime-0.1.0.dmg": b"dois"}
        linhas = [
            f"{nome}  {len(corpo)}  {hashlib.sha256(corpo).hexdigest()}"
            for nome, corpo in dados.items()
        ]
        indice = "\n".join(["APK Runtime 0.1.0, do commit abc", "", *linhas, ""])

        def por() -> None:
            for nome, corpo in dados.items():
                (self.pasta / nome).write_bytes(corpo)

        with self.assertRaisesRegex(Falha, "falta o INDICE.txt"):
            conferir_com_o_indice("0.1.0", self.pasta)
        (self.pasta / "INDICE.txt").write_text(indice, encoding="utf-8")
        por()
        self.assertEqual(conferir_com_o_indice("0.1.0", self.pasta), 2)
        with self.assertRaisesRegex(Falha, "de outra versão"):
            conferir_com_o_indice("0.1.1", self.pasta)
        (self.pasta / "instalar.sh").write_bytes(b"xx")
        with self.assertRaisesRegex(Falha, "instalar.sh não é o que o INDICE.txt diz"):
            conferir_com_o_indice("0.1.0", self.pasta)
        (self.pasta / "instalar.sh").unlink()
        with self.assertRaisesRegex(Falha, "falta ou sobra: instalar.sh"):
            conferir_com_o_indice("0.1.0", self.pasta)
        por()
        (self.pasta / "a-mais").touch()
        with self.assertRaisesRegex(Falha, "falta ou sobra: a-mais"):
            conferir_com_o_indice("0.1.0", self.pasta)


class OResumo(unittest.TestCase):
    def test_depois_de_uma_falha_nada_roda_e_o_resumo_diz(self) -> None:
        class SemNada(Roteiro):
            def passos(self):
                return [
                    ("o um", lambda: "3 arquivos"),
                    ("o dois", self.falhar),
                    ("o três", self.nao_roda),
                ]

            def nao_roda(self) -> str:
                raise AssertionError("rodou depois da falha")

            def falhar(self) -> str:
                raise Falha("o motivo | em\nduas linhas")

        with tempfile.TemporaryDirectory() as pasta:
            mac = Mac()
            mac.casa = Path(pasta)
            quedas = mac.casa / "Library/Logs/DiagnosticReports"
            quedas.mkdir(parents=True)
            (quedas / "janela-1.ips").write_text("a pilha", encoding="utf-8")
            roteiro = SemNada(mac, "0.1.0", Path("app.apk"))
            with contextlib.redirect_stdout(io.StringIO()) as registro:
                self.assertFalse(roteiro.rodar())
        self.assertIn("quedas:\njanela-1.ips\na pilha", registro.getvalue())
        resumo = roteiro.resumo()
        self.assertIn("| o um | certo, 0 s; 3 arquivos |", resumo)
        self.assertIn("| o dois | **FALHOU:** o motivo \\| em duas linhas |", resumo)
        self.assertIn("| o três | não rodou |", resumo)
        self.assertIn("**O que uma máquina destas não prova**", resumo)
        self.assertIn("o Gatekeeper responde", resumo)

    def test_o_curl_que_falha_nao_passa_por_instalacao(self) -> None:
        """Num `curl | bash`, o código é o do bash, que não recebeu nada e sai com 0."""
        with tempfile.TemporaryDirectory() as pasta:
            mac = Mac()
            mac.casa = mac.aplicativos = Path(pasta)
            roteiro = Roteiro(mac, "0.1.0", Path("app.apk"))
            roteiro.linha = "false | bash"
            with self.assertRaisesRegex(Falha, "a linha terminou, e não há"):
                roteiro.rodar_a_linha()


class ALinha(unittest.TestCase):
    def test_e_a_que_o_readme_vai_ter(self) -> None:
        linha, repositorio = mac_limpo.a_linha()
        self.assertEqual(repositorio, "https://github.com/waldirjunior/apk-runtime/releases")
        for guia in README_DO_DIA:
            linhas = (RAIZ / guia).read_text(encoding="utf-8").splitlines()
            self.assertIn(f"    {linha}", linhas, guia)


class OWorkflow(unittest.TestCase):
    def test_so_roda_a_mao(self) -> None:
        [gatilhos] = re.findall(r"^on:\n((?:  .*\n)+)", TEXTO, re.MULTILINE)
        self.assertEqual(re.findall(r"^  (\w+):", gatilhos, re.MULTILINE), ["workflow_dispatch"])

    def test_o_token_so_escreve_onde_ha_rascunho_e_so_esta_no_passo_que_baixa(self) -> None:
        self.assertIn("\npermissions: {}\n", TEXTO)
        rascunho, publicada = TEXTO.split("\n  publicada:\n")
        self.assertEqual(re.findall(r"contents: (\w+)", rascunho), ["write"])
        self.assertEqual(re.findall(r"contents: (\w+)", publicada), ["read"])
        self.assertEqual(TEXTO.count("permissions:"), 3)
        com_token = [passo for passo in TEXTO.split("\n      - ") if "token" in passo.split("#")[0]]
        self.assertEqual(
            [p.splitlines()[0] for p in com_token],
            ["name: Arquivos do rascunho, conferidos com o índice"],
        )
        self.assertNotIn("secrets", TEXTO)
        self.assertEqual(TEXTO.count("persist-credentials: false"), TEXTO.count("uses:"))

    def test_nenhum_comando_tem_uma_expressao_dentro(self) -> None:
        """Uma expressão no `run` põe no comando o que a pessoa escreveu na entrada."""
        comandos = re.findall(r"^ +run: (.*)$", TEXTO, re.MULTILINE)
        self.assertEqual(len(comandos), TEXTO.count("run:"))
        for comando in comandos:
            self.assertNotIn("${{", comando)
            self.assertNotIn(comando[0], "|>")

    def test_so_as_actions_do_outro_workflow_e_no_mesmo_commit(self) -> None:
        def usadas(texto: str) -> set[str]:
            return set(re.findall(r"uses: (\S+@[0-9a-f]{40}) # v", texto))

        do_linux = usadas((WORKFLOWS / "linux.yml").read_text(encoding="utf-8"))
        self.assertTrue(usadas(TEXTO))
        self.assertLessEqual(usadas(TEXTO), do_linux)
        self.assertEqual(TEXTO.count("uses:"), len(re.findall(r"uses: \S+@[0-9a-f]{40} ", TEXTO)))


if __name__ == "__main__":
    unittest.main()
