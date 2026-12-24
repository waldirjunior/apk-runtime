# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste de integração do Degrau 5 (integracao.sh): o Orca Mobile oficial, sem modificação e sem
pareamento, do instalar ao remover, pelo comando do Runtime.

Numa raiz de Instalações temporária, com o hospedeiro sem janela e com a janela nativa de teste do
macOS: confere o SHA-256 do APK, instala, abre, compara a tela inicial com a imagem de referencias/,
passa por todas as telas que não dependem de pareamento, muda o tema e fecha
(services/src/testeNoRuntime/.../RoteiroDoOrcaMobile.kt); abre de novo e confere que o tema ficou.
Confere também, no log, a inicialização do Firebase, as bibliotecas nativas que o app pediu e as que
ele não pediu, o que respondeu como ausente e que nenhum método ficou sem atender; e que nenhum
processo ficou vivo nem tomou o foco. O Runtime responde ao app que não há rede."""

from __future__ import annotations

import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

from teste_instalador import COMANDO
from teste_janela import RAIZ, app_em_primeiro_plano, pids_do_grupo
from teste_vm_art import servicos_no_android

RELATIVO = "aplicativos/orca-mobile-android-v0.0.78.apk"
APK = RAIZ / "fontes" / RELATIVO
REFERENCIAS = Path(__file__).resolve().parent / "referencias"
FOTOS = RAIZ / "saida" / "integracao-degrau-5"
PACOTE = "dev.orca.app"
QUANTAS_BIBLIOTECAS = 31
PRAZO_S = 180
IGUAL = r"igual à referência {}-\d+x\d+\.png \(\d+ pixels além de 2 níveis, maior diferença \d+\)"
# O WebView precisa da janela do macOS.
AMOSTRA = "ok Font and size: a amostra do terminal, no WebView"
PREFERENCIA = "ok prefers-color-scheme: a página do terminal é {}, como o app abriu"
DO_WEBVIEW = {AMOSTRA, PREFERENCIA.format("clara"), PREFERENCIA.format("escura")}
PRIMEIRA = [
    "ok tela inicial: " + IGUAL.format("orca-inicial"),
    "ok sistema escuro com o app aberto: " + IGUAL.format("orca-escuro"),
    "ok sistema claro com o app aberto: " + IGUAL.format("orca-inicial"),
    'ok português com o app aberto: "Conecte seu computador", e de volta ao inglês',
    'ok aba Bots: "No bots yet"',
    'ok aba Agents: "No agents running"',
    'ok aba Usage: "No usage yet"',
    'ok aba Automations: "Schedule agent work"',
    "ok de volta à aba Feed",
    "ok Scan code: a câmera negada, sem erro",
    "ok Paste code: a gaveta para colar o código",
    'ok Appearance: "Usage percentages"',
    'ok Notifications: "Enable notifications"',
    'ok Voice: "Transcribe on"',
    'ok Terminal: "Font and size"',
    'ok Chat: "Line spacing"',
    'ok Browser: "Open links"',
    'ok Troubleshooting: "Run check"',
    'ok About: "Open-source agent IDE for 100x builders"',
    AMOSTRA,
    PREFERENCIA.format("clara"),
    'ok Check for updates sem rede: "Couldn\'t check"',
    r"ok link externo no navegador: https://orca\.dev",
    "ok tema escuro: " + IGUAL.format("orca-escuro"),
]
ESCURA = [
    "ok aberto com o sistema escuro: " + IGUAL.format("orca-aberto-escuro"),
    AMOSTRA,
    PREFERENCIA.format("escura"),
]
SEGUNDA = ["ok tema escuro guardado: " + IGUAL.format("orca-aberto-escuro")]
CARREGADA = re.compile(rf"nativeloader: carregada: /data/app/{PACOTE}/lib/arm64/(\S+)$", re.M)
# As que a tela inicial usa, no mínimo, e as da câmera e da leitura de código, que só carregam se o
# app abrir a câmera.
ESSENCIAIS = {
    "libreactnative.so",
    "libhermesvm.so",
    "libfbjni.so",
    "libexpo-modules-core.so",
    "libreanimated.so",
    "librnscreens.so",
}
DA_CAMERA = {"libbarhopper_v3.so", "libimage_processing_util_jni.so", "libsurface_util_jni.so"}
# A inicialização, na ordem: os provedores, o Application e o JavaScript.
MARCADORES = [
    "FirebaseInitProvider: FirebaseApp initialization successful",
    "SoLoader: SoLoader initialized",
    'ReactNativeJS: Running "main"',
]
AUSENTES = [
    # Sem Play Services e sem serviço de fala do Google.
    "NameNotFoundException: com.google.android.gms",
    "NameNotFoundException: com.google.android.tts",
]
PROIBIDOS = re.compile(
    r"FATAL EXCEPTION|MetodoNaoAtendido|No implementation found|dlopen failed|cannot locate symbol|"
    r"ReactNativeJS: .*Error|não registrado: android\.system\.keystore2"
)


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

    def executar(self, raiz: Path, modo: str, qual: str, log: Path) -> tuple[str, str]:
        servicos, classpath = servicos_no_android()
        with (
            log.open("w", encoding="utf-8") as erros,
            subprocess.Popen(
                [
                    *(str(COMANDO), "--raiz", str(raiz), "executar", PACOTE),
                    *(modo, *servicos),
                    *("--raiz-leitura", f"/data/local/tmp/referencias={REFERENCIAS}"),
                    *("--", "-cp", classpath, "apkruntime.servicos.RoteiroDoOrcaMobile"),
                    f"/data/app/{PACOTE}/base.apk",
                    "/data/local/tmp/referencias",
                    f"/data/data/{PACOTE}/cache/fotos",
                    qual,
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
            # O app só escreve nos dados dele.
            fotos = raiz / PACOTE / "dados/cache/fotos"
            if fotos.is_dir():
                shutil.copytree(fotos, FOTOS, dirs_exist_ok=True)
            texto = log.read_text(encoding="utf-8")
            self.assertEqual(codigo, 0, "".join(linhas) + texto[-6000:])
            self.assertEqual(pids_do_grupo(processo.pid), set(), "processo vivo depois do fim")
        return "".join(linhas), texto

    def esperado(self, linhas: list[str], modo: str) -> str:
        do_modo = [x for x in linhas if x not in DO_WEBVIEW or modo == "--janela-de-teste"]
        return "^" + "\n".join(do_modo) + "\n$"

    def conferir_log(self, log: str) -> None:
        self.assertEqual(PROIBIDOS.findall(log), [], log[-6000:])
        posicoes = [log.find(marcador) for marcador in MARCADORES]
        self.assertNotIn(-1, posicoes, MARCADORES)
        self.assertEqual(posicoes, sorted(posicoes), "marcadores fora de ordem")
        carregadas = set(CARREGADA.findall(log))
        self.assertLessEqual(ESSENCIAIS, carregadas)
        self.assertEqual(DA_CAMERA & carregadas, set(), "biblioteca da câmera sem a câmera aberta")
        print(f"bibliotecas carregadas ({len(carregadas)}): {' '.join(sorted(carregadas))}")

    def test_do_instalar_ao_remover(self) -> None:
        registro = json.loads((RAIZ / "fontes.json").read_text(encoding="utf-8"))
        esperado = next(b["sha256"] for b in registro["binarios"] if b["caminho"] == RELATIVO)
        self.assertEqual(hashlib.sha256(APK.read_bytes()).hexdigest(), esperado)
        for modo in ("--sem-janela", "--janela-de-teste"):
            with self.subTest(modo=modo), tempfile.TemporaryDirectory() as pasta:
                raiz = Path(pasta) / "Instalacoes"
                instalacao = raiz / PACOTE
                self.assertEqual(
                    self.comando(raiz, "instalar", str(APK)),
                    f"{PACOTE} instalado: Orca, versão 0.0.78, em {instalacao}\n",
                )
                bibliotecas = list((instalacao / "lib" / "arm64").iterdir())
                self.assertEqual(len(bibliotecas), QUANTAS_BIBLIOTECAS)
                saida, log = self.executar(raiz, modo, "escura", Path(pasta) / "0.txt")
                self.assertRegex(saida, self.esperado(ESCURA, modo), log[-6000:])
                saida, log = self.executar(raiz, modo, "primeira", Path(pasta) / "1.txt")
                self.assertRegex(saida, self.esperado(PRIMEIRA, modo), log[-6000:])
                self.conferir_log(log)
                for ausente in AUSENTES:
                    self.assertIn(ausente, log)
                saida, log = self.executar(raiz, modo, "segunda", Path(pasta) / "2.txt")
                self.assertRegex(saida, self.esperado(SEGUNDA, modo), log[-6000:])
                self.conferir_log(log)
                self.assertEqual(
                    self.comando(raiz, "remover", PACOTE),
                    f"{PACOTE} removido: {instalacao} apagada\n",
                )
                self.assertEqual(list(raiz.iterdir()), [])
                print(f"ok {modo}: do instalar ao remover", flush=True)


if __name__ == "__main__":
    unittest.main()
