# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Se o fonte do CEF que vai ao lado do binário basta (DI.11, ADR 0049): os patches do CEF aplicam
no fonte do Chromium que scripts/juntar_fontes.py baixou, e a versão dos dois é a da biblioteca do
pacote.

    evidencias/instalador/patches_do_cef.py

Do Chromium, que aberto passa de vários GB, só extrai os arquivos que os patches tocam, numa pasta
temporária em saida/, apagada no fim. Aplica como o CEF: na ordem do patch.cfg dele, com git apply
-p0."""

from __future__ import annotations

import re
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))

import juntar_fontes as juntar

RAIZ = juntar.RAIZ
FRAMEWORK = "Chromium Embedded Framework"
BIBLIOTECA = RAIZ / "saida/pacote/system/bin/cef" / f"{FRAMEWORK}.framework" / FRAMEWORK
CRIADO = "/dev/null"


def alvos(patch: str) -> list[tuple[str, str]]:
    """O nome de antes e o de depois de cada arquivo do patch."""
    nomes = re.findall(r"^--- (\S+)[^\n]*\n\+\+\+ (\S+)", patch, re.M)
    renomeados = re.findall(r"^rename from (\S+)\nrename to (\S+)", patch, re.M)
    return [*nomes, *renomeados]


def lista_de_patches(cef: Path) -> list[tuple[str, str]]:
    """O nome e a pasta, a partir da raiz do Chromium, de cada patch que o CEF aplica."""
    definidos: dict[str, list[dict[str, str]]] = {}
    exec((cef / "patch/patch.cfg").read_text(encoding="utf-8"), definidos)
    return [(p["name"], p.get("path", "")) for p in definidos["patches"]]


def extrair(chromium: Path, queridos: set[str], destino: Path) -> None:
    with tarfile.open(chromium, "r|xz") as tar:
        for membro in tar:
            nome = membro.name.partition("/")[2]
            if nome in queridos and membro.isfile():
                aberto = tar.extractfile(membro)
                caminho = destino / nome
                caminho.parent.mkdir(parents=True, exist_ok=True)
                caminho.write_bytes(aberto.read() if aberto else b"")


def main() -> int:
    chromium, do_cef = juntar.fontes_do_cef(RAIZ)
    commit, versao = juntar.versao_do_cef(RAIZ)
    marca = f"+g{commit}+chromium-{versao}".encode()
    na_biblioteca = marca in BIBLIOTECA.read_bytes()
    print(f"biblioteca do pacote: {'diz' if na_biblioteca else 'NÃO diz'} {marca.decode()}")

    with tempfile.TemporaryDirectory(dir=RAIZ / "saida", prefix="patches-do-cef-") as temporaria:
        pasta = Path(temporaria)
        with tarfile.open(do_cef) as tar:
            tar.extractall(pasta / "cef")
        [cef] = (pasta / "cef").iterdir()
        pedido = (cef / "CHROMIUM_BUILD_COMPATIBILITY.txt").read_text(encoding="utf-8")
        combina = f"refs/tags/{versao}'" in pedido
        print(f"fonte do CEF: {'pede' if combina else 'NÃO pede'} o Chromium {versao}")

        patches = lista_de_patches(cef)
        textos = {
            nome: (cef / f"patch/patches/{nome}.patch").read_text(encoding="utf-8")
            for nome, _ in patches
        }
        queridos = {
            f"{onde}/{alvo}".lstrip("/")
            for nome, onde in patches
            for par in alvos(textos[nome])
            for alvo in par
            if alvo != CRIADO
        }
        arvore = pasta / "src"
        arvore.mkdir()
        subprocess.run(["git", "init", "--quiet", str(arvore)], check=True)
        extrair(chromium, queridos, arvore)

        falhas = []
        for nome, onde in patches:
            lugar = arvore / onde
            if not lugar.is_dir():
                falhas.append(f"{nome}: a pasta {onde} não está no fonte")
                continue
            comando = ["git", "apply", "-p0", "--ignore-whitespace"]
            if onde:
                comando.append(f"--directory={onde}")
            arquivo = cef / f"patch/patches/{nome}.patch"
            feito = subprocess.run(
                [*comando, str(arquivo)], cwd=arvore, capture_output=True, text=True, check=False
            )
            if feito.returncode:
                falhas.append(f"{nome}: {feito.stderr.strip()}")
    print(f"patches do CEF: {len(patches) - len(falhas)} de {len(patches)} aplicam")
    for falha in falhas:
        print(f"      {falha}")
    return 0 if na_biblioteca and combina and not falhas else 1


if __name__ == "__main__":
    sys.exit(main())
