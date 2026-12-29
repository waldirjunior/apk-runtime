# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste de integração do Degrau 3 (integracao.sh): o rn-template do começo ao fim, pelo comando do
Runtime.

Numa raiz de Instalações temporária, com o hospedeiro sem janela e com a janela nativa de teste do
macOS: instala o rn-template.apk, executa pelo nome do pacote, clica, digita com acentos, copia e
cola, rola a lista até o fim, liga e desliga a animação, fecha e remove. As entradas são feitas pelo
próprio processo do app (services/src/testeNoRuntime/.../RoteiroDoRnTemplate.kt), sem permissão de
privacidade, sem tomar o foco e com uma área de transferência que não é a do usuário. Confere o que
a janela mostra contra as imagens de referencias/, os marcadores do app e do JavaScript no log, na
ordem, o código de saída e que nenhum processo do Runtime ficou vivo."""

from __future__ import annotations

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

APK = RAIZ / "saida" / "apps" / "rn-template" / "rn-template.apk"
REFERENCIAS = Path(__file__).resolve().parent / "referencias"
FOTOS = RAIZ / "saida" / "integracao-degrau-3"
PACOTE = "apkruntime.rntemplate"
PRAZO_S = 120
IGUAL = r"igual à referência {}-\d+x\d+\.png \(\d+ pixels além de 2 níveis, maior diferença \d+\)"
ROTEIRO = [
    r"ok primeiro quadro com o React Native, o \d+º da janela: " + IGUAL.format("rn-template"),
    "ok primeira tela: " + IGUAL.format("rn-template"),
    'ok 3 cliques: "Cliques: 3"',
    "ok digitação: acentos, apagar, selecionar e trocar a seleção",
    "ok área de transferência: Cmd[+]A, Cmd[+]C, Cmd[+]X, Cmd[+]V, e o texto de outro app pelo "
    "botão",
    "ok rolagem: até o último item pelo trackpad e de volta ao primeiro pela roda",
    "ok depois de usada: " + IGUAL.format("rn-template-usado"),
    "ok animação: quadros com ela ligada e nenhum em 3000 ms com ela desligada",
    "ok janela coberta: batida lenta, sem pausar o app, e o ritmo da tela de volta ao descobrir",
]
BIBLIOTECAS = [
    "libappmodules.so",
    "libc++_shared.so",
    "libfbjni.so",
    "libhermestooling.so",
    "libhermesvm.so",
    "libimagepipeline.so",
    "libjsi.so",
    "libnative-filters.so",
    "libnative-imagetranscoder.so",
    "libreact_codegen_safeareacontext.so",
    "libreactnative.so",
]
TEXTO = "ação é útil"
MARCADOR = re.compile(r"(?:I RnTemplate|I ReactNativeJS): (.+)$", re.M)
# O que o React Native escreve no log dele sem ser marcador do app; a seleção, que muda também com
# cada letra digitada; e o que é conferido à parte.
PRIMEIRO_QUADRO = "primeiro quadro"
ESTADO = "estado do app: "
SEM_ORDEM = ('Running "RnTemplate"', PRIMEIRO_QUADRO, "seleção: ", "temporizador ", ESTADO)
MARCADORES = [
    "MainApplication.onCreate: fim",
    "bundle: executado pelo Hermes",
    "lista: item 1 visível",
    *(f"contador: {vez}" for vez in range(1, 4)),
    *(f"campo: {TEXTO[:n]}" for n in range(1, len(TEXTO) + 1)),
    f"campo: {TEXTO[:-1]}",
    "campo: ação é úI",
    "campo: ação é úIL",
    "campo: ",
    "campo: ação é úIL",
    "colado: de outro app: ç 🎉",
    "lista: item 200 visível",
    "lista: item 1 visível",
    "animação: ligada",
    "animação: desligada",
    "animação: ligada",
    "contador: 4",
    "animação: desligada",
]
TEMPORIZADOR = re.compile(r"I ReactNativeJS: temporizador (\d): (\d+) ms$", re.M)
TEMPORIZADOR_MS = 1000
# O que um temporizador do app pode atrasar além do segundo pedido. Ele dispara na primeira batida
# dos quadros depois do prazo: 17 ms com a janela à vista e 250 ms com ela coberta, o último; o
# resto é a folga da máquina carregada.
ATRASO_MS = {1: 300, 2: 300, 3: 300, 4: 550}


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
                    *(modo, *servicos),
                    *("--raiz-leitura", f"/data/local/tmp/referencias={REFERENCIAS}"),
                    *("--", "-cp", classpath, "apkruntime.servicos.RoteiroDoRnTemplate"),
                    f"/data/app/{PACOTE}/base.apk",
                    "/data/local/tmp/referencias",
                    f"/data/data/{PACOTE}/cache/fotos",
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
            # Sob o sandbox o app só escreve nos dados dele.
            fotos = raiz / PACOTE / "dados/cache/fotos"
            if fotos.is_dir():
                shutil.copytree(fotos, FOTOS, dirs_exist_ok=True)
            contexto = "".join(linhas) + log.read_text(encoding="utf-8")[-6000:]
            self.assertEqual(codigo, 0, contexto)
            self.assertEqual(pids_do_grupo(processo.pid), set(), "processo vivo depois do fim")
        return "".join(linhas)

    def test_do_instalar_ao_remover(self) -> None:
        for caminho in (COMANDO, APK):
            if not caminho.exists():
                self.fail(f"{caminho} ausente: rode scripts/testar")
        for modo in ("--sem-janela", "--janela-de-teste"):
            with self.subTest(modo=modo), tempfile.TemporaryDirectory() as pasta:
                raiz = Path(pasta) / "Instalacoes"
                instalacao = raiz / PACOTE
                self.assertEqual(
                    self.comando(raiz, "instalar", str(APK)),
                    f"{PACOTE} instalado: “RN Template”, versão 1.0, em {instalacao}\n",
                )
                bibliotecas = sorted(p.name for p in (instalacao / "lib" / "arm64").iterdir())
                self.assertEqual(bibliotecas, BIBLIOTECAS)
                caminho_do_log = Path(pasta) / "log.txt"
                saida = self.executar(raiz, modo, caminho_do_log)
                log = caminho_do_log.read_text(encoding="utf-8")
                self.assertRegex(saida, "^" + "\n".join(ROTEIRO) + "\n$", log[-6000:])
                todos = MARCADOR.findall(log)
                marcadores = [m for m in todos if not m.startswith(SEM_ORDEM)]
                self.assertEqual(marcadores, MARCADORES)
                # Nem a janela coberta nem outra etapa tira o app do primeiro plano: só fechar.
                estados = [m.removeprefix(ESTADO) for m in todos if m.startswith(ESTADO)]
                self.assertEqual(
                    (estados, todos[-1]), (["active", "background"], f"{ESTADO}background")
                )
                self.assertEqual(todos[: todos.index("contador: 1")].count(PRIMEIRO_QUADRO), 1)
                temporizadores = {int(n): int(ms) for n, ms in TEMPORIZADOR.findall(log)}
                self.assertEqual(sorted(temporizadores), sorted(ATRASO_MS))
                for vez, atraso in ATRASO_MS.items():
                    disparo = temporizadores[vez] - TEMPORIZADOR_MS
                    self.assertTrue(-1 <= disparo <= atraso, f"{vez}: {temporizadores[vez]} ms")
                print(f"{modo}: temporizador coberto: {temporizadores[4]} ms", flush=True)
                for medida in re.findall(r"^medida: .+", log, re.M):
                    print(f"{modo}: {medida}", flush=True)
                self.assertEqual(
                    self.comando(raiz, "remover", PACOTE),
                    f"{PACOTE} removido: {instalacao} apagada\n",
                )
                self.assertEqual(list(raiz.iterdir()), [])
                print(f"ok {modo}: do instalar ao remover", flush=True)


if __name__ == "__main__":
    unittest.main()
