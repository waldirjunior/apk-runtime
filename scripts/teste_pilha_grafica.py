# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes da pilha gráfica do Degrau B (parte gráfica da B.2): o libhwui ligado ao
libandroid_runtime do Runtime, com o Skia, o FreeType, os codecs e o mapa de fontes do sistema,
rodando de verdade.

O programa tests/degrau-b-framework-sem-janela/graficos/PilhaGrafica.java roda por
scripts/executar-art --framework e imprime uma linha por caso; as larguras de texto que ele mede são
conferidas aqui contra as métricas lidas do próprio arquivo da Roboto do pacote (tabelas cmap, hmtx
e head), sem passar pelo Skia nem pelo minikin.
"""

from __future__ import annotations

import math
import re
import shutil
import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_vm_art import TESTE, compilar_contra_o_framework, executar_art, raiz_de_teste

RAIZ = Path(__file__).resolve().parent.parent
PROGRAMA = RAIZ / "tests" / "degrau-b-framework-sem-janela" / "graficos" / "PilhaGrafica.java"
ROBOTO = RAIZ / "saida" / "pacote" / "system" / "fonts" / "Roboto-Regular.ttf"
PRAZO_S = 120
TAMANHO = 100.0


def tabelas(fonte: bytes) -> dict[str, bytes]:
    quantas = struct.unpack(">H", fonte[4:6])[0]
    resultado = {}
    for i in range(quantas):
        etiqueta, _, inicio, tamanho = struct.unpack(">4sIII", fonte[12 + 16 * i : 28 + 16 * i])
        resultado[etiqueta.decode()] = fonte[inicio : inicio + tamanho]
    return resultado


def glifo(cmap: bytes, caractere: int) -> int:
    """O glifo de um caractere pela subtabela Unicode da cmap (formato 12 ou 4); 0 se não há."""
    quantas = struct.unpack(">H", cmap[2:4])[0]
    subtabelas = {}
    for i in range(quantas):
        plataforma, codificacao, inicio = struct.unpack(">HHI", cmap[4 + 8 * i : 12 + 8 * i])
        subtabelas[(plataforma, codificacao)] = inicio
    if (3, 10) in subtabelas:
        inicio = subtabelas[(3, 10)]
        grupos = struct.unpack(">I", cmap[inicio + 12 : inicio + 16])[0]
        for g in range(grupos):
            primeiro, ultimo, base = struct.unpack(
                ">III", cmap[inicio + 16 + 12 * g : inicio + 28 + 12 * g]
            )
            if primeiro <= caractere <= ultimo:
                return base + caractere - primeiro
        return 0
    inicio = subtabelas[(3, 1)]
    segmentos = struct.unpack(">H", cmap[inicio + 6 : inicio + 8])[0] // 2

    def campo(deslocamento: int, i: int) -> int:
        return struct.unpack(">H", cmap[deslocamento + 2 * i : deslocamento + 2 * i + 2])[0]

    finais = inicio + 14
    iniciais = finais + 2 * segmentos + 2
    deltas = iniciais + 2 * segmentos
    deslocamentos = deltas + 2 * segmentos
    for i in range(segmentos):
        if campo(iniciais, i) <= caractere <= campo(finais, i):
            if campo(deslocamentos, i) == 0:
                return (caractere + campo(deltas, i)) & 0xFFFF
            posicao = (
                deslocamentos
                + 2 * i
                + campo(deslocamentos, i)
                + 2 * (caractere - campo(iniciais, i))
            )
            indice = struct.unpack(">H", cmap[posicao : posicao + 2])[0]
            return (indice + campo(deltas, i)) & 0xFFFF if indice else 0
    return 0


def largura_esperada(fonte: bytes, texto: str, tamanho: float) -> float:
    """A soma dos avanços horizontais dos glifos do texto na instância padrão, sem kerning, cada um
    arredondado ao pixel inteiro, como o FreeType o devolve com hinting (FT_PIX_ROUND), que é o
    que o Paint padrão do Android pede."""
    t = tabelas(fonte)
    unidades = struct.unpack(">H", t["head"][18:20])[0]
    metricas_longas = struct.unpack(">H", t["hhea"][34:36])[0]
    total = 0
    for caractere in texto:
        indice = min(glifo(t["cmap"], ord(caractere)), metricas_longas - 1)
        avanco = struct.unpack(">H", t["hmtx"][4 * indice : 4 * indice + 2])[0]
        total += math.floor(avanco * tamanho / unidades + 0.5)
    return float(total)


def largura_medida(saida: str, rotulo: str) -> float:
    achado = re.search(rf"^measureText {re.escape(rotulo)} {TAMANHO}: (\S+)$", saida, re.M)
    if achado is None:
        raise AssertionError(f"sem a medida de {rotulo} na saída:\n{saida}")
    return float(achado.group(1))


class MetricasDaRoboto(unittest.TestCase):
    def test_glifos_e_avancos_de_uma_fonte_minima(self) -> None:
        # Uma fonte com cmap formato 4 (A e B nos glifos 1 e 2), hmtx de 3 glifos e 1000 unidades.
        cmap4 = struct.pack(
            ">HHHHHHH" + "HH" + "H" + "HH" + "hh" + "HH",
            4, 32, 0, 4, 2, 0, 0,
            0x42, 0xFFFF,
            0,
            0x41, 0xFFFF,
            -0x40, 1,
            0, 0,
        )  # fmt: skip
        cmap = struct.pack(">HHHHI", 0, 1, 3, 1, 12) + cmap4
        head = bytes(18) + struct.pack(">H", 1000) + bytes(34)
        hhea = bytes(34) + struct.pack(">H", 3)
        hmtx = struct.pack(">HhHhHh", 500, 0, 600, 0, 700, 0)
        conteudo = {"cmap": cmap, "head": head, "hhea": hhea, "hmtx": hmtx}
        cabecalho = struct.pack(">IHHHH", 0x10000, len(conteudo), 0, 0, 0)
        diretorio, corpo = b"", b""
        inicio = 12 + 16 * len(conteudo)
        for etiqueta, dados in conteudo.items():
            diretorio += struct.pack(
                ">4sIII", etiqueta.encode(), 0, inicio + len(corpo), len(dados)
            )
            corpo += dados
        fonte = cabecalho + diretorio + corpo
        self.assertEqual(glifo(tabelas(fonte)["cmap"], 0x41), 1)
        self.assertEqual(glifo(tabelas(fonte)["cmap"], 0x43), 0)
        self.assertEqual(largura_esperada(fonte, "AB", 10.0), 13.0)
        self.assertEqual(largura_esperada(fonte, "C", 10.0), 5.0)
        self.assertEqual(largura_esperada(fonte, "AB", 1.25), 2.0)


class PilhaGrafica(unittest.TestCase):
    def test_fontes_desenho_codecs_e_glifo_ausente(self) -> None:
        if not ROBOTO.is_file():
            self.fail(f"{ROBOTO} ausente: rode scripts/empacotar")
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        dex = compilar_contra_o_framework(PROGRAMA, pasta)
        resultado = executar_art(
            [
                *raiz_de_teste(pasta),
                "--framework",
                "-Xmx128m",
                "-cp",
                f"{TESTE}/{dex.name}",
                "graficos.PilhaGrafica",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        saida = resultado.stdout
        linhas = [x for x in saida.splitlines() if not x.startswith("measureText ")]
        self.assertEqual(
            linhas,
            [
                "Typeface.DEFAULT: sans-serif, 13 nomes no mapa",
                "Canvas sobre Bitmap: retângulo com a cor exata, fundo intacto",
                "Canvas sobre Bitmap: texto dentro da caixa medida, nada fora dela",
                "PNG: 64x48, pixels iguais",
                "JPEG: 64x48",
                "WebP: 64x48",
                "Bitmap: pixels em RGBA na memória, nos dois sentidos",
                "PNG, JPEG e WebP de fora: a cor certa",
            ],
            resultado.stderr[-3000:],
        )
        fonte = ROBOTO.read_bytes()
        self.assertEqual(
            largura_medida(saida, "0123456789"), largura_esperada(fonte, "0123456789", TAMANHO)
        )
        # Sem fonte de reserva, o caractere sai com o glifo ausente (.notdef, o glifo 0) da Roboto.
        self.assertEqual(glifo(tabelas(fonte)["cmap"], 0x4E2D), 0)
        self.assertEqual(
            largura_medida(saida, "U+4E2D"), largura_esperada(fonte, "\u4e2d", TAMANHO)
        )


if __name__ == "__main__":
    unittest.main()
