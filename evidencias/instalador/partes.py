# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Quanto baixa quem atualiza o Runtime de um pacote para outro (DI.8, ADR 0049).

    evidencias/instalador/partes.py PACOTE-DE-ANTES PACOTE-NOVO

Assina o pacote novo como versão 0.2.0 com uma chave gerada na hora, num chaveiro temporário, e diz
o tamanho de cada parte e quais o Runtime de antes já tem, arquivo por arquivo."""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))

from chaveiro_de_teste import criar_chaveiro_ate
from teste_versoes import publicar


def tem(antes: Path, arquivo: dict[str, object]) -> bool:
    local = antes / str(arquivo["nome"])
    return local.is_file() and hashlib.sha256(local.read_bytes()).hexdigest() == arquivo["sha256"]


def main(antes: Path, novo: Path) -> None:
    caso = unittest.TestCase()
    with tempfile.TemporaryDirectory() as temporaria:
        pasta = Path(temporaria).resolve()
        chaveiro, arvore, pacote = (pasta / n for n in ("c.keychain-db", "arvore", "pacote"))
        try:
            criar_chaveiro_ate(caso.addCleanup, chaveiro)
            arvore.mkdir()
            git = ("git", "-c", "user.name=Medida", "-c", "user.email=medida@localhost")
            git += ("-c", "core.hooksPath=/dev/null")
            subprocess.run([*git, "init", "--quiet"], cwd=arvore, check=True)
            vazio = ("commit", "--quiet", "--allow-empty", "--message", "Medida")
            subprocess.run([*git, *vazio], cwd=arvore, check=True)
            commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=arvore, text=True)
            subprocess.run(["cp", "-cR", str(novo), str(pacote)], check=True)
            (pacote / "commit").write_text(commit, encoding="utf-8")
            (pacote / "versao").write_text("0.2.0\n", encoding="utf-8")
            chave = publicar(chaveiro, "chave-nova").stdout
            (pacote / "chaves-das-versoes").write_text(chave, encoding="utf-8")
            feita = publicar(chaveiro, "versao", pacote, pasta, "--primeira", arvore=arvore)
            feita.check_returncode()
            [lista] = pasta.glob("*.lista")
            partes = json.loads(lista.read_text(encoding="utf-8").split("\n", 1)[1])["partes"]
        finally:
            caso.doCleanups()
    baixados = 0
    for parte in partes:
        mudaram = [a["nome"] for a in parte["arquivos"] if not tem(antes, a)]
        baixados += parte["tamanho"] if mudaram else 0
        situacao = f"baixa: mudaram {len(mudaram)}" if mudaram else "já está no disco"
        print(f"{parte['nome']:12} {parte['tamanho'] / 1e6:6.1f} MB  {situacao}")
    print(f"{'a baixar':12} {baixados / 1e6:6.1f} MB")
    print(f"{'inteiro':12} {sum(p['tamanho'] for p in partes) / 1e6:6.1f} MB")


if __name__ == "__main__":
    main(*(Path(p).resolve() for p in sys.argv[1:3]))
