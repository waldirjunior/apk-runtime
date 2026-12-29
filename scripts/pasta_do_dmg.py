# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""A pasta que a pessoa vê ao abrir o DMG do APK Runtime (scripts/gerar-dmg, ADR 0049): o tamanho da
janela, o lugar dos ícones e o fundo.

O Finder lê isso do .DS_Store do volume. O arquivo é escrito aqui, e não pelo Finder: pedir a ele
abriria uma janela na tela e o pedido de permissão para controlar outro app. O formato não tem
documentação da Apple; o que se sabe dele é público (uma árvore B, "DSDB", dentro de um alocador de
blocos, "Bud1"), e aqui cabe tudo num nó só.

    pasta_do_dmg.py gravar VOLUME     escreve o .DS_Store do volume montado, que já tem o fundo
    pasta_do_dmg.py medidas           largura, altura e o centro de cada ícone, para o desenho
"""

from __future__ import annotations

import ctypes
import os
import plistlib
import struct
import sys
from pathlib import Path

VOLUME = "APK Runtime"
APP = "APK Runtime.app"
DESTINO = "Aplicativos"
FUNDO = ".background/fundo.tiff"
LARGURA, ALTURA = 640, 380
LADO_DO_ICONE = 128
CENTROS = {APP: (170, 210), DESTINO: (470, 210)}
# A barra de título do Finder entra na altura da janela.
BARRA = 28

ALIAS_CABECALHO = 150
ALIAS_PONTO_DE_MONTAGEM = 0x13
ALIAS_DA_IMAGEM = 0x14
ALIAS_FIM = 0xFFFF

BLOCO_DA_RAIZ = 0x800
BLOCO_DO_NO = 0x1000
BLOCO_DA_ARVORE = 0x20
TAMANHO_DO_NO = 0x1000

SERVICOS = ctypes.CDLL("/System/Library/Frameworks/CoreServices.framework/CoreServices")
SERVICOS.FSPathMakeRef.argtypes = [ctypes.c_char_p, ctypes.c_void_p, ctypes.c_void_p]
SERVICOS.FSNewAlias.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
SERVICOS.GetAliasSize.argtypes = [ctypes.c_void_p]
SERVICOS.GetAliasSize.restype = ctypes.c_long
SERVICOS.DisposeHandle.argtypes = [ctypes.c_void_p]


def alias_do_sistema(arquivo: Path) -> bytes:
    referencia = (ctypes.c_ubyte * 80)()
    alca = ctypes.POINTER(ctypes.c_void_p)()
    erro = SERVICOS.FSPathMakeRef(os.fsencode(arquivo), referencia, None)
    erro = erro or SERVICOS.FSNewAlias(None, referencia, ctypes.byref(alca))
    if erro:
        raise OSError(f"{arquivo}: o macOS não fez o alias (erro {erro})")
    dados = ctypes.string_at(alca[0], SERVICOS.GetAliasSize(alca))
    SERVICOS.DisposeHandle(alca)
    return dados


def alias_do_fundo(arquivo: Path) -> bytes:
    """O alias da imagem, como se o volume estivesse onde a pessoa o monta. O do sistema guarda onde
    ele está agora e, do disco desta máquina, o nome e o caminho do DMG."""
    dados = alias_do_sistema(arquivo)
    partes, posicao = [dados[:ALIAS_CABECALHO]], ALIAS_CABECALHO
    while True:
        tipo, tamanho = struct.unpack_from(">HH", dados, posicao)
        if tipo == ALIAS_FIM:
            break
        fim = posicao + 4 + tamanho + tamanho % 2
        if tipo not in (ALIAS_PONTO_DE_MONTAGEM, ALIAS_DA_IMAGEM):
            partes.append(dados[posicao:fim])
        posicao = fim
    montado = f"/Volumes/{VOLUME}".encode()
    partes.append(struct.pack(">HH", ALIAS_PONTO_DE_MONTAGEM, len(montado)) + montado)
    partes.append(b"\0" * (len(montado) % 2) + struct.pack(">HH", ALIAS_FIM, 0))
    inteiro = b"".join(partes)
    return inteiro[:4] + struct.pack(">H", len(inteiro)) + inteiro[6:]


def registro(nome: str, codigo: bytes, tipo: bytes, valor: bytes) -> bytes:
    escrito = nome.encode("utf-16-be")
    return struct.pack(">I", len(escrito) // 2) + escrito + codigo + tipo + valor


def blob(dados: bytes) -> bytes:
    return struct.pack(">I", len(dados)) + dados


def registros(alias: bytes) -> list[bytes]:
    """Na ordem do formato: por nome, sem distinguir maiúscula, e depois pelo código."""
    janela = {
        "WindowBounds": f"{{{{200, 200}}, {{{LARGURA}, {ALTURA + BARRA}}}}}",
        **dict.fromkeys(
            (
                *("ContainerShowSidebar", "PreviewPaneVisibility", "ShowPathbar", "ShowSidebar"),
                *("ShowStatusBar", "ShowTabView", "ShowToolbar"),
            ),
            False,
        ),
    }
    icones = {
        "viewOptionsVersion": 1,
        "arrangeBy": "none",
        "backgroundType": 2,
        "backgroundImageAlias": alias,
        **dict.fromkeys(("backgroundColorRed", "backgroundColorGreen", "backgroundColorBlue"), 1.0),
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "gridSpacing": 100.0,
        "iconSize": float(LADO_DO_ICONE),
        "labelOnBottom": True,
        "showIconPreview": False,
        "showItemInfo": False,
        "textSize": 13.0,
    }

    def propriedades(valor: dict[str, object]) -> bytes:
        return blob(plistlib.dumps(valor, fmt=plistlib.FMT_BINARY))

    lugares = [
        registro(nome, b"Iloc", b"blob", blob(struct.pack(">IIII", x, y, 0xFFFFFFFF, 0xFFFF0000)))
        for nome, (x, y) in sorted(CENTROS.items(), key=lambda item: item[0].lower())
    ]
    return [
        registro(".", b"bwsp", b"blob", propriedades(janela)),
        registro(".", b"icvp", b"blob", propriedades(icones)),
        registro(".", b"vSrn", b"long", struct.pack(">I", 1)),
        *lugares,
    ]


def ds_store(itens: list[bytes]) -> bytes:
    no = struct.pack(">II", 0, len(itens)) + b"".join(itens)
    if len(no) > TAMANHO_DO_NO:
        raise ValueError("os registros não cabem num nó só")
    # O nó de cima, quantos níveis há abaixo dele, os registros, os nós e o tamanho de cada um.
    arvore = struct.pack(">IIIII", 2, 0, len(itens), 1, TAMANHO_DO_NO)

    def endereco(posicao: int, tamanho: int) -> int:
        return posicao | (tamanho.bit_length() - 1)

    raiz_tamanho = BLOCO_DO_NO - BLOCO_DA_RAIZ
    enderecos = [
        endereco(BLOCO_DA_RAIZ, raiz_tamanho),
        endereco(BLOCO_DA_ARVORE, 0x20),
        endereco(BLOCO_DO_NO, TAMANHO_DO_NO),
    ]
    raiz = struct.pack(">II", len(enderecos), 0)
    raiz += struct.pack(">256I", *enderecos, *[0] * (256 - len(enderecos)))
    raiz += struct.pack(">IB4sI", 1, 4, b"DSDB", 1)
    # O que está livre de cada tamanho, de 2^0 a 2^31.
    ocupados = {BLOCO_DA_RAIZ, BLOCO_DO_NO}
    for expoente in range(32):
        usado = expoente <= 5 or expoente == 31 or 1 << expoente in ocupados
        livre = [] if usado else [1 << expoente]
        raiz += struct.pack(f">I{len(livre)}I", len(livre), *livre)

    arquivo = bytearray(BLOCO_DO_NO + TAMANHO_DO_NO)
    cabecalho = b"Bud1" + struct.pack(">III", BLOCO_DA_RAIZ, raiz_tamanho, BLOCO_DA_RAIZ)
    cabecalho += bytes.fromhex("0000100c000000870000200b00000000")
    for posicao, dados in (
        (0, cabecalho),
        (BLOCO_DA_ARVORE, arvore),
        (BLOCO_DA_RAIZ, raiz),
        (BLOCO_DO_NO, no),
    ):
        arquivo[posicao : posicao + len(dados)] = dados
    # Os endereços contam a partir do quinto byte.
    return struct.pack(">I", 1) + bytes(arquivo)


def ler(dados: bytes) -> dict[tuple[str, str], bytes]:
    """O que um .DS_Store de um nó só diz: (nome, código) e o valor cru."""
    posicao = 4 + BLOCO_DO_NO
    _, quantos = struct.unpack_from(">II", dados, posicao)
    posicao += 8
    lidos = {}
    for _ in range(quantos):
        (letras,) = struct.unpack_from(">I", dados, posicao)
        posicao += 4
        nome = dados[posicao : posicao + 2 * letras].decode("utf-16-be")
        posicao += 2 * letras
        codigo, tipo, valor = struct.unpack_from(">4s4sI", dados, posicao)
        posicao += 12
        if tipo == b"blob":
            lidos[nome, codigo.decode()] = dados[posicao : posicao + valor]
            posicao += valor
        else:
            lidos[nome, codigo.decode()] = struct.pack(">I", valor)
    return lidos


def principal(argumentos: list[str]) -> int:
    if argumentos == ["medidas"]:
        print(LARGURA, ALTURA, *(n for nome in (APP, DESTINO) for n in CENTROS[nome]))
    elif len(argumentos) == 2 and argumentos[0] == "gravar":
        volume = Path(argumentos[1])
        dados = ds_store(registros(alias_do_fundo(volume / FUNDO)))
        (volume / ".DS_Store").write_bytes(dados)
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(principal(sys.argv[1:]))
