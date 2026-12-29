# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""O comando `security` nos chaveiros de teste, sem diálogo na tela.

Com o chaveiro trancado, o `security` pede a senha a quem está no Mac, e nenhuma opção dele desliga
isso. Aqui o chaveiro nasce sem tranca automática, que por padrão vem em 5 minutos ou quando o Mac
dorme, e todo comando que precisaria da senha falha antes de rodar se o chaveiro está trancado."""

from __future__ import annotations

import ctypes
import subprocess
import unittest
from collections.abc import Callable
from pathlib import Path

SENHA = "x"
DESTRANCADO = 1  # kSecUnlockStateStatus
SEM_PRECISAR_DA_SENHA = ("create-keychain", "delete-keychain", "lock-keychain", "unlock-keychain")

SECURITY = ctypes.CDLL("/System/Library/Frameworks/Security.framework/Security")
SECURITY.SecKeychainSetUserInteractionAllowed.argtypes = [ctypes.c_ubyte]
SECURITY.SecKeychainOpen.argtypes = [ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p)]
SECURITY.SecKeychainGetStatus.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint32)]


class ChaveiroTrancado(Exception):
    pass


def exigir_destrancado(chaveiro: Path) -> None:
    aberto, estado = ctypes.c_void_p(), ctypes.c_uint32()
    erro = (
        SECURITY.SecKeychainSetUserInteractionAllowed(0)
        or SECURITY.SecKeychainOpen(str(chaveiro).encode(), ctypes.byref(aberto))
        or SECURITY.SecKeychainGetStatus(aberto, ctypes.byref(estado))
    )
    if erro or not estado.value & DESTRANCADO:
        raise ChaveiroTrancado(f"{chaveiro}: o security pediria a senha na tela (erro {erro})")


def security(
    comando: str,
    *argumentos: str,
    chaveiro: Path,
    ambiente: dict[str, str] | None = None,
    check: bool = True,
) -> subprocess.CompletedProcess[str]:
    if comando not in SEM_PRECISAR_DA_SENHA:
        exigir_destrancado(chaveiro)
    return subprocess.run(
        ["security", comando, *argumentos, str(chaveiro)],
        env=ambiente,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        check=check,
    )


def chaveiro_padrao(ambiente: dict[str, str]) -> str:
    """O caminho do chaveiro padrão, sem abrir o chaveiro."""
    comando = ["security", "default-keychain"]
    return subprocess.check_output(comando, env=ambiente, text=True).strip().strip('"')


def criar_chaveiro(
    caso: unittest.TestCase, chaveiro: Path, ambiente: dict[str, str] | None = None
) -> None:
    criar_chaveiro_ate(caso.addCleanup, chaveiro, ambiente)


def criar_chaveiro_ate(
    no_fim: Callable[..., object], chaveiro: Path, ambiente: dict[str, str] | None = None
) -> None:
    """O mesmo, com quem guarda o que fazer no fim: o de um teste ou o de uma classe."""
    security("create-keychain", "-p", SENHA, chaveiro=chaveiro, ambiente=ambiente)
    no_fim(security, "delete-keychain", chaveiro=chaveiro, ambiente=ambiente)
    security("set-keychain-settings", chaveiro=chaveiro, ambiente=ambiente)
