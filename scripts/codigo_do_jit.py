# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Confere, no código que o JIT gerou, que todo endereço de objeto é inteiro.

No macOS a referência de 32 bits é a metade baixa do endereço, e o código compilado a completa com
a base da janela do heap, que fica em x20 (ADR 0034). Nenhum endereço do processo cabe em 32 bits.
Então um registrador escrito pela metade (a forma `w`), que zera a metade alta, nunca pode servir de
endereço antes de ser completado: nem como base de leitura ou escrita, nem na conta do cartão do
coletor.

A entrada é o arquivo que o compilador escreve com --dump-cfg, com o desmontador ao lado do libart.
Cada método é seguido instrução a instrução, por todos os caminhos: a regra não olha o nome da
instrução do compilador, e pega também o que a leitura do fonte não viu.
"""

from __future__ import annotations

import dataclasses
import re
import sys
from collections.abc import Iterable, Iterator
from pathlib import Path

INSTRUCAO = re.compile(r"^\s*0x([0-9a-f]+):\s+[0-9a-f]{8}\s+(\S+)\s*(.*?)\s*$")
METODO = re.compile(r'^\s*method "(.*)"$')
BASE = re.compile(r"\[x(\d+)")
ALVO = re.compile(r"\(addr (?:0x)?([0-9a-f]+)\)")
REGISTRADOR = re.compile(r"^([wx])(\d+)$")
# Instruções que não escrevem no primeiro operando.
SO_LEEM = re.compile(
    r"^(?:st|cmp|cmn|tst|ccmp|ccmn|cbz|cbnz|tbz|tbnz|b$|b\.|bl$|blr$|br$|ret$|dmb|prfm|nop|fcmp|brk|udf)"
)
EXCLUSIVA = re.compile(r"^stl?x")
DUPLA = re.compile(r"^ld(?:p|ax?p|xp)")
FIM = re.compile(r"^(?:b|br|ret|brk|udf|unallocated)$")
# As funções do Runtime que lançam uma exceção ou trocam o quadro e não voltam a quem chamou.
# O desmontador não dá nome à pThrowStringBounds, que fica a 1304 bytes do começo do Thread.
SEM_VOLTA = re.compile(r"; (?:p(?:Throw|DeliverException|Deoptimize)|1304$)")
# Os registradores em que cada função do Runtime em C++ recebe o ponteiro de um objeto ou classe.
OBJETOS = (
    (re.compile(r"; pAlloc(?:Array|Object|StringObject)"), (0,)),
    (re.compile(r"; pInitializeStaticStorage"), (0,)),
    (re.compile(r"; p(?:InstanceofNonTrivial|CheckInstanceOf)"), (0, 1)),
    (re.compile(r"; p(?:Unl|L)ockObject"), (0,)),
    (re.compile(r"; pDeliverException"), (0,)),
    (re.compile(r"; pStringCompareTo"), (0, 1)),
    (re.compile(r"; pAllocStringFrom(?:Bytes|String)"), (0,)),
    (re.compile(r"; pAllocStringFromChars"), (2,)),
)
DESLOCAMENTO_DO_CARTAO = "#10"
# Os registradores dos argumentos. De outro método só se garante a metade baixa da referência.
DE_OUTRO_METODO = frozenset(range(1, 8))


@dataclasses.dataclass(frozen=True)
class Instrucao:
    endereco: int
    nome: str
    operandos: tuple[str, ...]
    sempre_lanca: bool = False
    fim_de_caminho_lento: bool = False

    def __str__(self) -> str:
        return f"{self.endereco:#x}: {self.nome} {', '.join(self.operandos)}".strip()

    def alvo(self) -> int | None:
        achado = ALVO.search(self.operandos[-1]) if self.operandos else None
        return int(achado[1], 16) if achado else None


def separar_operandos(texto: str) -> tuple[str, ...]:
    """Separa por vírgula, menos dentro de colchetes."""
    partes, nivel, atual = [], 0, ""
    for letra in texto:
        nivel += (letra == "[") - (letra == "]")
        if letra == "," and nivel == 0:
            partes.append(atual.strip())
            atual = ""
        else:
            atual += letra
    return tuple(parte for parte in (*partes, atual.strip()) if parte)


def metodos(linhas: Iterable[str]) -> Iterator[tuple[str, list[Instrucao]]]:
    """O nome e o código de cada compilação. O arquivo repete o método a cada fase do compilador, e
    só a fase do desmontador traz instruções, com os blocos fora da ordem dos endereços."""
    nome = ""
    codigo: list[Instrucao] = []
    comecou = sempre_lanca = False
    for linha in linhas:
        if linha.startswith(("begin_compilation", "begin_cfg")):
            if codigo:
                yield nome, sorted(codigo, key=lambda i: i.endereco)
            codigo = []
            comecou = linha.startswith("begin_compilation")
        elif comecou:
            achado = METODO.match(linha)
            if achado:
                nome, comecou = achado[1], False
        else:
            achado = INSTRUCAO.match(linha)
            if achado:
                endereco, operandos = int(achado[1], 16), separar_operandos(achado[3])
                codigo.append(Instrucao(endereco, achado[2], operandos, sempre_lanca))
            elif " disasm " in linha and codigo:
                # Cada caminho lento volta ao corpo do método por um salto, ou não volta.
                codigo[-1] = dataclasses.replace(codigo[-1], fim_de_caminho_lento=True)
            elif " dex_pc:" in linha:
                sempre_lanca = "always_throws:true" in linha
    if codigo:
        yield nome, sorted(codigo, key=lambda i: i.endereco)


def _numero(operando: str) -> int | None:
    achado = REGISTRADOR.match(operando)
    return int(achado[2]) if achado else None


def _entrada_do_runtime(codigo: list[Instrucao], posicao: int) -> str:
    """A leitura do endereço, com o nome que o desmontador lhe dá, se a instrução chama uma função
    do Runtime, que devolve o endereço inteiro; vazio se chama um método ou não é chamada."""
    if codigo[posicao].nome != "blr":
        return ""
    registrador = codigo[posicao].operandos[0]
    for i in reversed(codigo[max(0, posicao - 8) : posicao]):
        if i.nome == "ldr" and i.operandos[0] == registrador:
            return i.operandos[1] if i.operandos[1].startswith("[tr,") else ""
    return ""


def _termina(codigo: list[Instrucao], posicao: int) -> bool:
    """Se a execução nunca passa à instrução seguinte."""
    i = codigo[posicao]
    return bool(
        FIM.match(i.nome)
        or i.fim_de_caminho_lento
        or (i.nome == "blr" and i.sempre_lanca)
        or SEM_VOLTA.search(_entrada_do_runtime(codigo, posicao))
    )


def _depois(i: Instrucao, metade: frozenset[int]) -> frozenset[int]:
    """Os registradores pela metade depois da instrução."""
    if EXCLUSIVA.match(i.nome):
        escritos = i.operandos[:1]
    elif SO_LEEM.match(i.nome):
        return metade
    else:
        escritos = i.operandos[: 2 if DUPLA.match(i.nome) else 1]
    novo = set(metade)
    for operando in escritos:
        achado = REGISTRADOR.match(operando)
        if not achado:
            continue
        numero = int(achado[2])
        nulo = i.nome == "mov" and i.operandos[1] in ("#0x0", "wzr")
        # O endereço é o primeiro operando da soma; o segundo é o índice ou o deslocamento.
        origens = {"mov": i.operandos[1:2], "add": i.operandos[1:2], "sub": i.operandos[1:2]}.get(
            i.nome, i.operandos[1:3] if i.nome == "csel" else ()
        )
        incompleta = any(_numero(origem) in metade for origem in origens)
        if (achado[1] == "w" and not nulo) or (achado[1] == "x" and incompleta):
            novo.add(numero)
        else:
            novo.discard(numero)
    return frozenset(novo)


def violacoes(codigo: list[Instrucao]) -> list[str]:
    """As instruções do método que usam como endereço um registrador escrito pela metade.

    Num encontro de caminhos vale a união dos registradores pela metade: basta um caminho errado.
    Quem salta por `cbz` leva o nulo, que é um endereço completo.
    """
    ordem = {i.endereco: posicao for posicao, i in enumerate(codigo)}
    entrada: dict[int, frozenset[int]] = {}
    fila: list[int] = []
    achadas: dict[int, str] = {}

    def propagar(posicao: int, metade: frozenset[int]) -> None:
        if posicao < len(codigo):
            novo = entrada.get(posicao, frozenset()) | metade
            if posicao not in entrada or novo != entrada[posicao]:
                entrada[posicao] = novo
                fila.append(posicao)

    propagar(0, DE_OUTRO_METODO)
    # Os tratadores de exceção e a volta do código de outra versão do método não têm quem salte para
    # eles no texto.
    for posicao in range(1, len(codigo)):
        if _termina(codigo, posicao - 1):
            propagar(posicao, frozenset())
    while fila:
        posicao = fila.pop()
        i, metade = codigo[posicao], entrada[posicao]
        bases = {int(numero) for operando in i.operandos for numero in BASE.findall(operando)}
        if i.nome == "lsr" and i.operandos[2:] == (DESLOCAMENTO_DO_CARTAO,):
            seguinte = codigo[posicao + 1 : posicao + 2]
            if seguinte and seguinte[0].nome == "strb":
                bases.add(_numero(i.operandos[1]) or 0)
                if i.operandos[1].startswith("w"):
                    achadas[posicao] = str(i)
        funcao = _entrada_do_runtime(codigo, posicao)
        for nome, registradores in OBJETOS:
            if funcao and nome.search(funcao):
                bases.update(registradores)
        if bases & metade:
            achadas[posicao] = str(i)
        depois = _depois(i, metade)
        if i.nome == "blr":
            depois = depois - {0} if _entrada_do_runtime(codigo, posicao) else depois | {0}
        alvo = i.alvo() if not i.nome.startswith("bl") else None
        if alvo in ordem and alvo is not None:
            nulo = {_numero(i.operandos[0])} if i.nome == "cbz" else set()
            propagar(ordem[alvo], depois - nulo)
        if not _termina(codigo, posicao):
            propagar(posicao + 1, depois)
    return [achadas[posicao] for posicao in sorted(achadas)]


def main(arquivos: list[str]) -> int:
    compilacoes = instrucoes = erros = 0
    for arquivo in arquivos:
        with Path(arquivo).open(encoding="utf-8", errors="replace") as linhas:
            for nome, codigo in metodos(linhas):
                compilacoes += 1
                instrucoes += len(codigo)
                for violacao in violacoes(codigo):
                    erros += 1
                    print(f"endereço incompleto em {nome}: {violacao}")
    print(f"{compilacoes} compilações, {instrucoes} instruções, {erros} endereços incompletos")
    return 1 if erros or not compilacoes else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
