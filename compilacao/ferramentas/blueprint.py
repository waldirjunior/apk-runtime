# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Lê arquivos Android.bp do AOSP e devolve as propriedades de um módulo para um alvo.

Implementa o que o build do ART em macOS precisa da linguagem Blueprint: atribuição de variável
(`=` e `+=`, com escopo por arquivo), módulos, listas, mapas, concatenação com `+`, `select()` e
herança por `defaults`. As propriedades dependentes de alvo (`target`, `arch`, `multilib`,
`codegen` e a variante `static`/`shared`) são mescladas na ordem do Soong, para o alvo fixo deste
projeto: hospedeiro darwin arm64.

Uso como programa:

  blueprint.py cmake --raiz AOSP --arquivo art/libartbase/Android.bp [--arquivo ...] \\
      --modulo libartbase --variante static --prefixo artbase --saida arquivo.cmake
      propriedades do módulo em formato CMake, para compilacao/cmake/aosp.cmake

  blueprint.py arquivos --raiz AOSP --arquivo libcore/JavaLibrary.bp [--arquivo ...] \\
      --modulo core_oj_java_files [--modulo ...] --saida lista.txt
      arquivos de srcs dos módulos ou filegroups, um por linha, relativos à raiz
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Union

Valor = Union[str, int, bool, list, dict, None]

SISTEMA = "darwin"
ARQUITETURA = "arm64"
# Seções de `target` que valem para o hospedeiro darwin, na ordem em que o Soong as mescla.
SECOES_DE_ALVO = ("host", "not_windows", "darwin", "darwin_arm64", "host_darwin")
SECOES_DE_ARQUITETURA = ("arm64",)
SECOES_DE_MULTILIB = ("lib64", "first", "both")
# Módulos que repetem o nome de uma biblioteca só para gerar stubs de API do NDK ou do VNDK.
TIPOS_DE_STUB = frozenset({"ndk_library", "llndk_library", "ndk_headers"})

_TOKEN = re.compile(
    r"""
    (?P<espaco>\s+)
  | (?P<comentario>//[^\n]*|/\*.*?\*/)
  | (?P<texto>"(?:[^"\\]|\\.)*"|`[^`]*`)
  | (?P<numero>-?\d+)
  | (?P<nome>[A-Za-z_][A-Za-z0-9_]*)
  | (?P<mais_igual>\+=)
  | (?P<simbolo>[{}\[\](),:=+@])
""",
    re.S | re.X,
)


class ErroDeBlueprint(Exception):
    pass


@dataclass(frozen=True)
class Token:
    tipo: str
    valor: str
    linha: int


def tokens(conteudo: str, origem: str) -> list[Token]:
    resultado = []
    posicao = 0
    linha = 1
    while posicao < len(conteudo):
        achado = _TOKEN.match(conteudo, posicao)
        if achado is None:
            raise ErroDeBlueprint(f"{origem}:{linha}: caractere inesperado {conteudo[posicao]!r}")
        tipo = achado.lastgroup or ""
        valor = achado.group()
        if tipo not in ("espaco", "comentario"):
            resultado.append(Token(tipo, valor, linha))
        linha += valor.count("\n")
        posicao = achado.end()
    return resultado


@dataclass(frozen=True)
class Selecao:
    """Um `select(condições, {casos})`, avaliado só quando o contexto do alvo é conhecido."""

    condicoes: tuple[tuple[str, tuple[str, ...]], ...]
    casos: tuple[tuple[tuple[Any, ...], Any], ...]


@dataclass(frozen=True)
class Ligacao:
    """Nome ligado por `any @ nome` num caso de `select()`, substituído pelo valor casado."""

    nome: str


@dataclass(frozen=True)
class Soma:
    """Concatenação que envolve um `select()` ainda não avaliado."""

    partes: tuple[Any, ...]


@dataclass
class Modulo:
    tipo: str
    propriedades: dict[str, Any]
    arquivo: str


