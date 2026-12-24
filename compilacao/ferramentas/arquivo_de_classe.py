# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Leitura de arquivos de classe Java (JVMS 4): nome, hierarquia, membros declarados, atributo
SourceFile, o que o pool de constantes referencia (classes, campos e métodos), as classes citadas
nos descritores dos membros declarados e referenciados, e o bytecode de cada método.

Usado pelo build do boot classpath, para repartir as classes entre os jars, e pelo do framework,
para separar as classes do `android-all` e resolver as referências dele contra o boot classpath.
"""

from __future__ import annotations

import re
import struct
from dataclasses import dataclass, field

ACC_PUBLIC = 0x0001
ACC_PRIVATE = 0x0002
ACC_PROTECTED = 0x0004
ACC_INTERFACE = 0x0200

_UTF8 = 1
_CLASSE = 7
_CAMPO = 9
_METODO = 10
_METODO_DE_INTERFACE = 11
_NOME_E_TIPO = 12
_TIPO_DE_OBJETO = re.compile(r"L([^;]+);")


class ErroDeArquivoDeClasse(Exception):
    pass


@dataclass(frozen=True)
class Membro:
    """Campo ou método declarado; `codigo` é o bytecode do atributo Code de um método que o tem, e
    `assinatura` o atributo Signature (o tipo com os genéricos, JVMS 4.7.9.1), se houver."""

    campo: bool
    nome: str
    descritor: str
    acesso: int
    codigo: bytes | None = field(default=None, compare=False, repr=False)
    assinatura: str | None = field(default=None, compare=False)


@dataclass(frozen=True)
class ReferenciaAMembro:
    """Campo ou método citado no pool de constantes; `de_interface` distingue
    CONSTANT_InterfaceMethodref de CONSTANT_Methodref."""

    campo: bool
    dono: str
    nome: str
    descritor: str
    de_interface: bool = False


@dataclass(frozen=True)
class Classe:
    nome: str
    superclasse: str | None
    interfaces: tuple[str, ...]
    acesso: int
    origem: str | None
    membros: tuple[Membro, ...]
    classes_referenciadas: frozenset[str]
    referencias_a_membros: tuple[ReferenciaAMembro, ...]
    tipos_dos_descritores: frozenset[str]
    # Índice do pool de constantes -> classe (nome interno) ou membro, para ler os operandos do
    # bytecode.
    constantes: dict[int, str | ReferenciaAMembro] = field(
        default_factory=dict, compare=False, repr=False
    )

    @property
    def interface(self) -> bool:
        return bool(self.acesso & ACC_INTERFACE)


def _classe_de_descritor(nome: str) -> str | None:
    """Nome interno de uma entrada CONSTANT_Class: classe comum, ou o tipo base de um vetor de
    objetos; None para vetor de tipo primitivo."""
    if not nome.startswith("["):
        return nome
    nome = nome.lstrip("[")
    if nome.startswith("L") and nome.endswith(";"):
        return nome[1:-1]
    return None


def ler(dados: bytes) -> Classe:
    if dados[:4] != b"\xca\xfe\xba\xbe":
        raise ErroDeArquivoDeClasse("não é um arquivo de classe")
    (quantidade,) = struct.unpack_from(">H", dados, 8)
    constantes: list[object] = [None] * quantidade
    posicao = 10
    indice = 1
    while indice < quantidade:
        etiqueta = dados[posicao]
        posicao += 1
        if etiqueta == _UTF8:
            (tamanho,) = struct.unpack_from(">H", dados, posicao)
            # UTF-8 modificado da JVM: nomes de classe, membro e arquivo são ASCII na prática; o
            # que não decodifica (NUL como C0 80, pares substitutos) só aparece em textos.
            constantes[indice] = dados[posicao + 2 : posicao + 2 + tamanho].decode(
                "utf-8", errors="replace"
            )
            posicao += 2 + tamanho
        elif etiqueta in (3, 4):
            posicao += 4
        elif etiqueta in (5, 6):
            posicao += 8
            indice += 1
        elif etiqueta == _CLASSE:
            constantes[indice] = (_CLASSE, struct.unpack_from(">H", dados, posicao)[0])
            posicao += 2
        elif etiqueta in (8, 16, 19, 20):
            posicao += 2
        elif etiqueta in (_CAMPO, _METODO, _METODO_DE_INTERFACE, _NOME_E_TIPO):
            constantes[indice] = (etiqueta, *struct.unpack_from(">HH", dados, posicao))
            posicao += 4
        elif etiqueta in (17, 18):
            posicao += 4
        elif etiqueta == 15:
            posicao += 3
        else:
            raise ErroDeArquivoDeClasse(f"etiqueta de constante desconhecida {etiqueta}")
        indice += 1

    def texto(i: int) -> str:
        return str(constantes[i])

    def nome_da_classe(i: int) -> str:
        entrada = constantes[i]
        assert isinstance(entrada, tuple)
        return texto(entrada[1])

    acesso, este, superclasse = struct.unpack_from(">HHH", dados, posicao)
    posicao += 6
    (quantas_interfaces,) = struct.unpack_from(">H", dados, posicao)
    posicao += 2
    interfaces = tuple(
        nome_da_classe(struct.unpack_from(">H", dados, posicao + 2 * i)[0])
        for i in range(quantas_interfaces)
    )
    posicao += 2 * quantas_interfaces
    membros = []
    for campo in (True, False):
        (quantos,) = struct.unpack_from(">H", dados, posicao)
        posicao += 2
        for _ in range(quantos):
            acesso_do_membro, nome, descritor, atributos = struct.unpack_from(
                ">HHHH", dados, posicao
            )
            posicao += 8
            codigo = None
            assinatura = None
            for _ in range(atributos):
                nome_do_atributo, tamanho = struct.unpack_from(">HI", dados, posicao)
                if constantes[nome_do_atributo] == "Code":
                    (tamanho_do_codigo,) = struct.unpack_from(">I", dados, posicao + 10)
                    codigo = dados[posicao + 14 : posicao + 14 + tamanho_do_codigo]
                elif constantes[nome_do_atributo] == "Signature":
                    assinatura = texto(struct.unpack_from(">H", dados, posicao + 6)[0])
                posicao += 6 + tamanho
            membros.append(
                Membro(campo, texto(nome), texto(descritor), acesso_do_membro, codigo, assinatura)
            )
    (atributos,) = struct.unpack_from(">H", dados, posicao)
    posicao += 2
    origem = None
    for _ in range(atributos):
        nome_do_atributo, tamanho = struct.unpack_from(">HI", dados, posicao)
        if constantes[nome_do_atributo] == "SourceFile":
            origem = texto(struct.unpack_from(">H", dados, posicao + 6)[0])
        posicao += 6 + tamanho

    classes = set()
    referencias = []
    por_indice: dict[int, str | ReferenciaAMembro] = {}
    for indice_da_entrada, entrada in enumerate(constantes):
        if not isinstance(entrada, tuple):
            continue
        if entrada[0] == _CLASSE:
            por_indice[indice_da_entrada] = texto(entrada[1])
            classe = _classe_de_descritor(texto(entrada[1]))
            if classe is not None:
                classes.add(classe)
        elif entrada[0] in (_CAMPO, _METODO, _METODO_DE_INTERFACE):
            _, indice_do_nome, indice_do_descritor = constantes[entrada[2]]  # type: ignore[misc]
            referencia = ReferenciaAMembro(
                campo=entrada[0] == _CAMPO,
                dono=nome_da_classe(entrada[1]),
                nome=texto(indice_do_nome),
                descritor=texto(indice_do_descritor),
                de_interface=entrada[0] == _METODO_DE_INTERFACE,
            )
            referencias.append(referencia)
            por_indice[indice_da_entrada] = referencia
    descritores = [m.descritor for m in membros] + [r.descritor for r in referencias]
    return Classe(
        nome=nome_da_classe(este),
        superclasse=nome_da_classe(superclasse) if superclasse else None,
        interfaces=interfaces,
        acesso=acesso,
        origem=origem,
        membros=tuple(membros),
        classes_referenciadas=frozenset(classes),
        referencias_a_membros=tuple(referencias),
        tipos_dos_descritores=frozenset(
            tipo for descritor in descritores for tipo in _TIPO_DE_OBJETO.findall(descritor)
        ),
        constantes=por_indice,
    )
