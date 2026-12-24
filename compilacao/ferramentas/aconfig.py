# SPDX-License-Identifier: Apache-2.0
# Adapted from the Android Open Source Project (build/make/tools/aconfig)
# and modified by the APK Runtime project; see NOTICE.

"""Gera o código das flags do `aconfig` com os valores fixos de uma cadeia de configurações de
release, sem o armazenamento de flags do Android.

No Android, o `aconfig` gera bibliotecas C++ e Java a partir das declarações (`*.aconfig`) e dos
valores da configuração de release (`build/release/aconfig/<release>/<pacote>/*.textproto`). Flags
de leitura e escrita são lidas em tempo de execução do armazenamento do aparelho; aqui não há esse
armazenamento, e todas devolvem o valor da configuração de release, que é o que o código gerado
pelo AOSP devolve quando o armazenamento não existe. A API gerada segue a do `aconfig`:

- C++: `<pacote_com_sublinhado>.h`, com `pacote::nome()` em C++ e `pacote_com_sublinhado_nome()`
  em C; flags de valor fixo também viram macro `PACOTE_NOME` e função `constexpr`.
- Java: `<pacote>/Flags.java`, com `FLAG_NOME` (o nome completo da flag) e `nomeEmCamelCase()`.

Uso:
  aconfig.py cc --declaracoes X.aconfig --valores DIR [--valores DIR...] --saida DIR
  aconfig.py java --declaracoes X.aconfig --valores DIR [--valores DIR...] --saida DIR
"""

from __future__ import annotations

import argparse
import re
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any

_TOKEN_TEXTPROTO = re.compile(
    r'\s+|#[^\n]*|(?P<texto>"(?:[^"\\]|\\.)*")|(?P<simbolo>[{}:])|(?P<palavra>[A-Za-z0-9_.\-]+)'
)


class ErroDeAconfig(Exception):
    pass


def ler_textproto(conteudo: str, origem: str) -> list[tuple[str, Any]]:
    """Lê o subconjunto de protobuf em texto usado pelo `aconfig`: campos escalares (`nome: valor`)
    e mensagens (`nome { ... }`). Devolve pares (campo, valor) na ordem do arquivo."""
    itens: list[tuple[str, str]] = []
    posicao = 0
    while posicao < len(conteudo):
        achado = _TOKEN_TEXTPROTO.match(conteudo, posicao)
        if achado is None:
            raise ErroDeAconfig(f"{origem}: caractere inesperado {conteudo[posicao]!r}")
        posicao = achado.end()
        if achado.group("texto"):
            itens.append(("texto", achado.group("texto")[1:-1].encode().decode("unicode_escape")))
        elif achado.group("simbolo"):
            itens.append(("simbolo", achado.group("simbolo")))
        elif achado.group("palavra"):
            itens.append(("palavra", achado.group("palavra")))
    resultado, fim = _mensagem(itens, 0, origem)
    if fim != len(itens):
        raise ErroDeAconfig(f"{origem}: '}}' sem par")
    return resultado


def _mensagem(
    itens: list[tuple[str, str]], i: int, origem: str
) -> tuple[list[tuple[str, Any]], int]:
    campos: list[tuple[str, Any]] = []
    while i < len(itens) and itens[i] != ("simbolo", "}"):
        tipo, nome = itens[i]
        if tipo != "palavra":
            raise ErroDeAconfig(f"{origem}: nome de campo esperado, encontrado {nome!r}")
        i += 1
        if i < len(itens) and itens[i] == ("simbolo", ":"):
            i += 1
            if i < len(itens) and itens[i] == ("simbolo", "{"):
                filho, i = _mensagem(itens, i + 1, origem)
                campos.append((nome, filho))
                i += 1
                continue
            if i >= len(itens):
                raise ErroDeAconfig(f"{origem}: valor ausente para {nome}")
            valor = itens[i][1]
            i += 1
            while itens[i - 1][0] == "texto" and i < len(itens) and itens[i][0] == "texto":
                valor += itens[i][1]
                i += 1
            campos.append((nome, valor))
        elif i < len(itens) and itens[i] == ("simbolo", "{"):
            filho, i = _mensagem(itens, i + 1, origem)
            if i >= len(itens):
                raise ErroDeAconfig(f"{origem}: mensagem {nome} sem '}}'")
            campos.append((nome, filho))
            i += 1
        else:
            raise ErroDeAconfig(f"{origem}: ':' ou '{{' esperado depois de {nome}")
    return campos, i


def _campo(campos: list[tuple[str, Any]], nome: str, padrao: Any = None) -> Any:
    for chave, valor in campos:
        if chave == nome:
            return valor
    return padrao


@dataclass(frozen=True)
class Flag:
    nome: str
    ativa: bool
    somente_leitura: bool
    fixa: bool


@dataclass(frozen=True)
class Pacote:
    nome: str
    flags: tuple[Flag, ...]
    origem_dos_valores: tuple[str, ...]


