# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes de scripts/inventario_do_framework.py, sem rede: os projetos do AOSP são de mentira."""

from __future__ import annotations

import unittest
from unittest import mock

import inventario_do_framework as i

FLAGS = '# x\npackage: "com.android.sdksandbox.flags"\ncontainer: "system"\n'
PROTO = """
package android.app;
option java_package = "com.exemplo";
// message Comentada {}
message Tarefa { enum Estado { A = 0; } }
"""
XSD = """
xsd_config {
    name: "exibicao",
    srcs: ["exibicao/config.xsd"],
    package_name: "com.android.server.display.config",
}
"""
CONTEUDOS = {
    "core/java/android/app/Activity.java": "class Activity { void onCreate() {} }",
    "core/java/android/app/IApp.aidl": "interface IApp {}",
    "sdk/flags.aconfig": FLAGS,
    "proto/tarefa_nova.proto": PROTO,
    "services/Android.bp": XSD,
    "services/exibicao/config.xsd": "<xs:schema/>",
    "radio/1.0/IRadio.hal": "interface IRadio {}",
    "radio/1.0/types.hal": "enum Tipo {}",
    "core/java/android/widget/Button.java": "class Button {}",
    "outra/pasta/SoAqui.java": "class SoAqui {}",
    "tests/src/android/app/Activity.java": "class Activity {}",
}


def membro(nome: str, acesso: int = 0) -> i.ac.Membro:
    return i.ac.Membro(False, nome, "()V", acesso)


def classe(*membros: i.ac.Membro) -> i.ac.Classe:
    return i.ac.Classe("a/B", None, (), 0, "B.java", membros, frozenset(), (), frozenset())


class DaClasseAoFonte(unittest.TestCase):
    def setUp(self) -> None:
        arquivos = [i.Arquivo("frameworks/base", c, c) for c in CONTEUDOS]
        arquivos.append(i.Arquivo("external/guava", "g/com/google/common/base/Joiner.java", "j"))
        listas = {"frameworks/base": arquivos[:-1], "external/guava": arquivos[-1:]}
        with mock.patch.object(i, "ler", lambda a: {x: CONTEUDOS[x.blob].encode() for x in a}):
            self.indice = i.Indice(listas)

    def achar(self, pacote: str, fonte: str) -> tuple[str, str] | None:
        achado = self.indice.achar(pacote, fonte)
        return achado and (achado[0], achado[1][0].caminho)

    def test_pelo_pacote_e_pelo_nome_do_arquivo(self) -> None:
        esperado = (i.FONTE, "core/java/android/app/Activity.java")
        self.assertEqual(self.achar("android/app", "Activity.java"), esperado)

    def test_pacote_que_o_build_mudou(self) -> None:
        esperado = (i.FONTE, "g/com/google/common/base/Joiner.java")
        achado = self.achar("android/media/internal/guava_common/base", "Joiner.java")
        self.assertEqual(achado, esperado)

    def test_gerados(self) -> None:
        casos = {
            ("android/app", "IApp.java"): "core/java/android/app/IApp.aidl",
            ("com/android/sdksandbox/flags", "FeatureFlagsImpl.java"): "sdk/flags.aconfig",
            ("android/app/sdksandbox/flags", "Flags.java"): "sdk/flags.aconfig",
            ("com/exemplo", "Tarefa.java"): "proto/tarefa_nova.proto",
            ("com/exemplo", "TarefaNova.java"): "proto/tarefa_nova.proto",
            ("com/exemplo/nano", "Estado.java"): "proto/tarefa_nova.proto",
            ("android/app", "AppProtoEnums.java"): "proto/tarefa_nova.proto",
            ("com/android/server/display/config", "Ponto.java"): "services/exibicao/config.xsd",
            ("android/hardware/radio/V1_0", "IRadio.java"): "radio/1.0/IRadio.hal",
            ("android/hardware/radio/V1_0", "Tipo.java"): "radio/1.0/types.hal",
            ("android/widget", "Button$InspectionCompanion.java"): (
                "core/java/android/widget/Button.java"
            ),
        }
        for (pacote, fonte), caminho in casos.items():
            self.assertEqual(self.achar(pacote, fonte), (i.GERADO, caminho), f"{pacote}/{fonte}")

    def test_nome_que_so_existe_noutra_pasta(self) -> None:
        esperado = (i.FONTE, "outra/pasta/SoAqui.java")
        self.assertEqual(self.achar("com/mudou", "SoAqui.java"), esperado)

    def test_sem_fonte(self) -> None:
        self.assertIsNone(self.achar("com/exemplo", "Comentada.java"))


class OQueOFonteProva(unittest.TestCase):
    def escolher(self, conteudo: str, *membros: i.ac.Membro, nome: str = "B.java") -> bool:
        arquivo = i.Arquivo("p", nome, "b")
        achado = i.o_que_tem_os_membros([arquivo], [classe(*membros)], {arquivo: conteudo.encode()})
        return achado is not None

    def test_membro_ausente_derruba_a_prova(self) -> None:
        self.assertTrue(self.escolher("class B { void a() {} }", membro("a")))
        self.assertFalse(self.escolher("class B { void ab() {} }", membro("a")))

    def test_o_que_o_compilador_cria_nao_conta(self) -> None:
        criados = [membro(n) for n in ("<init>", "lambda$a$0", "access$100", "values", "$VALUES")]
        self.assertTrue(self.escolher("class B {}", *criados, membro("ponte", i.SINTETICO)))
        self.assertTrue(self.escolher("record B(int a) {}", membro("a"), membro("hashCode")))
        self.assertFalse(self.escolher("class B {}", membro("hashCode")))

    def test_o_primeiro_que_tem_todos(self) -> None:
        errado, certo = i.Arquivo("p", "x/B.java", "1"), i.Arquivo("q", "y/B.java", "2")
        conteudos = {errado: b"class B {}", certo: b"class B { int a; }"}
        achado = i.o_que_tem_os_membros([errado, certo], [classe(membro("a"))], conteudos)
        self.assertEqual(achado, certo)


class Licencas(unittest.TestCase):
    def test_do_cabecalho_ou_do_projeto(self) -> None:
        apache = "/* Licensed under the Apache License, Version 2.0 */ class A {}"
        self.assertEqual(i.licencas(apache, i.MIT), {i.APACHE})
        self.assertEqual(i.licencas("class A {}", i.MIT), {i.MIT})

    def test_so_o_comentario_conta(self) -> None:
        curva = 'class A { String x = "cc0 public domain gnu lesser general"; }'
        self.assertEqual(i.licencas(curva, i.MIT), {i.MIT})

    def test_restrita_aparece_mesmo_longe_do_comeco(self) -> None:
        longe = "/* Apache License */\n" + "int a;\n" * 5000 + "/* Mozilla Public License */"
        self.assertEqual(i.licencas(longe, i.APACHE), {"MPL"})


if __name__ == "__main__":
    unittest.main()
