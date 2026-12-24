# SPDX-License-Identifier: Apache-2.0
# Adapted from the Android Open Source Project (system/tools/sysprop)
# and modified by the APK Runtime project; see NOTICE.

"""Gera a API C++ de um arquivo .sysprop do AOSP, como o gerador `sysprop_cpp` de
system/tools/sysprop (CppGen.cpp, na tag android-16.0.0_r4, lido no gitiles): um cabeçalho
`<arquivo>.sysprop.h` com uma função por propriedade no espaço de nomes do módulo, e o fonte que
lê a propriedade pelo libbase e a interpreta com as mesmas regras (booleano `1`/`true`/`0`/`false`
sem distinção de caixa, inteiros pelo `ParseInt`/`ParseUint`, real pelo `strtod` inteiro, texto
vazio como ausente). Propriedade gravável ganha a função que grava.

Cobre os tipos escalares (Boolean, Integer, Long, UInt, ULong, Double, String); enumerações e
listas falham com o nome, até que um módulo do build as peça.

Uso: sysprop.py <arquivo.sysprop> <pasta do cabeçalho> <fonte .cpp de saída>
"""

from __future__ import annotations

import re
import sys
from dataclasses import dataclass
from pathlib import Path

TIPOS = {
    "Boolean": "bool",
    "Integer": "std::int32_t",
    "Long": "std::int64_t",
    "UInt": "std::uint32_t",
    "ULong": "std::uint64_t",
    "Double": "double",
    "String": "std::string",
}
ACESSOS = frozenset({"Readonly", "ReadWrite", "Writeonce"})
_SIMBOLO = re.compile(r'\s*(?:(#[^\n]*)|([{}:])|("(?:[^"\\]|\\.)*")|([A-Za-z0-9_.\-]+))')


class ErroDeSysprop(Exception):
    pass


@dataclass(frozen=True)
class Propriedade:
    api: str
    tipo: str
    nome: str
    acesso: str
    legada: str | None


def _simbolos(texto: str) -> list[str]:
    simbolos = []
    posicao = 0
    while posicao < len(texto):
        if texto[posicao:].strip() == "":
            break
        achado = _SIMBOLO.match(texto, posicao)
        if not achado or achado.end() == posicao:
            raise ErroDeSysprop(f"símbolo inesperado na posição {posicao}")
        posicao = achado.end()
        comentario, pontuacao, texto_entre_aspas, palavra = achado.groups()
        if comentario is None:
            simbolos.append(pontuacao or texto_entre_aspas or palavra)
    return simbolos


def _valor(simbolo: str) -> str:
    if simbolo.startswith('"'):
        return bytes(simbolo[1:-1], "utf-8").decode("unicode_escape")
    return simbolo


def ler(texto: str) -> tuple[str, list[Propriedade]]:
    """O módulo e as propriedades do texto de um .sysprop (formato texto do protobuf)."""
    simbolos = _simbolos(texto)
    modulo = None
    propriedades = []
    i = 0
    while i < len(simbolos):
        chave = simbolos[i]
        if chave == "prop" and simbolos[i + 1] == "{":
            campos: dict[str, str] = {}
            i += 2
            while simbolos[i] != "}":
                if simbolos[i + 1] != ":":
                    raise ErroDeSysprop(f"campo sem valor em prop: {simbolos[i]}")
                campos[simbolos[i]] = _valor(simbolos[i + 2])
                i += 3
            i += 1
            propriedades.append(_propriedade(campos))
            continue
        if simbolos[i + 1] != ":":
            raise ErroDeSysprop(f"campo sem valor: {chave}")
        if chave == "module":
            modulo = _valor(simbolos[i + 2])
        i += 3
    if not modulo:
        raise ErroDeSysprop("sem module")
    return modulo, propriedades


def _propriedade(campos: dict[str, str]) -> Propriedade:
    api = campos.get("api_name", "")
    tipo = campos.get("type", "")
    if tipo not in TIPOS:
        raise ErroDeSysprop(f"{api}: tipo {tipo} não suportado")
    acesso = campos.get("access", "Readonly")
    if acesso not in ACESSOS:
        raise ErroDeSysprop(f"{api}: acesso {acesso} desconhecido")
    if campos.get("integer_as_bool", "false") == "true":
        raise ErroDeSysprop(f"{api}: integer_as_bool não suportado")
    return Propriedade(
        api=re.sub(r"[^A-Za-z0-9_]", "_", api),
        tipo=tipo,
        nome=campos.get("prop_name") or api,
        acesso=acesso,
        legada=campos.get("legacy_prop_name") or None,
    )


def _tipo_cpp(propriedade: Propriedade) -> str:
    return f"std::optional<{TIPOS[propriedade.tipo]}>"


def cabecalho(modulo: str, propriedades: list[Propriedade]) -> str:
    espaco = modulo.replace(".", "::")
    linhas = [
        "// Gerado por compilacao/ferramentas/sysprop.py.",
        "#pragma once",
        "",
        "#include <cstdint>",
        "#include <optional>",
        "#include <string>",
        "",
        f"namespace {espaco} {{",
        "",
    ]
    for propriedade in propriedades:
        linhas.append(f"{_tipo_cpp(propriedade)} {propriedade.api}();")
        if propriedade.acesso != "Readonly":
            linhas.append(f"bool {propriedade.api}(const {_tipo_cpp(propriedade)}& value);")
    linhas += ["", f"}}  // namespace {espaco}", ""]
    return "\n".join(linhas)


