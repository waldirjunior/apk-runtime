# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da libc de fachada (ADR 0012): nenhuma imagem que o build compila importa da libc do
sistema uma função que recebe ou devolve caminho, nem uma de identidade, nem uma que fala com a
rede; todas ligam ao repasse de glue/libc, que chama a libhost. A libhost é a única imagem que
importa essas funções, e só ela.

O executável do Lançador (ADR 0027) não tem código que veio do Android e roda antes de a libhost
existir no processo: é ele que a carrega. Importa dlopen e dlerror, e nada mais da lista. O do
APK Runtime.app (ADR 0049) carrega a libjanela do mesmo jeito, e acha o Runtime em vigor pela HOME
do usuário, que nele ainda é a do Mac: importa também getenv, e nada mais da lista. O
preferencias-do-mac (ADR 0041) também não tem código do Android, e roda em outro processo, sem a
fachada: importa open, para vigiar a pasta das preferências do Mac, e nada mais da lista.

A lista é a das funções da libc do macOS que recebem ou devolvem caminho, as variantes `*at` e
de processo incluídas, mais `std::filebuf::open` da libc++, que abre por dentro da libc++; uma
função da lista que uma imagem passe a importar falha aqui até ganhar repasse.
"""

from __future__ import annotations

import subprocess
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
CONSTRUCAO = RAIZ / "saida" / "art" / "build"
DO_WEBVIEW = RAIZ / "saida" / "cef" / "bin" / "libwebview_cef.dylib"
EXCECOES = frozenset({"libhost.dylib"})
LANCADOR = CONSTRUCAO / "lancador"
JANELA = CONSTRUCAO / "janela"
PREFERENCIAS_DO_MAC = CONSTRUCAO / "preferencias-do-mac"
SO_DO_MAC = {
    LANCADOR: ["dlerror", "dlopen"],
    JANELA: ["dlerror", "dlopen", "getenv"],
    PREFERENCIAS_DO_MAC: ["open"],
}
FUNCOES_DE_CAMINHO = frozenset(
    {
        "access",
        "acct",
        "chdir",
        "chflags",
        "chmod",
        "chown",
        "chroot",
        "clonefile",
        "clonefileat",
        "copyfile",
        "creat",
        "dladdr",
        "dlerror",
        "dlopen",
        "execl",
        "execle",
        "execlp",
        "execv",
        "execve",
        "execvp",
        "execvP",
        "faccessat",
        "fchmodat",
        "fchownat",
        "fopen",
        "fopen$DARWIN_EXTSN",
        "freopen",
        "fstatat",
        "fstatat64",
        "getattrlist",
        "getattrlistat",
        "getcwd",
        "getwd",
        "getxattr",
        "lchmod",
        "lchown",
        "link",
        "linkat",
        "listxattr",
        "lstat",
        "lstat64",
        "lutimes",
        "mkdir",
        "mkdirat",
        "mkdtemp",
        "mkfifo",
        "mkfifoat",
        "mknod",
        "mknodat",
        "mkostemp",
        "mkostemps",
        "mkstemp",
        "mkstemps",
        "open",
        "openat",
        "opendir",
        "pathconf",
        "posix_spawn",
        "posix_spawnp",
        "readlink",
        "readlinkat",
        "realpath",
        "realpath$DARWIN_EXTSN",
        "remove",
        "removexattr",
        "rename",
        "renameat",
        "renameatx_np",
        "renamex_np",
        "rmdir",
        "setattrlist",
        "setxattr",
        "stat",
        "stat64",
        "statfs",
        "statfs64",
        "statvfs",
        "symlink",
        "symlinkat",
        "tempnam",
        "tmpfile",
        "tmpnam",
        "truncate",
        "undelete",
        "unlink",
        "unlinkat",
        "utime",
        "utimensat",
        "utimes",
    }
)
FUNCOES_DE_IDENTIDADE = frozenset(
    {
        "getuid",
        "geteuid",
        "getgid",
        "getegid",
        "fstat",
        "fstat64",
        "fchown",
        "getenv",
        "secure_getenv",
        "setenv",
        "unsetenv",
        "putenv",
        "_NSGetEnviron",
        "environ",
    }
)
FUNCOES_DE_REDE = frozenset(
    {
        "bind",
        "connect",
        "connectx",
        "getaddrinfo",
        "gethostbyaddr",
        "gethostbyname",
        "gethostbyname2",
        "getipnodebyname",
        "getnameinfo",
        "listen",
        "sendmsg",
        "sendto",
        "socket",
    }
)
ABRIR_DO_FILEBUF = "_ZNSt3__113basic_filebufIcNS_11char_traitsIcEEE4openEPKcj"


def imagens() -> list[Path]:
    """As bibliotecas dinâmicas e os executáveis Mach-O da pasta do build."""
    candidatas = [p for p in sorted(CONSTRUCAO.iterdir()) if p.is_file()]
    return [
        p
        for p in candidatas
        if p.suffix == ".dylib"
        or (
            p.suffix == ""
            and p.stat().st_mode & 0o111
            and p.read_bytes()[:4] == b"\xcf\xfa\xed\xfe"
        )
    ]


def importadas(imagem: Path) -> set[str]:
    saida = subprocess.run(
        ["nm", "-u", str(imagem)], capture_output=True, text=True, check=True
    ).stdout
    return {linha.strip().removeprefix("_") for linha in saida.splitlines() if linha.strip()}


class LibcDeFachada(unittest.TestCase):
    def test_so_a_libhost_importa_da_libc_do_sistema(self) -> None:
        if not (CONSTRUCAO / "dalvikvm").is_file():
            self.fail(f"{CONSTRUCAO} sem o build: rode scripts/compilar-art")
        lista = FUNCOES_DE_CAMINHO | FUNCOES_DE_IDENTIDADE | FUNCOES_DE_REDE | {ABRIR_DO_FILEBUF}
        vistas = [*imagens(), DO_WEBVIEW]
        self.assertGreater(len(vistas), 30)
        self.assertLessEqual(SO_DO_MAC.keys(), set(vistas))
        problemas = {}
        for imagem in vistas:
            if imagem.name in EXCECOES:
                continue
            proibidas = sorted(importadas(imagem) & lista)
            if proibidas != SO_DO_MAC.get(imagem, []):
                problemas[imagem.name] = proibidas
        self.assertEqual(problemas, {})
        self.assertTrue(importadas(CONSTRUCAO / "libhost.dylib") & FUNCOES_DE_CAMINHO)

    def test_o_que_roda_fora_da_fachada_e_so_o_programa_dele_e_o_sistema(self) -> None:
        do_sistema = ("/usr/lib/", "/System/Library/Frameworks/")
        for programa, fonte in (
            (LANCADOR, "lancador.c.o"),
            (PREFERENCIAS_DO_MAC, "preferencias.c.o"),
        ):
            with self.subTest(programa=programa.name):
                ligadas = subprocess.run(
                    ["otool", "-L", str(programa)], capture_output=True, text=True, check=True
                ).stdout.splitlines()[1:]
                fora = [ln.strip() for ln in ligadas if not ln.strip().startswith(do_sistema)]
                self.assertEqual(fora, [])
                consulta = subprocess.run(
                    ["ninja", "-C", str(CONSTRUCAO), "-t", "query", programa.name],
                    capture_output=True,
                    text=True,
                    check=True,
                ).stdout
                entradas = consulta.partition("input:")[2].partition("outputs:")[0].split()[1:]
                self.assertEqual([Path(e).name for e in entradas], [fonte], consulta)


if __name__ == "__main__":
    unittest.main()
