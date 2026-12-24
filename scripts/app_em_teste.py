# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Roda dentro do Runtime um programa de teste que abre um APK (o hello-kotlin.apk, sem outro)
numa Instalação nova, com o processo-do-app (services/src/testeNoRuntime/.../AppEmTeste.kt), e
confere a saída dele, o log e que nenhum processo do teste vem para o primeiro plano."""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from collections.abc import Sequence
from pathlib import Path
from typing import Callable

from teste_janela import APK, RAIZ, app_em_primeiro_plano, pids_do_grupo
from teste_vm_art import instalacao_de_teste, servicos_no_android

PRAZO_S = 120
SEM_JANELA = "--sem-janela"
JANELA_NATIVA = "--janela-de-teste"


def rodar(
    teste: unittest.TestCase,
    modo: str,
    programa: str,
    argumentos: list[str],
    esperado: list[str],
    *,
    a_cada_linha: Callable[[str, int], None] = lambda _linha, _grupo: None,
    apk: Path = APK,
    pacote: str = "apkruntime.hello",
    raizes_a_mais: Sequence[str] = (),
) -> str:
    """Roda o programa e confere que ele sai com 0 e que cada linha da saída casa com a expressão da
    mesma posição de `esperado`. Chama `a_cada_linha` com a linha, quando ela chega, e o grupo de
    processos do programa. As `raizes_a_mais` são opções de scripts/executar-art. Mostra as linhas
    que começam com "medida: " e devolve o log."""
    if not apk.is_file():
        teste.fail(f"{apk} ausente: rode scripts/compilar-{apk.stem}")
    raizes, classpath = servicos_no_android()
    linhas = []
    with tempfile.TemporaryDirectory() as pasta:
        comando = [
            str(RAIZ / "scripts" / "executar-art"),
            *raizes,
            *raizes_a_mais,
            *instalacao_de_teste(Path(pasta) / "instalacao", apk, pacote),
            "--framework",
            modo,
            "-Xmx128m",
            "-cp",
            classpath,
            f"apkruntime.servicos.{programa}",
            f"/data/app/{pacote}/base.apk",
            *argumentos,
        ]
        erros = Path(pasta) / "erros.txt"
        with (
            erros.open("w", encoding="utf-8") as saida_de_erros,
            subprocess.Popen(
                comando,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=saida_de_erros,
                text=True,
                encoding="utf-8",
                start_new_session=True,
            ) as processo,
        ):
            assert processo.stdout
            for linha in processo.stdout:
                linhas.append(linha.rstrip("\n"))
                a_cada_linha(linhas[-1], processo.pid)
                teste.assertNotIn(app_em_primeiro_plano(), pids_do_grupo(processo.pid))
            codigo = processo.wait(timeout=PRAZO_S)
        log = erros.read_text(encoding="utf-8")
    contexto = "\n".join(linhas) + "\n" + log[-9000:]
    teste.assertEqual(codigo, 0, contexto)
    teste.assertEqual(len(linhas), len(esperado), contexto)
    for linha, padrao in zip(linhas, esperado):
        teste.assertRegex(linha, f"^{padrao}$", contexto)
    for linha in linhas:
        if linha.startswith("medida: "):
            print(linha, file=sys.stderr)
    return log
