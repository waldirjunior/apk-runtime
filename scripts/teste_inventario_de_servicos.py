# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do inventário dos serviços falsos e dos nativos do caminho da janela (meta B.8 do Degrau B,
atualizado no Degrau 1).

A seção "Inventário dos serviços falsos e dos nativos (atualizado no Degrau 1)" de
docs/roadmap/degrau-1-app-kotlin-em-janela.md tem, por serviço falso, a classe do Runtime, a
interface AIDL do framework, os métodos atendidos e quantos falham de propósito (a tabela da B.8 no
arquivo do Degrau B é o registro do fechamento dele). O teste a confere contra os jars de classes
de services/ (scripts/compilar-servicos) e o classes.jar do framework: todo serviço falso estende a
classe gerada da interface (compilacao/ferramentas/nao_atendidos.py), em que todo método falha com
o nome; os métodos atendidos são os que a classe do Runtime sobrescreve.

A tabela "Nativos do caminho da janela" tem, por classe do framework, os nativos que a cola de JNI
(glue/jni) registra e quantos da classe ficam sem registro e falham pelo nome; o teste a confere
contra as tabelas de registro da cola e os métodos nativos das classes do framework.
"""

from __future__ import annotations

import re
import sys
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import framework as fw
import nao_atendidos as na

RAIZ = Path(__file__).resolve().parent.parent
ROTEIRO = RAIZ / "docs" / "roadmap" / "degrau-1-app-kotlin-em-janela.md"
SERVICOS = RAIZ / "saida" / "services" / "build" / "runtime" / "services.jar"
FRAMEWORK = RAIZ / "saida" / "art" / "framework" / "classes.jar"
PACOTE = "apkruntime/servicos/"
GERADO = "apkruntime/servicos/gerado/"
ACC_BRIDGE = 0x0040
ACC_SYNTHETIC = 0x1000
TITULO = "### Serviços falsos"
TITULO_DOS_NATIVOS = "### Nativos do caminho da janela"
LINHA = re.compile(r"^\| (?:`[^`]+`|\([^)]+\)) \| `([\w$]+)` \| `([\w.]+)` \| (.*) \| (\d+) \|")
LINHA_DE_NATIVOS = re.compile(r"^\| `([\w.$]+)` \| (.*) \| (\d+) \|$")
COLA = RAIZ / "glue" / "jni"
ACC_NATIVE = 0x0100
_COMENTARIO = re.compile(r"//[^\n]*|/\*.*?\*/", re.S)
_TABELA_DE_REGISTRO = re.compile(r"JNINativeMethod (\w+)\[\] = \{(.*?)\n\};", re.S)
_NOME_REGISTRADO = re.compile(r'\{\s*"(\w+)"\s*,')
_REGISTRO = re.compile(r'jniRegisterNativeMethods\(\s*env,\s*"([\w/$]+)",\s*(\w+),')


def tabela_do_roteiro() -> dict[str, tuple[str, frozenset[str], int]]:
    """Classe do Runtime -> (interface, métodos atendidos, quantos falham), da tabela do roteiro."""
    texto = ROTEIRO.read_text(encoding="utf-8")
    secao = texto.split(TITULO, 1)[1].split("\n#", 1)[0]
    linhas = {}
    for linha in secao.splitlines():
        achado = LINHA.match(linha)
        if achado:
            classe, interface, atendidos, falham = achado.groups()
            linhas[classe] = (interface, frozenset(re.findall(r"`(\w+)`", atendidos)), int(falham))
    return linhas


def servicos_compilados() -> dict[str, tuple[str, frozenset[str], int]]:
    """O mesmo, lido das classes compiladas."""
    classes = fw.ler_classes_do_jar(SERVICOS)
    encontrados = {}
    with zipfile.ZipFile(FRAMEWORK) as framework:
        for classe in classes.values():
            base = classe.superclasse or ""
            if not base.startswith(GERADO) or not classe.nome.startswith(PACOTE):
                continue
            nome_da_interface = base.removeprefix(GERADO).removesuffix("NaoAtendido")
            gerada = classes.get(base)
            if gerada is None:
                raise AssertionError(f"{base} não está em {SERVICOS}")
            interface_completa = gerada.superclasse.removesuffix("$Stub").replace("/", ".")
            assert interface_completa.endswith(f".{nome_da_interface}"), interface_completa
            interface, stub = na.ler_interface(framework, interface_completa)
            do_servico = {(m.nome, m.descritor) for m in na.metodos_do_servico(interface, stub)}
            atendidos = frozenset(
                m.nome
                for m in classe.membros
                if not m.campo
                and not m.acesso & (ACC_BRIDGE | ACC_SYNTHETIC)
                and (m.nome, m.descritor) in do_servico
            )
            simples = classe.nome.removeprefix(PACOTE)
            encontrados[simples] = (interface_completa, atendidos, len(do_servico) - len(atendidos))
    return encontrados


def nativos_do_roteiro() -> dict[str, tuple[frozenset[str], int]]:
    """Classe do framework -> (nativos atendidos, quantos falham), da tabela do roteiro."""
    texto = ROTEIRO.read_text(encoding="utf-8")
    secao = texto.split(TITULO_DOS_NATIVOS, 1)[1].split("\n#", 1)[0]
    linhas = {}
    for linha in secao.splitlines():
        achado = LINHA_DE_NATIVOS.match(linha)
        if achado:
            classe, atendidos, falham = achado.groups()
            linhas[classe] = (frozenset(re.findall(r"`(\w+)`", atendidos)), int(falham))
    return linhas


def nativos_registrados_pela_cola() -> dict[str, set[str]]:
    """Classe -> nativos que as fontes de glue/jni registram por jniRegisterNativeMethods."""
    registrados: dict[str, set[str]] = {}
    for fonte in sorted(COLA.glob("*.cpp")):
        texto = _COMENTARIO.sub("", fonte.read_text(encoding="utf-8"))
        tabelas = {
            nome: set(_NOME_REGISTRADO.findall(corpo))
            for nome, corpo in _TABELA_DE_REGISTRO.findall(texto)
        }
        for classe, tabela in _REGISTRO.findall(texto):
            registrados.setdefault(classe.replace("/", "."), set()).update(tabelas[tabela])
    return registrados


class InventarioDosServicosFalsos(unittest.TestCase):
    def test_tabela_do_roteiro_confere_com_as_classes(self) -> None:
        if not SERVICOS.is_file():
            self.fail(f"{SERVICOS} ausente: rode scripts/compilar-servicos")
        self.assertEqual(tabela_do_roteiro(), servicos_compilados())

    def test_tabela_de_nativos_confere_com_a_cola_e_o_framework(self) -> None:
        tabela = nativos_do_roteiro()
        self.assertTrue(tabela)
        registrados = nativos_registrados_pela_cola()
        classes = fw.ler_classes_do_jar(FRAMEWORK)
        for classe, (atendidos, falham) in tabela.items():
            with self.subTest(classe=classe):
                nativos = {
                    m.nome
                    for m in classes[classe.replace(".", "/")].membros
                    if not m.campo and m.acesso & ACC_NATIVE
                }
                self.assertEqual(atendidos, registrados.get(classe, set()))
                self.assertLessEqual(atendidos, nativos)
                self.assertEqual(falham, len(nativos - atendidos))


if __name__ == "__main__":
    unittest.main()
