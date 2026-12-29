# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste de integração do Degrau 2 (integracao.sh): o hello-jni do começo ao fim, pelo comando do
Runtime.

Numa raiz de Instalações temporária, com o hospedeiro sem janela e com a janela nativa de teste do
macOS: instala o hello-jni.apk, executa pelo nome do pacote, fecha e remove. Confere que o
executável do Runtime está assinado com hardened runtime e só com as permissões do pacote; que cada
capacidade nativa saiu com "ok", na tela e no log; que as três bibliotecas foram para a Instalação;
que o arquivo do código nativo está na pasta de dados do app e em nenhum outro lugar da Instalação;
e que nenhum processo do Runtime ficou vivo."""

from __future__ import annotations

import plistlib
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

from teste_instalador import COMANDO
from teste_janela import RAIZ, app_em_primeiro_plano, pids_do_grupo
from teste_vm_art import servicos_no_android

APK = RAIZ / "saida" / "apps" / "hello-jni" / "hello-jni.apk"
EXECUTAVEL = RAIZ / "saida" / "pacote" / "system" / "bin" / "processo-do-app"
PERMISSOES = RAIZ / "compilacao" / "pacote" / "permissoes.plist"
PACOTE = "apkruntime.hellojni"
PRAZO_S = 90
CAPACIDADES = [
    "texto e número",
    "chamadas ao Java",
    "função com muitos argumentos",
    "função registrada no JNI_OnLoad",
    "métodos rápidos e críticos",
    "threads",
    "exceção entre bibliotecas",
    "arquivos",
    "log e formatação",
    "asset",
    "bitmap",
    "dlopen e dlsym",
    "página, relógios e aleatório",
    "biblioteca de sistema pelo SoLoader",
]
DO_NATIVO = "do nativo: 1 dois 3.00 1099511627776 5 abc 4   7.2|8   |0009"
MARCADOR = re.compile(r"I HelloJni: (.+)$", re.M)


class Integracao(unittest.TestCase):
    def comando(self, raiz: Path, *argumentos: str) -> str:
        r = subprocess.run(
            [str(COMANDO), "--raiz", str(raiz), *argumentos],
            capture_output=True,
            text=True,
            check=False,
            timeout=PRAZO_S,
        )
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout

    def executar(self, raiz: Path, modo: str, log: Path) -> str:
        servicos, classpath = servicos_no_android()
        with (
            log.open("w", encoding="utf-8") as erros,
            subprocess.Popen(
                [
                    *(str(COMANDO), "--raiz", str(raiz), "executar", PACOTE),
                    *(modo, *servicos, "--"),
                    *("-cp", classpath, "apkruntime.servicos.RoteiroDoHelloJni"),
                    f"/data/app/{PACOTE}/base.apk",
                ],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=erros,
                text=True,
                encoding="utf-8",
                start_new_session=True,
            ) as processo,
        ):
            assert processo.stdout
            linhas = []
            for linha in processo.stdout:
                linhas.append(linha)
                self.assertNotIn(app_em_primeiro_plano(), pids_do_grupo(processo.pid))
            codigo = processo.wait(timeout=PRAZO_S)
            self.assertEqual(codigo, 0, log.read_text(encoding="utf-8")[-6000:])
            self.assertEqual(pids_do_grupo(processo.pid), set(), "processo vivo depois do fim")
        return "".join(linhas)

    def setUp(self) -> None:
        for caminho in (COMANDO, APK, EXECUTAVEL):
            if not caminho.exists():
                self.fail(f"{caminho} ausente: rode scripts/testar")

    def test_executavel_com_hardened_runtime_e_so_as_permissoes_do_pacote(self) -> None:
        def codesign(*opcoes: str) -> subprocess.CompletedProcess[bytes]:
            return subprocess.run(
                ["codesign", "--display", *opcoes, str(EXECUTAVEL)], capture_output=True, check=True
            )

        self.assertRegex(codesign("--verbose").stderr.decode(), r"flags=0x\w+\(adhoc,runtime\)")
        permissoes = plistlib.loads(codesign("--entitlements", "-", "--xml").stdout)
        self.assertEqual(permissoes, plistlib.loads(PERMISSOES.read_bytes()))
        self.assertEqual(
            set(permissoes),
            {
                "com.apple.security.cs.allow-jit",
                "com.apple.security.cs.disable-library-validation",
            },
        )

    def test_do_instalar_ao_remover(self) -> None:
        for modo in ("--sem-janela", "--janela-de-teste"):
            with self.subTest(modo=modo), tempfile.TemporaryDirectory() as pasta:
                raiz = Path(pasta) / "Instalacoes"
                instalacao = raiz / PACOTE
                self.assertEqual(
                    self.comando(raiz, "instalar", str(APK)),
                    f"{PACOTE} instalado: “Hello JNI”, versão 1.0, em {instalacao}\n",
                )
                self.assertEqual(
                    sorted(p.name for p in (instalacao / "lib" / "arm64").iterdir()),
                    ["libc++_shared.so", "libhello.so", "libhello2.so"],
                )
                caminho_do_log = Path(pasta) / "log.txt"
                tela = self.executar(raiz, modo, caminho_do_log)
                log = caminho_do_log.read_text(encoding="utf-8")
                esperado = [f"{capacidade}: ok" for capacidade in CAPACIDADES]
                self.assertEqual(tela.splitlines(), esperado, log[-6000:])
                fim = f"fim: {len(CAPACIDADES)} de {len(CAPACIDADES)}"
                marcadores = MARCADOR.findall(log)
                self.assertEqual([m for m in marcadores if m != DO_NATIVO], [*esperado, fim])
                self.assertIn(DO_NATIVO, marcadores)
                achados = list(instalacao.rglob("nativo.txt"))
                self.assertEqual(achados, [instalacao / "dados" / "files" / "nativo.txt"])
                self.assertEqual(
                    achados[0].read_text(encoding="utf-8"), "gravado pelo código nativo\n2 linhas\n"
                )
                self.assertEqual(
                    self.comando(raiz, "remover", PACOTE),
                    f"{PACOTE} removido: {instalacao} apagada\n",
                )
                print(f"ok {modo}: {len(CAPACIDADES)} capacidades nativas", flush=True)


if __name__ == "__main__":
    unittest.main()
