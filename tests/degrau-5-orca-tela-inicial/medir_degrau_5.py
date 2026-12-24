# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medições do Degrau 5 (medir-degrau-5.sh): os cinco campos de docs/qualidade.md com o Orca Mobile
oficial, sem pareamento, na janela nativa de teste, pelo mesmo caminho das do Degrau 3
(tests/degrau-3-react-native/medir_degrau_3.py).

  medir_degrau_5.py abertura EXECUCOES [--copia-nova]
  medir_degrau_5.py uso
  medir_degrau_5.py tudo

O app não tem marcador da tela completa. Quem o escreve é o programa MedicaoDoOrcaMobile.kt, dentro
do processo: o primeiro quadro entregue à janela igual, pixel a pixel, à imagem de referência da
tela inicial. A fluidez é a de rolar Settings e a das páginas que entram e saem, cada uma do
primeiro ao último quadro dela."""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "degrau-3-react-native"))

import medir_degrau_3 as medicao
from memoria_e_repouso import observar_repouso
from teste_janela import RAIZ
from teste_vm_art import servicos_no_android

PASTA = Path(__file__).resolve().parent
PACOTE = "dev.orca.app"
REFERENCIAS = "/data/local/tmp/referencias"
SERVICOS, CLASSPATH = servicos_no_android()
PROGRAMA = (
    *SERVICOS,
    *("--raiz-leitura", f"{REFERENCIAS}={PASTA / 'referencias'}"),
    *("--", "-cp", CLASSPATH, "apkruntime.servicos.MedicaoDoOrcaMobile"),
    f"/data/app/{PACOTE}/base.apk",
)
ORCA_MOBILE = medicao.App(
    RAIZ / "fontes" / "aplicativos" / "orca-mobile-android-v0.0.78.apk",
    PACOTE,
    [
        ("lançador e opções da VM", "setting boot class path"),
        ("VM criada", "Application private directory"),
        ("serviços falsos e leitura do APK", "Preloading /system/fonts"),
        ("provedores: Firebase", "FirebaseApp initialization successful"),
        ("Application até o SoLoader", "Initializing SoLoader"),
        ("bibliotecas do React Native e Activity", "startSurface(surfaceId = 0): Schedule"),
        ("módulos do Expo e Hermes", "evaluateJavaScript()"),
        ("bundle", 'Running "main"'),
        ("telas, layout e desenho: tela inicial completa", "OrcaMobile: tela inicial completa"),
    ],
    "a tela inicial completa",
    (*PROGRAMA, "abertura", REFERENCIAS),
)


def fluidez_das_transicoes(transicoes: list[list[float]]) -> tuple[float, float, int]:
    """Quadros por segundo, maior intervalo em ms e quadros perdidos com as páginas em movimento."""
    intervalos = [b - a for quadros in transicoes for a, b in zip(quadros, quadros[1:])]
    perdidos = sum(1 for i in intervalos if i > 1.5 * medicao.PERIODO_MS)
    return len(intervalos) * 1000 / sum(intervalos), max(intervalos), perdidos


def medir_em_uso(raiz: Path, log: Path) -> dict[str, float]:
    """A fluidez e a CPU com a janela coberta."""
    processo = medicao.lancar(ORCA_MOBILE, raiz, log, *PROGRAMA, "uso")
    registro: dict[str, float] = {}
    transicoes: list[list[float]] = []
    custos: dict[str, list[tuple[float, float]]] = {"rolagem": [], "transicao": []}
    assert processo.stdout
    for linha in processo.stdout:
        nome, _, valores = linha.strip().partition(": ")
        if nome == "rolagem":
            duracao, *instantes = map(float, valores.split())
            fps, maior, perdidos = medicao.fluidez(instantes, duracao)
            registro["fps_rolagem"] = fps
            print(descrever("rolagem de Settings", fps, maior, perdidos), flush=True)
        elif nome == "transicao":
            transicoes.append([float(instante) for instante in valores.split()[1:]])
        elif nome.startswith("custo_"):
            partes = [par.split("/") for par in valores.split()]
            custos[nome.removeprefix("custo_")] += [(float(ui), float(rt)) for ui, rt in partes]
        elif nome == "coberta":
            vm = medicao.processo_do_app(processo.pid)
            _, total_ms = observar_repouso(vm, medicao.PARADO_S)
            registro["cpu_coberta"] = total_ms / medicao.PARADO_S / 10
    if processo.wait(timeout=medicao.PRAZO_S) != 0:
        raise SystemExit(f"FALHA: o programa saiu com erro:\n{log.read_text()[-3000:]}")
    fps, maior, perdidos = fluidez_das_transicoes(transicoes)
    registro["fps_animacao"] = fps
    print(descrever(f"{len(transicoes)} trocas de página", fps, maior, perdidos))
    for etapa, partes in custos.items():
        print(f"    {etapa}, {medicao.custo(partes)}")
    return registro


def descrever(etapa: str, fps: float, maior: float, perdidos: int) -> str:
    return (
        f"  {etapa}: {fps:.1f} quadros por segundo, maior intervalo de {maior:.0f} ms, "
        f"{perdidos} de mais de um período e meio"
    )


if __name__ == "__main__":
    medicao.principal(ORCA_MOBILE, medir_em_uso, __doc__ or "")
