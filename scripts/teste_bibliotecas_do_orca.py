# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste de carga das bibliotecas nativas do Orca Mobile (Degrau 2, D2.1 e D2.5; adianta a D5.3): o
APK oficial, em cada versão dos testes, instalado pelo Instalador, e as 31 bibliotecas arm64 dele
carregadas pelo loader num processo do Runtime, uma por uma, com as dependências antes e com o
JNI_OnLoad de cada uma.

O processo é o dalvikvm do pacote, que tem hardened runtime, com o CheckJNI do ART ligado: uma
chamada errada da ponte JNI ou de uma biblioteca encerra o processo. O APK é o de fontes.json; nada
dele é alterado nem versionado."""

from __future__ import annotations

import re
import subprocess
import sys
import tempfile
import unittest
from graphlib import TopologicalSorter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import guardrails
from orca_mobile import PACOTE, VERSOES, apk
from superficie_do_orca import Elf
from teste_instalador import COMANDO
from teste_vm_art import RAIZ, executar_art, servicos_no_android

QUANTAS = 31
PRAZO_S = 120
# O JNI_OnLoad desta procura classes que carregam a biblioteca nativa do Kolibri, que o app embute
# nela e marca como em carga antes de carregá-la. Fora desse caminho, falha no Android também.
PELO_APP = {"libexpo-modules-v2.so": "io.github.expo.modules.v2.core.ExpoModulesV2#load"}


def em_ordem_de_dependencia(pasta: Path) -> list[str]:
    necessarias = {b.name: Elf(b.read_bytes()).necessarias for b in sorted(pasta.glob("*.so"))}
    grafo = {nome: [n for n in lista if n in necessarias] for nome, lista in necessarias.items()}
    return list(TopologicalSorter(grafo).static_order())


class BibliotecasDoOrca(unittest.TestCase):
    def setUp(self) -> None:
        if not COMANDO.exists():
            self.fail(f"{COMANDO} ausente: rode scripts/testar")
        for versao in VERSOES:
            if apk(versao).exists():
                continue
            falta = f"{apk(versao)} ausente: rode scripts/baixar-binarios --com-opcionais"
            if guardrails.ajuste_do_git(RAIZ, "apkruntime.conta"):
                self.fail(falta)
            self.skipTest(falta)

    def test_todas_carregam_com_o_jni_onload(self) -> None:
        for versao in VERSOES:
            with self.subTest(versao=versao):
                self.carregar_todas(versao)

    def carregar_todas(self, versao: str) -> None:
        with tempfile.TemporaryDirectory() as pasta:
            raiz = Path(pasta) / "Instalacoes"
            subprocess.run(
                [str(COMANDO), "--raiz", str(raiz), "instalar", str(apk(versao))],
                check=True,
                capture_output=True,
                timeout=PRAZO_S,
            )
            instalacao = raiz / PACOTE
            bibliotecas = em_ordem_de_dependencia(instalacao / "lib" / "arm64")
            self.assertEqual(len(bibliotecas), QUANTAS)
            pedidos = [PELO_APP.get(b, b) for b in bibliotecas]
            raizes, classpath = servicos_no_android()
            r = executar_art(
                [
                    *raizes,
                    *("--instalacao", str(instalacao), "--framework", "-Xmx256m", "-Xcheck:jni"),
                    *("-cp", classpath, "apkruntime.servicos.CargaDeBibliotecas"),
                    *(PACOTE, f"{PACOTE}.MainApplication", *pedidos),
                ],
                PRAZO_S,
            )
        resultados = re.findall(r"^(?:ok|FALHA) .+$", r.stdout, re.M)
        self.assertEqual(resultados, [f"ok {p}" for p in pedidos], r.stdout + r.stderr[-6000:])
        self.assertEqual(r.returncode, 0, r.stderr[-6000:])


if __name__ == "__main__":
    unittest.main()
