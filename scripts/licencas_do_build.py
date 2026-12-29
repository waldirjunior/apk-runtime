# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A licença de cada arquivo que o build compilou de fato (docs/guardrails.md, G1).

  licencas_do_build.py [RAIZ]    confere saida/ e mostra quantos arquivos há por licença

As outras regras do G1 olham o que é versionado, baixado ou declarado por uma dependência. Esta
olha o que entra no Runtime: as dependências que o ninja registrou (fontes e cabeçalhos do ART e do
motor do CEF) e a lista de fontes Java do boot classpath. A licença é a do cabeçalho do arquivo ou,
sem ele, a que a pasta do projeto declara. Os crates de terceiros ficam com a regra do Cargo
(guardrails.py), e o framework.jar, que só tem classes, com o ADR 0006.

Falha se um arquivo tem licença fora da lista, ou nenhuma. A que vale só para um projeto entra em
`ACEITAS`, com o aceite do dono do projeto registrado no G1."""

from __future__ import annotations

import os
import re
import subprocess
import sys
from collections import Counter
from dataclasses import dataclass, field
from functools import cache
from pathlib import Path

GPL = "gnu general " + "public license"
CLASSPATH = "GPL-2.0 com Classpath Exception"
LIDO = 12_000
# As que não estão na lista geral do G1. Um arquivo que cite uma delas só passa por ACEITAS, mesmo
# que cite também uma da lista.
RESTRITAS = {
    "GPL": re.compile(rf"{GPL}|license-identifier:[^\n]*(?<![al])gpl"),
    "LGPL": re.compile(r"gnu (?:lesser|library) general|license-identifier:[^\n]*lgpl"),
    "AGPL": re.compile(r"gnu affero|license-identifier:[^\n]*agpl"),
    "MPL": re.compile(r"mozilla public|license-identifier:[^\n]*mpl"),
    "CDDL": re.compile(r"common development and distribution|license-identifier:[^\n]*cddl"),
    "EPL": re.compile(r"eclipse public license|common public license"),
    "W3C": re.compile(
        r"w3c(?:\(r\))? (?:software |ipr )|see w3c license|copyright-software|"
        r"copyright[^\n]*world wide web consortium"
    ),
    "OpenSSL": re.compile(r"for use in the openssl toolkit|openssl license"),
    "SGI": re.compile(r"sgi free software"),
    "Adobe": re.compile(r"adobe permits you|adobe confidential"),
}
DESIGNACAO = re.compile(r'subject to the\W+"classpath"\W+exception')
GERAIS = {
    "Apache-2.0": re.compile(r"apache license|license-2\.0|license-identifier:[^\n]*apache"),
    "BSD": re.compile(
        r"redistribution and use in source|bsd[- ]style|license-identifier:[^\n]*bsd"
    ),
    "MIT": re.compile(r"permission is hereby granted|license-identifier:[^\n]*mit\b|mit license"),
    "ISC": re.compile(r"permission to use, copy, modify,? and/?(?:or)? ?distribute"),
    "Unicode-3.0": re.compile(r"unicode, inc|unicode\.org/copyright|machines\s+corp"),
    "zlib": re.compile(r"altered source versions|notice in zlib\.h|zlib license"),
    "domínio público": re.compile(r"public domain|\bcc0\b"),
    "FTL": re.compile(r"freetype project(?:'s)? license|ftl\.txt"),
    "libpng": re.compile(r"libpng license|png reference library"),
    "IJG": re.compile(r"independent jpeg group|readme\.ijg"),
}
# As licenças aceitas só para um projeto, pelo G1. O caminho é o da árvore do AOSP.
SO_DE_PROJETO = {
    "FTL": "external/freetype/",
    "libpng": "external/libpng/",
    "IJG": "external/libjpeg-turbo/",
}
ACEITAS = {
    "libcore/ojluni/": CLASSPATH,
    "art/openjdkjvm/": CLASSPATH,
    "libcore/luni/src/main/java/org/w3c/dom/": "W3C",
    "external/apache-xml/src/main/java/": "W3C",
}
# O cabeçalho destes arquivos remete ao LICENSE.txt da distribuição, que o AOSP não traz. Ele diz
# que a API está em domínio público: http://www.xmlpull.org/v1/download/unpacked/LICENSE.txt
DECLARADAS = {"libcore/xml/src/main/java/org/xmlpull/": "domínio público"}
DO_AOSP = {
    "APACHE2": "Apache-2.0",
    "BSD": "BSD",
    "BSD_LIKE": "BSD",
    "MIT": "MIT",
    "PUBLIC_DOMAIN": "domínio público",
    "W3C": "W3C",
    "GPL_WITH_CLASSPATH_EXCEPTION": CLASSPATH,
}


@dataclass
class Relatorio:
    por_licenca: Counter[str] = field(default_factory=Counter)
    problemas: list[str] = field(default_factory=list)


def restritas(conteudo: str) -> set[str]:
    achadas = {nome for nome, padrao in RESTRITAS.items() if padrao.search(conteudo)}
    if "GPL" in achadas and DESIGNACAO.search(re.sub(r"[\s*/#;]+", " ", conteudo)):
        achadas = achadas - {"GPL"} | {CLASSPATH}
    return achadas


def gerais(conteudo: str) -> set[str]:
    return {nome for nome, padrao in GERAIS.items() if padrao.search(conteudo)}


@cache
def da_pasta(pasta: Path, arvore: Path) -> frozenset[str]:
    """A licença que a pasta declara, subindo até a raiz do projeto: os MODULE_LICENSE_* do AOSP ou
    o texto dela."""
    while pasta != arvore and arvore in pasta.parents:
        itens = [p.name for p in pasta.iterdir()] if pasta.is_dir() else []
        marcas = {
            n.removeprefix("MODULE_LICENSE_") for n in itens if n.startswith("MODULE_LICENSE_")
        }
        if marcas:
            return frozenset(DO_AOSP.get(m, f"MODULE_LICENSE_{m}") for m in marcas)
        for nome in sorted(n for n in itens if re.match(r"LICENSE|COPYING|NOTICE", n)):
            conteudo = (
                (pasta / nome).read_text("utf-8", "replace").lower()
                if (pasta / nome).is_file()
                else ""
            )
            if achadas := restritas(conteudo) | gerais(conteudo):
                return frozenset(achadas)
        pasta = pasta.parent
    return frozenset()


def aceita(licenca: str, caminho: str) -> bool:
    return any(caminho.startswith(pasta) and licenca == dela for pasta, dela in ACEITAS.items())


def conferir(arquivos: set[Path], raiz: Path) -> Relatorio:
    arvore = raiz / "saida" / "art" / "aosp"
    relatorio = Relatorio()
    for arquivo in sorted(arquivos):
        do_aosp = arvore in arquivo.parents
        base = arvore if do_aosp else raiz
        if base not in arquivo.parents:
            continue  # O SDK do macOS e as ferramentas.
        caminho = arquivo.relative_to(base).as_posix()
        if not do_aosp and not caminho.startswith("saida/"):
            relatorio.por_licenca["do projeto"] += 1  # Conferido por avisos_de_licenca.py.
            continue
        with arquivo.open("rb") as aberto:
            conteudo = aberto.read(LIDO).decode("utf-8", "replace").lower()
        achadas = restritas(conteudo) or gerais(conteudo)
        if not achadas and do_aosp:
            declarada = {dela for pasta, dela in DECLARADAS.items() if caminho.startswith(pasta)}
            achadas = declarada or set(da_pasta(arquivo.parent, arvore))
        if not achadas and not do_aosp:
            relatorio.por_licenca["gerado pelo build"] += 1
            continue
        if not achadas:
            relatorio.problemas.append(f"{caminho}: sem licença no cabeçalho nem na pasta")
        for licenca in sorted(achadas):
            so_de = SO_DE_PROJETO.get(licenca)
            if licenca not in GERAIS and not aceita(licenca, caminho):
                relatorio.problemas.append(f"{caminho}: {licenca}, fora da lista do G1")
            elif so_de and not caminho.startswith(so_de):
                relatorio.problemas.append(f"{caminho}: {licenca}, aceita só em {so_de}")
            else:
                relatorio.por_licenca[licenca] += 1
    return relatorio


def compilados(raiz: Path) -> set[Path]:
    """Os arquivos que o ninja e o javac leram no último build."""
    arquivos: set[Path] = set()
    for construcao in (raiz / "saida" / "art" / "build", raiz / "saida" / "cef" / "build"):
        if not (construcao / "build.ninja").is_file():
            raise SystemExit(f"ERRO: {construcao.relative_to(raiz)} ausente: rode scripts/testar")
        # Com `-n`, o ninja lê o registro sem compactá-lo.
        listadas = subprocess.run(
            ["ninja", "-n", "-C", str(construcao), "-t", "deps"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.splitlines()
        lidas = {linha.strip() for linha in listadas if linha.startswith(" ")}
        arquivos |= {Path(os.path.normpath(construcao / lida)) for lida in lidas}
    java = raiz / "saida" / "art" / "boot-classpath" / "fontes.txt"
    arquivos |= {Path(linha) for linha in java.read_text(encoding="utf-8").splitlines() if linha}
    return {a for a in arquivos if a.is_file()}


def main(argumentos: list[str]) -> int:
    raiz = Path(argumentos[0] if argumentos else Path(__file__).parent.parent).resolve()
    arquivos = compilados(raiz)
    relatorio = conferir(arquivos, raiz)
    for licenca, quantos in relatorio.por_licenca.most_common():
        print(f"{quantos:6} {licenca}")
    for problema in relatorio.problemas:
        print(f"      {problema}")
    if relatorio.problemas:
        print(f"FALHA G1 licença do que é compilado: {len(relatorio.problemas)} arquivo(s)")
        return 1
    print(f"ok    G1 licença dos {len(arquivos)} arquivos que o build compilou")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
