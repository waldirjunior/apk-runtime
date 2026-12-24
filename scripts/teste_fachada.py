# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes da meta B.7 do Degrau B: a fachada de sistema de arquivos e o uid do app (ADR 0012).

Roda dentro do Runtime, com uma Instalação nova do hello-kotlin numa pasta temporária, os programas
de services/src/testeNoRuntime:

- TestesDaFachada: o app grava e lê pelos caminhos do Android (/data/data/<pacote>,
  /data/user/0/<pacote>, /system), o APK da Instalação é só leitura e carrega por PathClassLoader
  em /data/app/<pacote>/base.apk, e as tentativas de sair das raízes falham com EACCES. O teste
  confere, no hospedeiro, o arquivo gravado dentro da Instalação e que nada foi criado fora dela, e
  que nenhuma linha `visto` (propriedades do sistema, ambiente, carregadores de classe, mensagens de
  erro de abertura e de System.load, caminho canônico) tem caminho do hospedeiro.
- TestesDoUid: tudo que o Java vê de uid e gid é o da Instalação.

Os testes unitários de travessia e de configuração são os do crate host
(crates/host/src/fachada/testes.rs).
"""

from __future__ import annotations

import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_vm_art import executar_art, instalacao_de_teste, servicos_no_android

RAIZ = Path(__file__).resolve().parent.parent
APK = RAIZ / "saida" / "apps" / "hello-kotlin" / "hello-kotlin.apk"
PACOTE = "apkruntime.hello"
UID = 10042
CONTEUDO = '<map><int name="contador" value="3" /></map>\n'
PRAZO_S = 120
BOOT_CLASSPATH = ":".join(
    [
        *(
            f"/apex/com.android.art/javalib/{jar}.jar"
            for jar in ("core-oj", "core-libart", "okhttp", "bouncycastle", "apache-xml")
        ),
        "/apex/com.android.i18n/javalib/core-icu4j.jar",
        "/apex/com.android.conscrypt/javalib/conscrypt.jar",
        "/system/framework/framework.jar",
    ]
)
SAIDA_ESPERADA = f"""\
ok gravado em /data/data/{PACOTE}/shared_prefs/hello.xml
ok lido de volta
ok listado: [hello.xml]
ok Os.stat: {len(CONTEUDO)} bytes
ok /data/user/0/{PACOTE} é a mesma pasta
ok /data/user_de/0/{PACOTE} existe
ok o APK da Instalação está em /data/app/{PACOTE}/base.apk
ok recusado com EROFS: escrita no APK
ok /system/build.prop lido: ro.build.version.sdk=36
ok recusado com EROFS: escrita em /system
ok recusado com EACCES: caminho do hospedeiro
ok recusado com EACCES: a própria Instalação pelo caminho do hospedeiro
ok recusado com EACCES: subida com ..
ok recusado com EACCES: dados de outro pacote
ok recusado com EACCES: link simbólico para fora
ok recusado com EACCES: criar link para fora
ok recusado com EACCES: Os.stat fora
ok as pastas acima das raízes existem e não se leem: [/, /data, /data/user/0, /data/app]
ok o volume de /data é o dos dados do app
ok /Data/data com outra caixa não existe para o app
ok a raiz e o hospedeiro não são listados nem vistos
ok PathClassLoader carregou {PACOTE}.HelloApplication (android.app.Application)
"""
# O que o Java vê nos pontos que a tarefa da B.7 lista.
VISTOS_ESPERADOS = {
    "propriedade java.boot.class.path": BOOT_CLASSPATH,
    "propriedade java.library.path": "/system/lib64",
    "propriedade user.dir": "/",
    "carregador do APK": (
        f'dalvik.system.PathClassLoader[DexPathList[[zip file "/data/app/{PACOTE}/base.apk"],'
        "nativeLibraryDirectories=[/system/lib64]]]"
    ),
    "abertura que falha": (
        f"/data/data/{PACOTE}/nao-existe: open failed: ENOENT (No such file or directory)"
    ),
    "canônico": f"/data/user/0/{PACOTE}/shared_prefs/hello.xml",
    "System.load que falha": 'dlopen failed: library "/data/local/tmp/nao-existe.dylib" not found',
    "System.loadLibrary que falha": (
        'dlopen failed: library "/system/lib64/libnao_existe.so" not found'
    ),
    "System.loadLibrary do boot que falha": ('dlopen failed: library "libnao_existe.so" not found'),
    "ambiente HOME": "/data/local/tmp",
    "ambiente TMPDIR": "/data/local/tmp",
}
# O ambiente inteiro que o Java vê: o do Android que o lançador dá, sem as variáveis do hospedeiro.
AMBIENTE_ESPERADO = [
    "ANDROID_ART_ROOT",
    "ANDROID_DATA",
    "ANDROID_I18N_ROOT",
    "ANDROID_ROOT",
    "ANDROID_TZDATA_ROOT",
    "HOME",
    "LD_LIBRARY_PATH",
    "PATH",
    "TMPDIR",
]
UID_ESPERADO = f"""\
Os.getuid {UID}
Os.geteuid {UID}
Os.getgid {UID}
Os.getegid {UID}
Process.myUid {UID}
Binder.getCallingUid {UID}
UserHandle.myUserId 0
UserHandle.getAppId {UID}
stat de um arquivo do app: dono {UID}, grupo {UID}
chown com o uid do app: dono {UID}
fstat: dono {UID}
"""


class Instalacao(unittest.TestCase):
    def setUp(self) -> None:
        if not APK.is_file():
            self.fail(f"{APK} ausente: rode scripts/compilar-hello-kotlin")
        self.pasta = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, self.pasta)
        self.instalacao = self.pasta / "instalacao"
        self.opcoes = instalacao_de_teste(self.instalacao, APK, PACOTE, UID)

    def rodar(self, classe: str, *argumentos: str) -> str:
        raizes, classpath = servicos_no_android()
        resultado = executar_art(
            [
                *raizes,
                *self.opcoes,
                "--framework",
                "-Xmx64m",
                "-cp",
                classpath,
                classe,
                *argumentos,
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        return resultado.stdout

    def test_caminhos_do_android_e_nada_do_hospedeiro(self) -> None:
        fora = self.pasta / "fora"
        fora.mkdir()
        segredo = fora / "segredo"
        segredo.write_text("do hospedeiro\n")
        dados = self.instalacao / "dados"
        dados.mkdir()
        (dados / "atalho").symlink_to(fora)
        saida = self.rodar(
            "apkruntime.servicos.TestesDaFachada", str(segredo), str(self.instalacao)
        )
        linhas = saida.splitlines()
        oks = "".join(f"{linha}\n" for linha in linhas if not linha.startswith("visto "))
        self.assertEqual(oks, SAIDA_ESPERADA)
        vistos = dict(
            linha.removeprefix("visto ").split(": ", 1)
            for linha in linhas
            if linha.startswith("visto ")
        )
        for rotulo, valor in VISTOS_ESPERADOS.items():
            self.assertEqual(vistos.get(rotulo), valor, rotulo)
        ambiente = sorted(r.removeprefix("ambiente ") for r in vistos if r.startswith("ambiente "))
        self.assertEqual(ambiente, AMBIENTE_ESPERADO)
        do_hospedeiro = [
            str(RAIZ),
            str(self.pasta),
            "/Users/",
            "/private/",
            "/var/folders/",
            "/usr/",
            "/System/",
        ]
        for rotulo, valor in vistos.items():
            for marca in do_hospedeiro:
                self.assertNotIn(marca, valor, f"{rotulo} mostra caminho do hospedeiro")
        self.assertEqual((dados / "shared_prefs" / "hello.xml").read_text(), CONTEUDO)
        self.assertEqual(sorted(p.name for p in fora.iterdir()), ["segredo"])
        self.assertFalse(os.path.lexists(dados / "novo-atalho"))

    def test_uid_da_instalacao(self) -> None:
        self.assertEqual(self.rodar("apkruntime.servicos.TestesDoUid"), UID_ESPERADO)


if __name__ == "__main__":
    unittest.main()
