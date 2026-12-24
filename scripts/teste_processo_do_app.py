# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta B.5 do Degrau B: Application.onCreate do app executa.

Roda dentro do Runtime os testes de services/src/testeNoRuntime/.../TestesDoProcessoDoApp.kt sobre
o hello-kotlin.apk de scripts/compilar-hello-kotlin: os contratos do gerente de atividades e do
gerente de pacotes falsos, e o processo do app pelo ActivityThread do framework, do
attachApplication ao fim do handleBindApplication, com o Application do APK criado e o
Application.onCreate dele rodado. O marcador do app (HelloKotlin: Application.onCreate) tem de
estar no log.
"""

from __future__ import annotations

import re
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_vm_art import executar_art, instalacao_de_teste, servicos_no_android

RAIZ = Path(__file__).resolve().parent.parent
APK = RAIZ / "saida" / "apps" / "hello-kotlin" / "hello-kotlin.apk"
PRAZO_S = 120
SAIDA_ESPERADA = """\
ok android.app.IActivityManager.getRunningAppProcesses não atendido pelo Runtime
ok tipos de arquivo por MimeTypeMap e por URLConnection: svg, woff2, wasm, apk
ok checkPermission negada ao app: android.permission.STATUS_BAR_SERVICE, que o manifesto não pede
ok android.app.IActivityManager.checkPermissionForDevice(android.permission.STATUS_BAR_SERVICE, \
uid 1000) não atendido pelo Runtime
ok getPackagesForUid: apkruntime.hello só no uid 10000
ok getApplicationInfo: cópia da aplicação do app no usuário 0; outro pacote ou usuário, nulo
ok getPackageInfo: apkruntime.hello 1.0 (1), uid 10000
ok notifyDexLoad aceito sem compilação
ok hasSystemFeature: nenhum recurso declarado em /system/etc/permissions
ok hasSystemFeature: versão declarada, e unavailable-feature tira o recurso
ok android.content.pm.IPackageManager.getInstalledPackages não atendido pelo Runtime
ok bindApplication entregue: processo apkruntime.hello, \
Application apkruntime.hello.HelloApplication, uid 10000, dados em /data/user/0/apkruntime.hello
ok Application.onCreate do app: apkruntime.hello.HelloApplication, pacote apkruntime.hello
ok finishAttachApplication: o processo terminou o bind
ok segundo attachApplication recusado: o processo do app já se anunciou
"""
MARCADOR_DO_APP = re.compile(r"^\S+ \S+ +\d+ +\d+ I HelloKotlin: Application\.onCreate$", re.M)


class ProcessoDoApp(unittest.TestCase):
    def test_application_oncreate(self) -> None:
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
                "apkruntime.servicos.TestesDoProcessoDoApp",
                "/data/app/apkruntime.hello/base.apk",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        self.assertEqual(resultado.stdout, SAIDA_ESPERADA, resultado.stderr[-3000:])
        self.assertRegex(resultado.stderr, MARCADOR_DO_APP)


if __name__ == "__main__":
    unittest.main()
