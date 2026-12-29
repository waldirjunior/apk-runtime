# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Tira do volume de um DMG o número da conta e o do grupo de quem o gerou (scripts/gerar-dmg).

O HFS+ guarda os dois em cada arquivo e pasta. Numa conta dada por uma empresa eles são só dela, e o
DMG é público. Montar com -owners off só os esconde, e o macOS não deixa mudar o dono sem ser
administrador. Por isso eles são trocados aqui, no catálogo do volume, com ele fora do ar. No lugar
fica o 99, o "desconhecido" do macOS, que vale como o dono de quem monta o volume.

O que não está em uso, no catálogo e no resto do volume, é zerado: ali ficam cópias velhas dos
registros e o que já foi apagado.

    dono_do_dmg.py IMAGEM     muda a imagem, que tem de ser de leitura e escrita e estar desmontada

O formato é o que a Apple publicou na nota técnica TN1150."""

from __future__ import annotations

import os
import struct
import subprocess
import sys
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from typing import BinaryIO, NamedTuple

DESCONHECIDO = 99
CABECALHO = 1024
ASSINATURA = b"H+"
FOLHA = 0xFF
DE_PASTA_OU_ARQUIVO = (1, 2)
# Onde o dono e o grupo ficam no registro de uma pasta ou de um arquivo.
DONO = 32
# As partes de um dos arquivos do próprio volume que cabem no cabeçalho dele.
EXTENSOES = 8
PEDACO = 8 << 20
# Abaixo disto o número é o que todo Mac tem, e aparece por acaso em qualquer arquivo.
MENOR_NUMERO_DE_EMPRESA = 1 << 16


class Trecho(NamedTuple):
    inicio: int
    tamanho: int


class Dono(NamedTuple):
    onde: int
    uid: int
    gid: int


@contextmanager
def disco(imagem: Path, *opcoes: str) -> Iterator[Path]:
    """O disco da imagem, sem montar o volume."""
    comando = ["hdiutil", "attach", "-nomount", "-noautoopen", *opcoes, str(imagem)]
    dito = subprocess.run(comando, capture_output=True, text=True, check=True).stdout
    linhas = [linha.split() for linha in dito.splitlines() if linha.startswith("/dev/")]
    try:
        # Sem tabela de partições, o disco inteiro é o volume.
        volume = next((p[0] for p in linhas if p[1:] == ["Apple_HFS"]), linhas[0][0])
        yield Path(volume)
    finally:
        subprocess.run(["hdiutil", "detach", "-quiet", linhas[0][0]], check=True)


class Volume:
    def __init__(self, arquivo: BinaryIO) -> None:
        self.arquivo = arquivo
        cabecalho = self.ler(Trecho(CABECALHO, 512))
        if cabecalho[:2] != ASSINATURA:
            raise ValueError("o volume não é HFS+")
        self.bloco, self.blocos = struct.unpack_from(">II", cabecalho, 40)
        self.ocupacao = self.trechos(cabecalho[112:192])
        self.catalogo = self.trechos(cabecalho[272:352])
        inicio = self.do_catalogo(0, 512)
        (self.no,) = struct.unpack_from(">H", inicio, 32)
        (self.nos,) = struct.unpack_from(">I", inicio, 36)

    def ler(self, trecho: Trecho) -> bytes:
        self.arquivo.seek(trecho.inicio)
        lido = self.arquivo.read(trecho.tamanho)
        if len(lido) != trecho.tamanho:
            raise ValueError("o volume acaba antes do que diz")
        return lido

    def gravar(self, inicio: int, dados: bytes) -> None:
        self.arquivo.seek(inicio)
        self.arquivo.write(dados)

    def trechos(self, ficha: bytes) -> list[Trecho]:
        (blocos,) = struct.unpack_from(">I", ficha, 12)
        partes = [struct.unpack_from(">II", ficha, 16 + 8 * n) for n in range(EXTENSOES)]
        if sum(quantos for _, quantos in partes) != blocos:
            raise ValueError("um arquivo do volume está em mais partes do que se lê aqui")
        return [Trecho(i * self.bloco, q * self.bloco) for i, q in partes if q]

    def lugar_no_catalogo(self, posicao: int) -> int:
        for trecho in self.catalogo:
            if posicao < trecho.tamanho:
                return trecho.inicio + posicao
            posicao -= trecho.tamanho
        raise ValueError("o catálogo acaba antes do que diz")

    def do_catalogo(self, posicao: int, tamanho: int) -> bytes:
        return self.ler(Trecho(self.lugar_no_catalogo(posicao), tamanho))

    def nos_do_catalogo(self) -> Iterator[tuple[int, bytes, list[int]]]:
        """O lugar no volume de cada nó em uso, o conteúdo dele e onde cada registro começa. O
        último número é onde começa o espaço livre."""
        usados = self.nos_em_uso()
        for numero in range(self.nos):
            if numero in usados:
                no = self.do_catalogo(numero * self.no, self.no)
                (quantos,) = struct.unpack_from(">H", no, 10)
                inicios = struct.unpack_from(f">{quantos + 1}H", no, self.no - 2 * (quantos + 1))
                yield self.lugar_no_catalogo(numero * self.no), no, list(reversed(inicios))

    def nos_em_uso(self) -> set[int]:
        """O mapa começa no terceiro registro do primeiro nó e segue nos nós de mapa."""
        bits, numero, registro = b"", 0, 2
        while True:
            no = self.do_catalogo(numero * self.no, self.no)
            lugar = self.no - 2 * (registro + 1)
            fim, inicio = struct.unpack_from(">HH", no, lugar - 2)
            bits += no[inicio:fim]
            (numero,) = struct.unpack_from(">I", no, 0)
            registro = 0
            if numero == 0:
                break
        return {n for n in range(self.nos) if bits[n // 8] & (0x80 >> n % 8)}

    def donos(self) -> Iterator[Dono]:
        """O dono e o grupo de cada arquivo e pasta, e onde estão no volume."""
        for lugar, no, inicios in self.nos_do_catalogo():
            if no[8] != FOLHA:
                continue
            for inicio in inicios[:-1]:
                (chave,) = struct.unpack_from(">H", no, inicio)
                registro = inicio + 2 + chave
                (tipo,) = struct.unpack_from(">H", no, registro)
                if tipo in DE_PASTA_OU_ARQUIVO:
                    yield Dono(
                        lugar + registro + DONO, *struct.unpack_from(">II", no, registro + DONO)
                    )

    def zerar_o_livre(self) -> None:
        usados = self.nos_em_uso()
        for numero in set(range(self.nos)) - usados:
            self.gravar(self.lugar_no_catalogo(numero * self.no), bytes(self.no))
        for lugar, no, inicios in list(self.nos_do_catalogo()):
            livre = self.no - 2 * len(inicios) - inicios[-1]
            if no[8] in (FOLHA, 0):
                self.gravar(lugar + inicios[-1], bytes(livre))
        mapa = b"".join(self.ler(trecho) for trecho in self.ocupacao)
        inicio = None
        for bloco in range(self.blocos + 1):
            livre_aqui = bloco < self.blocos and not mapa[bloco // 8] & (0x80 >> bloco % 8)
            if livre_aqui and inicio is None:
                inicio = bloco
            elif not livre_aqui and inicio is not None:
                self.zerar(Trecho(inicio * self.bloco, (bloco - inicio) * self.bloco))
                inicio = None

    def zerar(self, trecho: Trecho) -> None:
        fim = trecho.inicio + trecho.tamanho
        for inicio in range(trecho.inicio, fim, PEDACO):
            self.gravar(inicio, bytes(min(PEDACO, fim - inicio)))


def tirar(imagem: Path) -> int:
    """Troca o dono e o grupo que são os desta conta. Diz em quantos lugares."""
    meu, do_grupo = os.getuid(), os.getgid()
    trocados = 0
    with disco(imagem) as volume:
        with volume.open("r+b") as arquivo:
            aberto = Volume(arquivo)
            for dono in list(aberto.donos()):
                uid = DESCONHECIDO if dono.uid == meu else dono.uid
                gid = DESCONHECIDO if dono.gid == do_grupo else dono.gid
                if (uid, gid) != (dono.uid, dono.gid):
                    aberto.gravar(dono.onde, struct.pack(">II", uid, gid))
                    trocados += 1
            aberto.zerar_o_livre()
        subprocess.run(["fsck_hfs", "-fn", str(volume)], capture_output=True, check=True)
    return trocados


def marcas_da_conta() -> list[bytes]:
    """Como o uid e o gid desta conta apareceriam em qualquer arquivo: juntos, em binário, nas duas
    ordens, e em texto. Um número pequeno é o de todo Mac, e não diz nada."""
    uid, gid = os.getuid(), os.getgid()
    if uid < MENOR_NUMERO_DE_EMPRESA:
        return []
    marcas = [struct.pack(ordem + "II", uid, gid) for ordem in "<>"]
    grandes = [n for n in (uid, gid) if n >= MENOR_NUMERO_DE_EMPRESA]
    return marcas + [str(numero).encode() for numero in grandes]


def marcas_em(arquivo: Path) -> list[bytes]:
    """As marcas da conta que estão no arquivo, ou no disco, lido inteiro."""
    achadas, resto, marcas = set(), b"", marcas_da_conta()
    with arquivo.open("rb") as aberto:
        while pedaco := aberto.read(PEDACO):
            visto = resto + pedaco
            achadas |= {marca for marca in marcas if marca in visto}
            resto = visto[-32:]
    return sorted(achadas)


def principal(argumentos: list[str]) -> int:
    if len(argumentos) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    print(f"dono tirado de {tirar(Path(argumentos[0]))} arquivos e pastas do volume")
    return 0


if __name__ == "__main__":
    sys.exit(principal(sys.argv[1:]))
