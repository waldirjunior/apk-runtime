# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Quanto tempo o Mac passou suspenso (a tampa fechada, por exemplo) durante uma execução.

  suspensao.py agora                     os segundos de suspensão desde que o Mac ligou
  suspensao.py relato INICIO [ARQUIVO]   diz quanto ele dormiu desde INICIO, um valor de `agora`, e
                                         os testes que ARQUIVO anota; nada, se ele não dormiu

A medida é a diferença entre o relógio que conta a suspensão e o que não conta. Quem roda testes
anota no arquivo de APK_RUNTIME_ATRAVESSARAM o que estava rodando quando o Mac dormiu."""

from __future__ import annotations

import os
import sys
import time
from pathlib import Path

LIMITE_S = 1.0


def segundos_suspensos() -> float:
    return time.clock_gettime(time.CLOCK_MONOTONIC_RAW) - time.clock_gettime(time.CLOCK_UPTIME_RAW)


def atravessou(desde: float) -> bool:
    return segundos_suspensos() - desde >= LIMITE_S


def anotar(teste: str) -> None:
    if arquivo := os.environ.get("APK_RUNTIME_ATRAVESSARAM"):
        with open(arquivo, "a", encoding="utf-8") as anotados:
            anotados.write(f"{teste}\n")


def relato(inicio: float, arquivo: Path | None) -> str:
    if not atravessou(inicio):
        return ""
    minutos, segundos = divmod(round(segundos_suspensos() - inicio), 60)
    texto = f"O Mac dormiu durante a execução, por {minutos} min {segundos} s ao todo.\n"
    if arquivo is None:
        return texto
    testes = arquivo.read_text(encoding="utf-8").splitlines() if arquivo.exists() else []
    if not testes:
        return texto + "Nenhum teste estava rodando.\n"
    return texto + "Estavam rodando:\n" + "".join(f"  {teste}\n" for teste in testes)


def main(argumentos: list[str]) -> None:
    if argumentos == ["agora"]:
        print(segundos_suspensos())
        return
    _, inicio, *arquivo = argumentos
    sys.stdout.write(relato(float(inicio), Path(arquivo[0]) if arquivo else None))


if __name__ == "__main__":
    main(sys.argv[1:])
