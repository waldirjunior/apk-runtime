# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários de compilacao/ferramentas/blueprint.py."""

from __future__ import annotations

import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import blueprint as b


def ler(conteudo: str) -> b.Projeto:
    pasta = Path(tempfile.mkdtemp())
    (pasta / "Android.bp").write_text(conteudo)
    projeto = b.Projeto(pasta)
    projeto.ler("Android.bp")
    return projeto


class Sintaxe(unittest.TestCase):
    def test_variaveis_listas_e_soma(self) -> None:
        projeto = ler(
            """
            fontes = ["a.cc"]
            fontes += ["b.cc"]
            cc_library {
                name: "x",
                srcs: fontes + ["c.cc",],
                cflags: ["-DA=" + "1"],
                enabled: true,
                // comentário
                /* comentário longo */
                stl: "libc++",
            }
            """
        )
        propriedades = projeto.propriedades("x", "static", b.Contexto())
        self.assertEqual(propriedades["srcs"], ["a.cc", "b.cc", "c.cc"])
        self.assertEqual(propriedades["cflags"], ["-DA=1"])
        self.assertTrue(propriedades["enabled"])

    def test_variavel_indefinida(self) -> None:
        with self.assertRaises(b.ErroDeBlueprint):
            ler('cc_library { name: "x", srcs: nada }')

    def test_caractere_invalido(self) -> None:
        with self.assertRaises(b.ErroDeBlueprint):
            ler('cc_library { name: "x" } ;')


class AlvoEVariante(unittest.TestCase):
    def test_secoes_do_hospedeiro_darwin(self) -> None:
        projeto = ler(
            """
            cc_library {
                name: "x",
                srcs: ["comum.cc"],
                target: {
                    android: { srcs: ["android.cc"] },
                    linux: { srcs: ["linux.cc"] },
                    host: { srcs: ["host.cc"] },
                    not_windows: { srcs: ["unix.cc"] },
                    darwin: { srcs: ["darwin.cc"], enabled: true },
                    windows: { srcs: ["windows.cc"] },
                },
                arch: { arm64: { cflags: ["-DARM64"] }, x86_64: { cflags: ["-DX86"] } },
                multilib: { lib32: { cflags: ["-D32"] }, lib64: { cflags: ["-D64"] } },
                static: { cflags: ["-DESTATICO"] },
                shared: { cflags: ["-DCOMPARTILHADO"] },
            }
            """
        )
        estatica = projeto.propriedades("x", "static", b.Contexto())
        self.assertEqual(estatica["srcs"], ["comum.cc", "host.cc", "unix.cc", "darwin.cc"])
        self.assertEqual(estatica["cflags"], ["-DARM64", "-D64", "-DESTATICO"])
        compartilhada = projeto.propriedades("x", "shared", b.Contexto())
        self.assertIn("-DCOMPARTILHADO", compartilhada["cflags"])
        self.assertNotIn("-DESTATICO", compartilhada["cflags"])

    def test_defaults_vem_antes_e_escalar_do_modulo_vence(self) -> None:
        projeto = ler(
            """
            cc_defaults { name: "base", cflags: ["-DBASE"], enabled: false }
            cc_defaults { name: "meio", defaults: ["base"], cflags: ["-DMEIO"] }
            cc_library {
                name: "x",
                defaults: ["meio"],
                cflags: ["-DX"],
                target: { darwin: { enabled: true } },
            }
            """
        )
        propriedades = projeto.propriedades("x", "static", b.Contexto())
        self.assertEqual(propriedades["cflags"], ["-DBASE", "-DMEIO", "-DX"])
        self.assertTrue(propriedades["enabled"])
        self.assertNotIn("defaults", propriedades)

    def test_secoes_de_alvo_de_todos_depois_das_gerais(self) -> None:
        projeto = ler(
            """
            cc_defaults {
                name: "base",
                cflags: ["-Wall"],
                target: { host: { cflags: ["-Wno-unused-private-field"] } },
            }
            cc_defaults { name: "jni", cflags: ["-Wunused"] }
            cc_library { name: "x", defaults: ["base", "jni"], cflags: ["-DX"] }
            """
        )
        propriedades = projeto.propriedades("x", "static", b.Contexto())
        self.assertEqual(
            propriedades["cflags"], ["-Wall", "-Wunused", "-DX", "-Wno-unused-private-field"]
        )

    def test_modulo_de_stub_nao_substitui_a_biblioteca(self) -> None:
        projeto = ler(
            """
            cc_library { name: "liblog", srcs: ["log.cc"] }
            ndk_library { name: "liblog", symbol_file: "liblog.map.txt" }
            """
        )
        self.assertEqual(projeto.modulo("liblog").tipo, "cc_library")

    def test_variavel_de_configuracao_indefinida_usa_o_ramo_padrao(self) -> None:
        projeto = ler(
            """
            soong_config_module_type {
                name: "versao_config",
                module_type: "cc_defaults",
                value_variables: ["versao"],
                properties: ["srcs"],
            }
            versao_config {
                name: "versao",
                soong_config_variables: {
                    versao: {
                        srcs: ["v%s/x.c"],
                        conditions_default: { srcs: ["padrao/x.c"] },
                    },
                },
            }
            cc_library { name: "x", defaults: ["versao"], srcs: ["y.c"] }
            """
        )
        propriedades = projeto.propriedades("x", "static", b.Contexto())
        self.assertEqual(propriedades["srcs"], ["padrao/x.c", "y.c"])
        self.assertNotIn("soong_config_variables", propriedades)

    def test_modulo_ausente(self) -> None:
        projeto = ler('cc_library { name: "x", defaults: ["nao_existe"] }')
        with self.assertRaises(b.ErroDeBlueprint):
            projeto.propriedades("x", "static", b.Contexto())


