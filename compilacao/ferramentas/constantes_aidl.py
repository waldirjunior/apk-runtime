# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Gera o cabeçalho C++ das constantes de um arquivo .aidl do AOSP: uma interface que só tem `const
int` vira uma classe com as constantes, e uma enumeração com `@Backing(type="int")` vira um `enum
class` de int32_t, com os nomes e o espaço de nomes que o gerador `aidl --lang=cpp` usa. O libinput
só usa essas constantes; o cabeçalho que o `aidl` gera de uma interface inclui o
`binder/IInterface.h` do libbinder, que o Runtime não tem (ADR 0010).

Um valor pode citar a constante de outra interface do mesmo pacote (`IInputConstants.NOME`), lida do
arquivo dela na mesma pasta. O que não for dessas duas formas (métodos, outros tipos, expressões)
falha com o arquivo e o trecho.

Uso: constantes_aidl.py <arquivo.aidl> <cabeçalho .h de saída>
"""

from __future__ import annotations

import re
import sys
from dataclasses import dataclass
from pathlib import Path

_COMENTARIO = re.compile(r"/\*.*?\*/|//[^\n]*", re.S)
_ARQUIVO = re.compile(
    r'^\s*package\s+([\w.]+)\s*;\s*(?:import\s+[\w.]+\s*;\s*)*(@Backing\(type="int"\)\s*)?'
    r"(interface|enum)\s+(\w+)\s*\{(.*)\}\s*$",
    re.S,
)
_CONSTANTE = re.compile(r"^const\s+int\s+(\w+)\s*=\s*(.+)$")
_ITEM = re.compile(r"^(\w+)\s*=\s*(.+)$")
_NUMERO = re.compile(r"^-?(?:0x[0-9a-fA-F]+|\d+)$")
_CITACAO = re.compile(r"^(\w+)\.(\w+)$")


class ErroDeAidl(Exception):
    pass


@dataclass(frozen=True)
class Constantes:
    pacote: str
    nome: str
    enumeracao: bool
    valores: dict[str, int]


def _em_32_bits(valor: int, onde: str) -> int:
    """O valor como inteiro de 32 bits com sinal: o aidl aceita 0x80000000 num int."""
    if not -(2**31) <= valor < 2**32:
        raise ErroDeAidl(f"{onde}: {valor} não cabe em 32 bits")
    return valor - 2**32 if valor >= 2**31 else valor


def ler(arquivo: Path) -> Constantes:
    texto = _COMENTARIO.sub("", arquivo.read_text(encoding="utf-8"))
    achado = _ARQUIVO.match(texto)
    if not achado:
        raise ErroDeAidl(f"{arquivo.name}: não é interface de constantes nem enumeração de int")
    pacote, com_base, forma, nome, corpo = achado.groups()
    enumeracao = forma == "enum"
    if enumeracao and not com_base:
        raise ErroDeAidl(f'{arquivo.name}: enumeração {nome} sem @Backing(type="int")')
    padrao, separador = (_ITEM, ",") if enumeracao else (_CONSTANTE, ";")
    valores: dict[str, int] = {}
    for trecho in (" ".join(t.split()) for t in corpo.split(separador)):
        if not trecho:
            continue
        item = padrao.match(trecho)
        if not item:
            raise ErroDeAidl(f"{arquivo.name}: declaração não atendida: {trecho}")
        chave, valor = item.groups()
        citacao = _CITACAO.match(valor)
        if _NUMERO.match(valor):
            numero = int(valor, 0)
        elif citacao:
            outra = ler(arquivo.with_name(f"{citacao[1]}.aidl"))
            if citacao[2] not in outra.valores:
                raise ErroDeAidl(f"{arquivo.name}: {valor} não existe")
            numero = outra.valores[citacao[2]]
        else:
            raise ErroDeAidl(f"{arquivo.name}: valor não atendido em {trecho}")
        valores[chave] = _em_32_bits(numero, f"{arquivo.name}: {chave}")
    if not valores:
        raise ErroDeAidl(f"{arquivo.name}: {nome} sem constantes")
    return Constantes(pacote, nome, enumeracao, valores)


def cabecalho(constantes: Constantes, origem: str) -> str:
    def literal(valor: int) -> str:
        # -2147483648 em C++ é o menos aplicado a 2147483648, que não cabe em int.
        return "-2147483647 - 1" if valor == -(2**31) else str(valor)

    if constantes.enumeracao:
        abertura = f"enum class {constantes.nome} : int32_t {{"
        itens = [f"  {n} = {literal(v)}," for n, v in constantes.valores.items()]
    else:
        abertura = f"struct {constantes.nome} {{"
        itens = [
            f"  static constexpr int32_t {n} = {literal(v)};" for n, v in constantes.valores.items()
        ]
    espaco = constantes.pacote.replace(".", "::")
    return "\n".join(
        [
            f"// Gerado de {origem} por constantes_aidl.py; não editar.",
            "#pragma once",
            "",
            "#include <stdint.h>",
            "",
            f"namespace {espaco} {{",
            "",
            abertura,
            *itens,
            "};",
            "",
            f"}}  // namespace {espaco}",
            "",
        ]
    )


def main() -> None:
    origem, destino = Path(sys.argv[1]), Path(sys.argv[2])
    destino.parent.mkdir(parents=True, exist_ok=True)
    destino.write_text(cabecalho(ler(origem), origem.name), encoding="utf-8")


if __name__ == "__main__":
    main()
