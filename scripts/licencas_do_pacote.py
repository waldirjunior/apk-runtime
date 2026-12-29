#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A licença e o aviso de cada arquivo de saida/pacote (docs/guardrails.md, G1; meta DI.11).

  licencas_do_pacote.py                    confere o pacote e o AVISOS.txt dele
  licencas_do_pacote.py --para-publicar    o mesmo, e falha se alguma peça espera decisão
  licencas_do_pacote.py --gerar            grava o AVISOS.txt e a LICENSE no pacote
  licencas_do_pacote.py --dmg VOLUME       confere o que o DMG acrescenta ao pacote

compilacao/licencas/pecas.json diz de que peças cada arquivo é feito, e a licença e o aviso de cada
peça. O que dá para tirar do build não se declara: `ninja:` são os projetos cujos fontes o ninja
registrou na ligação do binário, e `cargo:`, os crates que o cargo liga no pacote. O framework.jar e
o framework-res.apk são conferidos item a item contra compilacao/licencas/framework.tsv
(scripts/inventario_do_framework.py).

Falha, com o nome, se um arquivo não tem peça, se uma peça não tem licença aceita ou aviso, se o
build compilou algo sob licença que a peça não declara, se o framework tem item fora do inventário,
ou se sobra registro. O AVISOS.txt junta os avisos das peças e os que os próprios arquivos
compilados trazem."""

from __future__ import annotations

import argparse
import html
import json
import os
import re
import struct
import subprocess
import sys
import zipfile
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from fnmatch import fnmatchcase
from functools import cache
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import guardrails
import licencas_do_build as build

REGISTRO = Path("compilacao") / "licencas"
RUNTIME_NO_DMG = Path("APK Runtime.app") / "Contents" / "Resources" / "Runtime"
APACHE = "third_party/apksim/LICENSE"
SEM_AVISO_PROPRIO = "Copyright (C) The Android Open Source Project"
CLASSPATH = "GPL-2.0-only-WITH-Classpath-exception-2.0"
DOMINIO_PUBLICO = "domínio-público"
# As licenças fora da lista geral que o G1 aceita só para estas peças. A MPL do próprio projeto é a
# do ADR 0048.
SO_NESTAS_PECAS = {
    "apk-runtime": {"MPL-2.0"},
    "art": {CLASSPATH},
    "libcore": {CLASSPATH, "W3C-20021231"},
    "external/apache-xml": {"W3C-20021231"},
    "cef": {"LGPL-2.1-or-later", "MPL-2.0"},
    # O kotlin.math e o dicionário de japonês, por decisão de 2026-12-29.
    "kotlin-stdlib": {"BSL-1.0"},
    "external/icu": {"NAIST-2003"},
    **guardrails.LICENCAS_POR_PROJETO,
}
# Os nomes de licencas_do_build e do inventário, na forma do registro.
NO_REGISTRO = {
    build.CLASSPATH: CLASSPATH,
    "W3C": "W3C-20021231",
    "zlib": "Zlib",
    "libpng": "libpng-2.0",
    "domínio público": DOMINIO_PUBLICO,
}
BSD = re.compile(r"BSD-\d-Clause")
# Os crates por caminho do workspace são do projeto, e os do minikin, do AOSP.
CARGO_DO_MINIKIN = Path("compilacao") / "rust" / "minikin" / "Cargo.toml"
ALVO = "aarch64-apple-darwin"
AVISO_PROPRIO = re.compile(r"redistribution and use in source|permission is hereby granted", re.I)
_COMENTARIO = re.compile(r"/\*.*?\*/|(?:^[ \t]*(?://|#)[^\n]*(?:\n|$))+|<!--.*?-->", re.S | re.M)
_DECORACAO = re.compile(r"^[ \t]*(?:/\*+|\*/|\*|//+|#+|<!--|-->)?[ \t]?|[ \t]*\*+/[ \t]*$", re.M)
DO_D8 = re.compile(r"\$\$(?:External|Internal)Synthetic|-(?:IA|CC)$")
LINHA = "=" * 78
ABERTURA = """APK Runtime {commit}