_INTERPRETACOES = {
    "Boolean": """\
template <> std::optional<bool> Interpretar(const std::string& texto) {
    for (const char* sim : {"1", "true"}) {
        if (strcasecmp(sim, texto.c_str()) == 0) return true;
    }
    for (const char* nao : {"0", "false"}) {
        if (strcasecmp(nao, texto.c_str()) == 0) return false;
    }
    return std::nullopt;
}""",
    "Integer": """\
template <> std::optional<std::int32_t> Interpretar(const std::string& texto) {
    std::int32_t valor;
    return android::base::ParseInt(texto, &valor) ? std::make_optional(valor) : std::nullopt;
}""",
    "Long": """\
template <> std::optional<std::int64_t> Interpretar(const std::string& texto) {
    std::int64_t valor;
    return android::base::ParseInt(texto, &valor) ? std::make_optional(valor) : std::nullopt;
}""",
    "UInt": """\
template <> std::optional<std::uint32_t> Interpretar(const std::string& texto) {
    std::uint32_t valor;
    return android::base::ParseUint(texto, &valor) ? std::make_optional(valor) : std::nullopt;
}""",
    "ULong": """\
template <> std::optional<std::uint64_t> Interpretar(const std::string& texto) {
    std::uint64_t valor;
    return android::base::ParseUint(texto, &valor) ? std::make_optional(valor) : std::nullopt;
}""",
    "Double": """\
template <> std::optional<double> Interpretar(const std::string& texto) {
    if (texto.empty()) return std::nullopt;
    const int errno_antes = errno;
    errno = 0;
    char* fim;
    const double valor = std::strtod(texto.c_str(), &fim);
    const bool inteiro = errno == 0 && *fim == '\\0';
    errno = errno_antes;
    return inteiro ? std::make_optional(valor) : std::nullopt;
}""",
    "String": """\
template <> std::optional<std::string> Interpretar(const std::string& texto) {
    return texto.empty() ? std::nullopt : std::make_optional(texto);
}""",
}

_FORMATACOES = {
    "Boolean": 'value ? (*value ? "true" : "false") : ""',
    "String": 'value ? *value : ""',
}


def fonte(modulo: str, propriedades: list[Propriedade], nome_do_cabecalho: str) -> str:
    espaco = modulo.replace(".", "::")
    tipos = sorted({p.tipo for p in propriedades})
    linhas = [
        "// Gerado por compilacao/ferramentas/sysprop.py.",
        f'#include "{nome_do_cabecalho}"',
        "",
        "#include <android-base/parseint.h>",
        "#include <android-base/properties.h>",
        "#include <strings.h>",
        "",
        "#include <cerrno>",
        "#include <cstdlib>",
        "",
        "namespace {",
        "",
        "template <typename T> T Interpretar(const std::string& texto);",
        "",
    ]
    for tipo in tipos:
        linhas += [_INTERPRETACOES[tipo], ""]
    linhas += ["}  // namespace", "", f"namespace {espaco} {{", ""]
    for propriedade in propriedades:
        tipo = _tipo_cpp(propriedade)
        leitura = f'android::base::GetProperty("{propriedade.nome}", "")'
        linhas += [f"{tipo} {propriedade.api}() {{", f"    std::string valor = {leitura};"]
        if propriedade.legada:
            legada = f'android::base::GetProperty("{propriedade.legada}", "")'
            linhas.append(f"    if (valor.empty()) valor = {legada};")
        linhas += [f"    return Interpretar<{tipo}>(valor);", "}", ""]
        if propriedade.acesso != "Readonly":
            formato = _FORMATACOES.get(
                propriedade.tipo, "value ? std::to_string(*value) : std::string()"
            )
            linhas += [
                f"bool {propriedade.api}(const {tipo}& value) {{",
                f'    return android::base::SetProperty("{propriedade.nome}", {formato});',
                "}",
                "",
            ]
    linhas += [f"}}  // namespace {espaco}", ""]
    return "\n".join(linhas)


def main(argumentos: list[str]) -> int:
    if len(argumentos) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    entrada, pasta, saida = Path(argumentos[0]), Path(argumentos[1]), Path(argumentos[2])
    try:
        modulo, propriedades = ler(entrada.read_text(encoding="utf-8"))
    except ErroDeSysprop as erro:
        print(f"ERRO: {entrada}: {erro}", file=sys.stderr)
        return 1
    nome_do_cabecalho = f"{entrada.name}.h"
    pasta.mkdir(parents=True, exist_ok=True)
    saida.parent.mkdir(parents=True, exist_ok=True)
    (pasta / nome_do_cabecalho).write_text(cabecalho(modulo, propriedades), encoding="utf-8")
    saida.write_text(fonte(modulo, propriedades, nome_do_cabecalho), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
