# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""D0.2: tenta aplicar cada arquivo tocado pelos patches de art-darwin sobre os fontes do Android 16
em fontes/aosp/, sem alterar nada, e lista os arquivos novos do repositório.

Os patches são lidos na ordem de sources.lock.json (os de heap alto antes do de Darwin), separados
por arquivo e conferidos com `git apply --check` no projeto do AOSP correspondente: primeiro com o
contexto inteiro, depois com uma linha de contexto (`-C1`). O resultado é mecânico e entra no
inventário como fato; a classificação final de cada item é feita lendo o código.

Uso: inventario_art_darwin.py ART_DARWIN AOSP
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

PROJETOS_DO_AOSP = (
    "art",
    "libcore",
    "libnativehelper",
    "system/libbase",
    "system/logging",
    "system/libziparchive",
    "system/unwinding",
    "system/libprocinfo",
    "system/core",
    "external/zlib",
)
CABECALHO_DE_TRECHO = re.compile(r"^@@ -\d+(?:,\d+)? \+\d+(?:,\d+)? @@")


@dataclass
class Secao:
    patch: str
    caminho: str
    texto: str
    novo: bool
    trechos: int


def secoes_do_patch(nome: str, conteudo: str, nivel: int) -> list[Secao]:
    """Separa um patch do git por arquivo. `nivel` é quantos componentes tirar do caminho b/."""
    blocos = re.split(r"(?m)^(?=diff --git )", conteudo)
    secoes = []
    for bloco in blocos:
        if not bloco.startswith("diff --git "):
            continue
        destino = re.search(r"(?m)^\+\+\+ (\S+)", bloco)
        if destino is None:
            continue
        partes = destino.group(1).split("/")
        caminho = "/".join(partes[nivel:])
        trechos = sum(1 for linha in bloco.splitlines() if CABECALHO_DE_TRECHO.match(linha))
        novo = bool(re.search(r"(?m)^--- /dev/null$", bloco))
        secoes.append(Secao(nome, caminho, bloco, novo, trechos))
    return secoes


def projeto_de(caminho: str) -> tuple[str, str] | None:
    for projeto in sorted(PROJETOS_DO_AOSP, key=len, reverse=True):
        if caminho.startswith(projeto + "/"):
            return projeto, caminho[len(projeto) + 1 :]
    return None


def aplica(pasta: Path, secao: Secao, nivel: int, contexto: int | None) -> bool:
    with tempfile.NamedTemporaryFile("w", suffix=".patch", delete=False) as arquivo:
        arquivo.write(secao.texto)
    comando = ["git", "-C", str(pasta), "apply", "--check", f"-p{nivel}"]
    if contexto is not None:
        comando.append(f"-C{contexto}")
    resultado = subprocess.run(
        [*comando, arquivo.name], capture_output=True, text=True, check=False
    )
    Path(arquivo.name).unlink()
    return resultado.returncode == 0


def classificar(aosp: Path, secao: Secao, nivel_no_projeto: int) -> str:
    mapeado = projeto_de(secao.caminho)
    if mapeado is None:
        return "fora dos projetos conhecidos"
    projeto, relativo = mapeado
    pasta = aosp / projeto
    if not pasta.is_dir():
        return f"projeto {projeto} não baixado"
    existe = (pasta / relativo).is_file()
    if secao.novo:
        return "arquivo novo; já existe no Android 16" if existe else "arquivo novo"
    if not existe:
        return "arquivo ausente no Android 16"
    if aplica(pasta, secao, nivel_no_projeto, None):
        return "aplica"
    if aplica(pasta, secao, nivel_no_projeto, 1):
        return "aplica só com 1 linha de contexto"
    return "não aplica"


def main(argumentos: list[str]) -> int:
    if len(argumentos) != 2:
        print(__doc__.strip().splitlines()[-1], file=sys.stderr)
        return 2
    art_darwin, aosp = Path(argumentos[0]), Path(argumentos[1])
    trava = json.loads((art_darwin / "sources.lock.json").read_text())
    commit = subprocess.run(
        ["git", "-C", str(art_darwin), "rev-parse", "HEAD"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    print(f"art-darwin {commit}; base {trava['base']}; alvo: fontes/aosp (Android 16)")
    ordem = [p["file"] for p in trava["source_patches"]]
    total: dict[str, int] = {}
    for nome in ordem:
        relativo = nome.removeprefix("patches/")
        conteudo = (art_darwin / "patches" / relativo).read_text()
        nivel = 2 if relativo.startswith("highheap/") else 1
        secoes = secoes_do_patch(relativo, conteudo, nivel)
        print(f"\n{relativo}: {len(secoes)} arquivos, {sum(s.trechos for s in secoes)} trechos")
        for secao in secoes:
            mapeado = projeto_de(secao.caminho)
            profundidade = mapeado[0].count("/") + 1 if mapeado else 0
            resultado = classificar(aosp, secao, nivel + profundidade)
            total[resultado] = total.get(resultado, 0) + 1
            print(f"  {resultado:<38} {secao.trechos:>3} trechos  {secao.caminho}")
    print("\nArquivos novos do repositório (fora dos patches):")
    for caminho in sorted(
        p.relative_to(art_darwin).as_posix() for p in (art_darwin / "src").rglob("*") if p.is_file()
    ):
        print(f"  {caminho}")
    print("\nTotal por resultado:")
    for resultado, quantidade in sorted(total.items()):
        print(f"  {quantidade:>3}  {resultado}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