@dataclass
class Leitor:
    tokens: list[Token]
    origem: str
    variaveis: dict[str, Any] = field(default_factory=dict)
    posicao: int = 0

    def atual(self) -> Token | None:
        return self.tokens[self.posicao] if self.posicao < len(self.tokens) else None

    def consumir(self, valor: str | None = None, tipo: str | None = None) -> Token:
        token = self.atual()
        if token is None:
            raise ErroDeBlueprint(f"{self.origem}: fim inesperado do arquivo")
        if (valor is not None and token.valor != valor) or (
            tipo is not None and token.tipo != tipo
        ):
            esperado = valor or tipo
            raise ErroDeBlueprint(
                f"{self.origem}:{token.linha}: esperado {esperado!r}, encontrado {token.valor!r}"
            )
        self.posicao += 1
        return token

    def opcional(self, valor: str) -> bool:
        token = self.atual()
        if token is not None and token.valor == valor and token.tipo != "texto":
            self.posicao += 1
            return True
        return False

    def arquivo(self) -> list[Modulo]:
        modulos = []
        while self.atual() is not None:
            nome = self.consumir(tipo="nome")
            if self.opcional("="):
                self.variaveis[nome.valor] = self.expressao()
            elif self.opcional("+="):
                if nome.valor not in self.variaveis:
                    raise ErroDeBlueprint(
                        f"{self.origem}:{nome.linha}: += em variável indefinida {nome.valor}"
                    )
                self.variaveis[nome.valor] = somar(self.variaveis[nome.valor], self.expressao())
            else:
                modulos.append(Modulo(nome.valor, self.mapa(), self.origem))
        return modulos

    def mapa(self) -> dict[str, Any]:
        self.consumir("{")
        propriedades: dict[str, Any] = {}
        while not self.opcional("}"):
            chave = self.consumir()
            if chave.tipo not in ("nome", "texto"):
                raise ErroDeBlueprint(
                    f"{self.origem}:{chave.linha}: chave inválida {chave.valor!r}"
                )
            self.consumir(":")
            nome = texto_literal(chave.valor) if chave.tipo == "texto" else chave.valor
            propriedades[nome] = self.expressao()
            if not self.opcional(","):
                self.consumir("}")
                break
        return propriedades

    def expressao(self) -> Any:
        valor = self.termo()
        while self.opcional("+"):
            valor = somar(valor, self.termo())
        return valor

    def termo(self) -> Any:
        token = self.atual()
        if token is None:
            raise ErroDeBlueprint(f"{self.origem}: fim inesperado do arquivo")
        if token.tipo == "texto":
            self.posicao += 1
            return texto_literal(token.valor)
        if token.tipo == "numero":
            self.posicao += 1
            return int(token.valor)
        if token.valor == "[":
            return self.lista()
        if token.valor == "{":
            return self.mapa()
        if token.tipo == "nome":
            self.posicao += 1
            if token.valor in ("true", "false"):
                return token.valor == "true"
            if token.valor == "select":
                return self.selecao()
            if token.valor not in self.variaveis:
                raise ErroDeBlueprint(
                    f"{self.origem}:{token.linha}: variável indefinida {token.valor}"
                )
            return self.variaveis[token.valor]
        raise ErroDeBlueprint(f"{self.origem}:{token.linha}: termo inesperado {token.valor!r}")

    def lista(self) -> list[Any]:
        self.consumir("[")
        itens = []
        while not self.opcional("]"):
            itens.append(self.expressao())
            if not self.opcional(","):
                self.consumir("]")
                break
        return itens

    def chamada(self) -> tuple[str, tuple[str, ...]]:
        funcao = self.consumir(tipo="nome").valor
        self.consumir("(")
        argumentos = []
        while not self.opcional(")"):
            argumentos.append(texto_literal(self.consumir(tipo="texto").valor))
            if not self.opcional(","):
                self.consumir(")")
                break
        return funcao, tuple(argumentos)

    def selecao(self) -> Selecao:
        self.consumir("(")
        if self.opcional("("):
            condicoes = []
            while not self.opcional(")"):
                condicoes.append(self.chamada())
                if not self.opcional(","):
                    self.consumir(")")
                    break
        else:
            condicoes = [self.chamada()]
        self.consumir(",")
        self.consumir("{")
        casos = []
        while not self.opcional("}"):
            padrao = self.padrao()
            if len(condicoes) > 1 and not (isinstance(padrao, tuple) and padrao[0] == "tupla"):
                padrao = ("tupla", tuple([padrao] * len(condicoes)))
            self.consumir(":")
            ligados = _nomes_ligados(padrao)
            anteriores = {n: self.variaveis.get(n) for n in ligados}
            self.variaveis.update({n: Ligacao(n) for n in ligados})
            casos.append((padrao, self.expressao()))
            for nome, anterior in anteriores.items():
                if anterior is None:
                    del self.variaveis[nome]
                else:
                    self.variaveis[nome] = anterior
            if not self.opcional(","):
                self.consumir("}")
                break
        self.opcional(",")
        self.consumir(")")
        return Selecao(tuple(condicoes), tuple(casos))

    def padrao(self) -> tuple[Any, ...]:
        token = self.consumir()
        if token.tipo == "texto":
            return ("igual", texto_literal(token.valor))
        if token.valor in ("true", "false"):
            return ("igual", token.valor == "true")
        if token.valor == "default":
            return ("qualquer_ou_nada",)
        if token.valor == "unset":
            return ("ausente",)
        if token.valor == "any":
            if self.opcional("@"):
                return ("qualquer", self.consumir(tipo="nome").valor)
            return ("qualquer", None)
        if token.valor == "(":
            partes = []
            while not self.opcional(")"):
                partes.append(self.padrao())
                if not self.opcional(","):
                    self.consumir(")")
                    break
            return ("tupla", tuple(partes))
        raise ErroDeBlueprint(f"{self.origem}:{token.linha}: padrão inválido {token.valor!r}")


