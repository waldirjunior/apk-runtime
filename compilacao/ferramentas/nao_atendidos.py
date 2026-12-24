# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Gera as classes base dos serviços falsos do Runtime (Degrau B): para cada interface AIDL listada,
uma classe Java abstrata `<Interface>NaoAtendido` que estende o `Stub` da interface no framework e
faz cada método falhar com o nome do serviço e do método (`NaoAtendido.falha`), o guardrail do
Degrau. O serviço falso estende a classe gerada e sobrescreve só o que atende; método novo numa
versão nova do framework nasce recusado, sem passar despercebido.

O provider de android.webkit (Degrau 4) usa o mesmo gerador com as interfaces e classes abstratas do
framework que ele atende, que não são AIDL e não têm `Stub`: a classe gerada implementa a interface,
ou estende a classe, e recusa os métodos abstratos. Os métodos com corpo ficam os do framework.

Lê os arquivos de classe do `classes.jar` do framework convertido (scripts/compilar-framework): os
métodos abstratos da interface, com os genéricos do atributo Signature, menos os que o `Stub`
implementa, e os construtores públicos do `Stub`.

Uso: nao_atendidos.py <classes.jar> <lista de interfaces> <pasta de saída> [pacote das geradas]
A lista tem o nome de uma interface por linha (android.app.IActivityManager), com `$` antes do nome
da que fica dentro de outra; `#` comenta.
"""

from __future__ import annotations

import re
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import arquivo_de_classe as ac

PACOTE = "apkruntime.servicos.gerado"
ACC_STATIC = 0x0008
ACC_ABSTRACT = 0x0400
ACC_SYNTHETIC = 0x1000
_PRIMITIVOS = {
    "B": "byte",
    "C": "char",
    "D": "double",
    "F": "float",
    "I": "int",
    "J": "long",
    "S": "short",
    "Z": "boolean",
    "V": "void",
}


class ErroDeAssinatura(Exception):
    pass


class _Leitor:
    """Assinatura de método (JVMS 4.7.9.1) em tipos Java; o descritor é um caso particular dela."""

    def __init__(self, texto: str) -> None:
        self.texto = texto
        self.posicao = 0

    def _ver(self) -> str:
        if self.posicao >= len(self.texto):
            raise ErroDeAssinatura(f"assinatura incompleta: {self.texto}")
        return self.texto[self.posicao]

    def _consumir(self, esperado: str) -> None:
        if self._ver() != esperado:
            raise ErroDeAssinatura(f"esperado {esperado!r} na posição {self.posicao}: {self.texto}")
        self.posicao += 1

    def _identificador(self, fim: str) -> str:
        inicio = self.posicao
        while self._ver() not in fim:
            self.posicao += 1
        return self.texto[inicio : self.posicao]

    def parametros_de_tipo(self) -> list[str]:
        if self._ver() != "<":
            return []
        self._consumir("<")
        parametros = []
        while self._ver() != ">":
            nome = self._identificador(":")
            limites = []
            self._consumir(":")
            # O limite de classe pode faltar, e então vem o de interface (`T::Lp/I;`); o javac
            # sempre grava um dos dois.
            if self._ver() != ":":
                limites.append(self.referencia())
            while self._ver() == ":":
                self._consumir(":")
                limites.append(self.referencia())
            limites = [limite for limite in limites if limite != "java.lang.Object"]
            parametros.append(f"{nome} extends {' & '.join(limites)}" if limites else nome)
        self._consumir(">")
        return parametros

    def tipo(self) -> str:
        letra = self._ver()
        if letra in _PRIMITIVOS:
            self.posicao += 1
            return _PRIMITIVOS[letra]
        return self.referencia()

    def referencia(self) -> str:
        letra = self._ver()
        if letra == "[":
            self.posicao += 1
            return f"{self.tipo()}[]"
        if letra == "T":
            self.posicao += 1
            nome = self._identificador(";")
            self._consumir(";")
            return nome
        self._consumir("L")
        partes = [self._classe_simples(primeira=True)]
        while self._ver() == ".":
            self._consumir(".")
            partes.append(self._classe_simples(primeira=False))
        self._consumir(";")
        return ".".join(partes)

    def _classe_simples(self, *, primeira: bool) -> str:
        nome = self._identificador("<.;")
        nome = nome.replace("/", ".").replace("$", ".") if primeira else nome
        if self._ver() != "<":
            return nome
        self._consumir("<")
        argumentos = []
        while self._ver() != ">":
            letra = self._ver()
            if letra == "*":
                self.posicao += 1
                argumentos.append("?")
            elif letra == "+":
                self.posicao += 1
                argumentos.append(f"? extends {self.referencia()}")
            elif letra == "-":
                self.posicao += 1
                argumentos.append(f"? super {self.referencia()}")
            else:
                argumentos.append(self.referencia())
        self._consumir(">")
        return f"{nome}<{', '.join(argumentos)}>"

    def metodo(self) -> tuple[list[str], list[str], str]:
        parametros_de_tipo = self.parametros_de_tipo()
        self._consumir("(")
        parametros = []
        while self._ver() != ")":
            parametros.append(self.tipo())
        self._consumir(")")
        retorno = self.tipo()
        # O que vem depois (`^Excecao`) não importa: o método gerado não declara exceção.
        return parametros_de_tipo, parametros, retorno


def tipos_do_metodo(membro: ac.Membro) -> tuple[list[str], list[str], str]:
    """Parâmetros de tipo, tipos dos parâmetros e tipo de retorno em Java."""
    return _Leitor(membro.assinatura or membro.descritor).metodo()


def _nome_java(nome_interno: str) -> str:
    return nome_interno.replace("/", ".").replace("$", ".")


def metodos_do_servico(interface: ac.Classe, stub: ac.Classe) -> list[ac.Membro]:
    """Os métodos da interface que o serviço implementa: os abstratos, menos os do `Stub`."""
    if not interface.interface:
        raise ErroDeAssinatura(f"{interface.nome} não é interface")
    implementados = {
        (m.nome, m.descritor) for m in stub.membros if not m.campo and not m.acesso & ACC_ABSTRACT
    }
    return [
        m
        for m in interface.membros
        if not m.campo
        and m.acesso & ACC_ABSTRACT
        and not m.acesso & (ACC_STATIC | ACC_SYNTHETIC)
        and (m.nome, m.descritor) not in implementados
    ]


def metodos_abstratos(classe: ac.Classe) -> list[ac.Membro]:
    """Os métodos que quem implementa a interface ou estende a classe abstrata tem de escrever."""
    return [
        m
        for m in classe.membros
        if not m.campo and m.acesso & ACC_ABSTRACT and not m.acesso & (ACC_STATIC | ACC_SYNTHETIC)
    ]


def ler_interface(arquivo: zipfile.ZipFile, nome: str) -> tuple[ac.Classe, ac.Classe | None]:
    """A interface do nome dado (android.app.IActivityManager) e o `Stub` dela, se ela é AIDL, do
    jar aberto."""
    interno = nome.replace(".", "/")
    stub = f"{interno}$Stub.class"
    return (
        ac.ler(arquivo.read(f"{interno}.class")),
        ac.ler(arquivo.read(stub)) if stub in arquivo.NameToInfo else None,
    )


def nome_da_gerada(interface: str) -> str:
    return f"{re.split('[/.$]', interface)[-1]}NaoAtendido"


def gerar(interface: ac.Classe, stub: ac.Classe | None, pacote: str = PACOTE) -> str:
    """O fonte Java da classe base não atendida da interface ou da classe abstrata."""
    metodos = metodos_do_servico(interface, stub) if stub else metodos_abstratos(interface)
    base = stub or interface
    construtores = [
        m
        for m in base.membros
        if not m.campo and m.nome == "<init>" and m.acesso & (ac.ACC_PUBLIC | ac.ACC_PROTECTED)
    ]
    servico = _nome_java(interface.nome)
    classe = nome_da_gerada(interface.nome)
    liga = "implements" if base.interface else "extends"
    linhas = [
        f"package {pacote};",
        "",
        f"/** Gerado por compilacao/ferramentas/nao_atendidos.py a partir de {servico}. */",
        '@SuppressWarnings({"deprecation", "removal"})',
        f"public abstract class {classe} {liga} {_nome_java(base.nome)} {{",
    ]
    for construtor in construtores:
        _, parametros, _ = tipos_do_metodo(construtor)
        declarados = ", ".join(f"{tipo} a{i}" for i, tipo in enumerate(parametros))
        passados = ", ".join(f"a{i}" for i in range(len(parametros)))
        linhas += [
            "",
            f"    protected {classe}({declarados}) {{",
            f"        super({passados});",
            "    }",
        ]
    for metodo in sorted(metodos, key=lambda m: (m.nome, m.descritor)):
        parametros_de_tipo, parametros, retorno = tipos_do_metodo(metodo)
        genericos = f"<{', '.join(parametros_de_tipo)}> " if parametros_de_tipo else ""
        visibilidade = "protected" if metodo.acesso & ac.ACC_PROTECTED else "public"
        declarados = ", ".join(f"{tipo} a{i}" for i, tipo in enumerate(parametros))
        linhas += [
            "",
            "    @Override",
            f"    {visibilidade} {genericos}{retorno} {metodo.nome}({declarados}) {{",
            f'        throw apkruntime.servicos.NaoAtendido.falha("{servico}", "{metodo.nome}");',
            "    }",
        ]
    linhas += ["}", ""]
    return "\n".join(linhas)


def ler_lista(caminho: Path) -> list[str]:
    nomes = []
    for linha in caminho.read_text(encoding="utf-8").splitlines():
        nome = linha.split("#", 1)[0].strip()
        if nome:
            nomes.append(nome)
    if len(set(nomes)) != len(nomes):
        raise ErroDeAssinatura(f"interface repetida em {caminho}")
    return nomes


def main(argumentos: list[str]) -> int:
    if len(argumentos) not in (3, 4):
        print(__doc__, file=sys.stderr)
        return 2
    jar, lista, saida = Path(argumentos[0]), Path(argumentos[1]), Path(argumentos[2])
    pacote = argumentos[3] if len(argumentos) == 4 else PACOTE
    pasta = saida / pacote.replace(".", "/")
    pasta.mkdir(parents=True, exist_ok=True)
    gerados = set()
    with zipfile.ZipFile(jar) as arquivo:
        for nome in ler_lista(lista):
            interface, stub = ler_interface(arquivo, nome)
            destino = pasta / f"{nome_da_gerada(nome)}.java"
            fonte = gerar(interface, stub, pacote)
            if not destino.is_file() or destino.read_text(encoding="utf-8") != fonte:
                destino.write_text(fonte, encoding="utf-8")
            gerados.add(destino.name)
    for velho in pasta.glob("*.java"):
        if velho.name not in gerados:
            velho.unlink()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
