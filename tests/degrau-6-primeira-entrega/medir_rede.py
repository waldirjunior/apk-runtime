# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medições da rede do Degrau 6 (docs/medicoes/degrau-6.md): quanto custa ler a confiança do macOS a
cada abertura e quanto de CPU o app parado gasta com um WebSocket com TLS aberto.

A abertura é medida do comando até o fim de um programa curto, alternando a confiança do
Mac com a de um teste, que não a lê. Leva cerca de um minuto e meio."""

from __future__ import annotations

import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / "scripts"))

from servidor_de_teste import ServidorDeTeste
from teste_instalador import COMANDO
from teste_instalador import PACOTE as PACOTE_DO_HELLO_KOTLIN
from teste_janela import APK as HELLO_KOTLIN
from teste_rede import APK, PACOTE
from teste_vm_art import servicos_no_android

ABERTURAS = 9
PARADO_S = 60


def main() -> None:
    servicos, classpath = servicos_no_android()
    with tempfile.TemporaryDirectory() as pasta, ServidorDeTeste() as servidor:
        raiz = Path(pasta).resolve() / "Instalacoes"

        def comando(*argumentos: str) -> str:
            r = subprocess.run(
                [str(COMANDO), "--raiz", str(raiz), *argumentos],
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                check=True,
            )
            return r.stdout

        def abrir(pacote: str, *opcoes: str, programa: list[str]) -> str:
            return comando(
                *("executar", pacote, "--sem-janela", *opcoes, *servicos, "--"),
                *("-cp", classpath, *programa),
            )

        comando("instalar", str(APK))
        comando("instalar", str(HELLO_KOTLIN))
        arquivos = raiz / PACOTE / "dados" / "files"
        arquivos.mkdir(parents=True)
        (arquivos / "servidor.properties").write_text(servidor.propriedades(), encoding="utf-8")
        do_teste = ("--certificados", str(servidor.certificados))
        tempos: dict[str, list[float]] = {"do Mac": [], "de teste": []}
        for _ in range(ABERTURAS):
            for nome, opcoes in (("do Mac", ()), ("de teste", do_teste)):
                inicio = time.perf_counter()
                abrir(PACOTE_DO_HELLO_KOTLIN, *opcoes, programa=["apkruntime.servicos.TestesDoUid"])
                tempos[nome].append(1000 * (time.perf_counter() - inicio))
        for nome, valores in tempos.items():
            print(
                f"abertura com a confiança {nome}: mediana {statistics.median(valores):.0f} ms, "
                f"de {min(valores):.0f} a {max(valores):.0f}, em {ABERTURAS}"
            )
        apk = f"/data/app/{PACOTE}/base.apk"
        saida = abrir(
            *(PACOTE, "--rede-de-teste", *do_teste),
            programa=["apkruntime.servicos.RoteiroDoHelloRede", apk, str(PARADO_S)],
        )
        print(next(linha for linha in saida.splitlines() if linha.startswith("medida: ")))


if __name__ == "__main__":
    main()
