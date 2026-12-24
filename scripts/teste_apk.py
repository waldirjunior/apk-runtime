# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes da meta B.4 do Degrau B: o APK lido e apresentado ao framework.

Roda dentro do Runtime os testes de services/src/testeNoRuntime/.../TestesDoLeitorDeApk.kt sobre os
APKs de scripts/compilar-hello-kotlin: o hello-kotlin com pacote, versão, Activity de entrada,
Application e um recurso de string resolvidos pelo framework; o APK sem Activity de entrada; e a
recusa do APK sem assinatura e de um APK corrompido (o hello-kotlin cortado), com o motivo.
"""

from __future__ import annotations

import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_vm_art import TESTE, executar_art, raiz_de_teste, servicos_no_android

RAIZ = Path(__file__).resolve().parent.parent
APKS = RAIZ / "saida" / "apps" / "hello-kotlin"
PRAZO_S = 120
SAIDA_ESPERADA = """\
ok permissões divididas do platform.xml: 26
ok android.permission.IPermissionManager.checkUidPermission não atendido pelo Runtime
pacote apkruntime.hello, versão 1 (1.0)
Activity de entrada apkruntime.hello.MainActivity
Application apkruntime.hello.HelloApplication, rótulo "Hello Kotlin"
recurso string/saudacao = "Olá do APK Runtime"
recurso do sistema android:string/ok resolvido
ok sem-atividade-de-entrada.apk sem Activity de entrada
ok getActivityInfo, getReceiverInfo, getServiceInfo e getProviderInfo: o desligado só com a flag; \
outro, nulo
ok queryProperty: texto, sim ou não, inteiro, fração e recurso da aplicação; outra, vazia
ok android.content.pm.IPackageManager.queryProperty(componente do tipo 1) não atendido pelo Runtime
ok hello-kotlin-sem-assinatura.apk recusado: No APK Signature Scheme v2 signature in package
ok truncado.apk recusado: Failed to parse
"""


class LeituraDoApk(unittest.TestCase):
    def test_apk_no_runtime(self) -> None:
        if not (APKS / "hello-kotlin.apk").is_file():
            self.fail(f"{APKS} sem os APKs: rode scripts/compilar-hello-kotlin")
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        truncado = pasta / "truncado.apk"
        truncado.write_bytes((APKS / "hello-kotlin.apk").read_bytes()[:3000])
        raizes, classpath = servicos_no_android()
        apks = "/data/local/tmp/apks"
        resultado = executar_art(
            [
                *raizes,
                *raiz_de_teste(APKS, apks),
                *raiz_de_teste(pasta),
                "--framework",
                "-Xmx128m",
                "-cp",
                classpath,
                "apkruntime.servicos.TestesDoLeitorDeApk",
                apks,
                f"{TESTE}/{truncado.name}",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        self.assertEqual(resultado.stdout, SAIDA_ESPERADA, resultado.stderr[-3000:])


if __name__ == "__main__":
    unittest.main()