def _nomes_ligados(padrao: tuple[Any, ...]) -> list[str]:
    if padrao[0] == "qualquer" and padrao[1] is not None:
        return [padrao[1]]
    if padrao[0] == "tupla":
        return [n for p in padrao[1] for n in _nomes_ligados(p)]
    return []


def texto_literal(bruto: str) -> str:
    if bruto.startswith("`"):
        return bruto[1:-1]
    return json.loads(bruto)


def somar(esquerda: Any, direita: Any) -> Any:
    if isinstance(esquerda, (Selecao, Soma)) or isinstance(direita, (Selecao, Soma)):
        partes_e = esquerda.partes if isinstance(esquerda, Soma) else (esquerda,)
        partes_d = direita.partes if isinstance(direita, Soma) else (direita,)
        return Soma(partes_e + partes_d)
    if isinstance(esquerda, list) and isinstance(direita, list):
        return esquerda + direita
    if isinstance(esquerda, str) and isinstance(direita, str):
        return esquerda + direita
    if isinstance(esquerda, int) and isinstance(direita, int):
        return esquerda + direita
    if isinstance(esquerda, dict) and isinstance(direita, dict):
        return mesclar(esquerda, direita)
    raise ErroDeBlueprint(f"não sei somar {type(esquerda).__name__} e {type(direita).__name__}")


def mesclar(base: dict[str, Any], extra: dict[str, Any]) -> dict[str, Any]:
    """Mescla como o Soong mescla propriedades: listas concatenam, mapas mesclam por chave,
    escalares do segundo substituem os do primeiro."""
    resultado = dict(base)
    for chave, valor in extra.items():
        if chave in resultado:
            anterior = resultado[chave]
            if isinstance(anterior, dict) and isinstance(valor, dict):
                resultado[chave] = mesclar(anterior, valor)
            elif isinstance(anterior, list) and isinstance(valor, list):
                resultado[chave] = anterior + valor
            else:
                resultado[chave] = valor
        else:
            resultado[chave] = valor
    return resultado


@dataclass(frozen=True)
class Contexto:
    """Valores das funções de `select()` para o alvo. Variável de configuração do Soong não
    definida aqui conta como ausente."""

    configuracao: tuple[tuple[tuple[str, str], str], ...] = ()

    def valor(self, funcao: str, argumentos: tuple[str, ...]) -> Any:
        if funcao == "os":
            return SISTEMA
        if funcao == "arch":
            return ARQUITETURA
        if funcao == "soong_config_variable":
            return dict(self.configuracao).get(tuple(argumentos))  # type: ignore[arg-type]
        if funcao in ("release_flag", "product_variable", "variant"):
            return None
        raise ErroDeBlueprint(f"função de select desconhecida: {funcao}")


def _casa(padrao: tuple[Any, ...], valor: Any, ligacoes: dict[str, Any]) -> bool:
    tipo = padrao[0]
    if tipo == "qualquer_ou_nada":
        return True
    if tipo == "ausente":
        return valor is None
    if tipo == "qualquer":
        if valor is None:
            return False
        if padrao[1] is not None:
            ligacoes[padrao[1]] = valor
        return True
    if tipo == "igual":
        return valor == padrao[1]
    if tipo == "tupla":
        return len(padrao[1]) == len(valor) and all(
            _casa(p, v, ligacoes) for p, v in zip(padrao[1], valor)
        )
    raise ErroDeBlueprint(f"padrão desconhecido {padrao!r}")