class Selecao(unittest.TestCase):
    def test_select_por_sistema_e_configuracao(self) -> None:
        projeto = ler(
            """
            cc_library {
                name: "x",
                cflags: ["-DA"] + select(soong_config_variable("art", "opt"), {
                    any @ valor: [valor],
                    default: ["-Og"],
                }),
                shared_libs: select((os(), soong_config_variable("ANDROID", "SAN")), {
                    ("android", default): ["libz"],
                    (default, "true"): ["libz_san"],
                    (default, default): [],
                }),
                srcs: select(arch(), { "arm64": ["a64.cc"], default: ["outro.cc"] }),
            }
            """
        )
        padrao = projeto.propriedades("x", "static", b.Contexto())
        self.assertEqual(padrao["cflags"], ["-DA", "-Og"])
        self.assertEqual(padrao["shared_libs"], [])
        self.assertEqual(padrao["srcs"], ["a64.cc"])
        configurado = projeto.propriedades("x", "static", b.Contexto(((("art", "opt"), "-O1"),)))
        self.assertEqual(configurado["cflags"], ["-DA", "-O1"])

    def test_funcao_desconhecida(self) -> None:
        projeto = ler('cc_library { name: "x", srcs: select(misterio(), { default: [] }) }')
        with self.assertRaises(b.ErroDeBlueprint):
            projeto.propriedades("x", "static", b.Contexto())


class Arquivos(unittest.TestCase):
    def test_referencias_padroes_e_exclusoes(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        for nome in ("a/x/A.java", "a/x/B.java", "a/y/C.java", "b/D.java"):
            (pasta / nome).parent.mkdir(parents=True, exist_ok=True)
            (pasta / nome).write_text("class X {}\n")
        (pasta / "a" / "Android.bp").write_text(
            """
            filegroup {
                name: "grupo",
                srcs: ["x/**/*.java", "y/C.java"],
                exclude_srcs: ["x/B.java"],
            }
            java_library { name: "lib", srcs: [":grupo", ":outro"] }
            """
        )
        (pasta / "b" / "Android.bp").write_text('filegroup { name: "outro", srcs: ["D.java"] }')
        projeto = b.Projeto(pasta)
        projeto.ler("a/Android.bp")
        projeto.ler("b/Android.bp")
        self.assertEqual(
            projeto.arquivos("lib", b.Contexto()), ["a/x/A.java", "a/y/C.java", "b/D.java"]
        )

    def test_fontes_separam_regras_geradoras(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        for nome in ("m/a.cc", "m/g/b.cc"):
            (pasta / nome).parent.mkdir(parents=True, exist_ok=True)
            (pasta / nome).write_text("int x;\n")
        (pasta / "m" / "Android.bp").write_text(
            """
            filegroup { name: "grupo", srcs: ["g/*.cc"] }
            genrule { name: "gerador", out: ["c.cc"], cmd: "gerar > $(out)" }
            cc_library { name: "lib", srcs: ["a.cc", ":gerador", ":grupo"] }
            """
        )
        projeto = b.Projeto(pasta)
        projeto.ler("m/Android.bp")
        self.assertEqual(
            projeto.fontes("lib", "static", b.Contexto()), (["m/a.cc", "m/g/b.cc"], ["gerador"])
        )

    def test_arquivo_ou_padrao_inexistente(self) -> None:
        for fonte in ("nao/existe.java", "nada/**/*.java", ":grupo{.tag}"):
            pasta = Path(tempfile.mkdtemp())
            (pasta / "Android.bp").write_text(f'filegroup {{ name: "g", srcs: ["{fonte}"] }}')
            projeto = b.Projeto(pasta)
            projeto.ler("Android.bp")
            with self.assertRaises(b.ErroDeBlueprint, msg=fonte):
                projeto.arquivos("g", b.Contexto())


class SaidaCMake(unittest.TestCase):
    def test_escapa_e_lista_campos(self) -> None:
        propriedades = {
            "srcs": ["a.cc"],
            "cflags": ['-DNOME="v$1"', "-include stdio.h"],
            "enabled": True,
            "sanitize": {"address": False},
            "stl": "none",
        }
        texto = b.para_cmake("P", "art/x", propriedades, (["art/x/a.cc"], ["gerador"]))
        self.assertIn('set(P_DIRETORIO "art/x")', texto)
        self.assertIn('set(P_SRCS "art/x/a.cc")', texto)
        self.assertIn('set(P_SRCS_GERADAS "gerador")', texto)
        self.assertIn('set(P_CFLAGS "-DNOME=\\"v\\$1\\"" "-include" "stdio.h")', texto)
        self.assertIn('set(P_ENABLED "true")', texto)
        self.assertIn("set(P_SHARED_LIBS )", texto)
        self.assertIn('set(P_NAO_LIDAS "sanitize" "stl")', texto)

    def test_programa_grava_arquivo(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        (pasta / "Android.bp").write_text('cc_library { name: "x", srcs: ["a.cc"] }')
        (pasta / "a.cc").write_text("int x;\n")
        saida = pasta / "saida" / "x.cmake"
        argumentos = ["cmake", "--raiz", str(pasta), "--arquivo", "Android.bp", "--modulo", "x"]
        argumentos += ["--variante", "static", "--prefixo", "X", "--saida", str(saida)]
        self.assertEqual(b.main(argumentos), 0)
        self.assertIn('set(X_SRCS "a.cc")', saida.read_text())
        argumentos[6] = "y"
        with contextlib.redirect_stderr(io.StringIO()) as erro:
            self.assertEqual(b.main(argumentos), 2)
        self.assertIn("módulo y não está", erro.getvalue())


if __name__ == "__main__":
    unittest.main()