O que há neste programa, de quem é e sob que licença. O código do APK Runtime está sob a MPL-2.0. O
resto continua sob a licença de cada projeto.

What is in this program, who made it and under which license. The code of the APK Runtime is under
the MPL-2.0. Everything else stays under the license of its own project.

Este projeto não é afiliado ao Google, à Apple nem aos autores dos apps que ele abre.
This project is not affiliated with Google, Apple or the makers of the apps it opens.
Android is a trademark of Google LLC.
"""


class ErroDeLicenca(Exception):
    pass


@dataclass
class Composicao:
    """O que o pacote tem: as peças de cada arquivo dele e os fontes compilados de cada peça."""

    arquivos: dict[str, list[str]] = field(default_factory=dict)
    fontes: dict[str, set[Path]] = field(default_factory=lambda: defaultdict(set))
    problemas: list[str] = field(default_factory=list)


@dataclass(frozen=True)
class Peca:
    nome: str
    licenca: str
    avisos: tuple[str, ...]
    origem: str = ""
    citacao: str = ""
    pendente: str = ""


# ------------------------------------------------------------------------------ o que o build ligou


class GrafoDoNinja:
    """Os fontes, com os cabeçalhos, que entram em cada binário de uma pasta de build."""

    def __init__(self, pasta: Path) -> None:
        if not (pasta / "build.ninja").is_file():
            raise ErroDeLicenca(f"{pasta} sem build: rode scripts/testar --compilacao")
        self.pasta = pasta
        self.entradas: dict[str, list[str]] = {}
        self.caminhos: dict[str, Path] = {}
        self.dependencias = self._dependencias()

    def _ninja(self, *argumentos: str) -> list[str]:
        # Com `-n`, o ninja lê o registro sem compactá-lo.
        comando = ["ninja", "-n", "-C", str(self.pasta), "-t", *argumentos]
        return subprocess.run(
            comando, check=True, capture_output=True, text=True
        ).stdout.splitlines()

    def _dependencias(self) -> dict[str, list[str]]:
        lidas: dict[str, list[str]] = {}
        atual: list[str] = []
        for linha in self._ninja("deps"):
            if linha.startswith(" "):
                atual.append(linha.strip())
            elif ": #deps" in linha:
                atual = lidas.setdefault(linha.partition(": #deps")[0], [])
        return lidas

    def _consultar(self, alvos: list[str]) -> None:
        """`-t query` de vários alvos: as entradas de cada um, sem as que só dão a ordem (`||`)."""
        atual, na_entrada = "", False
        for linha in self._ninja("query", *alvos):
            if not linha.startswith(" "):
                atual, na_entrada = linha.rstrip(":"), False
                self.entradas[atual] = []
            elif linha.startswith("  input:"):
                na_entrada = True
            elif linha.startswith("  outputs:"):
                na_entrada = False
            elif na_entrada and not linha.strip().startswith("|| "):
                self.entradas[atual].append(linha.strip().removeprefix("| "))

    def fontes(self, binario: str) -> set[Path]:
        vistos, pendentes = {binario}, [binario]
        fontes: set[str] = set()
        while pendentes:
            if novos := [p for p in pendentes if p not in self.entradas]:
                self._consultar(novos)
            proximos = []
            for alvo in pendentes:
                for entrada in self.entradas[alvo]:
                    # Outra biblioteca dinâmica é outro arquivo do pacote.
                    if entrada in vistos or entrada.endswith((".dylib", ".tbd")):
                        continue
                    vistos.add(entrada)
                    if entrada.endswith((".o", ".a")) and not Path(entrada).is_absolute():
                        proximos.append(entrada)
                    fontes.add(entrada)
                fontes.update(self.dependencias.get(alvo, ()))
            pendentes = proximos
        for fonte in fontes - self.caminhos.keys():
            self.caminhos[fonte] = Path(os.path.normpath(self.pasta / fonte))
        return {self.caminhos[fonte] for fonte in fontes}


def crates_ligados(metadados: dict, pacote: str) -> list[dict]:
    """Os crates de terceiros que entram no binário de um pacote: as dependências normais, sem as
    de build e de teste nem as macros, que só rodam na compilação."""
    pacotes = {p["id"]: p for p in metadados["packages"]}
    nos = {no["id"]: no for no in metadados["resolve"]["nodes"]}
    [raiz] = [i for i in metadados["workspace_members"] if pacotes[i]["name"] == pacote]
    vistos, pendentes = {raiz}, [raiz]
    while pendentes:
        for dependencia in nos[pendentes.pop()]["deps"]:
            alvo = dependencia["pkg"]
            normal = any(tipo["kind"] is None for tipo in dependencia["dep_kinds"])
            macro = any("proc-macro" in t["kind"] for t in pacotes[alvo]["targets"])
            if normal and not macro and alvo not in vistos:
                vistos.add(alvo)
                pendentes.append(alvo)
    de_fora = [pacotes[i] for i in vistos if pacotes[i].get("source")]
    return sorted(de_fora, key=lambda p: (p["name"], p["version"]))


@cache
def metadados_do_cargo(manifesto: Path) -> dict:
    comando = ["cargo", "metadata", "--format-version", "1", "--locked", "--offline"]
    comando += ["--filter-platform", ALVO, "--manifest-path", str(manifesto)]
    resultado = subprocess.run(comando, check=False, capture_output=True, text=True)
    if resultado.returncode:
        raise ErroDeLicenca(f"cargo metadata falhou: {resultado.stderr.strip()[-300:]}")
    return json.loads(resultado.stdout)


@cache
def crates_da_resolucao(manifesto: Path, pacote: str) -> frozenset[tuple[str, str]]:
    """O nome e a versão dos crates que o cargo usa quando compila só este pacote. O `metadata`
    junta as features que todos os pacotes pedem, e por ele o apk-runtime ligaria o AppKit, que é do
    host inteiro (scripts/empacotar)."""
    comando = ["cargo", "tree", "--locked", "--offline", "--edges", "normal", "--prefix", "none"]
    comando += ["--target", ALVO, "--manifest-path", str(manifesto), "--package", pacote]
    resultado = subprocess.run(comando, check=False, capture_output=True, text=True)
    if resultado.returncode:
        raise ErroDeLicenca(f"cargo tree falhou: {resultado.stderr.strip()[-300:]}")
    linhas = (linha.split() for linha in resultado.stdout.splitlines() if linha)
    return frozenset((nome, versao.removeprefix("v")) for nome, versao, *_ in linhas)


@cache
def pasta_do_rust() -> Path:
    saida = subprocess.run(["rustc", "--print", "sysroot"], check=True, capture_output=True)
    return Path(saida.stdout.decode().strip())


# --------------------------------------------------------------------------------- o framework.jar


def classes_do_dex(dados: bytes) -> list[str]:
    """Os nomes das classes que um DEX define (header_item, type_id_item e class_def_item)."""
    if dados[:4] != b"dex\n":
        raise ErroDeLicenca("não é um arquivo DEX")
    strings, tipos = struct.unpack_from("<I", dados, 60)[0], struct.unpack_from("<I", dados, 68)[0]
    quantas, inicio = struct.unpack_from("<II", dados, 96)
    nomes = []
    for i in range(quantas):
        tipo = struct.unpack_from("<I", dados, inicio + 32 * i)[0]
        texto = struct.unpack_from("<I", dados, tipos + 4 * tipo)[0]
        posicao = struct.unpack_from("<I", dados, strings + 4 * texto)[0]
        while dados[posicao] & 0x80:  # O tamanho, em uleb128.
            posicao += 1
        nomes.append(dados[posicao + 2 : dados.index(b"\0", posicao + 1) - 1].decode())
    return nomes


def itens_do_framework(pasta: Path) -> Counter[tuple[str, str]]:
    """Quantos itens há por (arquivo, pacote), na forma do inventário, sem as classes que o d8
    cria, que não têm fonte."""
    itens: Counter[tuple[str, str]] = Counter()
    with zipfile.ZipFile(pasta / "framework.jar") as jar:
        for nome in jar.namelist():
            if nome.endswith(".dex"):
                for classe in classes_do_dex(jar.read(nome)):
                    if not DO_D8.search(classe):
                        itens["framework.jar", classe.rpartition("/")[0] or "-"] += 1
            else:
                itens["framework.jar", nome.rpartition("/")[0] + "/*"] += 1
    with zipfile.ZipFile(pasta / "framework-res.apk") as apk:
        for nome in apk.namelist():
            itens["framework-res.apk", nome.rpartition("/")[0] or "-"] += 1
    return itens


def ler_inventario(tabela: Path) -> list[dict[str, str]]:
    cabecalho, *linhas = tabela.read_text(encoding="utf-8").splitlines()
    return [dict(zip(cabecalho.split("\t"), linha.split("\t"))) for linha in linhas]


def problemas_do_framework(pasta: Path, inventario: list[dict[str, str]]) -> list[str]:
    esperados: Counter[tuple[str, str]] = Counter()
    problemas = []
    for linha in inventario:
        esperados[linha["arquivo"], linha["pacote"]] += int(linha["itens"])
        licenca = " AND ".join(no_registro(x) for x in linha["licenca"].split(" AND "))
        if not aceita(licenca):
            onde = f"{linha['arquivo']}: {linha['pacote']} ({linha['projeto']})"
            problemas.append(f"{onde}: {linha['licenca']}, fora da lista do G1")
    achados = itens_do_framework(pasta)
    for chave in sorted(set(esperados) | set(achados)):
        if esperados[chave] != achados[chave]:
            problemas.append(
                f"{chave[0]}: {chave[1]} tem {achados[chave]} itens, e o inventário, "
                f"{esperados[chave]}: rode scripts/inventario_do_framework.py"
            )
    return problemas


# ------------------------------------------------------------------------- os avisos dos arquivos


def comentarios(conteudo: str) -> list[str]:
    """Os blocos de comentário de um fonte, sem a decoração."""
    return [_DECORACAO.sub("", bloco).strip() for bloco in _COMENTARIO.findall(conteudo)]


def avisos_proprios(conteudo: str) -> list[str]:
    """Os comentários que trazem uma licença por extenso, que pede para ir junto do binário."""
    if not AVISO_PROPRIO.search(conteudo):
        return []
    return [comentario for comentario in comentarios(conteudo) if AVISO_PROPRIO.search(comentario)]


# ----------------------------------------------------------------------------------- as licenças


def no_registro(licenca: str) -> str:
    return NO_REGISTRO.get(licenca, licenca)


def aceita(licenca: str, peca: str = "") -> bool:
    do_projeto = frozenset({DOMINIO_PUBLICO}) | frozenset(SO_NESTAS_PECAS.get(peca, ()))
    return guardrails.expressao_spdx_permitida(licenca, do_projeto)


def declara(peca: Peca, achada: str) -> bool:
    """Se a licença da peça cobre a que o cabeçalho de um fonte dela diz."""
    if achada == "BSD":
        return bool(BSD.search(peca.licenca))
    return no_registro(achada) in re.findall(r"[^\s()]+", peca.licenca)


class Conferencia:
    def __init__(self, raiz: Path, pacote: Path) -> None:
        self.raiz, self.pacote = raiz, pacote
        self.arvore = raiz / "saida" / "art" / "aosp"
        registro = json.loads((raiz / REGISTRO / "pecas.json").read_text(encoding="utf-8"))
        self.regras = [(r["caminho"], r["pecas"]) for r in registro["arquivos"]]
        self.pecas = {
            chave: Peca(**{**dados, "avisos": tuple(dados["avisos"])})
            for chave, dados in registro["pecas"].items()
        }
        self.registradas = frozenset(self.pecas)
        self.inventario = ler_inventario(raiz / REGISTRO / "framework.tsv")
        self.grafos: dict[str, GrafoDoNinja] = {}
        self.donas: dict[Path, str | None] = {}
        self.composicao = self._compor()

    # As peças de cada arquivo.

    def _compor(self) -> Composicao:
        composicao = Composicao()
        usadas = set()
        for caminho in sorted(self.pacote.rglob("*")):
            if caminho.is_dir() and not caminho.is_symlink():
                continue
            nome = caminho.relative_to(self.pacote).as_posix()
            regra = next((r for r in self.regras if fnmatchcase(nome, r[0])), None)
            if regra is None:
                composicao.problemas.append(f"{nome}: sem peça em {REGISTRO}/pecas.json")
                continue
            usadas.add(regra[0])
            pecas: set[str] = set()
            for item in regra[1]:
                tipo, _, resto = item.partition(":")
                if tipo == "ninja":
                    pecas |= self._do_ninja(resto, caminho.name, nome, composicao)
                elif tipo == "cargo":
                    pecas |= self._do_cargo(self.raiz / "Cargo.toml", resto)
                else:
                    pecas.add(item)
            composicao.arquivos[nome] = sorted(pecas)
        for fonte in self._do_javac():
            if (peca := self._peca_do_fonte(fonte)) is not None:
                composicao.fontes[peca].add(fonte)
        gerados = {"AVISOS.txt", "LICENSE"}
        for padrao, _ in self.regras:
            if padrao not in usadas | gerados:
                composicao.problemas.append(f"{padrao}: regra sem arquivo no pacote")
        return composicao

    def _do_ninja(self, qual: str, binario: str, nome: str, composicao: Composicao) -> set[str]:
        grafo = self.grafos.get(qual) or GrafoDoNinja(self.raiz / "saida" / qual / "build")
        self.grafos[qual] = grafo
        achadas = set()
        try:
            fontes = grafo.fontes(binario)
        except subprocess.CalledProcessError:  # O ninja não conhece o nome.
            fontes = set()
        for fonte in fontes:
            peca = self._peca_do_fonte(fonte)
            if peca == "minikin":
                achadas |= {"frameworks/minikin", "system/logging"}
                achadas |= self._do_cargo(self.raiz / CARGO_DO_MINIKIN, "minikin")
            elif peca is not None:
                achadas.add(peca)
                composicao.fontes[peca].add(fonte)
        if not achadas:
            composicao.problemas.append(f"{nome}: o ninja não registrou nenhum fonte dele")
        if "art" in achadas:
            achadas.add("art-darwin")
        return achadas

    def _peca_do_fonte(self, fonte: Path) -> str | None:
        """A peça de um arquivo que o ninja registrou, ou nada, se é do sistema ou gerado."""
        if fonte not in self.donas:
            self.donas[fonte] = self._achar_a_peca(fonte)
        return self.donas[fonte]

    def _achar_a_peca(self, fonte: Path) -> str | None:
        if self.arvore in fonte.parents:
            caminho = fonte.relative_to(self.arvore).as_posix()
            donas = [p for p in self.registradas if caminho.startswith(f"{p}/")]
            partes = caminho.split("/")
            return max(donas, key=len) if donas else "/".join(partes[: 1 + (len(partes) > 2)])
        if self.raiz not in fonte.parents:
            return None
        caminho = fonte.relative_to(self.raiz).as_posix()
        if caminho.endswith("/libminikin.a") and "/release/" in caminho:
            return "minikin"
        if caminho.startswith("saida/cef/pacote/"):
            return "cef"
        return None if caminho.startswith("saida/") else "apk-runtime"

    def _do_cargo(self, manifesto: Path, pacote: str) -> set[str]:
        achadas = {"rust-std"}
        usados = crates_da_resolucao(manifesto, pacote)
        for crate in crates_ligados(metadados_do_cargo(manifesto), pacote):
            if (crate["name"], crate["version"]) not in usados:
                continue
            chave = f"crate:{crate['name']} {crate['version']}"
            achadas.add(chave)
            self.pecas.setdefault(chave, self._peca_do_crate(crate))
        return achadas

    def _peca_do_crate(self, crate: dict) -> Peca:
        pasta = Path(crate["manifest_path"]).parent
        textos = sorted(
            p.name
            for p in pasta.iterdir()
            if re.match(r"(?i)licen[sc]e|copying|copyright|notice", p.name)
        )
        # Entre as licenças à escolha, a MIT, que é a mais curta; sem ela, todas.
        preferidos = [t for t in textos if re.search(r"(?i)mit|copyright|unicode", t)]
        escolhidos = preferidos if any("MIT" in t.upper() for t in preferidos) else textos
        if not textos and crate["repository"] == "https://github.com/madsmtm/objc2":
            avisos = (f"{REGISTRO}/textos/objc2.txt",)
        else:
            avisos = tuple(str(pasta / texto) for texto in escolhidos)
        return Peca(
            nome=f"{crate['name']} {crate['version']}",
            licenca=(crate["license"] or "").replace("/", " OR "),
            avisos=avisos,
            origem=crate["repository"] or f"https://crates.io/crates/{crate['name']}",
        )

    # O que se confere.

    def problemas(self) -> list[str]:
        problemas = list(self.composicao.problemas)
        usadas = {peca for pecas in self.composicao.arquivos.values() for peca in pecas}
        for chave in sorted(usadas):
            peca = self.pecas.get(chave)
            if peca is None:
                onde = next(n for n, p in self.composicao.arquivos.items() if chave in p)
                problemas.append(f"{onde}: {chave} sem licença em {REGISTRO}/pecas.json")
                continue
            if not aceita(peca.licenca, chave) and not peca.pendente:
                problemas.append(
                    f"{chave}: {peca.licenca or 'nenhuma licença'}, fora da lista do G1"
                )
            if not peca.avisos and "crate:" in chave:
                problemas.append(f"{chave}: sem o texto da licença")
            for aviso in peca.avisos:
                if not self._texto(aviso).strip():
                    problemas.append(f"{chave}: aviso ausente ou vazio: {aviso}")
            for fonte in sorted(self.composicao.fontes.get(chave, ())):
                problemas += self._do_cabecalho(chave, peca, fonte)
        for chave in sorted(self.registradas - usadas):
            problemas.append(f"{chave}: peça registrada que nenhum arquivo do pacote usa")
        problemas += self._do_boot_classpath()
        framework = self.pacote / "system" / "framework"
        problemas += problemas_do_framework(framework, self.inventario)
        return problemas

    def _do_cabecalho(self, chave: str, peca: Peca, fonte: Path) -> list[str]:
        if self.arvore not in fonte.parents or not fonte.is_file():
            return []
        with fonte.open("rb") as aberto:
            conteudo = aberto.read(build.LIDO).decode("utf-8", "replace").lower()
        achadas = build.restritas(conteudo) or build.gerais(conteudo)
        caminho = fonte.relative_to(self.arvore)
        return [
            f"{chave}: {caminho} está sob {achada}, que a peça não declara"
            for achada in sorted(achadas)
            if not declara(peca, achada)
        ]

    def _do_javac(self) -> set[Path]:
        """Os fontes do boot classpath, que o ninja não registra."""
        lista = self.raiz / "saida" / "art" / "boot-classpath" / "fontes.txt"
        return {Path(linha) for linha in lista.read_text(encoding="utf-8").splitlines() if linha}

    def _do_boot_classpath(self) -> list[str]:
        """Todo projeto que o javac compilou está entre as peças dos jars do boot classpath."""
        compiladas = {self._peca_do_fonte(fonte) for fonte in self._do_javac()} - {None}
        declaradas = {
            peca
            for nome, pecas in self.composicao.arquivos.items()
            if nome.startswith("apex/") and nome.endswith(".jar")
            for peca in pecas
        }
        return [
            f"apex/: o boot classpath compila {peca}, que nenhum jar dele declara"
            for peca in sorted(compiladas - declaradas)
        ]

    def pendentes(self) -> list[str]:
        usadas = {peca for pecas in self.composicao.arquivos.values() for peca in pecas}
        return [
            f"{self.pecas[chave].nome}: {self.pecas[chave].pendente}"
            for chave in sorted(usadas & set(self.pecas))
            if self.pecas[chave].pendente
        ]

    # O AVISOS.txt.

    def _texto(self, aviso: str) -> str:
        lugar, _, resto = aviso.partition(":")
        if lugar == "aosp":
            caminho = self.arvore / resto
        elif lugar == "rust":
            caminho = pasta_do_rust() / resto
        else:
            caminho = self.raiz / aviso
        if not caminho.is_file():
            return ""
        texto = caminho.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n")
        if caminho.suffix == ".html":
            texto = html.unescape(re.sub(r"<[^>]+>", " ", texto))
        linhas = (linha.rstrip() for linha in texto.splitlines())
        return re.sub(r"\n{3,}", "\n\n", "\n".join(linhas)).strip("\n") + "\n" if texto else ""

    def _textos_da_peca(self, chave: str) -> list[str]:
        peca = self.pecas[chave]
        textos = [self._texto(aviso) for aviso in peca.avisos]
        if not textos and "Apache-2.0" in peca.licenca:
            textos = [f"{SEM_AVISO_PROPRIO}\n", self._texto(APACHE)]
        for fonte in sorted(self.composicao.fontes.get(chave, ())):
            if self.arvore not in fonte.parents or not fonte.is_file():
                continue
            textos += avisos_proprios(fonte.read_text(encoding="utf-8", errors="replace"))
        if chave == "framework":
            textos += self._textos_do_framework()
        return textos

    def _textos_do_framework(self) -> list[str]:
        textos = []
        for projeto in sorted({linha["projeto"] for linha in self.inventario}):
            do_projeto = self.raiz / REGISTRO / "framework" / f"{projeto.replace('/', '_')}.txt"
            if do_projeto.is_file():
                textos.append(do_projeto.read_text(encoding="utf-8", errors="replace"))
            elif projeto in self.pecas:
                textos += [self._texto(aviso) for aviso in self.pecas[projeto].avisos]
        textos.append(self._texto(f"{REGISTRO}/textos/chromium.txt"))
        textos.append(self._texto(APACHE))
        return textos

    def avisos(self) -> str:
        commit = (self.pacote / "commit").read_text(encoding="utf-8").strip()
        usadas = sorted({p for pecas in self.composicao.arquivos.values() for p in pecas})
        nomes = {chave: self.pecas[chave].nome for chave in usadas}
        partes = [
            ABERTURA.format(commit=commit),
            "CITAÇÕES PEDIDAS PELAS LICENÇAS / REQUIRED STATEMENTS\n\n"
            + "\n\n".join(self.pecas[c].citacao for c in usadas if self.pecas[c].citacao)
            + "\n",
            "PEÇAS / COMPONENTS\n\n" + "\n".join(self._linha_da_peca(c) for c in usadas) + "\n",
            "ARQUIVOS / FILES\n\n"
            + "\n".join(
                f"{nome}\n    {', '.join(nomes[p] for p in pecas)}"
                for nome, pecas in self.composicao.arquivos.items()
                if nome not in ("AVISOS.txt", "LICENSE")
            )
            + "\n",
        ]
        donas: dict[str, list[str]] = {}
        como_esta: dict[str, str] = {}
        for chave in usadas:
            for texto in self._textos_da_peca(chave):
                igual = re.sub(r"\s+", " ", texto).strip()
                if igual:
                    como_esta.setdefault(igual, texto.strip("\n"))
                    quem = donas.setdefault(igual, [])
                    if nomes[chave] not in quem:
                        quem.append(nomes[chave])
        for igual, quem in donas.items():
            partes.append(f"{', '.join(quem)}\n\n{como_esta[igual]}\n")
        return f"\n{LINHA}\n\n".join(partes)

    def _linha_da_peca(self, chave: str) -> str:
        peca = self.pecas[chave]
        origem = peca.origem or f"https://android.googlesource.com/platform/{chave}"
        return f"{peca.nome}\n    {peca.licenca}\n    {origem}"


def problemas_do_dmg(raiz: Path, volume: Path) -> list[str]:
    """Todo arquivo do DMG fora do Runtime tem peça, e ela já está no AVISOS.txt do pacote."""
    registro = json.loads((raiz / REGISTRO / "pecas.json").read_text(encoding="utf-8"))
    regras = {regra["caminho"]: regra["pecas"] for regra in registro["dmg"]}
    runtime = volume / RUNTIME_NO_DMG
    achados = {
        caminho.relative_to(volume).as_posix()
        for caminho in volume.rglob("*")
        if (caminho.is_symlink() or not caminho.is_dir()) and runtime not in caminho.parents
    }
    avisos = (runtime / "AVISOS.txt").read_text(encoding="utf-8")
    declaradas = {peca for pecas in regras.values() for peca in pecas}
    return [
        *(f"{nome}: sem peça em {REGISTRO}/pecas.json" for nome in sorted(achados - set(regras))),
        *(f"{nome}: regra sem arquivo no DMG" for nome in sorted(set(regras) - achados)),
        *(
            f"{peca}: fora do AVISOS.txt do pacote"
            for peca in sorted(declaradas)
            if f"\n{registro['pecas'][peca]['nome']}\n" not in avisos
        ),
    ]


def gerar(raiz: Path, pacote: Path) -> None:
    (pacote / "LICENSE").write_bytes((raiz / "LICENSE").read_bytes())
    # Existe antes da composição, para constar dela.
    (pacote / "AVISOS.txt").touch()
    conferencia = Conferencia(raiz, pacote)
    faltam = conferencia.composicao.problemas + [
        f"{nome}: {peca} sem licença em {REGISTRO}/pecas.json"
        for nome, pecas in conferencia.composicao.arquivos.items()
        for peca in pecas
        if peca not in conferencia.pecas
    ]
    if faltam:
        raise ErroDeLicenca("\n      ".join(faltam))
    (pacote / "AVISOS.txt").write_text(conferencia.avisos(), encoding="utf-8")


def main(argumentos: list[str] | None = None) -> int:
    analisador = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    analisador.add_argument("--raiz", type=Path, default=Path(__file__).resolve().parent.parent)
    analisador.add_argument("--gerar", action="store_true")
    analisador.add_argument("--para-publicar", action="store_true")
    analisador.add_argument("--dmg", type=Path, metavar="VOLUME")
    opcoes = analisador.parse_args(argumentos)
    raiz = opcoes.raiz.resolve()
    if opcoes.dmg:
        problemas = problemas_do_dmg(raiz, opcoes.dmg)
        for problema in problemas:
            print(f"      {problema}", file=sys.stderr)
        return 1 if problemas else 0
    pacote = raiz / "saida" / "pacote"
    if not (pacote / "commit").is_file():
        print("ERRO: saida/pacote ausente: rode scripts/empacotar", file=sys.stderr)
        return 2
    try:
        if opcoes.gerar:
            gerar(raiz, pacote)
            tamanho = (pacote / "AVISOS.txt").stat().st_size
            print(f"avisos do pacote: AVISOS.txt, {tamanho / 1000:.0f} kB")
            return 0
        conferencia = Conferencia(raiz, pacote)
        problemas = conferencia.problemas()
        gravado = pacote / "AVISOS.txt"
        if not problemas and (
            not gravado.is_file() or gravado.read_text(encoding="utf-8") != conferencia.avisos()
        ):
            problemas = ["AVISOS.txt: ausente ou velho: rode scripts/empacotar"]
    except ErroDeLicenca as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 1
    pendentes = conferencia.pendentes()
    for pendente in pendentes:
        print(f"info  espera decisão do dono do projeto: {pendente}")
    if opcoes.para_publicar:
        problemas += [f"decisão pendente: {pendente}" for pendente in pendentes]
    for problema in problemas:
        print(f"      {problema}")
    if problemas:
        print(f"FALHA G1 licença e aviso do pacote: {len(problemas)} problema(s)")
        return 1
    print(
        f"ok    G1 licença e aviso dos {len(conferencia.composicao.arquivos)} arquivos do pacote e "
        f"dos {sum(int(linha['itens']) for linha in conferencia.inventario)} itens do framework"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
