# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes do conjunto DEX de teste do Degrau 0 (apps/dex-testes/, meta D0.1).

Conferem a árvore gerada por scripts/compilar-dex-testes: o pacote DEX traz uma classe por
programa, cada programa tem a saída esperada versionada e termina no marcador da capacidade dele.
A saída esperada foi escrita a partir da especificação da linguagem e das APIs. Rodar os
programas na JVM do hospedeiro só confere que eles produzem essa saída, isto é, que os programas
de teste estão certos antes de existir o ART no macOS; divergência é defeito do programa ou da
saída esperada, nunca motivo para copiar o que a JVM imprimiu.
"""

from __future__ import annotations

import json
import os
import struct
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
ORIGEM = RAIZ / "apps" / "dex-testes"
SAIDA = RAIZ / "saida" / "dex-testes"
CAPACIDADES_DO_DEGRAU = (
    "classes-e-heranca",
    "excecoes",
    "reflexao",
    "threads-e-sincronizacao",
    "coleta-de-lixo",
    "strings-e-colecoes",
    "arquivos",
    "sockets-locais",
    "jni",
    "abi-jni",
)
TEMPO_MAXIMO_S = 300


def carregar_manifesto() -> dict:
    return json.loads((ORIGEM / "programas.json").read_text())


def descritor(classe: str) -> str:
    return "L" + classe.replace(".", "/") + ";"


def _uleb128(dados: bytes, posicao: int) -> tuple[int, int]:
    valor = deslocamento = 0
    while True:
        byte = dados[posicao]
        posicao += 1
        valor |= (byte & 0x7F) << deslocamento
        if byte < 0x80:
            return valor, posicao
        deslocamento += 7


def classes_definidas_no_dex(dados: bytes) -> list[str]:
    """Descritores das classes definidas num arquivo DEX, lidos de class_defs pela tabela de
    tipos e pela de strings (formato do DEX, seções header_item, type_id_item e class_def_item)."""
    if dados[:4] != b"dex\n" or dados[7] != 0:
        raise ValueError("não é um arquivo DEX")
    (string_ids_off,) = struct.unpack_from("<I", dados, 60)
    (type_ids_off,) = struct.unpack_from("<I", dados, 68)
    classes_tamanho, classes_off = struct.unpack_from("<II", dados, 96)
    descritores = []
    for i in range(classes_tamanho):
        (indice_do_tipo,) = struct.unpack_from("<I", dados, classes_off + 32 * i)
        (indice_da_string,) = struct.unpack_from("<I", dados, type_ids_off + 4 * indice_do_tipo)
        (dados_da_string,) = struct.unpack_from("<I", dados, string_ids_off + 4 * indice_da_string)
        _, inicio = _uleb128(dados, dados_da_string)
        fim = dados.index(b"\0", inicio)
        descritores.append(dados[inicio:fim].decode("utf-8"))
    return descritores


def _java() -> str:
    return str(Path(os.environ["JAVA_HOME"]) / "bin" / "java")


class DescritorDex(unittest.TestCase):
    def test_uleb128(self) -> None:
        self.assertEqual(_uleb128(bytes([0x7F]), 0), (127, 1))
        self.assertEqual(_uleb128(bytes([0x80, 0x01]), 0), (128, 2))
        self.assertEqual(_uleb128(bytes([0xE5, 0x8E, 0x26]), 0), (624485, 3))

    def test_rejeita_o_que_nao_e_dex(self) -> None:
        with self.assertRaises(ValueError):
            classes_definidas_no_dex(b"PK\x03\x04" + bytes(200))


class ManifestoEEsperado(unittest.TestCase):
    def test_uma_capacidade_por_programa_cobrindo_o_degrau(self) -> None:
        capacidades = [p["capacidade"] for p in carregar_manifesto()["programas"]]
        self.assertEqual(sorted(capacidades), sorted(CAPACIDADES_DO_DEGRAU))

    def test_saida_esperada_termina_no_marcador(self) -> None:
        for programa in carregar_manifesto()["programas"]:
            nome = programa["classe"].rsplit(".", 1)[1]
            esperado = (ORIGEM / "esperado" / f"{nome}.txt").read_text(encoding="utf-8")
            with self.subTest(programa=nome):
                self.assertTrue(esperado.endswith("\n"))
                linhas = esperado.splitlines()
                self.assertEqual(linhas[-1], f"MARCADOR d0 {programa['capacidade']}")
                self.assertEqual(sum(linha.startswith("MARCADOR") for linha in linhas), 1)


class ArvoreDeSaida(unittest.TestCase):
    def setUp(self) -> None:
        if not SAIDA.is_dir():
            self.fail(f"{SAIDA} ausente: rode scripts/compilar-dex-testes")
        self.manifesto = carregar_manifesto()

    def test_arquivos_esperados(self) -> None:
        for nome in (self.manifesto["pacote_dex"], self.manifesto["biblioteca_jni"], "classes"):
            self.assertTrue((SAIDA / nome).exists(), nome)

    def test_pacote_dex_define_cada_programa(self) -> None:
        with zipfile.ZipFile(SAIDA / self.manifesto["pacote_dex"]) as pacote:
            nomes = [n for n in pacote.namelist() if n.endswith(".dex")]
            self.assertIn("classes.dex", nomes)
            definidas = set()
            for nome in nomes:
                definidas |= set(classes_definidas_no_dex(pacote.read(nome)))
        for programa in self.manifesto["programas"]:
            self.assertIn(descritor(programa["classe"]), definidas)

    def test_biblioteca_jni_exporta_o_carregamento(self) -> None:
        simbolos = subprocess.run(
            ["nm", "-gU", str(SAIDA / self.manifesto["biblioteca_jni"])],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        self.assertIn("_JNI_OnLoad", simbolos)
        self.assertIn("_Java_dextestes_Jni_soma", simbolos)


class ProgramasNaJvmDoHospedeiro(unittest.TestCase):
    def test_saida_igual_a_esperada(self) -> None:
        if not SAIDA.is_dir():
            self.fail(f"{SAIDA} ausente: rode scripts/compilar-dex-testes")
        manifesto = carregar_manifesto()
        biblioteca = SAIDA / manifesto["biblioteca_jni"]
        for programa in manifesto["programas"]:
            nome = programa["classe"].rsplit(".", 1)[1]
            with self.subTest(programa=nome), tempfile.TemporaryDirectory() as pasta:
                substituicoes = {"{pasta_vazia}": pasta, "{biblioteca_jni}": str(biblioteca)}
                argumentos = [substituicoes.get(a, a) for a in programa.get("argumentos", [])]
                resultado = subprocess.run(
                    [
                        _java(),
                        *programa.get("opcoes_da_vm", []),
                        "-cp",
                        str(SAIDA / "classes"),
                        programa["classe"],
                        *argumentos,
                    ],
                    capture_output=True,
                    timeout=TEMPO_MAXIMO_S,
                    check=False,
                )
                erros = [
                    linha
                    for linha in resultado.stderr.decode("utf-8", errors="replace").splitlines()
                    if not linha.startswith("Picked up JAVA_TOOL_OPTIONS")
                ]
                esperado = (ORIGEM / "esperado" / f"{nome}.txt").read_text(encoding="utf-8")
                self.assertEqual(resultado.stdout.decode("utf-8"), esperado)
                self.assertEqual(erros, [])
                self.assertEqual(resultado.returncode, 0)


if __name__ == "__main__":
    unittest.main()
