#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""Verificações automáticas de docs/guardrails.md.

Subcomandos:
  guardrails  regras estáticas sobre os arquivos do repositório e sobre fontes/
  arquivos    lista os arquivos de um tipo, para os formatadores e linters
  disco       relatório de uso de disco do projeto, com falha acima do teto
  processos   falha se sobrou processo vivo de uma execução da verificação local

Com --indice, as regras leem a lista de arquivos do índice do git e o conteúdo de uma cópia
do índice (o que vai entrar no commit). Sem ele, leem a árvore de trabalho: arquivos
versionados mais os novos que o .gitignore não exclui.
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import time
import unicodedata
import xml.etree.ElementTree as ET
import zipfile
from collections import Counter
from collections.abc import Iterable
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable

import avisos_de_licenca
import guias_nas_duas_linguas

LICENCAS_PERMITIDAS = frozenset(
    {
        "Apache-2.0",
        "BSD-2-Clause",
        "BSD-3-Clause",
        "0BSD",
        "MIT",
        "ISC",
        "Zlib",
        "Unlicense",
        "CC0-1.0",
        "Unicode-3.0",
    }
)
EXCECOES_PERMITIDAS = frozenset({"LLVM-exception"})
# Licenças aceitas só para um projeto, cada uma pela decisão de docs/guardrails.md (G1, pilha
# gráfica, 2026-12-19). A chave é o caminho do projeto em fontes.json; a mesma licença em qualquer
# outra dependência continua fora da lista.
LICENCAS_POR_PROJETO = {
    "external/freetype": frozenset({"FTL"}),
    "external/libpng": frozenset({"Libpng", "libpng-2.0"}),
    "external/libjpeg-turbo": frozenset({"IJG"}),
    "external/roboto-fonts": frozenset({"OFL-1.1"}),
}
# O texto da licença da W3C, dos arquivos de XML do AOSP (G1, 2026-12-24).
LICENCAS_POR_PASTA = {"w3c": frozenset({"W3C-20021231"})}
LICENCAS_SO_DE_PROJETO = frozenset().union(*LICENCAS_POR_PROJETO.values())
FAMILIA_GPL = re.compile(r"^[AL]?GPL")
# O pacote oficial do CEF, com partes sob LGPL e MPL, pela decisão de docs/guardrails.md (G1, CEF,
# 2026-12-22). Vale para o arquivo com este nome e este SHA-256; outra versão pede entrada nova, e
# nenhum outro binário sob essas licenças entra.
BINARIOS_COM_PARTES_LGPL_E_MPL = {
    "cef/cef_binary_158.0.7+g8900448+chromium-158.0.8127.108_macosarm64_minimal.tar.bz2": (
        "45a375d112040bd5b1aa38df1dedb6152b5bc44fd5cf5ee5fca85a3050aa7647"
    ),
}
LICENCA_RECIPROCA = re.compile(r"\b(?:[AL]?GPL|MPL)\b|\b(?:[AL]?GPL|MPL)v?-?\d")

CRATES_COM_UNSAFE = frozenset({"host", "loader", "shims"})
CRATE_DO_HOSPEDEIRO = "host"
CRATES_DE_API_DO_SO = frozenset(
    {
        "libc",
        "nix",
        "rustix",
        "winapi",
        "mach",
        "mach2",
        "cocoa",
        "objc",
        "io-kit-sys",
        "system-configuration",
        "block2",
        "dispatch",
    }
)
PREFIXOS_DE_API_DO_SO = (
    "windows",
    "objc2",
    "core-foundation",
    "core-graphics",
    "security-framework",
)
API_DO_SO_NO_FONTE = (
    (re.compile(r'\bextern\s+"[^"]*"\s*\{'), 'bloco extern "..." { }'),
    (re.compile(r"#\s*\[\s*link\s*\("), "#[link(...)]"),
    (
        re.compile(r"\bstd::os::(unix|macos|darwin|linux|windows|fd)\b"),
        "std::os específico de sistema",
    ),
)

CLASSPATHS_DO_PRODUTO = frozenset(
    {"compileClasspath", "runtimeClasspath", "testCompileClasspath", "testRuntimeClasspath"}
)

FERRAMENTAS_DE_BUILD = (
    "cargo",
    "gradle",
    "cmake",
    "ctest",
    "ninja",
    "make",
    "d8",
    "javac",
    "java",
    "kotlinc",
    "clang",
    "clang++",
    "xcodebuild",
)
_POSICAO_DE_COMANDO = (
    r"(?:^|[;&|(!{]|\$\(|\b(?:then|do|else|exec|time)\b)\s*(?:[A-Za-z_][A-Za-z0-9_]*=\S*\s+)*"
)
_FERRAMENTA = "|".join(re.escape(f) for f in FERRAMENTAS_DE_BUILD)
CHAMADA_SEM_LIMITE = re.compile(
    _POSICAO_DE_COMANDO
    + rf'(?:"(?:[^\s"]*/)?({_FERRAMENTA})"|(?:[^\s"]*/)?({_FERRAMENTA})(?![\w+.-]))'
)

MARCADORES_PROIBIDOS = re.compile(
    r"\b(?:T[O]DO|F[I]XME|X[X]X|H[A]CK)\b|\b(?:t[o]do|u[n]implemented)!\s*\("
)
LICENCA_PROIBIDA = (
    re.compile(r"GNU\s+(?:Affero\s+|Lesser\s+|Library\s+)?General\s+Public\s+License", re.I),
    re.compile(r"SPDX-License-Identifier:\s*\(?\s*[AL]?GPL", re.I),
    re.compile(r"\bMODULE_LICENSE_[AL]?GPL\b"),
)

EXTENSOES_DE_DADOS = frozenset(
    {".ttf", ".otf", ".ttc", ".woff", ".woff2", ".pem", ".crt", ".cer", ".der", ".p7b", ".dat"}
)
NOMES_DE_DADOS = frozenset({"tzdata", "tz_version", "tzlookup.xml"})
EXTENSOES_BINARIAS_EM_APPS = frozenset(
    {".apk", ".aab", ".apks", ".dex", ".jar", ".aar", ".class", ".so", ".o", ".a", ".dylib"}
)
EXTENSOES_DE_APK = frozenset({".apk", ".aab", ".apks", ".xapk"})

PASTA_DE_PATCHES = "patches/"
PASTA_DE_PATCHES_DO_LIBCORE = "patches/libcore/"
EXTENSAO_DE_PATCH = ".patch"
PASTA_DO_OJLUNI = "ojluni/"
# O nome da licença vem partido para que este arquivo não seja barrado pela própria regra.
NOME_DA_GPL = "GNU General " + "Public License"
GPL_SIMPLES = re.compile(NOME_DA_GPL + r"(?= version 2\b)")
DESIGNACAO_CLASSPATH = re.compile(
    NOME_DA_GPL + r" version 2 only\b.{0,200}?"
    r'designates this particular file as subject to the "Classpath" exception'
)
_DECORACAO_DE_COMENTARIO = re.compile(r"^\s*(?:/\*+|\*+/?|//+|#+)?\s*")
_CABECALHO_DE_TRECHO = re.compile(r"^@@ -\d+(?:,(\d+))? \+\d+(?:,(\d+))? @@")

PASTAS_DE_DOCUMENTACAO = ("docs/", "evidencias/")
PAGINAS_COM_LINKS_CONFERIDOS = re.compile(
    r"(?:README(?:\.[\w-]+)?|docs/(?:guias|en/guides)/.+)\.md"
)
_BLOCO_DE_CODIGO = re.compile(r"^ *(`{3,}|~{3,}).*?^ *\1[ \t]*$", re.M | re.S)
_CODIGO_NA_LINHA = re.compile(r"(`+)(?!`).+?(?<!`)\1(?!`)")
_TITULO = re.compile(r"^#{1,6} +(.+?) *#*$", re.M)
_TEXTO_DE_LINK = re.compile(r"!?\[([^\]]*)\]\([^)]*\)")
_DESTINO_DE_LINK = re.compile(r"\]\(<?([^)\s>]+)>?(?: +\"[^\"]*\")?\)")
_ENDERECO_EXTERNO = re.compile(r"[a-z][a-z0-9+.-]*:", re.I)
PASTA_DE_TERCEIROS = "third_party/"
# Os textos oficiais de licença que citam a GPL e podem ser versionados, cada um só neste caminho e
# com este SHA-256: a MPL-2.0 do projeto (ADR 0048) e a GPLv2 com Classpath Exception, que acompanha
# os patches do ojluni (docs/guardrails.md, G1).
TEXTOS_DE_LICENCA = {
    "LICENSE": "66a3107d5ad6a058aab753eaac2047ccb2ed0e39465dd0fe5844da3e300d5172",
    "patches/libcore/LICENSE": "067d8f7f645efe1131a9df13aa80ec2910d4ff898f9b14d337443a4202d56ab6",
}
CAMPOS_DE_REPOSITORIO = ("caminho", "origem", "commit", "licenca", "uso")
TIPOS_DE_TERCEIROS = frozenset({"código", "dados"})


