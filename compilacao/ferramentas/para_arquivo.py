# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Executa um comando e grava a saída padrão dele num arquivo, só se o conteúdo mudou.

Os geradores do AOSP escrevem na saída padrão; o CMake precisa do resultado em arquivo, sem
depender de redirecionamento do shell. Uso: para_arquivo.py SAIDA COMANDO [ARGUMENTOS...]
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path


def main(argumentos: list[str]) -> int:
    if len(argumentos) < 2:
        print(__doc__.strip().splitlines()[-1], file=sys.stderr)
        return 2
    saida = Path(argumentos[0])
    resultado = subprocess.run(argumentos[1:], capture_output=True, check=False)
    if resultado.returncode != 0:
        sys.stderr.buffer.write(resultado.stderr)
        return resultado.returncode
    if not saida.is_file() or saida.read_bytes() != resultado.stdout:
        saida.parent.mkdir(parents=True, exist_ok=True)
        saida.write_bytes(resultado.stdout)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