def avaliar(valor: Any, contexto: Contexto) -> Any:
    """Resolve `select()` e somas pendentes, recursivamente."""
    if isinstance(valor, Selecao):
        valores = tuple(contexto.valor(f, a) for f, a in valor.condicoes)
        alvo: Any = valores if len(valores) > 1 else valores[0]
        for padrao, resultado in valor.casos:
            ligacoes: dict[str, Any] = {}
            if _casa(padrao, alvo, ligacoes):
                return avaliar(_substituir(resultado, ligacoes), contexto)
        return None
    if isinstance(valor, Soma):
        partes = [avaliar(p, contexto) for p in valor.partes]
        partes = [p for p in partes if p is not None]
        if not partes:
            return None
        acumulado = partes[0]
        for parte in partes[1:]:
            acumulado = somar(acumulado, parte)
        return acumulado
    if isinstance(valor, list):
        itens = [avaliar(v, contexto) for v in valor]
        return [i for i in itens if i is not None]
    if isinstance(valor, dict):
        return {
            k: v for k, v in ((k, avaliar(v, contexto)) for k, v in valor.items()) if v is not None
        }
    return valor


def _substituir(valor: Any, ligacoes: dict[str, Any]) -> Any:
    if not ligacoes:
        return valor
    if isinstance(valor, list):
        return [_substituir(v, ligacoes) for v in valor]
    if isinstance(valor, dict):
        return {k: _substituir(v, ligacoes) for k, v in valor.items()}
    if isinstance(valor, Ligacao):
        return ligacoes[valor.nome]
    return valor


@dataclass
class Projeto:
    """Os módulos de um conjunto de Android.bp, indexados por nome."""

    raiz: Path
    modulos: dict[str, Modulo] = field(default_factory=dict)

    def ler(self, relativo: str) -> None:
        caminho = self.raiz / relativo
        leitor = Leitor(tokens(caminho.read_text(), relativo), relativo)
        for modulo in leitor.arquivo():
            nome = modulo.propriedades.get("name")
            if not isinstance(nome, str):
                continue
            if nome in self.modulos and modulo.tipo in TIPOS_DE_STUB:
                continue
            self.modulos[nome] = modulo

    def modulo(self, nome: str) -> Modulo:
        if nome not in self.modulos:
            raise ErroDeBlueprint(f"módulo {nome} não está nos Android.bp lidos")
        return self.modulos[nome]

    def propriedades(self, nome: str, variante: str, contexto: Contexto) -> dict[str, Any]:
        """Propriedades do módulo para o alvo darwin arm64 e a variante pedida. Como no Soong, os
        `defaults` são aplicados antes das do próprio módulo, com as seções de alvo ainda
        separadas, e as seções que valem só se juntam no fim: as opções de alvo de todos vêm
        depois das gerais de todos."""
        return achatar(self._com_defaults(nome, contexto), variante)

    def _com_defaults(self, nome: str, contexto: Contexto) -> dict[str, Any]:
        proprias = avaliar(self.modulo(nome).propriedades, contexto)
        # Num módulo de tipo criado por soong_config_module_type: nenhuma variável do Soong está
        # definida, e de cada uma vale o ramo conditions_default.
        for variavel in proprias.pop("soong_config_variables", {}).values():
            proprias = mesclar(proprias, variavel.get("conditions_default", {}))
        acumulado: dict[str, Any] = {}
        for padrao in proprias.get("defaults", []):
            acumulado = mesclar(acumulado, self._com_defaults(padrao, contexto))
        acumulado = mesclar(acumulado, proprias)
        acumulado.pop("defaults", None)
        return acumulado

    def arquivos(self, nome: str, contexto: Contexto) -> list[str]:
        """Arquivos de `srcs` de um módulo ou filegroup, relativos à raiz, com as referências
        `:outro` resolvidas, os padrões (`*`, `**`) expandidos e `exclude_srcs` aplicado."""
        modulo = self.modulo(nome)
        propriedades = self.propriedades(nome, "static", contexto)
        base = Path(modulo.arquivo).parent
        incluidos: list[str] = []
        for fonte in propriedades.get("srcs", []):
            incluidos += self._expandir(fonte, base, contexto, nome)
        excluidos: set[str] = set()
        for fonte in propriedades.get("exclude_srcs", []):
            excluidos.update(self._expandir(fonte, base, contexto, nome))
        return sorted({a for a in incluidos if a not in excluidos})

    def fontes(self, nome: str, variante: str, contexto: Contexto) -> tuple[list[str], list[str]]:
        """Fontes de um módulo de compilação: arquivos relativos à raiz (filegroups e padrões
        expandidos, `exclude_srcs` aplicado) e as referências `:modulo` a módulos que geram
        fontes (genrule, gensrcs), na ordem em que aparecem."""
        modulo = self.modulo(nome)
        propriedades = self.propriedades(nome, variante, contexto)
        base = Path(modulo.arquivo).parent
        arquivos: list[str] = []
        referencias: list[str] = []
        for fonte in propriedades.get("srcs", []):
            if fonte.startswith(":") and self.modulo(fonte[1:].split("{")[0]).tipo != "filegroup":
                referencias.append(fonte[1:])
                continue
            arquivos += self._expandir(fonte, base, contexto, nome)
        excluidos: set[str] = set()
        for fonte in propriedades.get("exclude_srcs", []):
            excluidos.update(self._expandir(fonte, base, contexto, nome))
        vistos: set[str] = set()
        unicos = []
        for arquivo in arquivos:
            if arquivo not in excluidos and arquivo not in vistos:
                vistos.add(arquivo)
                unicos.append(arquivo)
        return unicos, referencias

    def _expandir(self, fonte: str, base: Path, contexto: Contexto, dono: str) -> list[str]:
        if fonte.startswith(":"):
            if "{" in fonte:
                raise ErroDeBlueprint(f"{dono}: saída com etiqueta não suportada: {fonte}")
            return self.arquivos(fonte[1:], contexto)
        if any(c in fonte for c in "*?["):
            encontrados = [
                c.relative_to(self.raiz).as_posix()
                for c in sorted((self.raiz / base).glob(fonte))
                if c.is_file()
            ]
            if not encontrados:
                raise ErroDeBlueprint(f"{dono}: o padrão {fonte} não encontrou arquivo em {base}")
            return encontrados
        caminho = (base / fonte).as_posix()
        if not (self.raiz / caminho).is_file():
            raise ErroDeBlueprint(f"{dono}: arquivo {caminho} não existe")
        return [caminho]