def carregar(declaracoes: Path, diretorios_de_valores: list[Path]) -> Pacote:
    """Lê as declarações e aplica os valores na ordem dada: o último diretório vence, como na
    herança de configurações de release (`inherits`)."""
    campos = ler_textproto(declaracoes.read_text(), str(declaracoes))
    pacote = _campo(campos, "package")
    if not pacote:
        raise ErroDeAconfig(f"{declaracoes}: sem package")
    declaradas = {}
    for chave, valor in campos:
        if chave != "flag":
            continue
        nome = _campo(valor, "name")
        fixa = _campo(valor, "is_fixed_read_only", "false") == "true"
        declaradas[nome] = {"ativa": False, "somente_leitura": fixa, "fixa": fixa}
    usados = []
    for diretorio in diretorios_de_valores:
        if not diretorio.is_dir():
            continue
        usados.append(str(diretorio))
        for arquivo in sorted(diretorio.glob("*.textproto")):
            for chave, valor in ler_textproto(arquivo.read_text(), str(arquivo)):
                if chave != "flag_value" or _campo(valor, "package") != pacote:
                    continue
                nome = _campo(valor, "name")
                if nome not in declaradas:
                    raise ErroDeAconfig(f"{arquivo}: valor para flag não declarada {pacote}.{nome}")
                declaradas[nome]["ativa"] = _campo(valor, "state") == "ENABLED"
                permissao = _campo(valor, "permission")
                if permissao is not None and not declaradas[nome]["fixa"]:
                    declaradas[nome]["somente_leitura"] = permissao == "READ_ONLY"
    flags = tuple(
        Flag(nome, d["ativa"], d["somente_leitura"], d["fixa"])
        for nome, d in sorted(declaradas.items())
    )
    return Pacote(pacote, flags, tuple(usados))


def _sublinhado(pacote: str) -> str:
    return pacote.replace(".", "_")


def _camel(nome: str) -> str:
    primeira, *resto = nome.split("_")
    return primeira + "".join(p[:1].upper() + p[1:] for p in resto)


def _cabecalho_de_origem(pacote: Pacote, comentario: str) -> str:
    origem = ", ".join(pacote.origem_dos_valores) or "nenhum diretório de valores"
    return (
        f"{comentario} Gerado por compilacao/ferramentas/aconfig.py para {pacote.nome}.\n"
        f"{comentario} Valores de: {origem}.\n"
    )


def gerar_cc(pacote: Pacote) -> tuple[str, str]:
    base = _sublinhado(pacote.nome)
    namespace = pacote.nome.replace(".", "::")
    h = [_cabecalho_de_origem(pacote, "//"), "#pragma once\n"]
    for flag in pacote.flags:
        if flag.fixa:
            h.append(f"#define {base.upper()}_{flag.nome.upper()} {str(flag.ativa).lower()}")
    h += ["", "#ifdef __cplusplus", 'extern "C" {', "#endif", ""]
    h += [f"bool {base}_{flag.nome}();" for flag in pacote.flags]
    h += ["", "#ifdef __cplusplus", "}", "", f"namespace {namespace} {{", ""]
    for flag in pacote.flags:
        valor = f"{base.upper()}_{flag.nome.upper()}" if flag.fixa else str(flag.ativa).lower()
        especificador = "constexpr inline" if flag.somente_leitura else "inline"
        h.append(f"{especificador} bool {flag.nome}() {{ return {valor}; }}")
    h += ["", f"}}  // namespace {namespace}", "#endif", ""]
    cc = [_cabecalho_de_origem(pacote, "//"), f'#include "{base}.h"', ""]
    cc += [f"bool {base}_{f.nome}() {{ return {namespace}::{f.nome}(); }}" for f in pacote.flags]
    return "\n".join(h), "\n".join(cc) + "\n"


def gerar_java(pacote: Pacote) -> str:
    linhas = [_cabecalho_de_origem(pacote, "//"), f"package {pacote.nome};", ""]
    linhas += ["/** Flags do pacote, com os valores fixos da configuração de release. */"]
    linhas += ["public final class Flags {", "  private Flags() {}", ""]
    for flag in pacote.flags:
        linhas.append(
            f'  public static final String FLAG_{flag.nome.upper()} = "{pacote.nome}.{flag.nome}";'
        )
    linhas.append("")
    for flag in pacote.flags:
        linhas += [
            f"  public static boolean {_camel(flag.nome)}() {{",
            f"    return {str(flag.ativa).lower()};",
            "  }",
            "",
        ]
    linhas[-1] = "}"
    return "\n".join(linhas) + "\n"


def _escrever_se_mudou(caminho: Path, conteudo: str) -> None:
    if caminho.is_file() and caminho.read_text() == conteudo:
        return
    caminho.parent.mkdir(parents=True, exist_ok=True)
    caminho.write_text(conteudo)


def main(argumentos: list[str] | None = None) -> int:
    analisador = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    analisador.add_argument("linguagem", choices=("cc", "java"))
    analisador.add_argument("--declaracoes", type=Path, required=True)
    analisador.add_argument("--valores", type=Path, action="append", default=[])
    analisador.add_argument("--saida", type=Path, required=True)
    opcoes = analisador.parse_args(argumentos)
    try:
        pacote = carregar(opcoes.declaracoes, opcoes.valores)
    except (ErroDeAconfig, OSError) as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 2
    if opcoes.linguagem == "cc":
        cabecalho, fonte = gerar_cc(pacote)
        base = _sublinhado(pacote.nome)
        _escrever_se_mudou(opcoes.saida / f"{base}.h", cabecalho)
        _escrever_se_mudou(opcoes.saida / f"{base}.cc", fonte)
    else:
        caminho = opcoes.saida / Path(*pacote.nome.split(".")) / "Flags.java"
        _escrever_se_mudou(caminho, gerar_java(pacote))
    return 0


if __name__ == "__main__":
    sys.exit(main())
