# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes de scripts/licencas_do_pacote.py sobre um pacote de mentira, sem ninja nem cargo. O de
verdade é conferido por ./verificar, que roda o programa."""

from __future__ import annotations

import contextlib
import io
import json
import struct
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path
from typing import ClassVar
from unittest import mock

import licencas_do_pacote as l

APACHE = "Licensed under the Apache License, Version 2.0"
BSD = "Redistribution and use in source and binary forms, with or without modification"
INVENTARIO = (
    "arquivo\tpacote\titens\tprojeto\tlicenca\tprova\n"
    "framework.jar\tandroid/app\t2\tframeworks/base\tApache-2.0\tfonte\n"
    "framework.jar\tres/*\t1\texternal/mime-support\tdomínio público\tfonte\n"
    "framework-res.apk\tres/raw\t1\tframeworks/base\tApache-2.0\tfonte\n"
)


def dex(*classes: str) -> bytes:
    """Um DEX só com as tabelas de strings, de tipos e de classes."""
    descritores = [f"L{classe};".encode() for classe in classes]
    n, inicio = len(descritores), 0x70
    tipos = inicio + 4 * n
    definicoes = tipos + 4 * n
    textos = definicoes + 32 * n
    posicoes, corpo = [], b""
    for descritor in descritores:
        posicoes.append(textos + len(corpo))
        corpo += bytes([len(descritor)]) + descritor + b"\0"
    cabecalho = bytearray(inicio)
    cabecalho[:8] = b"dex\n039\0"
    struct.pack_into("<II", cabecalho, 56, n, inicio)
    struct.pack_into("<II", cabecalho, 64, n, tipos)
    struct.pack_into("<II", cabecalho, 96, n, definicoes)
    classes_def = b"".join(struct.pack("<8I", i, *[0] * 7) for i in range(n))
    ids = struct.pack(f"<{n}I", *posicoes) + struct.pack(f"<{n}I", *range(n))
    return bytes(cabecalho) + ids + classes_def + corpo


class PacoteDeMentira(unittest.TestCase):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.raiz = Path(pasta.name).resolve()
        self.registro = {
            "arquivos": [
                {"caminho": "AVISOS.txt", "pecas": ["apk-runtime"]},
                {"caminho": "LICENSE", "pecas": ["apk-runtime"]},
                {"caminho": "commit", "pecas": ["apk-runtime"]},
                {"caminho": "system/framework/framework*", "pecas": ["framework"]},
                {"caminho": "lib/*", "pecas": ["external/lib"]},
            ],
            "pecas": {
                "apk-runtime": {"nome": "APK Runtime", "licenca": "MPL-2.0", "avisos": ["LICENSE"]},
                "framework": {"nome": "Framework", "licenca": "Apache-2.0", "avisos": []},
                "external/lib": {
                    "nome": "Biblioteca",
                    "licenca": "BSD-3-Clause",
                    "avisos": ["aosp:external/lib/NOTICE"],
                    "citacao": "Uses the Library.",
                },
            },
        }
        self.escrever("LICENSE", "Mozilla Public License\n")
        self.escrever(l.APACHE, f"{APACHE}\n")
        self.escrever("compilacao/licencas/textos/chromium.txt", f"Chromium. {BSD}\n")
        self.escrever("compilacao/licencas/framework.tsv", INVENTARIO)
        self.escrever("compilacao/licencas/framework/frameworks_base.txt", "Android Code\n")
        self.escrever("saida/art/aosp/external/lib/NOTICE", f"Lib. {BSD}\n")
        self.escrever("saida/art/boot-classpath/fontes.txt", "")
        self.escrever("saida/pacote/commit", "abc\n")
        self.escrever("saida/pacote/lib/liba.dylib", "")
        self.framework(dex("android/app/Activity", "android/app/Activity$1"))

    def escrever(self, caminho: str, conteudo: str) -> Path:
        arquivo = self.raiz / caminho
        arquivo.parent.mkdir(parents=True, exist_ok=True)
        arquivo.write_text(conteudo, encoding="utf-8")
        return arquivo

    def framework(self, classes: bytes) -> None:
        pasta = self.raiz / "saida/pacote/system/framework"
        pasta.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(pasta / "framework.jar", "w") as jar:
            jar.writestr("classes.dex", classes)
            jar.writestr("res/debian.mime.types", "")
        with zipfile.ZipFile(pasta / "framework-res.apk", "w") as apk:
            apk.writestr("res/raw/a.ogg", "")

    def rodar(self, *opcoes: str) -> tuple[int, str]:
        self.escrever("compilacao/licencas/pecas.json", json.dumps(self.registro))
        saida = io.StringIO()
        with contextlib.redirect_stdout(saida), contextlib.redirect_stderr(saida):
            codigo = l.main(["--raiz", str(self.raiz), *opcoes])
        return codigo, saida.getvalue()

    def conferir(self, *opcoes: str) -> tuple[int, str]:
        self.assertEqual(self.rodar("--gerar")[0], 0)
        return self.rodar(*opcoes)


class Conferencia(PacoteDeMentira):
    def test_pacote_completo(self) -> None:
        codigo, saida = self.conferir("--para-publicar")
        self.assertEqual(codigo, 0, saida)
        self.assertIn("6 arquivos do pacote e dos 4 itens do framework", saida)

    def test_arquivo_sem_peca_e_dito_pelo_nome(self) -> None:
        self.escrever("saida/pacote/system/novo.bin", "")
        codigo, saida = self.rodar("--gerar")
        self.assertEqual(codigo, 1)
        self.assertIn("system/novo.bin: sem peça", saida)

    def test_peca_que_o_registro_nao_tem(self) -> None:
        self.registro["arquivos"][-1]["pecas"] = ["external/outra"]
        codigo, saida = self.rodar("--gerar")
        self.assertEqual(codigo, 1)
        self.assertIn("lib/liba.dylib: external/outra sem licença", saida)

    def test_licenca_fora_da_lista(self) -> None:
        for licenca in ("BSL-1.0", "LGPL-2.1-or-later", "MPL-2.0", l.CLASSPATH, ""):
            self.registro["pecas"]["external/lib"]["licenca"] = licenca
            codigo, saida = self.conferir()
            self.assertEqual(codigo, 1, licenca)
            self.assertIn(f"external/lib: {licenca or 'nenhuma licença'}, fora da lista", saida)

    def test_as_licencas_aceitas_valem_so_para_a_peca_citada(self) -> None:
        for peca, licenca in (("kotlin-stdlib", "BSL-1.0"), ("external/icu", "NAIST-2003")):
            self.assertTrue(l.aceita(licenca, peca))
            for outra in ("", "apk-runtime", "framework", "cef"):
                self.assertFalse(l.aceita(licenca, outra), f"{licenca} em {outra}")

    def test_o_registro_do_projeto_nao_espera_decisao(self) -> None:
        do_projeto = Path(__file__).resolve().parent.parent / l.REGISTRO / "pecas.json"
        registro = json.loads(do_projeto.read_text(encoding="utf-8"))
        self.assertEqual([n for n, p in registro["pecas"].items() if "pendente" in p], [])

    def test_aviso_ausente_ou_vazio(self) -> None:
        self.escrever("saida/art/aosp/external/lib/NOTICE", " \n")
        codigo, saida = self.conferir()
        self.assertEqual(codigo, 1)
        self.assertIn("external/lib: aviso ausente ou vazio: aosp:external/lib/NOTICE", saida)

    def test_decisao_pendente_so_impede_publicar(self) -> None:
        peca = self.registro["pecas"]["external/lib"]
        peca.update(licenca="BSL-1.0", pendente="espera a escolha")
        codigo, saida = self.conferir()
        self.assertEqual(codigo, 0, saida)
        self.assertIn("espera decisão do dono do projeto: Biblioteca: espera a escolha", saida)
        codigo, saida = self.rodar("--para-publicar")
        self.assertEqual(codigo, 1)
        self.assertIn("decisão pendente: Biblioteca", saida)

    def test_registro_que_sobra(self) -> None:
        self.registro["arquivos"].append({"caminho": "bin/sumiu", "pecas": ["external/lib"]})
        codigo, saida = self.rodar("--gerar")
        self.assertEqual(codigo, 1)
        self.assertIn("bin/sumiu: regra sem arquivo", saida)
        self.registro["arquivos"].pop()
        self.registro["pecas"]["external/sobra"] = {"nome": "S", "licenca": "MIT", "avisos": []}
        codigo, saida = self.conferir()
        self.assertEqual(codigo, 1)
        self.assertIn("external/sobra: peça registrada que nenhum arquivo", saida)

    def test_classe_a_mais_no_framework(self) -> None:
        self.framework(dex("android/app/Activity", "android/app/Activity$1", "org/outra/X"))
        codigo, saida = self.conferir()
        self.assertEqual(codigo, 1)
        self.assertIn("framework.jar: org/outra tem 1 itens, e o inventário, 0", saida)

    def test_licenca_do_inventario_fora_da_lista(self) -> None:
        tabela = INVENTARIO.replace("frameworks/base\tApache-2.0", "x\tApache-2.0 AND MPL", 1)
        self.escrever("compilacao/licencas/framework.tsv", tabela)
        codigo, saida = self.conferir()
        self.assertEqual(codigo, 1)
        self.assertIn("android/app (x): Apache-2.0 AND MPL, fora da lista", saida)

    def test_projeto_do_boot_classpath_que_nenhum_jar_declara(self) -> None:
        fonte = self.escrever("saida/art/aosp/external/lib/A.java", "class A {}")
        self.escrever("saida/art/boot-classpath/fontes.txt", f"{fonte}\n")
        codigo, saida = self.conferir()
        self.assertEqual(codigo, 1)
        self.assertIn("o boot classpath compila external/lib", saida)


class Dmg(PacoteDeMentira):
    def setUp(self) -> None:
        super().setUp()
        self.registro["dmg"] = [{"caminho": "fundo.tiff", "pecas": ["apk-runtime"]}]
        self.escrever("dmg/fundo.tiff", "")
        self.escrever(f"dmg/{l.RUNTIME_NO_DMG}/lib/liba.dylib", "")
        self.escrever(f"dmg/{l.RUNTIME_NO_DMG}/AVISOS.txt", "PEÇAS\n\nAPK Runtime\n    MPL-2.0\n")

    def recusado(self, motivo: str) -> None:
        codigo, saida = self.rodar("--dmg", str(self.raiz / "dmg"))
        self.assertEqual(codigo, 1)
        self.assertIn(motivo, saida)

    def test_o_que_o_dmg_acrescenta_tem_peca(self) -> None:
        self.assertEqual(self.rodar("--dmg", str(self.raiz / "dmg")), (0, ""))
        self.escrever("dmg/leia-me.txt", "")
        self.recusado("leia-me.txt: sem peça")

    def test_registro_que_sobra(self) -> None:
        (self.raiz / "dmg/fundo.tiff").unlink()
        self.recusado("fundo.tiff: regra sem arquivo no DMG")

    def test_peca_que_o_pacote_nao_avisa(self) -> None:
        self.registro["dmg"][0]["pecas"].append("external/lib")
        self.recusado("external/lib: fora do AVISOS.txt do pacote")


class Avisos(PacoteDeMentira):
    def ler(self) -> str:
        return (self.raiz / "saida/pacote/AVISOS.txt").read_text(encoding="utf-8")

    def test_junta_citacao_peca_arquivo_e_texto(self) -> None:
        self.assertEqual(self.conferir()[0], 0)
        avisos = self.ler()
        for trecho in ("Uses the Library.", "Biblioteca\n    BSD-3-Clause", f"Lib. {BSD}"):
            self.assertIn(trecho, avisos)
        self.assertIn("lib/liba.dylib\n    Biblioteca", avisos)
        self.assertIn("Android Code", avisos)
        self.assertEqual(
            (self.raiz / "saida/pacote/LICENSE").read_text(), "Mozilla Public License\n"
        )

    def test_o_mesmo_texto_sai_uma_vez_com_todas_as_pecas(self) -> None:
        self.escrever("saida/art/aosp/external/outra/NOTICE", f"Lib.   {BSD}\n\n")
        self.escrever("saida/pacote/outra", "")
        self.registro["arquivos"].append({"caminho": "outra", "pecas": ["external/outra"]})
        self.registro["pecas"]["external/outra"] = {
            "nome": "Outra",
            "licenca": "BSD-3-Clause",
            "avisos": ["aosp:external/outra/NOTICE"],
        }
        self.assertEqual(self.conferir()[0], 0)
        self.assertEqual(self.ler().count("Lib."), 1)
        self.assertIn(f"Biblioteca, Outra\n\nLib. {BSD}", self.ler())

    def test_avisos_velhos(self) -> None:
        self.assertEqual(self.rodar("--gerar")[0], 0)
        self.escrever("saida/art/aosp/external/lib/NOTICE", f"Lib, de novo. {BSD}\n")
        codigo, saida = self.rodar()
        self.assertEqual(codigo, 1)
        self.assertIn("AVISOS.txt: ausente ou velho", saida)

    def test_aviso_dentro_do_fonte_do_boot_classpath(self) -> None:
        fonte = self.escrever("saida/art/aosp/external/lib/A.java", f"/* Copyright Y. {BSD} */")
        self.escrever("saida/art/boot-classpath/fontes.txt", f"{fonte}\n")
        self.escrever("saida/pacote/apex/javalib/a.jar", "")
        self.registro["arquivos"].append({"caminho": "apex/*", "pecas": ["external/lib"]})
        codigo, saida = self.conferir()
        self.assertEqual(codigo, 0, saida)
        self.assertIn("Copyright Y.", self.ler())

    def test_aviso_dentro_do_fonte(self) -> None:
        fonte = f"/*\n * Copyright X\n * {BSD}\n */\nint a; // {APACHE}\n"
        self.assertEqual(l.avisos_proprios(fonte), [f"Copyright X\n{BSD}"])
        self.assertEqual(l.avisos_proprios(f"# Copyright X\n# {BSD}\n"), [f"Copyright X\n{BSD}"])
        self.assertEqual(l.avisos_proprios(f'char a[] = "{BSD}";'), [])


class Ninja(PacoteDeMentira):
    """O `ninja -t` de verdade é usado na verificação; aqui, a leitura da saída dele."""

    CONSULTAS: ClassVar[dict[str, str]] = {
        "liba.dylib": "liba.dylib:\n  input: LINK\n    a.o\n    | libb.a\n    | outra.dylib\n"
        "    || ordem\n  outputs:\n    all\n",
        "a.o": "a.o:\n  input: CXX\n    | ../aosp/external/lib/a.c\n  outputs:\n    liba.dylib\n",
        "libb.a": "libb.a:\n  input: AR\n    b.o\n  outputs:\n    liba.dylib\n",
        "b.o": "b.o:\n  input: CXX\n    ../aosp/external/lib/b.c\n  outputs:\n    libb.a\n",
    }
    DEPS = (
        "a.o: #deps 2, deps mtime 1 (VALID)\n    ../aosp/external/lib/a.c\n"
        "    ../aosp/external/lib/a.h\n\n"
        "outro.o: #deps 1, deps mtime 1 (VALID)\n    ../aosp/external/nada/c.c\n"
    )

    def grafo(self) -> l.GrafoDoNinja:
        def ninja(_: l.GrafoDoNinja, ferramenta: str, *alvos: str) -> list[str]:
            if ferramenta == "deps":
                return self.DEPS.splitlines()
            if not set(alvos) <= self.CONSULTAS.keys():
                raise subprocess.CalledProcessError(1, "ninja")
            return "".join(self.CONSULTAS[alvo] for alvo in alvos).splitlines()

        self.escrever("saida/art/build/build.ninja", "")
        remendo = mock.patch.object(l.GrafoDoNinja, "_ninja", ninja)
        remendo.start()
        self.addCleanup(remendo.stop)
        return l.GrafoDoNinja(self.raiz / "saida/art/build")

    def test_fontes_de_um_binario_sem_os_da_outra_biblioteca(self) -> None:
        lib = self.raiz / "saida/art/aosp/external/lib"
        fontes = {f for f in self.grafo().fontes("liba.dylib") if f.suffix in {".c", ".h"}}
        self.assertEqual(fontes, {lib / "a.c", lib / "a.h", lib / "b.c"})

    def test_fonte_sob_licenca_que_a_peca_nao_declara(self) -> None:
        self.grafo()
        self.escrever("saida/art/aosp/external/lib/a.c", f"/* {BSD} */")
        self.escrever("saida/art/aosp/external/lib/b.c", f"/* {APACHE} */")
        self.registro["arquivos"][-1]["pecas"] = ["ninja:art"]
        codigo, saida = self.conferir()
        self.assertEqual(codigo, 1)
        self.assertIn("external/lib: external/lib/b.c está sob Apache-2.0", saida)
        self.assertNotIn("a.c", saida)

    def test_binario_que_o_build_nao_fez(self) -> None:
        self.grafo()
        self.escrever("saida/pacote/lib/estranha.dylib", "")
        self.registro["arquivos"][-1]["pecas"] = ["ninja:art"]
        codigo, saida = self.rodar("--gerar")
        self.assertEqual(codigo, 1)
        self.assertIn("lib/estranha.dylib: o ninja não registrou nenhum fonte dele", saida)

    def test_sem_build(self) -> None:
        with self.assertRaisesRegex(l.ErroDeLicenca, "sem build"):
            l.GrafoDoNinja(self.raiz / "saida/cef/build")


class Crates(unittest.TestCase):
    def test_so_o_que_entra_no_binario(self) -> None:
        def pacote(nome: str, tipo: str = "lib", fora: bool = True) -> dict:
            origem = "registry" if fora else None
            alvos = [{"kind": [tipo]}]
            return {"id": nome, "name": nome, "version": "1", "source": origem, "targets": alvos}

        def no(nome: str, **dependencias: str | None) -> dict:
            deps = [{"pkg": d, "dep_kinds": [{"kind": k}]} for d, k in dependencias.items()]
            return {"id": nome, "deps": deps}

        metadados = {
            "workspace_members": ["host", "nosso"],
            "packages": [
                pacote("host", fora=False),
                pacote("nosso", fora=False),
                pacote("liga"),
                pacote("indireta"),
                pacote("macro", "proc-macro"),
                pacote("do_build"),
                pacote("de_teste"),
                pacote("da_macro"),
            ],
            "resolve": {
                "nodes": [
                    no("host", nosso=None, macro=None, do_build="build", de_teste="dev"),
                    no("nosso", liga=None),
                    no("liga", indireta=None),
                    no("indireta"),
                    no("macro", da_macro=None),
                    no("do_build"),
                    no("de_teste"),
                    no("da_macro"),
                ]
            },
        }
        nomes = [crate["name"] for crate in l.crates_ligados(metadados, "host")]
        self.assertEqual(nomes, ["indireta", "liga"])


class Framework(unittest.TestCase):
    def test_classes_de_um_dex(self) -> None:
        self.assertEqual(l.classes_do_dex(dex("a/B", "c/D$1")), ["a/B", "c/D$1"])
        with self.assertRaisesRegex(l.ErroDeLicenca, "DEX"):
            l.classes_do_dex(b"PK\3\4" + bytes(200))

    def test_classes_que_o_d8_cria_nao_contam(self) -> None:
        do_d8 = ("a/B$$ExternalSyntheticLambda0", "a/B-IA", "a/I$-CC", "a/B$$InternalSyntheticX")
        for nome in do_d8:
            self.assertRegex(nome, l.DO_D8)
        for nome in ("a/AlertCategory$$", "a/B$1", "a/IA"):
            self.assertNotRegex(nome, l.DO_D8)


if __name__ == "__main__":
    unittest.main()