def achatar(propriedades: dict[str, Any], variante: str) -> dict[str, Any]:
    """Junta às propriedades gerais as seções que valem para o alvo e a variante."""
    base = {
        k: v
        for k, v in propriedades.items()
        if k not in ("target", "arch", "multilib", "codegen", "static", "shared")
    }
    secoes: list[dict[str, Any]] = []
    arquitetura = propriedades.get("arch", {})
    secoes += [arquitetura[s] for s in SECOES_DE_ARQUITETURA if s in arquitetura]
    multilib = propriedades.get("multilib", {})
    secoes += [multilib[s] for s in SECOES_DE_MULTILIB if s in multilib]
    alvo = propriedades.get("target", {})
    secoes += [alvo[s] for s in SECOES_DE_ALVO if s in alvo]
    codegen = propriedades.get("codegen", {})
    secoes += [codegen[s] for s in SECOES_DE_ARQUITETURA if s in codegen]
    if variante in propriedades:
        secoes.append(propriedades[variante])
    for secao in secoes:
        base = mesclar(base, achatar(secao, variante))
    return base


CAMPOS_PARA_CMAKE = (
    "cflags",
    "cppflags",
    "conlyflags",
    "asflags",
    "include_dirs",
    "local_include_dirs",
    "export_include_dirs",
    "export_system_include_dirs",
    "header_libs",
    "export_header_lib_headers",
    "static_libs",
    "whole_static_libs",
    "shared_libs",
    "generated_sources",
    "generated_headers",
    "c_std",
    "cpp_std",
    "rtti",
    "enabled",
)


CAMPOS_DE_OPCOES = frozenset({"cflags", "cppflags", "conlyflags", "asflags"})


# Propriedades que o build em CMake lê ou que não têm efeito no código compilado (metadados de
# empacotamento, visibilidade, testes, análise estática). As demais aparecem em
# <prefixo>_NAO_LIDAS, para que nenhuma falte em silêncio.
PROPRIEDADES_CONHECIDAS = frozenset(
    {
        *CAMPOS_PARA_CMAKE,
        "srcs",
        "exclude_srcs",
        "name",
        "defaults",
        "host_supported",
        "device_supported",
        "visibility",
        "defaults_visibility",
        "apex_available",
        "min_sdk_version",
        "sdk_version",
        "vendor_available",
        "product_available",
        "vendor_ramdisk_available",
        "ramdisk_available",
        "recovery_available",
        "native_bridge_supported",
        "double_loadable",
        "installable",
        "compile_multilib",
        "licenses",
        "default_applicable_licenses",
        "team",
        "tidy",
        "tidy_checks",
        "tidy_checks_as_errors",
        "tidy_flags",
        "tidy_disabled_srcs",
        "header_abi_checker",
        "stubs",
        "llndk",
        "test_for",
        "runtime_libs",
        "required",
        "afdo",
        "lto",
        "vndk",
        "bootstrap",
        "export_shared_lib_headers",
        "export_static_lib_headers",
        "export_generated_headers",
        "notice",
        "symbol_file",
        "unexported_symbols_list",
        "version_script",
        "strip",
        "pack_relocations",
        "use_version_lib",
    }
)