class ErroDeUso(Exception):
    pass


@dataclass(frozen=True)
class Arvore:
    raiz: Path
    conteudo: Path
    indice: bool

    def arquivos(self) -> list[str]:
        argumentos = ["ls-files", "-z", "--cached"]
        if not self.indice:
            argumentos += ["--others", "--exclude-standard"]
        nomes = sorted({n for n in git(self.raiz, *argumentos).split("\0") if n})
        return [n for n in nomes if (self.conteudo / n).is_file()]

    def ler(self, nome: str) -> bytes:
        return (self.conteudo / nome).read_bytes()


def git(raiz: Path, *argumentos: str) -> str:
    return subprocess.run(
        ["git", "-C", str(raiz), *argumentos], check=True, capture_output=True, text=True
    ).stdout


def commit_do_projeto(pasta: Path) -> str:
    """O commit de um projeto de fontes/. O gancho de commit de uma árvore secundária do git roda
    com GIT_DIR apontando para ela, e o git obedece à variável antes de olhar a pasta."""
    ambiente = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    return subprocess.run(
        ["git", "-C", str(pasta), "rev-parse", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
        env=ambiente,
    ).stdout.strip()


def eh_binario(dados: bytes) -> bool:
    return b"\0" in dados[:8192]


def texto(dados: bytes) -> str:
    return dados.decode("utf-8", errors="replace")


# ---------------------------------------------------------------- licenças (SPDX)


def _tokens_spdx(expressao: str) -> list[str]:
    return re.findall(r"\(|\)|[^\s()]+", expressao.replace("/", " OR "))


def expressao_spdx_permitida(expressao: str, do_projeto: frozenset[str] = frozenset()) -> bool:
    """Avalia uma expressão SPDX: OR basta um lado permitido; AND exige os dois; WITH exige
    licença e exceção permitidas. Identificador desconhecido conta como não permitido.
    `do_projeto` são as licenças aceitas só para o projeto avaliado (LICENCAS_POR_PROJETO)."""
    aceitas = LICENCAS_PERMITIDAS | do_projeto
    tokens = _tokens_spdx(expressao)
    posicao = 0

    def proximo() -> str | None:
        return tokens[posicao] if posicao < len(tokens) else None

    def consumir() -> str:
        nonlocal posicao
        if posicao >= len(tokens):
            raise ValueError(f"expressão SPDX incompleta: {expressao!r}")
        posicao += 1
        return tokens[posicao - 1]

    def ou() -> bool:
        resultado = e()
        while proximo() == "OR":
            consumir()
            lado = e()
            resultado = resultado or lado
        return resultado

    def e() -> bool:
        resultado = com_excecao()
        while proximo() == "AND":
            consumir()
            lado = com_excecao()
            resultado = resultado and lado
        return resultado

    def com_excecao() -> bool:
        resultado = atomo()
        if proximo() == "WITH":
            consumir()
            excecao = consumir()
            resultado = resultado and excecao in EXCECOES_PERMITIDAS
        return resultado

    def atomo() -> bool:
        token = consumir()
        if token == "(":
            resultado = ou()
            if consumir() != ")":
                raise ValueError(f"parêntese sem par em {expressao!r}")
            return resultado
        if token in {")", "AND", "OR", "WITH"}:
            raise ValueError(f"expressão SPDX malformada: {expressao!r}")
        return token.rstrip("+") in aceitas

    if not tokens:
        return False
    resultado = ou()
    if posicao != len(tokens):
        raise ValueError(f"sobra na expressão SPDX: {expressao!r}")
    return resultado


_LICENCAS_POR_NOME = (
    (re.compile(r"apache.*2(\.0)?|asl[- ]?2(\.0)?"), "Apache-2.0"),
    (re.compile(r"^(the )?mit( license)?$|^mit-0$"), "MIT"),
    (re.compile(r"bsd[- ]?3|new bsd|revised bsd|modified bsd|3-clause"), "BSD-3-Clause"),
    (re.compile(r"bsd[- ]?2|simplified bsd|freebsd|2-clause"), "BSD-2-Clause"),
    (re.compile(r"^(the )?bsd( license)?$"), "BSD-3-Clause"),
    (re.compile(r"^isc( license)?$"), "ISC"),
    (re.compile(r"^zlib( license)?$|zlib/libpng"), "Zlib"),
    (re.compile(r"^(the )?unlicense$"), "Unlicense"),
    (re.compile(r"cc0|creative commons zero"), "CC0-1.0"),
    (re.compile(r"^public domain$"), "CC0-1.0"),
    (re.compile(r"^unicode license v(ersion )?3$"), "Unicode-3.0"),
)
_LICENCAS_POR_URL = (
    (re.compile(r"apache\.org/licenses/license-2\.0"), "Apache-2.0"),
    (re.compile(r"opensource\.org/licenses/mit"), "MIT"),
    (re.compile(r"opensource\.org/licenses/bsd-3-clause"), "BSD-3-Clause"),
    (re.compile(r"opensource\.org/licenses/bsd-2-clause"), "BSD-2-Clause"),
)


def licenca_maven_para_spdx(nome: str, url: str) -> str | None:
    nome_normalizado = " ".join(nome.lower().split())
    if nome.strip() and expressao_spdx_conhecida(nome.strip()):
        return nome.strip()
    for padrao, spdx in _LICENCAS_POR_NOME:
        if padrao.search(nome_normalizado):
            return spdx
    url_normalizada = url.lower()
    for padrao, spdx in _LICENCAS_POR_URL:
        if padrao.search(url_normalizada):
            return spdx
    return None


def expressao_spdx_conhecida(expressao: str, do_projeto: frozenset[str] = frozenset()) -> bool:
    try:
        return expressao_spdx_permitida(expressao, do_projeto)
    except ValueError:
        return False


# ---------------------------------------------------------------- dependências


def metadados_cargo(arvore: Arvore, manifesto: Path | None = None) -> dict:
    manifesto = manifesto or arvore.conteudo / "Cargo.toml"
    resultado = subprocess.run(
        [
            "cargo",
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--manifest-path",
            str(manifesto),
        ],
        check=False,
        capture_output=True,
        text=True,
    )
    if resultado.returncode != 0:
        raise ErroDeUso(f"cargo metadata falhou: {resultado.stderr.strip()}")
    return json.loads(resultado.stdout)


def problemas_de_licenca_cargo(metadados: dict, crates_do_aosp: bool = False) -> list[str]:
    """Licenças dos crates de terceiros. Com `crates_do_aosp`, os crates por caminho são os da
    árvore do AOSP (a licença é a do projeto, conferida no download) e ficam de fora."""
    membros = set(metadados["workspace_members"])
    problemas = []
    for pacote in metadados["packages"]:
        if pacote["id"] in membros or (crates_do_aosp and pacote.get("source") is None):
            continue
        identificacao = f"{pacote['name']} {pacote['version']}"
        licenca = pacote.get("license")
        if not licenca:
            problemas.append(f"crate {identificacao} não declara licença SPDX")
            continue
        try:
            permitida = expressao_spdx_permitida(licenca)
        except ValueError as erro:
            problemas.append(f"crate {identificacao}: {erro}")
            continue
        if not permitida:
            problemas.append(f"crate {identificacao} tem licença fora da lista: {licenca}")
    return problemas


def coordenadas_do_lockfile_gradle(conteudo: str) -> list[str]:
    coordenadas = []
    for bruta in conteudo.splitlines():
        linha = bruta.strip()
        if not linha or linha.startswith(("#", "empty=")):
            continue
        coordenada, _, configuracoes = linha.partition("=")
        if CLASSPATHS_DO_PRODUTO & set(configuracoes.split(",")):
            coordenadas.append(coordenada)
    return coordenadas


_NS_POM = re.compile(r"^\{[^}]*\}")


def _filho(elemento: ET.Element, nome: str) -> ET.Element | None:
    for filho in elemento:
        if _NS_POM.sub("", filho.tag) == nome:
            return filho
    return None


def _texto_do_filho(elemento: ET.Element, nome: str) -> str:
    filho = _filho(elemento, nome)
    return (filho.text or "").strip() if filho is not None else ""


def caminho_do_pom(cache_gradle: Path, coordenada: str) -> Path | None:
    grupo, modulo, versao = coordenada.split(":")
    pasta = cache_gradle / "caches" / "modules-2" / "files-2.1" / grupo / modulo / versao
    encontrados = sorted(pasta.glob(f"*/{modulo}-{versao}.pom"))
    return encontrados[0] if encontrados else None


def licencas_do_pom(cache_gradle: Path, coordenada: str) -> list[tuple[str, str]]:
    """Licenças declaradas no POM, subindo pelos POMs pais até achar alguma."""
    visitados = set()
    atual: str | None = coordenada
    while atual and atual not in visitados:
        visitados.add(atual)
        caminho = caminho_do_pom(cache_gradle, atual)
        if caminho is None:
            raise ErroDeUso(
                f"POM de {atual} não está no cache do Gradle ({cache_gradle}); "
                "rode scripts/compilar"
            )
        projeto = ET.parse(caminho).getroot()
        licencas = _filho(projeto, "licenses")
        if licencas is not None:
            encontradas = [
                (_texto_do_filho(item, "name"), _texto_do_filho(item, "url")) for item in licencas
            ]
            if encontradas:
                return encontradas
        pai = _filho(projeto, "parent")
        atual = (
            ":".join(_texto_do_filho(pai, campo) for campo in ("groupId", "artifactId", "version"))
            if pai is not None
            else None
        )
    return []


def problemas_de_licenca_gradle(cache_gradle: Path, coordenadas: Iterable[str]) -> list[str]:
    """Várias licenças num POM são alternativas (convenção do Maven): basta uma permitida."""
    problemas = []
    for coordenada in coordenadas:
        licencas = licencas_do_pom(cache_gradle, coordenada)
        if not licencas:
            problemas.append(f"{coordenada} não declara licença no POM")
            continue
        spdx = [licenca_maven_para_spdx(nome, url) for nome, url in licencas]
        if any(s and expressao_spdx_conhecida(s) for s in spdx):
            continue
        descricao = "; ".join(f"{nome or '?'} <{url or '?'}>" for nome, url in licencas)
        problemas.append(f"{coordenada} tem licença fora da lista ou não reconhecida: {descricao}")
    return problemas


# ---------------------------------------------------------------- tabelas e TOML simples


def tabelas_markdown(conteudo: str) -> list[tuple[list[str], list[list[str]]]]:
    """As tabelas de um texto em Markdown, cada uma com o cabeçalho e as linhas."""
    tabelas: list[tuple[list[str], list[list[str]]]] = []
    atual: list[list[str]] = []
    for bruta in [*conteudo.splitlines(), ""]:
        linha = bruta.strip()
        if not linha.startswith("|"):
            if atual:
                tabelas.append((atual[0], atual[1:]))
                atual = []
            continue
        celulas = [c.strip() for c in linha.strip("|").split("|")]
        if all(re.fullmatch(r":?-+:?", c) for c in celulas if c):
            continue
        atual.append(celulas)
    return tabelas


def linhas_da_tabela(conteudo: str, primeira_coluna: str) -> list[list[str]]:
    """As linhas da primeira tabela cujo cabeçalho começa pela coluna dada."""
    for cabecalho, linhas in tabelas_markdown(conteudo):
        if cabecalho and cabecalho[0] == primeira_coluna:
            return linhas
    return []


def secoes_toml(conteudo: str) -> dict[str, dict[str, str]]:
    """Lê seções e pares chave = valor de um TOML simples, como os Cargo.toml do projeto."""
    secoes: dict[str, dict[str, str]] = {"": {}}
    atual = ""
    for bruta in conteudo.splitlines():
        linha = bruta.split("#", 1)[0].strip()
        if not linha:
            continue
        cabecalho = re.fullmatch(r"\[([^\[\]]+)\]", linha)
        if cabecalho:
            atual = cabecalho.group(1).strip()
            secoes.setdefault(atual, {})
            continue
        chave, sinal, valor = linha.partition("=")
        if sinal:
            secoes[atual][chave.strip()] = valor.strip()
    return secoes


# ---------------------------------------------------------------- regras


def regra_licencas_das_dependencias(
    arvore: Arvore, metadados: dict | None, cache_gradle: Path | None, avisos: list[str]
) -> list[str]:
    problemas = []
    if metadados is not None:
        problemas += problemas_de_licenca_cargo(metadados)
        terceiros = len(metadados["packages"]) - len(metadados["workspace_members"])
        avisos.append(f"varredura de licenças: {terceiros} crates de terceiros")
    # O crate em Rust do minikin (compilacao/rust/minikin) aponta para a árvore preparada do AOSP,
    # que só existe na raiz do projeto, depois de scripts/compilar-art.
    minikin = arvore.raiz / "compilacao" / "rust" / "minikin" / "Cargo.toml"
    if (arvore.raiz / "saida" / "art" / "aosp" / "frameworks" / "minikin").is_dir():
        metadados_do_minikin = metadados_cargo(arvore, minikin)
        problemas += problemas_de_licenca_cargo(metadados_do_minikin, crates_do_aosp=True)
        terceiros = sum(1 for p in metadados_do_minikin["packages"] if p.get("source"))
        avisos.append(f"varredura de licenças: {terceiros} crates de terceiros na ponte do minikin")
    else:
        avisos.append("varredura de licenças: ponte do minikin sem a árvore do AOSP preparada")
    # Só o produto: os gradle.lockfile de apps/ são de apps de teste (o hello-kotlin) e ficam fora,
    # por decisão do coordenador de 2026-12-19.
    lockfile = arvore.conteudo / "services" / "gradle.lockfile"
    if (arvore.conteudo / "services" / "build.gradle.kts").is_file():
        if not lockfile.is_file():
            problemas.append(
                "services/gradle.lockfile ausente: as dependências Gradle precisam de trava"
            )
        else:
            coordenadas = coordenadas_do_lockfile_gradle(lockfile.read_text())
            modulos = f"varredura de licenças: {len(coordenadas)} módulos Maven"
            if cache_gradle is None:
                avisos.append(f"{modulos} NÃO conferidos (--sem-gradle)")
            else:
                problemas += problemas_de_licenca_gradle(cache_gradle, coordenadas)
                avisos.append(f"{modulos} nos classpaths do produto")
    return problemas


def entradas_de_terceiros(conteudo: str) -> dict[str, list[str]]:
    entradas = {}
    for celulas in linhas_da_tabela(conteudo, "Pasta"):
        if len(celulas) < 5:
            continue
        pasta = celulas[0].strip("`").strip().removeprefix(PASTA_DE_TERCEIROS).strip("/")
        entradas[pasta] = celulas
    return entradas


def regra_terceiros(arvore: Arvore, arquivos: list[str]) -> list[str]:
    pastas = sorted(
        {
            n[len(PASTA_DE_TERCEIROS) :].split("/", 1)[0]
            for n in arquivos
            if n.startswith(PASTA_DE_TERCEIROS) and n.count("/") >= 2
        }
    )
    registro = arvore.conteudo / "THIRD_PARTY.md"
    entradas = entradas_de_terceiros(registro.read_text()) if registro.is_file() else {}
    problemas = []
    for pasta in pastas:
        celulas = entradas.get(pasta)
        if celulas is None:
            problemas.append(f"third_party/{pasta} sem entrada em THIRD_PARTY.md")
            continue
        _, tipo, origem, commit, licenca = celulas[:5]
        if not (origem and commit and licenca):
            problemas.append(f"third_party/{pasta}: origem, commit e licença são obrigatórios")
        if tipo not in TIPOS_DE_TERCEIROS:
            problemas.append(
                f"third_party/{pasta}: tipo deve ser 'código' ou 'dados', não {tipo!r}"
            )
        elif (
            tipo == "código"
            and licenca
            and not expressao_spdx_conhecida(licenca, LICENCAS_POR_PASTA.get(pasta, frozenset()))
        ):
            problemas.append(f"third_party/{pasta}: licença de código fora da lista: {licenca}")
        elif tipo == "dados" and _identificadores_spdx(licenca) & LICENCAS_SO_DE_PROJETO:
            problemas.append(
                f"third_party/{pasta}: licença aceita só para outro projeto (G1): {licenca}"
            )
    for pasta in sorted(set(entradas) - set(pastas)):
        problemas.append(f"THIRD_PARTY.md tem entrada para third_party/{pasta}, que não existe")
    return problemas


def _identificadores_spdx(expressao: str) -> set[str]:
    return {t.rstrip("+") for t in _tokens_spdx(expressao)} - {"(", ")", "AND", "OR", "WITH"}


def problema_de_licenca_de_projeto(projeto: str, licenca: str) -> str | None:
    """A licença com que um projeto baixado entra no Runtime é a escolhida, sem alternativa GPL, e
    vem da lista geral ou das aceitas só para aquele projeto (LICENCAS_POR_PROJETO)."""
    if any(FAMILIA_GPL.match(t) for t in _identificadores_spdx(licenca)):
        return f"{projeto}: licença registrada com GPL ({licenca}); registre só a escolhida"
    try:
        permitida = expressao_spdx_permitida(
            licenca, LICENCAS_POR_PROJETO.get(projeto, frozenset())
        )
    except ValueError as erro:
        return f"{projeto}: {erro}"
    return None if permitida else f"{projeto} tem licença fora da lista: {licenca}"


def projetos_com_aviso(conteudo: str) -> dict[str, list[str]]:
    """A tabela de projetos do AOSP de THIRD_PARTY.md: projeto, tipo, tag, commit e licença."""
    return {
        celulas[0].strip("`").strip(): [c.strip("`").strip() for c in celulas]
        for celulas in linhas_da_tabela(conteudo, "Projeto")
        if len(celulas) >= 5
    }


def regra_licencas_dos_projetos(arvore: Arvore) -> list[str]:
    """Os projetos do AOSP com licença registrada em fontes.json têm licença da lista geral ou das
    aceitas só para eles; os que usam uma dessas registram a licença e têm o aviso de atribuição em
    THIRD_PARTY.md, com a mesma licença e o mesmo commit."""
    projetos = {
        p["caminho"]: p
        for p in carregar_registro_de_fontes(arvore).get("aosp", {}).get("projetos", [])
    }
    problemas = []
    for caminho, projeto in sorted(projetos.items()):
        licenca = str(projeto.get("licenca", "")).strip()
        if not licenca:
            if caminho in LICENCAS_POR_PROJETO:
                problemas.append(f"fontes.json: {caminho} sem licenca registrada")
            continue
        problema = problema_de_licenca_de_projeto(caminho, licenca)
        if problema:
            problemas.append(f"fontes.json: {problema}")
    registro = arvore.conteudo / "THIRD_PARTY.md"
    avisos = projetos_com_aviso(registro.read_text()) if registro.is_file() else {}
    for caminho, (_, tipo, _, commit, licenca, *_) in sorted(avisos.items()):
        projeto = projetos.get(caminho)
        if projeto is None:
            problemas.append(f"THIRD_PARTY.md: {caminho} sem registro em fontes.json")
            continue
        if tipo not in TIPOS_DE_TERCEIROS:
            problemas.append(f"THIRD_PARTY.md: {caminho} com tipo {tipo!r}")
        if commit != projeto.get("commit") or licenca != projeto.get("licenca"):
            problemas.append(
                f"THIRD_PARTY.md: {caminho} com commit ou licença diferente de fontes.json"
            )
        problema = problema_de_licenca_de_projeto(caminho, licenca)
        if problema:
            problemas.append(f"THIRD_PARTY.md: {problema}")
    for caminho in sorted((set(LICENCAS_POR_PROJETO) & set(projetos)) - set(avisos)):
        problemas.append(f"THIRD_PARTY.md sem o aviso de {caminho}")
    return problemas


def regra_dados_embarcados(arquivos: list[str]) -> list[str]:
    return [
        f"{n}: dado embarcado fora de third_party/ (precisa de entrada em THIRD_PARTY.md)"
        for n in arquivos
        if not n.startswith(PASTA_DE_TERCEIROS)
        and (Path(n).suffix.lower() in EXTENSOES_DE_DADOS or Path(n).name in NOMES_DE_DADOS)
    ]


@dataclass
class TrechoDeDiff:
    """Um arquivo tocado por um diff unificado: caminhos e as linhas de cada lado."""

    antes: str
    depois: str
    lado_antigo: list[str] = field(default_factory=list)
    lado_novo: list[str] = field(default_factory=list)
    removidas: list[str] = field(default_factory=list)


def _caminho_do_diff(linha: str) -> str:
    return linha[4:].split("\t", 1)[0].strip()


LINHA_FORA = "fora"
LINHA_DE_ARQUIVO = "arquivo"
LINHA_DE_CABECALHO_DE_TRECHO = "cabecalho"
LINHA_DE_CONTEXTO = "contexto"
LINHA_REMOVIDA = "removida"
LINHA_ACRESCENTADA = "acrescentada"
LINHA_DE_CONTROLE = "controle"


def classificar_linhas_do_diff(conteudo: str) -> list[tuple[int, str, str]]:
    """Classifica cada linha de um diff unificado, numerada a partir de 1: fora dos trechos
    (cabeçalho do patch, linhas de controle do git), par ---/+++ de um arquivo, cabeçalho @@,
    contexto, removida, acrescentada ou marca "\\ No newline". As linhas de cada trecho são
    contadas pelo cabeçalho @@, para que uma linha removida que comece com "--" não seja lida como
    início de outro arquivo."""
    linhas = conteudo.splitlines()
    classificadas: list[tuple[int, str, str]] = []
    restam_antigo = restam_novo = 0
    dentro_de_arquivo = False
    i = 0
    while i < len(linhas):
        linha = linhas[i]
        numero = i + 1
        if restam_antigo > 0 or restam_novo > 0:
            marca = linha[:1]
            if marca in (" ", ""):
                classificadas.append((numero, LINHA_DE_CONTEXTO, linha))
                restam_antigo -= 1
                restam_novo -= 1
            elif marca == "-":
                classificadas.append((numero, LINHA_REMOVIDA, linha))
                restam_antigo -= 1
            elif marca == "+":
                classificadas.append((numero, LINHA_ACRESCENTADA, linha))
                restam_novo -= 1
            elif marca == "\\":
                classificadas.append((numero, LINHA_DE_CONTROLE, linha))
            else:
                classificadas.append((numero, LINHA_FORA, linha))
                restam_antigo = restam_novo = 0
            i += 1
            continue
        if linha.startswith("--- ") and i + 1 < len(linhas) and linhas[i + 1].startswith("+++ "):
            classificadas.append((numero, LINHA_DE_ARQUIVO, linha))
            classificadas.append((numero + 1, LINHA_DE_ARQUIVO, linhas[i + 1]))
            dentro_de_arquivo = True
            i += 2
            continue
        cabecalho = _CABECALHO_DE_TRECHO.match(linha)
        if cabecalho and dentro_de_arquivo:
            restam_antigo = int(cabecalho.group(1) or 1)
            restam_novo = int(cabecalho.group(2) or 1)
            classificadas.append((numero, LINHA_DE_CABECALHO_DE_TRECHO, linha))
        elif linha.startswith("\\") and dentro_de_arquivo:
            classificadas.append((numero, LINHA_DE_CONTROLE, linha))
        else:
            classificadas.append((numero, LINHA_FORA, linha))
        i += 1
    return classificadas


def ler_diff(conteudo: str) -> tuple[list[str], list[TrechoDeDiff]]:
    """Separa um diff unificado no que fica fora dos trechos (cabeçalho, linhas de controle) e nos
    arquivos tocados, com as linhas de cada lado."""
    fora: list[str] = []
    trechos: list[TrechoDeDiff] = []
    pendente: str | None = None
    for _, tipo, linha in classificar_linhas_do_diff(conteudo):
        corpo = linha[1:]
        if tipo == LINHA_DE_ARQUIVO:
            if pendente is None:
                pendente = _caminho_do_diff(linha)
            else:
                trechos.append(TrechoDeDiff(pendente, _caminho_do_diff(linha)))
                pendente = None
        elif tipo == LINHA_DE_CONTEXTO:
            trechos[-1].lado_antigo.append(corpo)
            trechos[-1].lado_novo.append(corpo)
        elif tipo == LINHA_REMOVIDA:
            trechos[-1].lado_antigo.append(corpo)
            trechos[-1].removidas.append(corpo)
        elif tipo == LINHA_ACRESCENTADA:
            trechos[-1].lado_novo.append(corpo)
        elif tipo == LINHA_FORA:
            fora.append(linha)
    return fora, trechos


def eh_arquivo_de_patch(nome: str) -> bool:
    return nome.startswith(PASTA_DE_PATCHES) and nome.endswith(EXTENSAO_DE_PATCH)


LINHAS_ORIGINAIS_DO_PATCH = frozenset(
    {LINHA_DE_CONTEXTO, LINHA_REMOVIDA, LINHA_DE_CABECALHO_DE_TRECHO}
)


def linhas_proprias(nome: str, conteudo: str) -> list[tuple[int, str]]:
    """Linhas escritas pelo projeto, numeradas. Num arquivo de patch, as de contexto, as removidas
    e o cabeçalho @@ (que repete a assinatura da função original) são código de terceiros e ficam
    de fora; contam as acrescentadas e o texto do patch fora dos trechos."""
    if not eh_arquivo_de_patch(nome):
        return list(enumerate(conteudo.splitlines(), start=1))
    return [
        (numero, linha)
        for numero, tipo, linha in classificar_linhas_do_diff(conteudo)
        if tipo not in LINHAS_ORIGINAIS_DO_PATCH
    ]


def _sem_decoracao(linhas: list[str]) -> str:
    return " ".join(
        " ".join(_DECORACAO_DE_COMENTARIO.sub("", linha).split()) for linha in linhas
    ).strip()


def _tem_licenca_proibida(conteudo: str) -> bool:
    return any(p.search(conteudo) for p in LICENCA_PROIBIDA)


def _lado_com_gplv2_classpath(linhas: list[str], original_designado: bool) -> bool:
    """Um lado do diff sem texto de GPL passa. Com texto, só se for o cabeçalho do OpenJDK: toda
    menção é à GPL versão 2, sem SPDX nem MODULE_LICENSE, e o arquivo é designado para a Classpath
    Exception, no próprio diff ou, quando o contexto do diff mostra só parte do cabeçalho, no
    arquivo original."""
    bruto = "\n".join(linhas)
    if not _tem_licenca_proibida(bruto):
        return True
    if any(p.search(bruto) for p in LICENCA_PROIBIDA[1:]):
        return False
    normalizado = _sem_decoracao(linhas)
    if len(LICENCA_PROIBIDA[0].findall(normalizado)) != len(GPL_SIMPLES.findall(normalizado)):
        return False
    return original_designado or bool(DESIGNACAO_CLASSPATH.search(normalizado))


def designado_para_classpath(conteudo: str) -> bool:
    return bool(DESIGNACAO_CLASSPATH.search(_sem_decoracao(conteudo.splitlines())))


def _sob_ojluni(caminho: str, prefixo: str) -> bool:
    return caminho == "/dev/null" or caminho.startswith(prefixo + PASTA_DO_OJLUNI)


def patch_do_ojluni_aceito(nome: str, conteudo: str, original: Callable[[str], str | None]) -> bool:
    """Exceção do portão P1 (ADR 0002): o cabeçalho da GPLv2 com Classpath Exception é aceito só
    num arquivo .patch de patches/libcore/, dentro do diff de um arquivo sob ojluni/. Texto de GPL
    no cabeçalho do patch, no diff de outro arquivo ou sem a Classpath Exception continua barrado.
    `original` devolve o conteúdo de um arquivo do libcore baixado (caminho relativo à raiz do
    projeto libcore), ou None se não existir."""
    if not (nome.startswith(PASTA_DE_PATCHES_DO_LIBCORE) and nome.endswith(EXTENSAO_DE_PATCH)):
        return False
    fora, trechos = ler_diff(conteudo)
    if not trechos or _tem_licenca_proibida("\n".join(fora)):
        return False
    for trecho in trechos:
        lados = "\n".join(trecho.lado_antigo + trecho.lado_novo)
        if not _tem_licenca_proibida(lados):
            continue
        if (trecho.antes, trecho.depois) == ("/dev/null", "/dev/null") or not (
            _sob_ojluni(trecho.antes, "a/") and _sob_ojluni(trecho.depois, "b/")
        ):
            return False
        anterior = None if trecho.antes == "/dev/null" else original(trecho.antes[2:])
        antigo_designado = anterior is not None and designado_para_classpath(anterior)
        designacao_removida = any(
            "designates" in linha or "Classpath" in linha for linha in trecho.removidas
        )
        if not (
            _lado_com_gplv2_classpath(trecho.lado_antigo, antigo_designado)
            and _lado_com_gplv2_classpath(
                trecho.lado_novo, antigo_designado and not designacao_removida
            )
        ):
            return False
    return True


def leitor_do_libcore(arvore: Arvore) -> Callable[[str], str | None]:
    pasta = (
        arvore.raiz
        / "fontes"
        / carregar_registro_de_fontes(arvore).get("aosp", {}).get("pasta", "aosp")
        / "libcore"
    )

    def ler(relativo: str) -> str | None:
        caminho = (pasta / relativo).resolve()
        if pasta.resolve() not in caminho.parents or not caminho.is_file():
            return None
        return caminho.read_text(errors="replace")

    return ler


def eh_texto_de_licenca_aceito(nome: str, dados: bytes) -> bool:
    return TEXTOS_DE_LICENCA.get(nome) == hashlib.sha256(dados).hexdigest()


def regra_licenca_proibida(arvore: Arvore, arquivos: list[str]) -> list[str]:
    original = leitor_do_libcore(arvore)
    problemas = []
    for nome in arquivos:
        if nome.startswith("docs/"):
            continue
        dados = arvore.ler(nome)
        if eh_binario(dados) or eh_texto_de_licenca_aceito(nome, dados):
            continue
        conteudo = texto(dados)
        if _tem_licenca_proibida(conteudo) and not patch_do_ojluni_aceito(nome, conteudo, original):
            problemas.append(f"{nome}: texto ou marcador de licença GPL, LGPL ou AGPL")
    return problemas


def regra_aviso_de_licenca(arvore: Arvore, arquivos: list[str]) -> list[str]:
    """Os textos de licença são os oficiais, e cada arquivo de código tem o aviso dela ou
    o da licença de origem (scripts/avisos_de_licenca.py)."""
    problemas = [
        f"{nome}: sem o aviso de licença: rode scripts/avisos_de_licenca.py --gravar"
        for nome in avisos_de_licenca.sem_aviso(arvore.ler, arquivos)
    ]
    problemas += [
        f"{nome}: ausente ou diferente do texto oficial da licença"
        for nome in TEXTOS_DE_LICENCA
        if nome not in arquivos or not eh_texto_de_licenca_aceito(nome, arvore.ler(nome))
    ]
    notice = texto(arvore.ler("NOTICE")) if "NOTICE" in arquivos else ""
    problemas += [
        f"NOTICE: não cita {caminho}, que é adaptado de outro projeto"
        for caminho in avisos_de_licenca.ADAPTADOS
        if f"`{caminho}`" not in notice
    ]
    return problemas


def sha256_de(caminho: Path) -> str:
    resumo = hashlib.sha256()
    with caminho.open("rb") as arquivo:
        for bloco in iter(lambda: arquivo.read(1 << 20), b""):
            resumo.update(bloco)
    return resumo.hexdigest()


def carregar_registro_de_fontes(arvore: Arvore) -> dict:
    caminho = arvore.conteudo / "fontes.json"
    if not caminho.is_file():
        return {"binarios": [], "aosp": {"projetos": []}}
    return json.loads(caminho.read_text())


def regra_fontes(arvore: Arvore, avisos: list[str]) -> list[str]:
    registro = carregar_registro_de_fontes(arvore)
    fontes = arvore.raiz / "fontes"
    problemas = []
    binarios = {}
    for entrada in registro.get("binarios", []):
        faltando = [
            campo
            for campo in ("caminho", "origem", "sha256", "licenca", "redistribuicao")
            if not str(entrada.get(campo, "")).strip()
        ]
        if faltando:
            problemas.append(
                f"fontes.json: binário {entrada.get('caminho', '?')} sem {', '.join(faltando)}"
            )
        caminho_do_binario = entrada.get("caminho", "")
        aceito = BINARIOS_COM_PARTES_LGPL_E_MPL.get(caminho_do_binario)
        if LICENCA_RECIPROCA.search(str(entrada.get("licenca", ""))) and (
            aceito is None or aceito != entrada.get("sha256")
        ):
            problemas.append(
                f"fontes.json: binário {caminho_do_binario} com GPL, LGPL ou MPL na licença; a "
                "exceção do G1 é só do pacote do CEF registrado em scripts/guardrails.py"
            )
        binarios[caminho_do_binario] = entrada
    aosp = registro.get("aosp", {})
    projetos = {p["caminho"]: p for p in aosp.get("projetos", [])}
    pasta_aosp = aosp.get("pasta", "aosp")
    repositorios = {}
    for entrada in registro.get("repositorios", []):
        faltando = [
            campo for campo in CAMPOS_DE_REPOSITORIO if not str(entrada.get(campo, "")).strip()
        ]
        if faltando:
            problemas.append(
                f"fontes.json: repositório {entrada.get('caminho', '?')} sem {', '.join(faltando)}"
            )
        repositorios[entrada.get("caminho", "")] = entrada

    if fontes.is_dir():
        for caminho in arquivos_fora_dos_projetos(fontes, {pasta_aosp, *repositorios}):
            relativo = caminho.relative_to(fontes).as_posix()
            entrada = binarios.get(relativo)
            if entrada is None:
                problemas.append(f"fontes/{relativo}: binário sem registro em fontes.json")
            elif sha256_de(caminho) != entrada.get("sha256"):
                problemas.append(f"fontes/{relativo}: SHA-256 diferente do registrado")
        problemas += _problemas_de_projetos_aosp(fontes / pasta_aosp, projetos)
        for relativo, entrada in sorted(repositorios.items()):
            pasta = fontes / relativo
            if relativo and pasta.is_dir():
                obtido = commit_do_projeto(pasta)
                if obtido != entrada.get("commit"):
                    problemas.append(
                        f"fontes/{relativo} está em {obtido}, registrado {entrada.get('commit')}"
                    )

    for relativo in sorted(binarios):
        if relativo and not (fontes / relativo).is_file():
            avisos.append(f"fontes/{relativo} registrado e ainda não baixado")
    for relativo in sorted(projetos):
        if not (fontes / pasta_aosp / relativo).is_dir():
            avisos.append(f"fontes/{pasta_aosp}/{relativo} registrado e ainda não baixado")
    for relativo in sorted(repositorios):
        if relativo and not (fontes / relativo).is_dir():
            avisos.append(f"fontes/{relativo} registrado e ainda não baixado")
    return problemas


def arquivos_fora_dos_projetos(fontes: Path, projetos: set[str]) -> list[Path]:
    """Arquivos de fontes/ que não estão dentro de um projeto git registrado (a pasta do AOSP ou
    um repositório da seção "repositorios" de fontes.json)."""
    encontrados = []
    for atual, pastas, arquivos in os.walk(fontes):
        relativo = Path(atual).relative_to(fontes)
        for pasta in list(pastas):
            if (relativo / pasta).as_posix() in projetos:
                pastas.remove(pasta)
        pastas.sort()
        encontrados += [Path(atual) / a for a in sorted(arquivos) if a != ".DS_Store"]
    return encontrados


def _problemas_de_projetos_aosp(pasta: Path, projetos: dict[str, dict]) -> list[str]:
    if not pasta.is_dir():
        return []
    problemas = []
    prefixos = {"/".join(p.split("/")[:i]) for p in projetos for i in range(1, p.count("/") + 1)}
    pendentes = [pasta]
    while pendentes:
        atual = pendentes.pop()
        for item in sorted(atual.iterdir()):
            relativo = item.relative_to(pasta).as_posix()
            if item.name == ".DS_Store":
                continue
            if relativo in projetos:
                esperado = projetos[relativo]["commit"]
                obtido = commit_do_projeto(item)
                if obtido != esperado:
                    problemas.append(
                        f"fontes/aosp/{relativo} está em {obtido}, registrado {esperado}"
                    )
            elif relativo in prefixos and item.is_dir():
                pendentes.append(item)
            else:
                problemas.append(f"fontes/aosp/{relativo}: projeto sem registro em fontes.json")
    return problemas


def ajuste_do_git(raiz: Path, nome: str) -> str:
    """Um valor da configuração local do git. O clone de quem mantém o projeto é o que tem
    `apkruntime.conta` (scripts/conferir_envio.py)."""
    return subprocess.run(
        ["git", "-C", str(raiz), "config", "--local", "--get", nome],
        capture_output=True,
        text=True,
        check=False,
    ).stdout.strip()


def regra_remoto(raiz: Path, avisos: list[str]) -> list[str]:
    if not ajuste_do_git(raiz, "apkruntime.conta"):
        avisos.append("G2: o remoto só é conferido no clone de quem mantém o projeto")
        return []
    aceito = ajuste_do_git(raiz, "apkruntime.remoto")
    # Sem `git remote get-url`, que aplica os `insteadOf`: o que vale é o endereço escrito.
    listados = subprocess.run(
        ["git", "-C", str(raiz), "config", "--get-regexp", r"^remote\..*\.(push)?url$"],
        capture_output=True,
        text=True,
        check=False,
    ).stdout.splitlines()
    return [
        f"remoto que não é o do projeto: {chave}"
        for chave, _, endereco in (linha.partition(" ") for linha in listados)
        if endereco != aceito
    ]


def eh_script_shell(nome: str, dados: bytes) -> bool:
    if nome.endswith((".sh", ".bash")):
        return True
    primeira = dados.split(b"\n", 1)[0]
    return bool(re.match(rb"#!\s*(/usr/bin/env\s+)?(/bin/)?(ba)?sh\b", primeira))


def linhas_logicas(conteudo: str) -> list[tuple[int, str]]:
    """Junta as linhas terminadas em barra invertida, guardando o número da primeira."""
    logicas = []
    inicio, partes = 0, []
    for numero, linha in enumerate(conteudo.splitlines(), start=1):
        sem_comentario = re.sub(r"(^|\s)#.*$", "", linha)
        if not partes:
            inicio = numero
        if sem_comentario.rstrip().endswith("\\"):
            partes.append(sem_comentario.rstrip()[:-1])
            continue
        partes.append(sem_comentario)
        logicas.append((inicio, " ".join(partes)))
        partes = []
    if partes:
        logicas.append((inicio, " ".join(partes)))
    return logicas


def chamadas_sem_limite(conteudo: str) -> list[tuple[int, str]]:
    encontradas = []
    for numero, linha in linhas_logicas(conteudo):
        codigo = re.sub(r"'[^']*'", "''", linha)
        for ocorrencia in CHAMADA_SEM_LIMITE.finditer(codigo):
            encontradas.append((numero, ocorrencia.group(1) or ocorrencia.group(2)))
    return encontradas


def regra_limites_nos_scripts(arvore: Arvore, arquivos: list[str]) -> list[str]:
    problemas = []
    for nome in arquivos:
        if nome.startswith(PASTA_DE_TERCEIROS):
            continue
        dados = arvore.ler(nome)
        if eh_binario(dados) or not eh_script_shell(nome, dados):
            continue
        for numero, ferramenta in chamadas_sem_limite(texto(dados)):
            problemas.append(f"{nome}:{numero}: '{ferramenta}' chamado sem passar por limitado")
    return problemas


def eh_apk(nome: str, dados: bytes) -> bool:
    if Path(nome).suffix.lower() in EXTENSOES_DE_APK:
        return True
    if not dados.startswith(b"PK\x03\x04"):
        return False
    try:
        with zipfile.ZipFile(io.BytesIO(dados)) as arquivo:
            nomes = set(arquivo.namelist())
    except zipfile.BadZipFile:
        return False
    return "AndroidManifest.xml" in nomes and any(n.endswith(".dex") for n in nomes)


def regra_apks(arvore: Arvore, arquivos: list[str]) -> list[str]:
    return [f"{n}: APK versionado" for n in arquivos if eh_apk(n, arvore.ler(n))]


def regra_binarios_em_apps(arquivos: list[str]) -> list[str]:
    return [
        f"{n}: binário versionado em apps/ (os apps são compilados do fonte para saida/)"
        for n in arquivos
        if n.startswith("apps/") and Path(n).suffix.lower() in EXTENSOES_BINARIAS_EM_APPS
    ]


def crates_do_workspace(arvore: Arvore, arquivos: list[str]) -> list[str]:
    return sorted(
        {n.split("/")[1] for n in arquivos if re.fullmatch(r"crates/[^/]+/Cargo\.toml", n)}
    )


def regra_unsafe(arvore: Arvore, arquivos: list[str]) -> list[str]:
    problemas = []
    raiz = arvore.conteudo / "Cargo.toml"
    if raiz.is_file():
        lints = secoes_toml(raiz.read_text()).get("workspace.lints.rust", {})
        if lints.get("unsafe_code") != '"forbid"':
            problemas.append('Cargo.toml: [workspace.lints.rust] precisa de unsafe_code = "forbid"')
    for crate in crates_do_workspace(arvore, arquivos):
        if crate in CRATES_COM_UNSAFE:
            continue
        secoes = secoes_toml((arvore.conteudo / "crates" / crate / "Cargo.toml").read_text())
        if secoes.get("lints", {}).get("workspace") != "true":
            problemas.append(
                f"crates/{crate}: só host, loader e shims podem usar unsafe; "
                "declare [lints] workspace = true"
            )
    return problemas


def nome_de_crate_de_api_do_so(nome: str) -> bool:
    return nome in CRATES_DE_API_DO_SO or nome.startswith(PREFIXOS_DE_API_DO_SO)


def regra_api_do_so(arvore: Arvore, arquivos: list[str], metadados: dict | None) -> list[str]:
    problemas = []
    if metadados is not None:
        membros = set(metadados["workspace_members"])
        for pacote in metadados["packages"]:
            if pacote["id"] not in membros or pacote["name"] == CRATE_DO_HOSPEDEIRO:
                continue
            for dependencia in pacote["dependencies"]:
                if nome_de_crate_de_api_do_so(dependencia["name"]):
                    problemas.append(
                        f"crate {pacote['name']} depende de {dependencia['name']}: "
                        "API do sistema operacional só na camada de hospedeiro (crate host)"
                    )
    for nome in arquivos:
        partes = nome.split("/")
        if len(partes) < 3 or partes[0] != "crates" or partes[1] == CRATE_DO_HOSPEDEIRO:
            continue
        if not nome.endswith(".rs"):
            continue
        conteudo = texto(arvore.ler(nome))
        for padrao, descricao in API_DO_SO_NO_FONTE:
            for ocorrencia in padrao.finditer(conteudo):
                linha = conteudo.count("\n", 0, ocorrencia.start()) + 1
                problemas.append(f"{nome}:{linha}: {descricao} fora da camada de hospedeiro")
    return problemas


def regra_marcadores(arvore: Arvore, arquivos: list[str]) -> list[str]:
    problemas = []
    for nome in arquivos:
        if (
            nome.startswith(PASTAS_DE_DOCUMENTACAO)
            or nome.startswith(PASTA_DE_TERCEIROS)
            or nome.endswith(".md")
        ):
            continue
        dados = arvore.ler(nome)
        if eh_binario(dados):
            continue
        for numero, linha in linhas_proprias(nome, texto(dados)):
            if MARCADORES_PROIBIDOS.search(linha):
                problemas.append(f"{nome}:{numero}: marcador de trabalho inacabado")
    return problemas


def _apagado(trecho: re.Match[str]) -> str:
    return re.sub(r"[^\n]", " ", trecho.group())


def ancoras_do_markdown(conteudo: str) -> set[str]:
    """As âncoras que o GitHub dá aos títulos; o título repetido ganha -1, -2 na ordem."""
    ancoras: set[str] = set()
    vistas: Counter[str] = Counter()
    for titulo in _TITULO.findall(_BLOCO_DE_CODIGO.sub(_apagado, conteudo)):
        visivel = _TEXTO_DE_LINK.sub(r"\1", titulo).lower().replace(" ", "-")
        ancora = "".join(
            c for c in visivel if c in "-_" or c.isalnum() or unicodedata.category(c)[0] == "M"
        )
        ancoras.add(f"{ancora}-{vistas[ancora]}" if vistas[ancora] else ancora)
        vistas[ancora] += 1
    return ancoras


def regra_links(arvore: Arvore, arquivos: list[str]) -> list[str]:
    """Todo link relativo das páginas públicas leva a um arquivo versionado e a uma seção dele."""
    destinos = set(arquivos)
    for nome in arquivos:
        destinos.update(str(pasta) for pasta in Path(nome).parents)
    problemas = []
    for nome in filter(PAGINAS_COM_LINKS_CONFERIDOS.fullmatch, arquivos):
        conteudo = _BLOCO_DE_CODIGO.sub(_apagado, texto(arvore.ler(nome)))
        conteudo = _CODIGO_NA_LINHA.sub(_apagado, conteudo)
        for ocorrencia in _DESTINO_DE_LINK.finditer(conteudo):
            destino = ocorrencia.group(1)
            if _ENDERECO_EXTERNO.match(destino):
                continue
            caminho, _, ancora = destino.partition("#")
            alvo = os.path.normpath(Path(nome).parent / caminho) if caminho else nome
            linha = conteudo.count("\n", 0, ocorrencia.start()) + 1
            if alvo not in destinos:
                problemas.append(
                    f"{nome}:{linha}: o link leva a um arquivo que não existe: {destino}"
                )
            elif (
                ancora
                and alvo.endswith(".md")
                and ancora not in ancoras_do_markdown(texto(arvore.ler(alvo)))
            ):
                problemas.append(
                    f"{nome}:{linha}: o link leva a uma seção que não existe: {destino}"
                )
    return problemas


def regra_gancho(raiz: Path) -> list[str]:
    resultado = subprocess.run(
        ["git", "-C", str(raiz), "config", "--get", "core.hooksPath"],
        capture_output=True,
        text=True,
        check=False,
    )
    caminho = resultado.stdout.strip()
    problemas = []
    if caminho != ".githooks":
        problemas.append(
            "gancho de commit desativado: rode git config core.hooksPath .githooks "
            f"(valor atual: {caminho or 'vazio'})"
        )
    gancho = raiz / ".githooks" / "pre-commit"
    if not (gancho.is_file() and os.access(gancho, os.X_OK)):
        problemas.append(".githooks/pre-commit ausente ou sem permissão de execução")
    return problemas


# ---------------------------------------------------------------- subcomandos


def executar_guardrails(arvore: Arvore, cache_gradle: Path | None) -> int:
    arquivos = arvore.arquivos()
    avisos: list[str] = []
    metadados = metadados_cargo(arvore) if (arvore.conteudo / "Cargo.toml").is_file() else None
    regras: list[tuple[str, Callable[[], list[str]]]] = [
        (
            "G1 licenças das dependências",
            lambda: regra_licencas_das_dependencias(arvore, metadados, cache_gradle, avisos),
        ),
        ("G1 licenças dos projetos do AOSP", lambda: regra_licencas_dos_projetos(arvore)),
        ("G1 third_party/ registrado em THIRD_PARTY.md", lambda: regra_terceiros(arvore, arquivos)),
        ("G1 dados embarcados só em third_party/", lambda: regra_dados_embarcados(arquivos)),
        ("G1 nenhum arquivo de licença proibida", lambda: regra_licenca_proibida(arvore, arquivos)),
        (
            "aviso de licença nos arquivos de código (ADR 0048)",
            lambda: regra_aviso_de_licenca(arvore, arquivos),
        ),
        (
            "G1/G2 binários e projetos em fontes/ registrados e conferidos",
            lambda: regra_fontes(arvore, avisos),
        ),
        ("G2 só o remoto do projeto", lambda: regra_remoto(arvore.raiz, avisos)),
        (
            "G3 build e teste passam por limitado",
            lambda: regra_limites_nos_scripts(arvore, arquivos),
        ),
        ("G4 nenhum APK versionado", lambda: regra_apks(arvore, arquivos)),
        ("G4 apps/ só com fonte", lambda: regra_binarios_em_apps(arquivos)),
        ("G6 unsafe só em host, loader e shims", lambda: regra_unsafe(arvore, arquivos)),
        (
            "G7 API do sistema só na camada de hospedeiro",
            lambda: regra_api_do_so(arvore, arquivos, metadados),
        ),
        ("G9 sem marcador de trabalho inacabado", lambda: regra_marcadores(arvore, arquivos)),
        (
            "G9 ganchos do git ativos no clone de quem mantém o projeto",
            lambda: (
                regra_gancho(arvore.raiz) if ajuste_do_git(arvore.raiz, "apkruntime.conta") else []
            ),
        ),
        ("links internos do README e dos guias", lambda: regra_links(arvore, arquivos)),
        (
            "guias iguais em português e em inglês",
            lambda: guias_nas_duas_linguas.problemas(arvore.ler, arquivos),
        ),
    ]
    falhou = False
    for titulo, regra in regras:
        problemas = regra()
        if problemas:
            falhou = True
            print(f"FALHA {titulo}")
            for problema in problemas:
                print(f"      {problema}")
        else:
            print(f"ok    {titulo}")
    for aviso in avisos:
        print(f"info  {aviso}")
    return 1 if falhou else 0


def classificar(nome: str, dados: bytes) -> str | None:
    if nome.startswith((PASTA_DE_TERCEIROS, "patches/")):
        return None
    sufixo = Path(nome).suffix
    if sufixo in {".kt", ".kts"}:
        return "kotlin"
    if sufixo in {".c", ".cc", ".cpp", ".cxx", ".h", ".hpp"}:
        return "cpp"
    if sufixo == ".java":
        return "java"
    if sufixo == ".py":
        return "python"
    if not eh_binario(dados) and eh_script_shell(nome, dados):
        return "shell"
    return None


def executar_arquivos(arvore: Arvore, tipo: str) -> int:
    nomes = [n for n in arvore.arquivos() if classificar(n, arvore.ler(n)) == tipo]
    sys.stdout.write("".join(n + "\0" for n in nomes))
    return 0


def uso_de_disco_kb(caminho: Path) -> int:
    resultado = subprocess.run(
        ["du", "-sk", str(caminho)], capture_output=True, text=True, check=True
    )
    return int(resultado.stdout.split()[0])


def executar_disco(raiz: Path, teto_gb: float) -> int:
    itens = sorted(raiz.iterdir(), key=lambda p: p.name)
    tamanhos = [(item.name, uso_de_disco_kb(item)) for item in itens]
    total_kb = sum(t for _, t in tamanhos)
    print(f"{'pasta':<20} {'tamanho':>12}")
    for nome, kb in sorted(tamanhos, key=lambda t: -t[1]):
        if kb >= 1024:
            print(f"{nome:<20} {kb / 1024:>9.1f} MB")
    teto_kb = teto_gb * 1024 * 1024
    print(f"{'total':<20} {total_kb / 1024 / 1024:>9.2f} GB  (teto {teto_gb:g} GB)")
    if total_kb > teto_kb:
        print(f"FALHA G3 projeto acima do teto de disco: {total_kb / 1024 / 1024:.2f} GB")
        return 1
    print("ok    G3 projeto abaixo do teto de disco")
    return 0


@dataclass(frozen=True)
class Processo:
    pid: int
    ppid: int
    pgid: int
    inicio: float
    comando: str


def listar_processos(com_ambiente: bool) -> list[Processo]:
    opcoes = ["-E"] if com_ambiente else []
    listagem = subprocess.run(
        ["ps", "-A", *opcoes, "-ww", "-o", "pid=,ppid=,pgid=,lstart=,command="],
        capture_output=True,
        text=True,
        check=True,
        env={**os.environ, "LC_ALL": "C"},
    ).stdout
    processos = []
    for linha in listagem.splitlines():
        partes = linha.split(None, 8)
        if len(partes) < 9 or not all(p.isdigit() for p in partes[:3]):
            continue
        inicio = time.mktime(time.strptime(" ".join(partes[3:8]), "%a %b %d %H:%M:%S %Y"))
        processos.append(
            Processo(int(partes[0]), int(partes[1]), int(partes[2]), inicio, partes[8])
        )
    return processos


def ancestrais(pid: int, pais: dict[int, int]) -> set[int]:
    resultado = set()
    while pid in pais and pid not in resultado and pid > 1:
        resultado.add(pid)
        pid = pais[pid]
    return resultado


def processos_da_execucao(
    processos_com_ambiente: list[Processo], token: str, inicio: float, proprio_pid: int
) -> set[int]:
    """PIDs nascidos da execução: herdaram a marca no ambiente, ou estão no grupo de processos do
    verificador e começaram depois dele, e os descendentes desses. O grupo cobre os binários do
    sistema, cujo ambiente o macOS não deixa ler; os descendentes cobrem quem troca de grupo, como
    os compiladores que o ninja dispara. Ficam de fora o verificador, os ancestrais dele e os
    filhos diretos (o ps que gerou a listagem)."""
    marca = f"APK_RUNTIME_VERIFICACAO={token}"
    pais = {p.pid: p.ppid for p in processos_com_ambiente}
    grupos = {p.pid: p.pgid for p in processos_com_ambiente}
    grupo = grupos.get(proprio_pid)
    excluidos = ancestrais(proprio_pid, pais)
    excluidos |= {p.pid for p in processos_com_ambiente if p.ppid == proprio_pid}
    marcados = {
        p.pid
        for p in processos_com_ambiente
        if p.pid not in excluidos
        and (marca in p.comando or (p.pgid == grupo and p.inicio > inicio))
    }
    return {
        p.pid
        for p in processos_com_ambiente
        if p.pid not in excluidos and (ancestrais(p.pid, pais) & marcados)
    }


def executar_processos(token: str, inicio: float, espera_s: float) -> int:
    limite = time.monotonic() + espera_s
    while True:
        vivos_marcados = processos_da_execucao(
            listar_processos(com_ambiente=True), token, inicio, os.getpid()
        )
        if not vivos_marcados or time.monotonic() >= limite:
            break
        time.sleep(0.5)
    comandos = {p.pid: p.comando for p in listar_processos(com_ambiente=False)}
    vivos = sorted(pid for pid in vivos_marcados if pid in comandos)
    if vivos:
        print(f"FALHA G3 processos ainda vivos {espera_s:g} s depois da verificação:")
        for pid in vivos:
            print(f"      pid {pid}: {comandos[pid][:160]}")
        return 1
    print("ok    G3 nenhum processo da verificação ficou vivo")
    return 0


def main(argumentos: list[str] | None = None) -> int:
    analisador = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = analisador.add_subparsers(dest="comando", required=True)
    for nome in ("guardrails", "arquivos"):
        parser = sub.add_parser(nome)
        parser.add_argument("--raiz", type=Path, required=True)
        parser.add_argument("--conteudo", type=Path)
        parser.add_argument("--indice", action="store_true")
        if nome == "arquivos":
            parser.add_argument(
                "--tipo", choices=("shell", "python", "kotlin", "cpp", "java"), required=True
            )
        else:
            gradle = parser.add_mutually_exclusive_group(required=True)
            gradle.add_argument("--cache-gradle", type=Path)
            gradle.add_argument(
                "--sem-gradle",
                action="store_true",
                help="sem o cache de um build: não confere as licenças dos módulos Maven",
            )
    disco = sub.add_parser("disco")
    disco.add_argument("--raiz", type=Path, required=True)
    disco.add_argument("--teto-gb", type=float, required=True)
    processos = sub.add_parser("processos")
    processos.add_argument("--token", required=True)
    processos.add_argument("--inicio", type=float, required=True)
    processos.add_argument("--espera-s", type=float, default=10.0)
    opcoes = analisador.parse_args(argumentos)

    try:
        if opcoes.comando == "disco":
            return executar_disco(opcoes.raiz.resolve(), opcoes.teto_gb)
        if opcoes.comando == "processos":
            return executar_processos(opcoes.token, opcoes.inicio, opcoes.espera_s)
        arvore = Arvore(
            raiz=opcoes.raiz.resolve(),
            conteudo=(opcoes.conteudo or opcoes.raiz).resolve(),
            indice=opcoes.indice,
        )
        if opcoes.comando == "arquivos":
            return executar_arquivos(arvore, opcoes.tipo)
        return executar_guardrails(arvore, opcoes.cache_gradle)
    except ErroDeUso as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
