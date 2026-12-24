# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do WebView do Runtime (Degrau 4), com o ART: roda dentro do Runtime, com a janela nativa de
teste, o hello-webview.apk de scripts/compilar-hello-webview.

TestesDoWebView é o app do Degrau como o usuário o usa: a página que ele serve por interceptação,
com a barra nativa por cima, contra a referência versionada; as mensagens nos dois sentidos; o
teclado e o foco entre a página e a barra; o redimensionamento. TestesDasApisDoWebView confere cada
API da tabela da D4.1, e TestesDosLimitesDoWebView, os casos fora do caminho comum, contra o que o
WebView do Android faz. De fora ficam: o log do app; os processos auxiliares, que são dois e não
sobrevivem ao app; e a janela, que não toma o foco.
"""

from __future__ import annotations

import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import app_em_teste
from teste_cef import diferentes, gravar_png, ler_png, rgb_de_bgra
from teste_janela import RAIZ, pids_do_grupo

APK = RAIZ / "saida" / "apps" / "hello-webview" / "hello-webview.apk"
REFERENCIAS = RAIZ / "tests" / "degrau-4-webview" / "referencias"
ORIGEM = "https://hello-webview.invalid"
PRAZO_DO_FIM_S = 5
# O desenho da página é do Chromium na GPU, e o da barra, do Skia na CPU: só uma borda de letra pode
# mudar com o driver.
PIXELS_TOLERADOS = 0.001


class WebView(unittest.TestCase):
    def rodar(
        self, programa: str, esperado: list[str], pasta: Path, *argumentos: str, **opcoes
    ) -> str:
        grupos: set[int] = set()
        a_cada_linha = opcoes.pop("a_cada_linha", lambda _linha, _grupo: None)

        def linha_do_programa(linha: str, grupo: int) -> None:
            grupos.add(grupo)
            a_cada_linha(linha, grupo)

        log = app_em_teste.rodar(
            self,
            app_em_teste.JANELA_NATIVA,
            programa,
            ["/data/local/tmp/saida", *argumentos],
            esperado,
            a_cada_linha=linha_do_programa,
            apk=APK,
            pacote="apkruntime.hellowebview",
            raizes_a_mais=["--raiz", f"/data/local/tmp/saida={pasta}"],
        )
        [grupo] = grupos
        limite = time.monotonic() + PRAZO_DO_FIM_S
        while pids_do_grupo(grupo) and time.monotonic() < limite:
            time.sleep(0.05)
        self.assertEqual(pids_do_grupo(grupo), set(), "processos do app depois do fim dele")
        return log

    def comparar(self, foto: Path, tamanho: str) -> None:
        largura, altura = map(int, tamanho.split("x"))
        rgb = rgb_de_bgra(foto.read_bytes())
        referencia = REFERENCIAS / f"hello-webview-{tamanho}.png"
        obtida = RAIZ / "saida" / "apps" / "hello-webview" / referencia.name
        gravar_png(obtida, largura, altura, rgb)
        self.assertTrue(referencia.is_file(), f"sem a referência {referencia}; a obtida: {obtida}")
        quantos, maior = diferentes(rgb, ler_png(referencia)[2])
        print(
            f"medida: janela contra a referência: {quantos} pixels fora, maior diferença {maior}",
            file=sys.stderr,
        )
        self.assertLessEqual(quantos, largura * altura * PIXELS_TOLERADOS, f"obtida: {obtida}")

    def test_janela_nativa_app(self) -> None:
        self.app_na_escala(1)

    def test_janela_nativa_app_em_retina(self) -> None:
        self.app_na_escala(2)

    def app_na_escala(self, escala: int) -> None:
        auxiliares: list[str] = []
        fotos: list[str] = []

        def ver(linha: str, grupo: int) -> None:
            if linha.startswith("ok a página na janela: "):
                fotos.append(linha.rsplit(" ", 1)[1])
                comandos = subprocess.run(
                    ["pgrep", "-fl", "-g", str(grupo), "auxiliar-do-cef"],
                    capture_output=True,
                    text=True,
                    check=False,
                ).stdout
                auxiliares.extend(re.findall(r"--type=(\S+)", comandos))

        with tempfile.TemporaryDirectory() as pasta:
            log = self.rodar(
                "TestesDoWebView",
                [
                    f"ok a página na janela: {360 * escala}x{640 * escala}",
                    'ok texto digitado ecoa na grade: "ação é útil"',
                    "ok Backspace chega à página como tecla",
                    "ok botão da barra nativa: a mensagem do app chega à página",
                    "ok a página continua com o teclado depois do botão",
                    "ok copiar, cortar, desfazer e colar com o Comando, no campo da página",
                    "ok a roda rola a página, na distância que o sistema diz",
                    "ok prefers-color-scheme: a página segue o tema do app, na mesma página",
                    r'ok janela de 640 x 480 dp: a grade tem "\d+ x \d+"',
                    r'ok janela de 360 x 640 dp: a grade tem "\d+ x \d+"',
                    "ok a Activity que trata a mudança de tamanho recebe cada uma",
                    "ok pilha cheia com o motor aberto: StackOverflowError, e a página continua",
                ],
                Path(pasta),
                str(escala),
                a_cada_linha=ver,
            )
            self.comparar(Path(pasta) / "pagina.bgra", fotos[0])
        self.assertEqual(sorted(auxiliares), ["renderer", "utility"])
        self.assertNotIn("MetodoNaoAtendido: android.webkit", log)
        origem = rf"\({re.escape(ORIGEM)}, quadro principal: true\)"
        etapas = [
            f"página começou: {ORIGEM}/",
            *(
                rf"requisição: GET {ORIGEM}/{nome}, documento: false, servida: true"
                for nome in ("estilo\\.css", "marca\\.svg", "grade\\.js")
            ),
            rf"mensagem: tamanho \d+x\d+ a \S+ {origem}",
            f"mensagem: pronta antes da página {origem}",
            f"página terminou: {ORIGEM}/, título: Grade de texto",
            f"mensagem: linha ação é útil {origem}",
            "botão: aviso 1",
            f"mensagem: recebida aviso 1 do app {origem}",
        ]
        for etapa in etapas:
            self.assertRegex(log, rf"I HelloWebView: {etapa}\n")
        densidades = set(re.findall(r"mensagem: tamanho \d+x\d+ a (\S+)", log))
        self.assertEqual(densidades, {str(escala)}, "o devicePixelRatio que a página viu")

    def test_janela_nativa_apis(self) -> None:
        def ver(linha: str, grupo: int) -> None:
            if linha == "encerrar o processo da página":
                pagina = subprocess.run(
                    ["pgrep", "-f", "-g", str(grupo), "type=renderer"],
                    capture_output=True,
                    text=True,
                    check=True,
                ).stdout
                for pid in pagina.split():
                    os.kill(int(pid), signal.SIGKILL)

        with tempfile.TemporaryDirectory() as pasta:
            self.rodar(
                "TestesDasApisDoWebView",
                [
                    "ok loadDataWithBaseURL com base: .*",
                    "ok loadDataWithBaseURL sem base: origem opaca, com 3 milhões de letras",
                    "ok loadUrl com cabeçalhos, postUrl, getUrl, getTitle e getProgress",
                    "ok stopLoading com a resposta no meio, e a carga seguinte",
                    "ok onReceivedHttpError, com o corpo do app na página",
                    "ok onReceivedError sem resposta do app: ERR_INTERNET_DISCONNECTED",
                    "ok onReceivedError de um recurso",
                    "ok goBack, goForward, reload, canGoBack, canGoForward e "
                    "doUpdateVisitedHistory",
                    "ok clearHistory, clearCache e clearFormData",
                    "ok shouldOverrideUrlLoading: recusada, de outro esquema e aceita",
                    "ok onConsoleMessage e onProgressChanged",
                    "ok onCreateWindow só com setSupportMultipleWindows, e a janela não abre",
                    "ok setDownloadListener: o app fica sabendo, e nada é gravado",
                    r"ok User-Agent e getCurrentWebViewPackage: apkruntime\.webview [\d.]+",
                    "ok onPause e onResume: a página sabe que não aparece",
                    "ok getCookie, flush e removeAllCookies; o cookie de terceiro é recusado",
                    "ok setAcceptThirdPartyCookies",
                    "ok WebSettings: javaScriptEnabled, domStorageEnabled, minimumFontSize e os "
                    "que só se guardam",
                    "ok fora da tabela, erro com o nome: .*",
                    "encerrar o processo da página",
                    "ok onRenderProcessGone",
                    "ok destroy",
                ],
                Path(pasta),
                a_cada_linha=ver,
            )

    def test_janela_nativa_limites(self) -> None:
        with tempfile.TemporaryDirectory() as pasta:
            self.rodar(
                "TestesDosLimitesDoWebView",
                [
                    "ok a página de erro que outra já trocou não avisa que terminou",
                    r"ok Cmd\+C e Cmd\+V num terminal copiam e colam, e Ctrl\+C é a tecla",
                    "ok 12 respostas que não acabam não param as outras da mesma página",
                    "ok 40 respostas presas não param as outras páginas",
                    "ok nem as que ignoram o cancelamento",
                    "ok file:///android_asset/ carrega, e nenhum outro arquivo",
                    "ok window.open e target=_blank sem outras janelas navegam no próprio WebView",
                    "ok onCreateWindow aceito com um WebView novo é erro com o nome",
                    "ok setForceDark guardado, e removeJavascriptInterface sem nada a tirar",
                    "ok voltar a um documento dado pronto mostra o documento",
                    "ok no fim de cada carga, o título já é o da página",
                    "ok sem ninguém ver, a página desenha devagar",
                    "ok fora da janela a página continua visível, como no Android",
                ],
                Path(pasta),
            )


if __name__ == "__main__":
    unittest.main()