def para_cmake(
    prefixo: str,
    diretorio: str,
    propriedades: dict[str, Any],
    fontes: tuple[list[str], list[str]] = ([], []),
) -> str:
    linhas = [f'set({prefixo}_DIRETORIO "{diretorio}")']
    arquivos, referencias = fontes
    linhas.append(f"set({prefixo}_SRCS {' '.join(_cmake_texto(a) for a in arquivos)})")
    linhas.append(f"set({prefixo}_SRCS_GERADAS {' '.join(_cmake_texto(r) for r in referencias)})")
    nao_lidas = sorted(k for k in propriedades if k not in PROPRIEDADES_CONHECIDAS)
    linhas.append(f"set({prefixo}_NAO_LIDAS {' '.join(_cmake_texto(k) for k in nao_lidas)})")
    for campo in CAMPOS_PARA_CMAKE:
        valor = propriedades.get(campo)
        if valor is None:
            valores: list[str] = []
        elif isinstance(valor, list):
            valores = [str(v) for v in valor]
            if campo in CAMPOS_DE_OPCOES:
                # "-include stdio.h" vira dois argumentos. Opção com aspas vai inteira, com as
                # aspas, como o Soong a passa (NinjaAndShellEscapeList em cc/compiler.go):
                # "-DLOG_TAG=\"HWUI\"" define LOG_TAG como texto.
                valores = [
                    parte for v in valores for parte in ([v] if '"' in v or "'" in v else v.split())
                ]
        else:
            valores = [str(valor).lower() if isinstance(valor, bool) else str(valor)]
        itens = " ".join(_cmake_texto(v) for v in valores)
        linhas.append(f"set({prefixo}_{campo.upper()} {itens})")
    return "\n".join(linhas) + "\n"


def _cmake_texto(valor: str) -> str:
    return '"' + valor.replace("\\", "\\\\").replace('"', '\\"').replace("$", "\\$") + '"'


def main(argumentos: list[str] | None = None) -> int:
    analisador = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = analisador.add_subparsers(dest="comando", required=True)
    cmake = sub.add_parser("cmake", help="propriedades de um módulo em formato CMake")
    arquivos = sub.add_parser("arquivos", help="arquivos de srcs de um módulo ou filegroup")
    for parser in (cmake, arquivos):
        parser.add_argument("--raiz", type=Path, required=True)
        parser.add_argument("--arquivo", action="append", required=True)
        parser.add_argument("--modulo", action="append", required=True)
        parser.add_argument("--saida", type=Path, required=True)
    cmake.add_argument("--variante", choices=("static", "shared"), required=True)
    cmake.add_argument("--prefixo", required=True)
    opcoes = analisador.parse_args(argumentos)
    try:
        projeto = Projeto(opcoes.raiz)
        for arquivo in opcoes.arquivo:
            projeto.ler(arquivo)
        if opcoes.comando == "cmake":
            if len(opcoes.modulo) != 1:
                raise ErroDeBlueprint("cmake aceita um módulo só")
            modulo = opcoes.modulo[0]
            propriedades = projeto.propriedades(modulo, opcoes.variante, Contexto())
            diretorio = str(Path(projeto.modulo(modulo).arquivo).parent)
            fontes = projeto.fontes(modulo, opcoes.variante, Contexto())
            conteudo = para_cmake(opcoes.prefixo, diretorio, propriedades, fontes)
        else:
            lista: list[str] = []
            for modulo in opcoes.modulo:
                lista += projeto.arquivos(modulo, Contexto())
            conteudo = "".join(f"{a}\n" for a in sorted(set(lista)))
    except (ErroDeBlueprint, OSError) as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 2
    if not opcoes.saida.is_file() or opcoes.saida.read_text() != conteudo:
        opcoes.saida.parent.mkdir(parents=True, exist_ok=True)
        opcoes.saida.write_text(conteudo)
    return 0


if __name__ == "__main__":
    sys.exit(main())
