# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Gera o `InputEventLookup` que o Runtime usa no lugar do `InputEventLabels.cpp` do libinput: os
rótulos dos códigos de tecla (`AKEYCODE_*`) e dos eixos de movimento (`AMOTION_EVENT_AXIS_*`), lidos
do `android/keycodes.h` e do `android/input.h` do NDK (Apache-2.0). O arquivo do AOSP tem também as
tabelas do evdev e inclui o `linux/input.h` do kernel, sob GPL-2.0 com a nota de syscall, fora do
Runtime (ADR 0002). Só as quatro consultas que o `KeyEvent` e o `MotionEvent` fazem são definidas;
outra que o código venha a usar falha na ligação, com o nome dela.

Como no AOSP, a tecla ou o eixo desconhecido não tem rótulo, e o eixo reservado se chama
`RESERVED_<n>`.

Uso: rotulos_de_entrada.py <keycodes.h> <input.h> <fonte .cpp de saída>
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

_CONSTANTE = r"^\s*{prefixo}(\w+)\s*=\s*(\d+)\s*,?"

_CONSULTAS = """\
template <size_t N>
const char* Rotulo(const char* const (&tabela)[N], int32_t valor) {
  return valor >= 0 && static_cast<size_t>(valor) < N ? tabela[valor] : nullptr;
}

template <size_t N>
std::optional<int> Valor(const char* const (&tabela)[N], const char* rotulo) {
  for (size_t i = 0; i < N; i++) {
    if (tabela[i] != nullptr && strcmp(tabela[i], rotulo) == 0) return static_cast<int>(i);
  }
  return std::nullopt;
}

}  // namespace

const char* InputEventLookup::getLabelByKeyCode(int32_t keyCode) {
  return Rotulo(kTeclas, keyCode);
}

std::optional<int> InputEventLookup::getKeyCodeByLabel(const char* label) {
  return Valor(kTeclas, label);
}

const char* InputEventLookup::getAxisLabel(int32_t axisId) { return Rotulo(kEixos, axisId); }

std::optional<int> InputEventLookup::getAxisByLabel(const char* label) {
  return Valor(kEixos, label);
}

}  // namespace android
"""


class ErroDeRotulos(Exception):
    pass


def ler_constantes(texto: str, prefixo: str) -> list[str]:
    """Os nomes sem o prefixo, na posição do valor de cada um; posição vaga fica vazia."""
    por_valor: dict[int, str] = {}
    for nome, valor in re.findall(_CONSTANTE.format(prefixo=prefixo), texto, re.M):
        if int(valor) in por_valor:
            raise ErroDeRotulos(f"{prefixo}{nome} e {prefixo}{por_valor[int(valor)]} valem {valor}")
        por_valor[int(valor)] = nome
    if not por_valor:
        raise ErroDeRotulos(f"nenhuma constante {prefixo}")
    return [por_valor.get(i, "") for i in range(max(por_valor) + 1)]


def fonte(teclas: list[str], eixos: list[str]) -> str:
    def tabela(nome: str, rotulos: list[str]) -> str:
        itens = "".join(f'    "{r}",\n' if r else "    nullptr,\n" for r in rotulos)
        return f"constexpr const char* {nome}[] = {{\n{itens}}};\n\n"

    eixos = [nome or f"RESERVED_{i}" for i, nome in enumerate(eixos)]
    return (
        "// Gerado do NDK por rotulos_de_entrada.py; não editar.\n"
        "#include <input/InputEventLabels.h>\n\n#include <cstring>\n\n"
        "namespace android {\nnamespace {\n\n"
        + tabela("kTeclas", teclas)
        + tabela("kEixos", eixos)
        + _CONSULTAS
    )


def main() -> None:
    teclas = ler_constantes(Path(sys.argv[1]).read_text(encoding="utf-8"), "AKEYCODE_")
    eixos = ler_constantes(Path(sys.argv[2]).read_text(encoding="utf-8"), "AMOTION_EVENT_AXIS_")
    destino = Path(sys.argv[3])
    destino.parent.mkdir(parents=True, exist_ok=True)
    destino.write_text(fonte(teclas, eixos), encoding="utf-8")


if __name__ == "__main__":
    main()
