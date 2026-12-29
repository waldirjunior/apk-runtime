# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste de integração do Degrau 4 (integracao.sh): o app com WebView do começo ao fim, pelo
comando do Runtime.

Em cada volta, numa raiz de Instalações temporária e com a janela nativa de teste do macOS: instala
o hello-webview.apk, executa pelo nome do pacote, digita na página, deixa parado, fecha a janela e
remove a Instalação (services/src/testeNoRuntime/.../RoteiroDoWebView.kt). Confere os marcadores do
app no log, na ordem; os dois auxiliares do CEF; que nenhum processo do Runtime nem do CEF fica
vivo; que o que o CEF gravou está na Instalação; e que a pasta dela some. A janela contra a
referência, a entrada e as APIs são de scripts/teste_webview.py, na mesma verificação."""

from __future__ import annotations

import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

from processos_do_webview import executar
from teste_cef import fora_da_instalacao, item_do_keychain
from teste_instalador import COMANDO
from teste_vm_art import servicos_no_android
from teste_webview import APK, ORIGEM

PACOTE = "apkruntime.hellowebview"
VOLTAS = 3
REPOUSO_S = 3
PRAZO_S = 90
MARCADOR = re.compile(r"I HelloWebView: (.+)$", re.M)
DA_PAGINA = rf"\({re.escape(ORIGEM)}, quadro principal: true\)"
# As requisições dos recursos chegam em qualquer ordem.
EM_ORDEM = [
    r"Activity\.onCreate",
    r"Activity\.onResume",
    rf"requisição: GET {ORIGEM}/, documento: true, servida: true",
    f"página começou: {ORIGEM}/",
    rf"mensagem: tamanho \d+x\d+ a \S+ {DA_PAGINA}",
    f"mensagem: pronta antes da página {DA_PAGINA}",
    f"mensagem: foco página {DA_PAGINA}",
    f"mensagem: linha ação é útil {DA_PAGINA}",
    r"Activity\.onPause",
    r"Activity\.onDestroy",
]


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

    def test_do_instalar_ao_remover(self) -> None:
        for caminho in (COMANDO, APK):
            if not caminho.exists():
                self.fail(f"{caminho} ausente: rode scripts/testar")
        servicos, classpath = servicos_no_android()
        keychain, fora = item_do_keychain(), fora_da_instalacao()
        for volta in range(1, VOLTAS + 1):
            with self.subTest(volta=volta), tempfile.TemporaryDirectory() as pasta:
                raiz, log = Path(pasta) / "Instalacoes", Path(pasta) / "log.txt"
                instalacao = raiz / PACOTE
                self.assertEqual(
                    self.comando(raiz, "instalar", str(APK)),
                    f"{PACOTE} instalado: “Hello WebView”, versão 1.0, em {instalacao}\n",
                )
                comando = [
                    *(str(COMANDO), "--raiz", str(raiz), "executar", PACOTE),
                    *("--janela-de-teste", *servicos, "--"),
                    *("-cp", classpath, "apkruntime.servicos.RoteiroDoWebView"),
                    *(f"/data/app/{PACOTE}/base.apk", f"/data/data/{PACOTE}/fechar"),
                ]
                feita = executar(comando, REPOUSO_S, log, instalacao / "dados" / "fechar")
                self.assertEqual(
                    sorted(feita.processos),
                    ["auxiliar StorageService", "auxiliar renderer", "processo do app"],
                )
                marcadores = iter(MARCADOR.findall(log.read_text(encoding="utf-8")))
                for esperado in EM_ORDEM:
                    self.assertTrue(
                        any(re.fullmatch(esperado, m) for m in marcadores),
                        f"sem o marcador, na ordem: {esperado}",
                    )
                self.assertTrue((instalacao / "dados" / "app_webview" / "Default").is_dir())
                self.assertEqual(
                    self.comando(raiz, "remover", PACOTE),
                    f"{PACOTE} removido: {instalacao} apagada\n",
                )
                self.assertEqual(list(raiz.iterdir()), [])
                self.assertEqual(item_do_keychain(), keychain)
                self.assertEqual(fora_da_instalacao(), fora)
                print(f"ok volta {volta} de {VOLTAS}: do instalar ao remover", flush=True)


if __name__ == "__main__":
    unittest.main()
