# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Levanta a superfície nativa do Orca Mobile (meta D2.0): os símbolos que as bibliotecas arm64 do
APK oficial importam de cada biblioteca de sistema do Android.

  superficie_do_orca.py extrair APK PASTA          grava as bibliotecas arm64 do APK em PASTA
  superficie_do_orca.py listar PASTA NDK           imprime a lista
  superficie_do_orca.py conferir PASTA NDK LISTA   falha se a lista difere da guardada

Um símbolo versionado é da biblioteca que o `.gnu.version_r` cita. O sem versão que nenhuma
biblioteca do APK define é da biblioteca de sistema que o exporta nos arquivos de ligação do NDK;
o que nem ela exporta é referência fraca sem dono, e o Android a deixa em zero. O tipo (função ou
variável) também é o do NDK. Nada do APK é executado."""

from __future__ import annotations

import struct
import sys
import zipfile
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

PREFIXO_NO_APK = "lib/arm64-v8a/"
NIVEL_DE_API = 36
BIBLIOTECAS_DE_SISTEMA = ("libc", "libm", "libdl", "liblog", "libandroid", "libjnigraphics")
SEM_DONO = "nenhuma"

PT_LOAD, PT_DYNAMIC = 1, 2
DT_NEEDED, DT_STRTAB, DT_SYMTAB, DT_STRSZ = 1, 5, 6, 10
DT_HASH, DT_GNU_HASH = 4, 0x6FFFFEF5
DT_VERSYM, DT_VERNEED, DT_VERNEEDNUM = 0x6FFFFFF0, 0x6FFFFFFE, 0x6FFFFFFF
STB_LOCAL, STB_WEAK = 0, 2
STT_OBJECT = 1
EM_AARCH64 = 183


@dataclass(frozen=True)
class Simbolo:
    nome: str
    definido: bool
    fraco: bool
    variavel: bool
    biblioteca: str | None
    versao: str | None


class Elf:
    """O que o carregador dinâmico enxerga de uma biblioteca: segmentos, dependências e símbolos."""

    def __init__(self, dados: bytes) -> None:
        if dados[:4] != b"\x7fELF" or dados[4] != 2 or dados[5] != 1:
            raise ValueError("não é um ELF de 64 bits little-endian")
        maquina = struct.unpack_from("<H", dados, 18)[0]
        if maquina != EM_AARCH64:
            raise ValueError(f"arquitetura {maquina} no lugar de AArch64")
        self.dados = dados
        phoff = struct.unpack_from("<Q", dados, 32)[0]
        phentsize, phnum = struct.unpack_from("<HH", dados, 54)
        self.segmentos = [
            struct.unpack_from("<IIQQQQQQ", dados, phoff + i * phentsize) for i in range(phnum)
        ]
        self.dinamica: dict[int, int] = {}
        necessarias = []
        for tipo, _, deslocamento, _, _, tamanho, _, _ in self.segmentos:
            if tipo != PT_DYNAMIC:
                continue
            for posicao in range(deslocamento, deslocamento + tamanho, 16):
                etiqueta, valor = struct.unpack_from("<qQ", dados, posicao)
                if etiqueta == 0:
                    break
                if etiqueta == DT_NEEDED:
                    necessarias.append(valor)
                else:
                    self.dinamica[etiqueta & 0xFFFFFFFFFFFFFFFF] = valor
        self.textos = self.no_arquivo(self.dinamica[DT_STRTAB])
        self.necessarias = [self.texto(n) for n in necessarias]
        self.simbolos = self._ler_simbolos()

    def no_arquivo(self, endereco: int) -> int:
        for tipo, _, deslocamento, virtual, _, tamanho, _, _ in self.segmentos:
            if tipo == PT_LOAD and virtual <= endereco < virtual + tamanho:
                return endereco - virtual + deslocamento
        raise ValueError(f"endereço {endereco:#x} fora dos segmentos")

    def texto(self, deslocamento: int) -> str:
        inicio = self.textos + deslocamento
        return self.dados[inicio : self.dados.index(b"\0", inicio)].decode("utf-8")

    def _quantos_simbolos(self) -> int:
        if DT_HASH in self.dinamica:
            tabela = self.no_arquivo(self.dinamica[DT_HASH])
            return struct.unpack_from("<I", self.dados, tabela + 4)[0]
        tabela = self.no_arquivo(self.dinamica[DT_GNU_HASH])
        baldes, primeiro, filtros, _ = struct.unpack_from("<IIII", self.dados, tabela)
        inicio = tabela + 16 + filtros * 8
        maior = max(struct.unpack_from(f"<{baldes}I", self.dados, inicio), default=0)
        if maior < primeiro:
            return primeiro
        correntes = inicio + baldes * 4
        while not struct.unpack_from("<I", self.dados, correntes + (maior - primeiro) * 4)[0] & 1:
            maior += 1
        return maior + 1

    def _versoes_pedidas(self) -> dict[int, tuple[str, str]]:
        versoes = {}
        if DT_VERNEED not in self.dinamica:
            return versoes
        entrada = self.no_arquivo(self.dinamica[DT_VERNEED])
        for _ in range(self.dinamica[DT_VERNEEDNUM]):
            _, quantas, arquivo, auxiliar, proxima = struct.unpack_from(
                "<HHIII", self.dados, entrada
            )
            posicao = entrada + auxiliar
            for _ in range(quantas):
                _, _, indice, nome, seguinte = struct.unpack_from("<IHHII", self.dados, posicao)
                versoes[indice & 0x7FFF] = (self.texto(arquivo), self.texto(nome))
                posicao += seguinte
            entrada += proxima
        return versoes

    def _ler_simbolos(self) -> list[Simbolo]:
        tabela = self.no_arquivo(self.dinamica[DT_SYMTAB])
        pedidas = self._versoes_pedidas()
        versym = self.dinamica.get(DT_VERSYM)
        indices = self.no_arquivo(versym) if versym is not None else None
        simbolos = []
        for i in range(1, self._quantos_simbolos()):
            nome, info, _, secao, _, _ = struct.unpack_from("<IBBHQQ", self.dados, tabela + i * 24)
            if info >> 4 == STB_LOCAL:
                continue
            biblioteca = versao = None
            if indices is not None and secao == 0:
                indice = struct.unpack_from("<H", self.dados, indices + i * 2)[0] & 0x7FFF
                biblioteca, versao = pedidas.get(indice, (None, None))
            simbolos.append(
                Simbolo(
                    self.texto(nome),
                    secao != 0,
                    info >> 4 == STB_WEAK,
                    info & 0xF == STT_OBJECT,
                    biblioteca.removesuffix(".so") if biblioteca else None,
                    versao,
                )
            )
        return simbolos


@dataclass
class Importacao:
    biblioteca: str
    nome: str
    versao: str
    variavel: bool | None = None
    fraca: bool = True
    importadores: list[str] = field(default_factory=list)

    def linha(self) -> str:
        tipo = "-" if self.variavel is None else "variável" if self.variavel else "função"
        forca = "fraca" if self.fraca else "forte"
        return "\t".join(
            (self.biblioteca, self.nome, tipo, forca, self.versao, ",".join(self.importadores))
        )


def extrair(apk: Path, pasta: Path) -> int:
    pasta.mkdir(parents=True, exist_ok=True)
    quantas = 0
    with zipfile.ZipFile(apk) as arquivo:
        for entrada in arquivo.infolist():
            nome = entrada.filename.removeprefix(PREFIXO_NO_APK)
            if nome == entrada.filename or "/" in nome or not nome.endswith(".so"):
                continue
            (pasta / nome).write_bytes(arquivo.read(entrada))
            quantas += 1
    if quantas == 0:
        raise ValueError(f"nenhuma biblioteca em {PREFIXO_NO_APK} de {apk}")
    return quantas


def exportados_pelo_ndk(ndk: Path) -> dict[str, dict[str, bool]]:
    """Por biblioteca de sistema, cada símbolo que o NDK exporta e se ele é variável."""
    pastas = sorted(
        ndk.glob(f"toolchains/llvm/prebuilt/*/sysroot/usr/lib/aarch64-linux-android/{NIVEL_DE_API}")
    )
    if len(pastas) != 1:
        raise ValueError(
            f"esperada uma pasta da API {NIVEL_DE_API} em {ndk}, achadas {len(pastas)}"
        )
    return {
        biblioteca: {
            s.nome: s.variavel
            for s in Elf((pastas[0] / f"{biblioteca}.so").read_bytes()).simbolos
            if s.definido
        }
        for biblioteca in BIBLIOTECAS_DE_SISTEMA
    }


def importacoes(pasta: Path, ndk: Path) -> list[Importacao]:
    bibliotecas = {
        arquivo.stem: Elf(arquivo.read_bytes()) for arquivo in sorted(pasta.glob("*.so"))
    }
    if not bibliotecas:
        raise ValueError(f"nenhuma biblioteca em {pasta}")
    definidos = {s.nome for elf in bibliotecas.values() for s in elf.simbolos if s.definido}
    ndk_exporta = exportados_pelo_ndk(ndk)
    achadas: dict[tuple[str, str], Importacao] = {}
    for importador, elf in bibliotecas.items():
        for simbolo in elf.simbolos:
            if simbolo.definido:
                continue
            biblioteca = simbolo.biblioteca
            if biblioteca is None:
                if simbolo.nome in definidos:
                    continue
                donas = [b for b, nomes in ndk_exporta.items() if simbolo.nome in nomes]
                biblioteca = donas[0] if donas else SEM_DONO
            importacao = achadas.setdefault(
                (biblioteca, simbolo.nome),
                Importacao(biblioteca, simbolo.nome, simbolo.versao or "-"),
            )
            importacao.fraca &= simbolo.fraco
            importacao.variavel = ndk_exporta.get(biblioteca, {}).get(simbolo.nome)
            importacao.importadores.append(importador)
    ordem = {b: i for i, b in enumerate((*BIBLIOTECAS_DE_SISTEMA, SEM_DONO))}
    return sorted(achadas.values(), key=lambda i: (ordem[i.biblioteca], i.nome))


def contagens(lista: list[Importacao]) -> dict[str, int]:
    """Por biblioteca de sistema, quantos símbolos o app exige: a referência fraca pode faltar."""
    return dict(Counter(i.biblioteca for i in lista if not i.fraca))


def texto_da_lista(lista: list[Importacao]) -> str:
    linhas = [
        "# Símbolos que as bibliotecas arm64 do Orca Mobile importam do Android (meta D2.0).",
        "# Gerado por scripts/listar-simbolos-do-orca; não se edita à mão.",
        "# biblioteca, símbolo, tipo, ligação, versão e quem importa, separados por tabulação.",
        "# Exigidos (ligação forte): "
        + ", ".join(f"{b}: {n}" for b, n in contagens(lista).items()),
    ]
    return "\n".join([*linhas, *(i.linha() for i in lista)]) + "\n"


def principal(argumentos: list[str]) -> int:
    comando, *resto = argumentos
    if comando == "extrair":
        apk, pasta = map(Path, resto)
        print(f"{extrair(apk, pasta)} bibliotecas arm64 em {pasta}")
        return 0
    if comando == "listar":
        pasta, ndk = map(Path, resto)
        sys.stdout.write(texto_da_lista(importacoes(pasta, ndk)))
        return 0
    if comando == "conferir":
        pasta, ndk, guardada = map(Path, resto)
        if texto_da_lista(importacoes(pasta, ndk)) != guardada.read_text(encoding="utf-8"):
            print(f"FALHA a lista do APK difere de {guardada}", file=sys.stderr)
            return 1
        print(f"ok    lista igual a {guardada.name}")
        return 0
    raise SystemExit(__doc__)


if __name__ == "__main__":
    sys.exit(principal(sys.argv[1:]))
