# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste de integração do Degrau 1 (integracao.sh): o app do começo ao fim, pelo comando do Runtime.

Em cada volta, numa raiz de Instalações temporária e com a janela nativa de teste do macOS: instala
o hello-kotlin.apk, executa pelo nome do pacote, clica três vezes no botão, digita um texto com
acentos, arrasta a borda da janela, fecha a janela e remove a Instalação. As entradas são feitas
pelo próprio processo do app (services/src/testeNoRuntime/.../RoteiroDoUsuario.kt), sem permissão de
privacidade e sem tomar o foco. Confere o que cada comando diz, o que a janela mostra contra as
imagens de referencias/, ao abrir e depois de tudo, os marcadores do app no log, na ordem, o código
de saída, que nenhum processo do Runtime ficou vivo e que a pasta da Instalação sumiu."""

from __future__ import annotations

import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

from teste_instalador import COMANDO, PACOTE
from teste_janela import APK, RAIZ, REFERENCIAS, app_em_primeiro_plano, pids_do_grupo
from teste_vm_art import servicos_no_android

SAIDA = RAIZ / "saida"
VOLTAS = 3
# Onde o roteiro grava as fotos, para o app e na Instalação: sob o sandbox ele só escreve nos dados
# do app.
FOTOS = f"/data/data/{PACOTE}/cache/fotos"
FOTOS_NA_INSTALACAO = "dados/cache/fotos"
PRAZO_S = 90
IGUAL = r"igual à referência {}-\d+x\d+\.png \(\d+ pixels além de 2 níveis, maior diferença \d+\)"
ROTEIRO = [
    "ok app aberto: a janela " + IGUAL.format("hello-kotlin"),
    r'ok 3 cliques no botão: "Olá do APK Runtime \(3\)"',
    'ok texto digitado no campo: "ação é útil"',
    "ok janela redimensionada para 480 x 700 dp, com o contador e o texto: "
    + IGUAL.format("hello-kotlin-usado"),
]
TEXTO = "ação é útil"
MARCADOR = re.compile(r"I HelloKotlin: (.+)$", re.M)
MARCADORES = [
    "Application.onCreate",
    "Activity.onCreate (execução 1)",
    "Activity.onStart",
    "Activity.onResume",
    "botão: 1",
    "botão: 2",
    "botão: 3",
    *(f"campo: {TEXTO[:n]}" for n in range(1, len(TEXTO) + 1)),
    "Activity.onPause",
    "Activity.onStop",
    "Activity.onDestroy",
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

    def executar(self, raiz: Path, log: Path) -> str:
        servicos, classpath = servicos_no_android()
        with (
            log.open("w", encoding="utf-8") as erros,
            subprocess.Popen(
                [
                    *(str(COMANDO), "--raiz", str(raiz), "executar", PACOTE),
                    *("--janela-de-teste", *servicos),
                    *("--raiz-leitura", f"/data/local/tmp/referencias={REFERENCIAS}"),
                    *("--", "-cp", classpath, "apkruntime.servicos.RoteiroDoUsuario"),
                    f"/data/app/{PACOTE}/base.apk",
                    "/data/local/tmp/referencias",
                    FOTOS,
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
            fotos = raiz / PACOTE / FOTOS_NA_INSTALACAO
            if fotos.is_dir():
                shutil.copytree(fotos, SAIDA / "integracao-degrau-1", dirs_exist_ok=True)
            self.assertEqual(codigo, 0, log.read_text(encoding="utf-8")[-4000:])
            self.assertEqual(pids_do_grupo(processo.pid), set(), "processo vivo depois do fim")
        return "".join(linhas)

    def test_do_instalar_ao_remover(self) -> None:
        for caminho in (COMANDO, APK):
            if not caminho.exists():
                self.fail(f"{caminho} ausente: rode scripts/testar")
        for volta in range(1, VOLTAS + 1):
            with self.subTest(volta=volta), tempfile.TemporaryDirectory() as pasta:
                raiz = Path(pasta) / "Instalacoes"
                instalacao = raiz / PACOTE
                self.assertEqual(
                    self.comando(raiz, "instalar", str(APK)),
                    f"{PACOTE} instalado: “Hello Kotlin”, versão 1.0, em {instalacao}\n",
                )
                log = Path(pasta) / "log.txt"
                self.assertRegex(self.executar(raiz, log), "^" + "\n".join(ROTEIRO) + "\n$")
                marcadores = MARCADOR.findall(log.read_text(encoding="utf-8"))
                do_layout = [m for m in marcadores if m.startswith("layout: ")]
                self.assertEqual([m for m in marcadores if m not in do_layout], MARCADORES)
                self.assertRegex(do_layout[-1], r"^layout: (480|960)x\d+ px a (160|320) dpi$")
                preferencias = instalacao / "dados" / "shared_prefs" / "hello.xml"
                self.assertIn('name="parou" value="true"', preferencias.read_text("utf-8"))
                self.assertEqual(
                    self.comando(raiz, "remover", PACOTE),
                    f"{PACOTE} removido: {instalacao} apagada\n",
                )
                self.assertEqual(list(raiz.iterdir()), [])
                print(f"ok volta {volta} de {VOLTAS}: do instalar ao remover", flush=True)


if __name__ == "__main__":
    unittest.main()
