# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Levanta os valores que as bibliotecas arm64 do Orca Mobile passam a funções do Android escolhidas
por número ou por nome (meta D2.7): syscall, getauxval, sysconf, prctl, __system_property_get e
outras em que o argumento decide o que atender.

  pontos_de_chamada.py PASTA                  imprime a tabela das funções de `FUNCOES`: função,
                                              valores dos argumentos e bibliotecas
  pontos_de_chamada.py PASTA FUNÇÃO ARG...    os argumentos (0 a 7) de uma função, por ponto

A análise é estática: de cada desvio para a entrada da função na PLT, segue o registrador do
argumento para trás, por todos os caminhos, até a constante. Se ele vem de quem chamou a função que
contém o ponto, segue pelos pontos de chamada dela. O valor que não é constante aparece com o
motivo. O endereço da função usado como dado (ponteiro) aparece como tal."""

from __future__ import annotations

import struct
import sys
from array import array
from collections import defaultdict
from pathlib import Path
from typing import Union

from superficie_do_orca import Elf

FUNCOES: dict[str, tuple[int, ...]] = {
    "syscall": (0,),
    "getauxval": (0,),
    "sysconf": (0,),
    "prctl": (0,),
    "__system_property_get": (0,),
    "clock_gettime": (0,),
    "sigaction": (0,),
    "pathconf": (1,),
    "fcntl": (1,),
    "ioctl": (1,),
    "madvise": (2,),
    "mmap": (2, 3),
    "mprotect": (2,),
    "mremap": (3,),
    "open": (1,),
    "openat": (2,),
    "fopen": (1,),
    "popen": (0,),
    "newlocale": (0, 1),
    "setlocale": (0, 1),
    "pthread_mutexattr_settype": (1,),
    "pthread_kill": (1,),
}
DT_ANDROID_RELA, DT_ANDROID_RELASZ = 0x60000011, 0x60000012
DT_SYMTAB, DT_RELA, DT_RELASZ, DT_JMPREL, DT_PLTRELSZ = 6, 7, 8, 23, 2
R_ABS64, R_GLOB_DAT, R_JUMP_SLOT = 257, 1025, 1026
PT_LOAD, PF_X, SHF_EXECINSTR = 1, 1, 4
PROFUNDIDADE = 3
PASSOS = 4000
MASCARA_64 = (1 << 64) - 1


class Endereco(int):
    """Valor calculado a partir do contador de programa: endereço dentro da biblioteca."""


class Motivo(str):
    """Por que o valor não é constante."""


Valor = Union[int, Motivo]


def com_sinal(valor: int, bits: int) -> int:
    return valor - (1 << bits) if valor >> (bits - 1) else valor


def imediato_logico(instrucao: int, largura: int) -> int:
    """O imediato de `orr Rd, xzr, #imm` (DecodeBitMasks do manual da arquitetura)."""
    n, immr, imms = instrucao >> 22 & 1, instrucao >> 16 & 0x3F, instrucao >> 10 & 0x3F
    tamanho = 1 << ((n << 6 | (~imms & 0x3F)).bit_length() - 1)
    uns, giro = (imms & (tamanho - 1)) + 1, immr & (tamanho - 1)
    padrao = (1 << uns) - 1
    padrao = (padrao >> giro | padrao << (tamanho - giro)) & ((1 << tamanho) - 1)
    return sum(padrao << i for i in range(0, largura, tamanho))


def relocacoes_empacotadas(dados: bytes) -> list[tuple[int, int]]:
    """O endereço e a informação de cada relocação de `DT_ANDROID_RELA`: grupos de números em
    SLEB128, com o que as relocações do grupo têm em comum dito uma vez só."""
    if dados[:4] != b"APS2":
        raise ValueError("relocações empacotadas sem a marca APS2")
    posicao = 4

    def numero() -> int:
        nonlocal posicao
        valor = deslocamento = 0
        while True:
            byte = dados[posicao]
            posicao += 1
            valor |= (byte & 0x7F) << deslocamento
            deslocamento += 7
            if not byte & 0x80:
                return valor - (1 << deslocamento) if byte & 0x40 else valor

    mesma_info, mesmo_passo, mesmo_acrescimo, com_acrescimo = 1, 2, 4, 8
    quantas, endereco = numero(), numero()
    achadas: list[tuple[int, int]] = []
    while len(achadas) < quantas:
        do_grupo, marcas = numero(), numero()
        passo = numero() if marcas & mesmo_passo else 0
        info = numero() if marcas & mesma_info else 0
        if marcas & com_acrescimo and marcas & mesmo_acrescimo:
            numero()
        for _ in range(do_grupo):
            endereco += passo if marcas & mesmo_passo else numero()
            if not marcas & mesma_info:
                info = numero()
            if marcas & com_acrescimo and not marcas & mesmo_acrescimo:
                numero()
            achadas.append((endereco, info))
    return achadas


class Codigo:
    """O código de uma biblioteca, com as entradas da PLT e os desvios indexados pelo destino."""

    def __init__(self, dados: bytes) -> None:
        self.elf = Elf(dados)
        self.dados = dados
        (segmento,) = [s for s in self.elf.segmentos if s[0] == PT_LOAD and s[1] & PF_X]
        self.base, tamanho = segmento[3], segmento[5] & ~3
        self.palavras = array("I", self._so_o_codigo(segmento[2], tamanho))
        self.ponteiros: dict[str, int] = defaultdict(int)
        self.entradas = self._entradas_da_plt()
        self.saltos: dict[int, list[int]] = defaultdict(list)
        self.chamadas: dict[int, list[int]] = defaultdict(list)
        self._indexar()

    def _so_o_codigo(self, inicio: int, tamanho: int) -> bytes:
        """O segmento executável com o que não é seção de código em zero: ele também guarda dados só
        de leitura, em que um padrão de bits pode parecer um desvio."""
        codigo = bytearray(tamanho)
        shoff = struct.unpack_from("<Q", self.dados, 40)[0]
        shentsize, shnum = struct.unpack_from("<HH", self.dados, 58)
        for i in range(shnum):
            _, _, flags, _, posicao, quantos = struct.unpack_from(
                "<IIQQQQ", self.dados, shoff + i * shentsize
            )
            if flags & SHF_EXECINSTR:
                codigo[posicao - inicio : posicao - inicio + quantos] = self.dados[
                    posicao : posicao + quantos
                ]
        return bytes(codigo)

    def _relocacoes(self) -> list[tuple[int, int, str]]:
        cruas: list[tuple[int, int]] = []
        for tabela, tamanho in ((DT_RELA, DT_RELASZ), (DT_JMPREL, DT_PLTRELSZ)):
            if tabela in self.elf.dinamica:
                inicio = self.elf.no_arquivo(self.elf.dinamica[tabela])
                fim = inicio + self.elf.dinamica[tamanho]
                cruas += [
                    struct.unpack_from("<QQ", self.dados, posicao)
                    for posicao in range(inicio, fim, 24)
                ]
        if DT_ANDROID_RELA in self.elf.dinamica:
            inicio = self.elf.no_arquivo(self.elf.dinamica[DT_ANDROID_RELA])
            fim = inicio + self.elf.dinamica[DT_ANDROID_RELASZ]
            cruas += relocacoes_empacotadas(self.dados[inicio:fim])
        simbolos = self.elf.no_arquivo(self.elf.dinamica[DT_SYMTAB])
        achadas = []
        for endereco, info in cruas:
            if info & 0xFFFFFFFF in (R_ABS64, R_GLOB_DAT, R_JUMP_SLOT):
                nome = struct.unpack_from("<I", self.dados, simbolos + (info >> 32) * 24)[0]
                achadas.append((info & 0xFFFFFFFF, endereco, self.elf.texto(nome)))
        return achadas

    def _entradas_da_plt(self) -> dict[int, str]:
        vagas = {}
        for tipo, endereco, nome in self._relocacoes():
            if tipo == R_JUMP_SLOT:
                vagas[endereco] = nome
            else:
                self.ponteiros[nome] += 1
        entradas = {}
        for i, palavra in enumerate(self.palavras[:-1]):
            if palavra & 0x9F00001F != 0x90000010:
                continue
            seguinte = self.palavras[i + 1]
            if seguinte & 0xFFC003FF != 0xF9400211:
                continue
            vaga = self._pagina(i, palavra) + (seguinte >> 10 & 0xFFF) * 8
            if vaga in vagas:
                entradas[i] = entradas[i - 1] = vagas[vaga]
        return entradas

    def _pagina(self, i: int, palavra: int) -> int:
        paginas = com_sinal((palavra >> 5 & 0x7FFFF) << 2 | palavra >> 29 & 3, 21)
        return ((self.base + i * 4) & ~0xFFF) + paginas * 4096

    def _indexar(self) -> None:
        for i, p in enumerate(self.palavras):
            grupo = p >> 26
            if grupo == 0x25:
                self.chamadas[i + com_sinal(p & 0x3FFFFFF, 26)].append(i)
            elif grupo == 0x05:
                destino = i + com_sinal(p & 0x3FFFFFF, 26)
                self.saltos[destino].append(i)
            elif p >> 24 == 0x54 or p & 0x7E000000 == 0x34000000:
                self.saltos[i + com_sinal(p >> 5 & 0x7FFFF, 19)].append(i)
            elif p & 0x7E000000 == 0x36000000:
                self.saltos[i + com_sinal(p >> 5 & 0x3FFF, 14)].append(i)

    def pontos(self, funcao: str) -> list[int]:
        return [
            i
            for destino, nome in self.entradas.items()
            if nome == funcao
            for desvios in (self.chamadas, self.saltos)
            for i in desvios.get(destino, ())
        ]

    def valores(self, indice: int, registrador: int, profundidade: int = 0) -> set[Valor]:
        """Os valores possíveis do registrador logo antes da instrução `indice`."""
        achados: set[Valor] = set()
        visitados = set()
        pendentes = [(indice, registrador)]
        while pendentes:
            i, r = pendentes.pop()
            if (i, r) in visitados:
                continue
            visitados.add((i, r))
            if len(visitados) > PASSOS:
                return {Motivo("caminhos demais")}
            origens = [(origem, r) for origem in self.saltos.get(i, ())]
            anterior = self.palavras[i - 1] if i > 0 else 0xD65F03C0
            termina = anterior >> 26 == 0x05 or anterior & 0xFE1F0000 == 0xD61F0000 or anterior == 0
            pendentes += origens
            if termina:
                achados |= self._de_quem_chama(i, r, profundidade, bool(origens))
                continue
            resultado = self._antes(i - 1, r, profundidade)
            if resultado is None:
                pendentes.append((i - 1, r))
            elif isinstance(resultado, tuple):
                pendentes.append((i - 1, resultado[0]))
            else:
                achados |= resultado
        return achados

    def _de_quem_chama(self, inicio: int, r: int, profundidade: int, tem_salto: bool) -> set[Valor]:
        """Os valores que chegam à primeira instrução de uma função pelos `bl`; os saltos que
        chegam a ela, entre eles as chamadas de cauda, quem chama este método já segue."""
        pontos = self.chamadas.get(inicio, [])
        if r >= 8 or not (pontos or tem_salto):
            return {Motivo("argumento de função chamada por ponteiro")}
        if pontos and profundidade == PROFUNDIDADE:
            return {Motivo("vem de longe")}
        achados: set[Valor] = set()
        for ponto in pontos:
            achados |= self.valores(ponto, r, profundidade + 1)
        return achados

    def _antes(self, i: int, r: int, profundidade: int) -> tuple[int] | set[Valor] | None:
        """O que a instrução `i` faz com o registrador: nada, cópia de outro, ou valores."""
        p = self.palavras[i]
        largura = 64 if p >> 31 else 32
        if p >> 26 == 0x25 or p & 0xFFFFFC1F == 0xD63F0000:
            return {Motivo("resultado de chamada")} if r < 19 else None
        if p & 0x3A000000 == 0x28000000 and p >> 22 & 1 and r in (p & 0x1F, p >> 10 & 0x1F):
            return {Motivo("lido da memória")}
        if (
            p & 0x3B000000 == 0x39000000
            or p & 0x3B200000 == 0x38000000
            or p & 0x3B200C00 == 0x38200800
        ):
            carrega = p >> 22 & 3 != 0 and not p >> 26 & 1
            return {Motivo("lido da memória")} if carrega and p & 0x1F == r else None
        if p >> 24 == 0x54 or p >> 26 == 0x05 or p & 0x7C000000 == 0x34000000 or p >> 24 == 0xD5:
            return (
                {Motivo("registrador do sistema")} if p >> 20 == 0xD53 and p & 0x1F == r else None
            )
        if p & 0x1F != r or p & 0x3A000000 == 0x28000000 or p >> 25 & 7 == 7:
            return None
        if p & 0x7F800000 == 0x52800000:
            return {(p >> 5 & 0xFFFF) << (p >> 21 & 3) * 16}
        if p & 0x7F800000 == 0x12800000:
            return {
                com_sinal(
                    ~((p >> 5 & 0xFFFF) << (p >> 21 & 3) * 16) & ((1 << largura) - 1), largura
                )
            }
        if p & 0x7F800000 == 0x72800000:
            deslocamento = (p >> 21 & 3) * 16
            return {
                (v & ~(0xFFFF << deslocamento) & MASCARA_64) | (p >> 5 & 0xFFFF) << deslocamento
                if isinstance(v, int)
                else v
                for v in self.valores(i, r, profundidade)
            }
        if p & 0x7F8003E0 == 0x320003E0:
            return {imediato_logico(p, largura)}
        if p & 0x7FE0FFE0 == 0x2A0003E0:
            origem = p >> 16 & 0x1F
            return {0} if origem == 31 else (origem,)
        if p & 0x9F000000 == 0x90000000:
            return {Endereco(self._pagina(i, p))}
        if p & 0x9F000000 == 0x10000000:
            return {
                Endereco(self.base + i * 4 + com_sinal((p >> 5 & 0x7FFFF) << 2 | p >> 29 & 3, 21))
            }
        if p & 0x7F000000 == 0x11000000 and p >> 5 & 0x1F != 31:
            soma = (p >> 10 & 0xFFF) << (12 if p >> 22 & 1 else 0)
            return {
                type(v)(v + soma) if isinstance(v, int) else v
                for v in self.valores(i, p >> 5 & 0x1F, profundidade)
            }
        if p & 0x7FE00C00 == 0x1A800000:
            return (
                self.valores(i, p >> 5 & 0x1F, profundidade)
                | self.valores(i, p >> 16 & 0x1F, profundidade)
                if 31 not in (p >> 5 & 0x1F, p >> 16 & 0x1F)
                else {Motivo("calculado")}
            )
        return {Motivo("calculado")}

    def texto(self, valor: Valor) -> str:
        """O texto C no endereço, o número ou o motivo de não haver constante."""
        if isinstance(valor, Motivo):
            return f"({valor})"
        if not isinstance(valor, Endereco):
            return str(valor)
        posicao = self.elf.no_arquivo(valor)
        trecho = self.dados[posicao : self.dados.index(b"\0", posicao)]
        return f'"{trecho.decode("ascii")}"' if trecho.isascii() else "(endereço de dado)"


def tabela(pasta: Path, funcoes: dict[str, tuple[int, ...]]) -> dict[str, dict[str, set[str]]]:
    achadas: dict[str, dict[str, set[str]]] = {f: defaultdict(set) for f in funcoes}
    for arquivo in sorted(pasta.glob("*.so")):
        codigo = Codigo(arquivo.read_bytes())
        for funcao, argumentos in funcoes.items():
            if codigo.ponteiros.get(funcao):
                achadas[funcao]["endereço usado como dado"].add(arquivo.stem)
            for ponto in codigo.pontos(funcao):
                conjuntos = [
                    " | ".join(sorted(codigo.texto(v) for v in codigo.valores(ponto, a)))
                    for a in argumentos
                ]
                achadas[funcao][", ".join(conjuntos)].add(arquivo.stem)
    return achadas


def principal(argumentos: list[str]) -> int:
    if not argumentos:
        raise SystemExit(__doc__)
    pasta, *resto = argumentos
    funcoes = {resto[0]: tuple(map(int, resto[1:]))} if resto else FUNCOES
    for funcao, valores in tabela(Path(pasta), funcoes).items():
        for valor, bibliotecas in sorted(valores.items()):
            print(funcao, valor, ",".join(sorted(bibliotecas)), sep="\t")
    return 0


if __name__ == "__main__":
    sys.exit(principal(sys.argv[1:]))
