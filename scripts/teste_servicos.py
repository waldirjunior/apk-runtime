# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes da meta B.3 do Degrau B: o registro de serviços no processo, sem binder entre processos.

Roda dentro do Runtime (scripts/executar-art --framework) os testes de contrato de
services/src/testeNoRuntime, compilados por scripts/compilar-servicos: serviço registrado obtido
pelo nome, pelo ServiceManager do framework, com a interface correta; serviço ausente e método não
atendido falham com o nome.

Também confere a regra de 2026-12-19 sobre o services.jar embutido no framework: as classes do
Runtime em services/ só citam classes com.android.server.* de uma lista explícita, hoje vazia.
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import framework as fw
from teste_vm_art import executar_art, servicos_no_android

RAIZ = Path(__file__).resolve().parent.parent
DEX = RAIZ / "saida" / "services" / "dex"
CLASSES = RAIZ / "saida" / "services" / "build" / "runtime"
# Classes do services.jar que o código do Runtime pode citar: só as que o próprio framework obriga a
# usar. Hoje nenhuma.
SERVICES_JAR_PERMITIDAS: frozenset[str] = frozenset()
PRAZO_S = 120
SAIDA_ESPERADA = """\
ok o ServiceManager do framework obtém o serviço registrado, com a interface dele
ok o gerente acha o registro como objeto local, sem proxy
ok serviço ausente falha com o nome pedido no framework
ok serviço ausente falha com o nome pedido no registro
ok um nome só tem um serviço
ok addService pelo framework registra, e a lista tem os nomes
ok o Runtime não tem serviço de HAL declarado
ok método não atendido falha com o nome do serviço e do método
ok instalar duas vezes falha
registro de serviços: 9 casos
"""


class SemImplementacaoDoSystemServer(unittest.TestCase):
    def test_so_classes_permitidas_de_com_android_server(self) -> None:
        jars = sorted(CLASSES.glob("services*.jar"))
        if not jars:
            self.fail(f"{CLASSES} sem os jars dos serviços: rode scripts/compilar-servicos")
        citadas = set()
        for jar in jars:
            for classe in fw.ler_classes_do_jar(jar).values():
                for nome in classe.classes_referenciadas | classe.tipos_dos_descritores:
                    if nome.startswith("com/android/server/"):
                        citadas.add(f"{nome} (em {classe.nome})")
        fora_da_lista = {c for c in citadas if c.split(" ")[0] not in SERVICES_JAR_PERMITIDAS}
        self.assertEqual(sorted(fora_da_lista), [])


class RegistroDeServicos(unittest.TestCase):
    def test_contrato_no_runtime(self) -> None:
        if not (DEX / "servicos-testes.jar").is_file():
            self.fail(f"{DEX} sem os serviços: rode scripts/compilar-servicos")
        raizes, classpath = servicos_no_android()
        resultado = executar_art(
            [
                *raizes,
                "--framework",
                "-Xmx64m",
                "-cp",
                classpath,
                "apkruntime.servicos.TestesDoRegistro",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        self.assertEqual(resultado.stdout, SAIDA_ESPERADA, resultado.stderr[-3000:])
        self.assertIn("serviço pedido e não registrado: ausente", resultado.stderr)
        self.assertIn(
            "android.os.IServiceManager.registerForNotifications não atendido pelo Runtime",
            resultado.stderr,
        )


if __name__ == "__main__":
    unittest.main()
