#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários de scripts/guias_nas_duas_linguas.py e dos comandos que os guias dão."""

import json
import os
import re
import subprocess
import unittest
from pathlib import Path

import guias_nas_duas_linguas as g

RAIZ = Path(__file__).resolve().parent.parent
# Um programa do projeto com o que vem depois dele. Sem nada depois, é só o nome de um arquivo.
NUMA_FRASE = re.compile(r"`((?:\./|scripts/)[\w./-]+) [^`\n]+`")
BLOCO = re.compile(r"^```sh\n(.*?)^```", re.M | re.S)
NUM_BLOCO = re.compile(r"(?:^|&& )((?:\./|scripts/)[\w./-]+)", re.M)

PORTUGUES = (
    "# Memória\n\n1.500 linhas em 0,77 s ([ADR](../adr/0009.md#a)) e [arte](arte.md#o-fim).\n"
)
INGLES = (
    "# Memory\n\n1,500 lines in 0.77 s ([ADR](../../adr/0009.md#a)) and [art](arte.md#the-end).\n"
)


class Guias(unittest.TestCase):
    def setUp(self) -> None:
        self.arquivos = {
            "docs/guias/memoria.md": PORTUGUES,
            "docs/en/guides/memoria.md": INGLES,
        }
        self.registrar()

    def ler(self, nome: str) -> bytes:
        return self.arquivos[nome].encode()

    def registrar(self) -> None:
        self.arquivos[g.REGISTRO] = json.dumps(g.resumos(self.ler, list(self.arquivos)))

    def problemas(self) -> list[str]:
        return g.problemas(self.ler, list(self.arquivos))

    def test_guias_iguais_passam(self) -> None:
        self.assertEqual(self.problemas(), [])

    def test_mudanca_numa_lingua_so(self) -> None:
        self.arquivos["docs/guias/memoria.md"] += "Mais uma frase.\n"
        self.assertEqual(
            self.problemas(),
            ["docs/guias/memoria.md: mudou só em português: leve a mudança ao inglês"],
        )
        self.arquivos["docs/guias/memoria.md"] = PORTUGUES
        self.arquivos["docs/en/guides/memoria.md"] += "One more sentence.\n"
        self.assertEqual(
            self.problemas(),
            ["docs/en/guides/memoria.md: mudou só em inglês: leve a mudança ao português"],
        )

    def test_mudanca_nas_duas_pede_o_registro(self) -> None:
        self.arquivos["docs/guias/memoria.md"] += "Mais uma frase.\n"
        self.arquivos["docs/en/guides/memoria.md"] += "One more sentence.\n"
        self.assertEqual(
            self.problemas(),
            [f"memoria.md: mudou nas duas línguas: confira os textos e rode {g.COMANDO}"],
        )
        self.registrar()
        self.assertEqual(self.problemas(), [])

    def test_numero_e_link_diferentes_aparecem_mesmo_com_o_registro(self) -> None:
        self.arquivos["docs/en/guides/memoria.md"] = INGLES.replace("0.77", "0.78").replace(
            "0009", "0010"
        )
        self.registrar()
        self.assertEqual(
            self.problemas(),
            [
                "docs/en/guides/memoria.md: link só em português: docs/adr/0009.md#a",
                "docs/en/guides/memoria.md: link só em inglês: docs/adr/0010.md#a",
                "docs/en/guides/memoria.md: número só em português: 077",
                "docs/en/guides/memoria.md: número só em inglês: 078",
            ],
        )

    def test_guia_que_falta_numa_lingua(self) -> None:
        del self.arquivos["docs/en/guides/memoria.md"]
        self.registrar()
        self.assertEqual(
            self.problemas(), ["docs/en/guides/memoria.md: o guia só existe na outra língua"]
        )

    def test_guia_apagado_sai_do_registro(self) -> None:
        del self.arquivos["docs/en/guides/memoria.md"]
        del self.arquivos["docs/guias/memoria.md"]
        self.assertEqual(self.problemas(), [f"{g.REGISTRO}: memoria.md não existe mais"])

    def test_os_indices_se_apontam_e_podem_ter_numeros_diferentes(self) -> None:
        self.arquivos["docs/guias/README.md"] = "[em inglês](../en/guides/README.md)\n"
        self.arquivos["docs/en/guides/README.md"] = "[in Portuguese](../../guias/README.md) 2\n"
        self.registrar()
        self.assertEqual(self.problemas(), [])


class Comandos(unittest.TestCase):
    def setUp(self) -> None:
        pastas = (RAIZ / g.PORTUGUES, RAIZ / g.INGLES)
        self.guias = {
            str(guia.relative_to(RAIZ)): guia.read_text(encoding="utf-8")
            for pasta in pastas
            for guia in pasta.glob("*.md")
        }

    def test_o_programa_que_um_guia_manda_rodar_roda(self) -> None:
        comandos = set()
        for guia, texto in self.guias.items():
            blocos = "".join(BLOCO.findall(texto))
            for programa in NUMA_FRASE.findall(texto) + NUM_BLOCO.findall(blocos):
                comandos.add((guia, programa))
        self.assertGreater(len(comandos), 5)
        nao_rodam = [(g, p) for g, p in sorted(comandos) if not os.access(RAIZ / p, os.X_OK)]
        self.assertEqual(nao_rodam, [])

    def test_o_que_os_comandos_escrevem_nao_muda_a_arvore(self) -> None:
        """Com um arquivo novo fora do que o git ignora, montar-versao recusa a árvore."""
        for pasta in (g.PORTUGUES, g.INGLES):
            guia = f"{pasta}publicar-uma-versao.md"
            blocos = "".join(BLOCO.findall(self.guias[guia]))
            escritos = set(re.findall(r"--(?:notes-file|dir) (\S+)", blocos))
            self.assertEqual(len(escritos), 2, guia)
            comando = ["git", "check-ignore", *escritos]
            ignorados = subprocess.run(
                comando, cwd=RAIZ, capture_output=True, text=True, check=False
            ).stdout.split()
            self.assertEqual(escritos - set(ignorados), set(), guia)


if __name__ == "__main__":
    unittest.main()
