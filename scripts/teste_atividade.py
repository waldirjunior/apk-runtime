# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta B.6 do Degrau B: a Activity do app pelo caminho real da janela, e os contratos dos
serviços falsos desse caminho (services/src/testeNoRuntime/.../TestesDaJanela.kt).

Roda dentro do Runtime services/src/testeNoRuntime/.../TestesDaAtividade.kt sobre o hello-kotlin.apk
de scripts/compilar-hello-kotlin, duas vezes na mesma Instalação. O gerente de tarefas falso entrega
a Activity de entrada (LaunchActivityItem e ResumeActivityItem) ao processo do app, o ViewRootImpl
adiciona a janela à sessão de janelas e faz o relayout sem superfície, e o primeiro traversal mede e
põe a árvore de Views no display. Confere: os marcadores do app na ordem (Application.onCreate,
Activity.onCreate, onStart, onResume), a árvore com o texto, o botão e o campo, o texto vindo do
recurso do APK, a preferência gravada pelo app (no arquivo da Instalação e vista pelo Java, com o
dono e o modo do Android) e lida de volta na segunda execução, o processo parado no Looper da thread
principal sem gastar CPU e o encerramento pedido pelo teste com código 0.
"""

from __future__ import annotations

import os
import re
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_vm_art import executar_art, instalacao_de_teste, servicos_no_android

RAIZ = Path(__file__).resolve().parent.parent
APK = RAIZ / "saida" / "apps" / "hello-kotlin" / "hello-kotlin.apk"
PRAZO_S = 120
PARADO = "ok parado no Looper da thread principal"
# Janela em que o processo parado é observado, e o tempo de CPU que ele pode gastar nela.
OCIOSO_S = 3.0
CPU_OCIOSA_MAXIMA = 0.02
SAIDA_ESPERADA = """\
ok Activity retomada e ociosa: apkruntime.hello.MainActivity
ok layout: android.widget.LinearLayout com 3 elementos
ok android.widget.TextView @id/texto, texto "Olá do APK Runtime", medida e posta no display
ok android.widget.Button @id/botao, texto "Contar", medida e posta no display
ok android.widget.EditText @id/campo, dica "Seu nome", medida e posta no display
ok o texto vem do recurso string/saudacao do APK
ok preferências em /data/data/apkruntime.hello/shared_prefs/hello.xml: dono 10000:10000, modo 660
ok parado no Looper da thread principal
ok encerrando a pedido do teste: encerrar
"""
CONTRATOS_ESPERADOS = """\
ok getActivityClientController: o controlador das Activities do processo
ok android.app.IActivityTaskManager.getRecentTasks não atendido pelo Runtime
ok reportSizeConfigurations, activityResumed e activityIdle: estado LANCADA, RETOMADA, OCIOSA
ok mudarConfiguracao: recria a Activity só por limite cruzado ou mudança que ela não declara
ok setTaskDescription: cópia guardada por Activity
ok getDisplayId: o display padrão; Activity desconhecida, display inválido
ok android.app.IActivityClientController.activityResumed de Activity desconhecida não \
atendido pelo Runtime
ok finishActivity, activityPaused e activityDestroyed: o fim de cada Activity, e o aviso da última
ok android.app.IActivityClientController.finishActivityAffinity não atendido pelo Runtime
ok openSession, getCurrentAnimatorScale e hasNavigationBar: a sessão do processo, escala \
1, sem barra
ok android.view.IWindowManager.isKeyguardLocked não atendido pelo Runtime
ok addToDisplayAsUser: visível, em modo de toque, com canal de entrada e o display \
inteiro; de novo, duplicada
ok InputChannel.getToken: um por canal, o mesmo na cópia dele
ok nativo de InputChannel não atendido falha pelo nome: nativeGetName
ok relayout: o display inteiro, a configuração da tela e nenhuma superfície
ok relayout de janela não adicionada recusado com o nome
ok finishDrawing e setOnBackInvokedCallbackInfo guardados na janela; o fim do desenho de uma \
que já fechou, ignorado
ok relayoutAsync, updateRequestedVisibleTypes, onRectangleOnScreenRequested e setInTouchMode: \
só o que a janela pediu
ok android.view.IWindowSession.pokeDrawLock não atendido pelo Runtime
ok addToDisplayAsUser sem dona, com dona desconhecida e de sistema: recusadas, as duas primeiras \
com o código do Android
ok janela presa a outra: o lugar pedido, trazido para dentro da tela, e a parte que recebe toque
ok getWindowId: uma identidade por janela, e nenhuma para a desconhecida
ok android.view.IWindowId.isFocused não atendido pelo Runtime
ok remove: a janela sai, com as presas a ela e o lado do sistema do canal
ok getDisplayInfo e getDisplayIds: um display, 1080x1920
ok getPreferredWideGamutColorSpaceId e getOverlaySupport: sRGB e as propriedades padrão do AOSP
ok registerCallbackWithEventMask: um ouvinte por binder, com a última máscara
ok android.hardware.display.IDisplayManager.getStableDisplaySize não atendido pelo Runtime
ok addClient: o cliente guardado com o display
ok getImeTrackerService: nenhum, porque não há teclado na tela
ok showSoftInput e hideSoftInput: recusados, com o teclado na tela sempre escondido
ok com.android.internal.view.IInputMethodManager.getInputMethodList não atendido pelo Runtime
ok registerContentObserver e unregisterContentObserver: o observador guardado e tirado
ok android.content.IContentService.notifyChange não atendido pelo Runtime
ok área de transferência: o que foi copiado, a descrição, o texto, e o aviso a quem ouve
ok área de transferência do sistema: o texto de outro app, lido só ao colar, e o do app \
para os outros
ok android.content.IClipboard.getPrimaryClipSource não atendido pelo Runtime
ok getCurrentModeType, getContrast, getForceInvertState e addCallback: aparelho comum, nada muda
ok getNightMode: o modo noturno da configuração
ok android.app.IUiModeManager.setNightMode não atendido pelo Runtime
ok playSoundEffect: os sons de toque estão desligados
ok android.media.IAudioService.getStreamVolume não atendido pelo Runtime
ok isUserUnlockingOrUnlocked: o usuário 0, sempre desbloqueado; outro, não
ok android.os.IUserManager.getPrimaryUser não atendido pelo Runtime
ok getInputDeviceIds e getInputDevice: só o teclado virtual, alfabético
ok IInputManager.getInputDevice: o dispositivo 1 não existe no Runtime
ok getVelocityTrackerStrategy e registerInputDevicesChangedListener: a estratégia padrão, \
ouvinte guardado
ok setPointerIcon: recusado, o ponteiro é o do sistema hospedeiro
ok android.hardware.input.IInputManager.isInTabletMode não atendido pelo Runtime
ok KeyCharacterMap.load(VIRTUAL_KEYBOARD): tipo FULL do Virtual.kcm, KEYCODE_A dá a, e A \
com SHIFT
ok nativo de KeyCharacterMap não atendido falha pelo nome: nativeGetMatch
ok mapa recusado com o arquivo e a linha: teste.kcm:2: diretiva 'map' não atendida pelo Runtime
ok texto sem editor: as teclas do teclado virtual, ou um evento com os caracteres
ok getContentProvider: o provedor das configurações do sistema; outra autoridade, nulo
ok provedor settings: nenhuma configuração gravada, nenhuma flag
ok provedor settings.PUT_global não atendido pelo Runtime
ok getSdkSandboxPackageName: o Runtime não tem sandbox de SDK
"""
MARCADORES = (
    "Application.onCreate",
    "Activity.onCreate (execução {execucao})",
    "Activity.onStart",
    "Activity.onResume",
)
AVISOS_DO_CACHE = re.compile(r"Failed to (ensure|update)")


def segundos_de_cpu(grupo: int) -> float:
    """Tempo de CPU somado dos processos do grupo (ps do macOS: [[dd-]hh:]mm:ss.cc)."""
    pids = subprocess.run(
        ["pgrep", "-g", str(grupo)], capture_output=True, text=True, check=False
    ).stdout.split()
    if not pids:
        return 0.0
    tempos = subprocess.run(
        ["ps", "-o", "time=", "-p", ",".join(pids)], capture_output=True, text=True, check=True
    ).stdout.split()
    total = 0.0
    for tempo in tempos:
        dias, _, horario = tempo.rpartition("-")
        segundos = 0.0
        for parte in horario.split(":"):
            segundos = segundos * 60 + float(parte)
        total += float(dias or 0) * 86400 + segundos
    return total


def executar_ate_parar(argumentos: list[str], erros: Path) -> tuple[int, str, float]:
    """Roda scripts/executar-art até a Activity parar no Looper, mede o tempo de CPU do grupo de
    processos parado por OCIOSO_S, pede o encerramento e devolve o código de saída, a saída padrão
    e a fração de CPU usada na janela."""
    with (
        erros.open("w", encoding="utf-8") as saida_de_erros,
        subprocess.Popen(
            [str(RAIZ / "scripts" / "executar-art"), *argumentos],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=saida_de_erros,
            start_new_session=True,
        ) as processo,
    ):
        assert processo.stdin is not None and processo.stdout is not None
        linhas: list[str] = []
        prazo = time.monotonic() + PRAZO_S
        pendente = b""
        try:
            while PARADO not in linhas:
                restante = prazo - time.monotonic()
                if restante <= 0:
                    raise TimeoutError(f"prazo de {PRAZO_S} s vencido antes de: {PARADO}")
                prontos, _, _ = select.select([processo.stdout], [], [], restante)
                if not prontos:
                    continue
                bloco = os.read(processo.stdout.fileno(), 65536)
                if not bloco:
                    break
                pendente += bloco
                *completas, pendente = pendente.split(b"\n")
                linhas += [linha.decode("utf-8") for linha in completas]
            fracao = 0.0
            if PARADO in linhas:
                inicio = segundos_de_cpu(processo.pid)
                time.sleep(OCIOSO_S)
                fracao = (segundos_de_cpu(processo.pid) - inicio) / OCIOSO_S
                processo.stdin.write(b"encerrar\n")
                processo.stdin.flush()
            processo.stdin.close()
            resto = processo.stdout.read()
            codigo = processo.wait(timeout=PRAZO_S)
        except (TimeoutError, subprocess.TimeoutExpired):
            os.killpg(processo.pid, signal.SIGKILL)
            processo.wait()
            raise
        texto = "".join(f"{linha}\n" for linha in linhas) + (pendente + resto).decode("utf-8")
        return codigo, texto, fracao


class Atividade(unittest.TestCase):
    def test_activity_pelo_caminho_da_janela(self) -> None:
        if not APK.is_file():
            self.fail(f"{APK} ausente: rode scripts/compilar-hello-kotlin")
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        raizes, classpath = servicos_no_android()
        instalacao = instalacao_de_teste(pasta / "instalacao", APK)
        preferencias = pasta / "instalacao" / "dados" / "shared_prefs" / "hello.xml"
        for execucao in (1, 2):
            with self.subTest(execucao=execucao):
                erros = pasta / f"erros-{execucao}.txt"
                codigo, saida, cpu = executar_ate_parar(
                    [
                        *raizes,
                        *instalacao,
                        "--framework",
                        "-Xmx128m",
                        "-cp",
                        classpath,
                        "apkruntime.servicos.TestesDaAtividade",
                        "/data/app/apkruntime.hello/base.apk",
                    ],
                    erros,
                )
                log = erros.read_text(encoding="utf-8")
                self.assertEqual(codigo, 0, log[-3000:])
                self.assertEqual(saida, SAIDA_ESPERADA, log[-3000:])
                self.assertLessEqual(cpu, CPU_OCIOSA_MAXIMA, f"CPU parado: {cpu:.1%}")
                posicoes = []
                for marcador in MARCADORES:
                    linha = re.search(
                        rf"^\S+ \S+ +\d+ +\d+ I HelloKotlin: "
                        rf"{re.escape(marcador.format(execucao=execucao))}$",
                        log,
                        re.M,
                    )
                    self.assertIsNotNone(linha, marcador)
                    assert linha is not None
                    posicoes.append(linha.start())
                self.assertEqual(posicoes, sorted(posicoes))
                self.assertIsNone(AVISOS_DO_CACHE.search(log))
                conteudo = preferencias.read_text(encoding="utf-8")
                self.assertIn('<string name="saudacao">Olá do APK Runtime</string>', conteudo)
                self.assertIn(f'<int name="execucoes" value="{execucao}" />', conteudo)
                estado = preferencias.stat()
                self.assertEqual(estado.st_mode & 0o777, 0o660)
                self.assertEqual(estado.st_uid, os.getuid())


class ContratosDosServicosDaJanela(unittest.TestCase):
    def test_contratos(self) -> None:
        if not APK.is_file():
            self.fail(f"{APK} ausente: rode scripts/compilar-hello-kotlin")
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        raizes, classpath = servicos_no_android()
        resultado = executar_art(
            [
                *raizes,
                *instalacao_de_teste(pasta / "instalacao", APK),
                "--framework",
                "-Xmx128m",
                "-cp",
                classpath,
                "apkruntime.servicos.TestesDaJanela",
                "/data/app/apkruntime.hello/base.apk",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        self.assertEqual(resultado.stdout, CONTRATOS_ESPERADOS, resultado.stderr[-3000:])


if __name__ == "__main__":
    unittest.main()
