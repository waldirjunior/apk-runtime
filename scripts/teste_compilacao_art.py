# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Confere a árvore gerada por scripts/compilar-art em saida/art/build (Degrau 0, D0.3, D0.4 e
D0.6).

O build produz o executável da VM (dalvikvm), o libart e o que ele liga, as nativas do libcore e
as do Conscrypt, como bibliotecas dinâmicas com os nomes do AOSP, e a libhost da camada de
hospedeiro, que as nativas do libcore chamam. Toda dependência dinâmica de cada
uma precisa existir no build (@rpath) ou ser do sistema, e o libartbase passa no teste de
hospedeiro compilado junto com ele.
"""

from __future__ import annotations

import os
import re
import subprocess
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
CONSTRUCAO = RAIZ / "saida" / "art" / "build"
EXECUTAVEIS = (
    "dalvikvm",
    "processo-do-app",
    "lancador",
    "janela",
    "preferencias-do-mac",
    "conscrypt_generate_constants",
)
BIBLIOTECAS_DINAMICAS = (
    "libart.dylib",
    "libartbase.dylib",
    "libartpalette.dylib",
    "libdexfile.dylib",
    "libprofile.dylib",
    "libnativebridge.dylib",
    "libnativeloader.dylib",
    "libnativehelper.dylib",
    "libsigchain.dylib",
    "libopenjdkjvm.dylib",
    "libbase.dylib",
    "liblog.dylib",
    "libz.dylib",
    "libziparchive.dylib",
    "liblz4.dylib",
    "liblzma.dylib",
    "libjavacore.dylib",
    "libopenjdk.dylib",
    "libandroidio.dylib",
    "libexpat.dylib",
    "libicu.dylib",
    "libicuuc.dylib",
    "libicui18n.dylib",
    "libicu_jni.dylib",
    "libcrypto.dylib",
    "libssl.dylib",
    "libjavacrypto.dylib",
    "libhost.dylib",
    "libprocesso-do-app.dylib",
)
DEPENDENCIAS_DO_SISTEMA = ("/usr/lib/", "/System/Library/Frameworks/")
# Cabeçalhos UAPI do kernel Linux (linux/, asm/, asm-generic/, uapi/ e a cópia do bionic), sob
# GPL-2.0 WITH Linux-syscall-note: fora do Runtime (G1), mesmo só como cabeçalho.
CABECALHO_DO_KERNEL = re.compile(r"(^|/)(linux|asm|asm-generic|uapi)/[^/]+\.h$|bionic/libc/kernel/")
SIMBOLOS_EXPORTADOS = {
    "libartbase.dylib": (
        "__ZN3art6MemMap4InitEv",
        "__ZN3art6GetTidEv",
        "__ZN3art23GetInstructionSetStringENS_14InstructionSetE",
    ),
    "libart.dylib": (
        "_JNI_CreateJavaVM",
        "_JNI_GetCreatedJavaVMs",
        "_JNI_GetDefaultJavaVMInitArgs",
    ),
    "libjavacore.dylib": ("_JNI_OnLoad",),
    "libopenjdk.dylib": ("_JNI_OnLoad",),
    "libjavacrypto.dylib": ("_JNI_OnLoad",),
    "libhost.dylib": (
        "_host_constante_para_hospedeiro",
        "_host_constante_para_android",
        "_host_errno_para_android",
        "_host_lancamento_abrir",
        "_host_lancamento_abrir_com_opcoes",
        "_host_processo_do_app",
    ),
    "libprocesso-do-app.dylib": ("_apkruntime_processo_do_app",),
}


def dependencias(arquivo: Path) -> list[str]:
    linhas = subprocess.run(
        ["otool", "-L", str(arquivo)], capture_output=True, text=True, check=True
    ).stdout.splitlines()[1:]
    return [linha.split()[0] for linha in linhas if linha.strip()]


class ArvoreDoArt(unittest.TestCase):
    def setUp(self) -> None:
        if not (CONSTRUCAO / "build.ninja").is_file():
            self.fail(f"{CONSTRUCAO} ausente: rode scripts/compilar-art")

    def test_produtos(self) -> None:
        for nome in (*EXECUTAVEIS, *BIBLIOTECAS_DINAMICAS):
            self.assertTrue((CONSTRUCAO / nome).is_file(), nome)

    def test_dependencias_no_build_ou_no_sistema(self) -> None:
        for nome in (*EXECUTAVEIS, *BIBLIOTECAS_DINAMICAS):
            for caminho in dependencias(CONSTRUCAO / nome):
                if caminho.startswith("@rpath/"):
                    self.assertTrue(
                        (CONSTRUCAO / caminho.removeprefix("@rpath/")).is_file(),
                        f"{nome}: {caminho}",
                    )
                else:
                    self.assertTrue(
                        caminho.startswith(DEPENDENCIAS_DO_SISTEMA), f"{nome}: {caminho}"
                    )

    def test_api_exportada(self) -> None:
        for biblioteca, esperados in SIMBOLOS_EXPORTADOS.items():
            simbolos = subprocess.run(
                ["nm", "-gU", str(CONSTRUCAO / biblioteca)],
                capture_output=True,
                text=True,
                check=True,
            ).stdout.split()
            for simbolo in esperados:
                self.assertIn(simbolo, simbolos, biblioteca)

    def test_nenhum_cabecalho_do_kernel(self) -> None:
        # O Ninja guarda, por objeto, os cabeçalhos que o compilador de fato leu.
        dependencias = subprocess.run(
            ["ninja", "-C", str(CONSTRUCAO), "-t", "deps"],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.splitlines()
        lidos = {linha.strip() for linha in dependencias if linha.startswith(" ")}
        self.assertGreater(len(lidos), 1000)
        self.assertEqual(sorted(c for c in lidos if CABECALHO_DO_KERNEL.search(c)), [])
        caminhos_de_inclusao = re.findall(
            r"(?:-I|-isystem\s+)(\S+)", (CONSTRUCAO / "build.ninja").read_text(encoding="utf-8")
        )
        self.assertEqual(
            sorted({c for c in caminhos_de_inclusao if re.search(r"bionic|/uapi\b|kernel", c)}), []
        )

    def test_libartbase_no_hospedeiro(self) -> None:
        # A libc de fachada vale em toda imagem do build (ADR 0012); o programa não abre arquivo,
        # e a configuração só dá o uid.
        resultado = subprocess.run(
            [str(CONSTRUCAO / "libartbase_no_macos")],
            env=dict(os.environ, APKRUNTIME_FACHADA="uid\t2000"),
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
        self.assertNotIn("FALHA", resultado.stdout)
        self.assertEqual(resultado.returncode, 0, resultado.stdout + resultado.stderr)
        self.assertEqual(resultado.stdout.count("ok "), 8)


if __name__ == "__main__":
    unittest.main()
