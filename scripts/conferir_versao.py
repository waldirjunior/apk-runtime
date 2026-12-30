#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Confere a pasta de uma versão antes de alguém pensar em publicá-la (scripts/montar-versao) e
escreve o INDICE.txt dela, com o nome, o tamanho e o SHA-256 de cada arquivo. Não envia nada.

  conferir_versao.py PASTA

Falha, dizendo o quê, se falta ou sobra um arquivo, se um deles não é o desta versão, ou se algum
tem dado pessoal de quem a montou. O dado pessoal é procurado:

  - no DMG, no disco cru, com os nomes, os donos e o que já foi apagado nele;
  - nos fontes, descomprimidos, com o dono de cada arquivo;
  - na lista, no instalar.sh e nos avisos.

As partes do Runtime são os arquivos do DMG comprimidos, o que a lista prova. O fonte do Chromium é
o que ele publica, com o SHA-256 dele, e não passou pelo nosso build."""

from __future__ import annotations

import getpass
import hashlib
import json
import lzma
import re
import socket
import subprocess
import sys
import tempfile
import time
from collections.abc import Iterable, Iterator
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import conferir_envio
import dono_do_dmg
import juntar_fontes

RAIZ = Path(__file__).resolve().parent.parent
INDICE = "INDICE.txt"
DMG = "APK-Runtime-{numero}.dmg"
LISTA = "APK-Runtime-{numero}-macos-aarch64.lista"
RUNTIME_NO_DMG = Path("APK Runtime.app/Contents/Resources/Runtime")
PEDACO = 8 << 20
# Quanto de um pedaço é visto de novo com o seguinte, para um dado cortado ao meio aparecer.
SOBRA = 1 << 10
MENOR_NOME = 4


class ErroDeVersao(Exception):
    pass


@dataclass(frozen=True)
class Versao:
    pasta: Path
    pacote: Path

    @property
    def numero(self) -> str:
        return (self.pacote / "versao").read_text(encoding="utf-8").strip()

    @property
    def commit(self) -> str:
        return (self.pacote / "commit").read_text(encoding="utf-8").strip()

    @property
    def dmg(self) -> Path:
        return self.pasta / DMG.format(numero=self.numero)

    @property
    def lista(self) -> Path:
        return self.pasta / LISTA.format(numero=self.numero)

    @property
    def fontes(self) -> list[Path]:
        do_runtime = juntar_fontes.nome_do_fonte_do_runtime(self.commit)
        nomes = (do_runtime, juntar_fontes.nome_do_fonte_do_cef())
        return [self.pasta / nome for nome in nomes]

    @property
    def fonte_do_chromium(self) -> Path:
        return self.pasta / juntar_fontes.CHROMIUM.arquivo

    def partes(self) -> dict[str, dict]:
        """O que a lista diz de cada parte, pelo nome do arquivo dela."""
        _, texto = self.lista.read_text(encoding="utf-8").split("\n", 1)
        comeco = self.lista.name.removesuffix(".lista")
        return {f"{comeco}-{p['nome']}.parte": p for p in json.loads(texto)["partes"]}


# ------------------------------------------------------------------------------- o que tem de haver


def conferir_os_nomes(versao: Versao) -> None:
    obrigatorios = [versao.lista, versao.dmg, versao.fonte_do_chromium, *versao.fontes]
    esperados = {arquivo.name for arquivo in obrigatorios} | {"instalar.sh", "AVISOS.txt"}
    if versao.lista.is_file():
        esperados |= set(versao.partes())
    achados = {item.name for item in versao.pasta.iterdir()} - {INDICE}
    if faltam := sorted(esperados - achados):
        raise ErroDeVersao(f"falta: {', '.join(faltam)}")
    if sobram := sorted(achados - esperados):
        raise ErroDeVersao(f"não é desta versão: {', '.join(sobram)}")
    for nome in esperados:
        arquivo = versao.pasta / nome
        if not 0 < arquivo.stat().st_size < juntar_fontes.LIMITE_DO_GITHUB:
            raise ErroDeVersao(f"{nome} está vazio ou passa de 2 GiB, o limite do GitHub")


def conferir_as_partes(versao: Versao, resumos: dict[str, str]) -> None:
    for nome, parte in versao.partes().items():
        tamanho = (versao.pasta / nome).stat().st_size
        if (tamanho, resumos[nome]) != (parte["tamanho"], parte["sha256"]):
            raise ErroDeVersao(f"{nome} não é o que a lista diz")


def conferir_o_instalar(versao: Versao, resumos: dict[str, str]) -> None:
    texto = (versao.pasta / "instalar.sh").read_text(encoding="utf-8")
    if sobrou := re.findall(r"@[A-Z0-9_]+@", texto):
        raise ErroDeVersao(f"o instalar.sh ainda tem {sobrou[0]}")
    for nome, valor in (
        ("versao", versao.numero),
        ("sha256", resumos[versao.dmg.name]),
        ("tamanho_do_dmg", str(versao.dmg.stat().st_size)),
    ):
        if f"\n  {nome}='{valor}'\n" not in texto:
            raise ErroDeVersao(f"o instalar.sh não é o deste DMG: {nome} não é {valor}")


def conferir_o_runtime(versao: Versao) -> None:
    """O Runtime de dentro do DMG, o das partes e o do pacote são o mesmo, arquivo por arquivo."""
    registro = versao.pacote.with_name(f"{versao.pacote.name}.sha256")
    linhas = registro.read_text(encoding="utf-8").splitlines()
    do_pacote = {nome: resumo for resumo, nome in (linha.split("  ", 1) for linha in linhas)}
    na_lista = {
        arquivo["nome"]: arquivo["sha256"]
        for parte in versao.partes().values()
        for arquivo in parte["arquivos"]
    }
    with volume_montado(versao.dmg) as volume:
        runtime = volume / RUNTIME_NO_DMG
        no_dmg = {
            arquivo.relative_to(runtime).as_posix(): juntar_fontes.sha256_de(arquivo)
            for arquivo in runtime.rglob("*")
            if arquivo.is_file() and not arquivo.is_symlink()
        }
    for onde, achados in (("na lista", na_lista), ("no DMG", no_dmg)):
        diferentes = {nome for nome, _ in do_pacote.items() ^ achados.items()}
        if diferentes:
            raise ErroDeVersao(f"o Runtime {onde} não é o do pacote: {sorted(diferentes)[0]}")


@contextmanager
def volume_montado(dmg: Path) -> Iterator[Path]:
    """O volume do DMG, só para leitura e fora da vista."""
    with tempfile.TemporaryDirectory() as pasta:
        ponto = Path(pasta).resolve() / "volume"
        ponto.mkdir()
        comando = ["hdiutil", "attach", "-quiet", "-readonly", "-nobrowse", "-noautoopen"]
        subprocess.run([*comando, "-mountpoint", str(ponto), str(dmg)], check=True)
        try:
            yield ponto
        finally:
            # Quem confere arquivos novos no Mac pode segurar o volume por segundos.
            for vez in range(6):
                forcado = ["-force"] if vez == 5 else []
                comando = ["hdiutil", "detach", "-quiet", *forcado, str(ponto)]
                if subprocess.run(comando, capture_output=True, check=False).returncode == 0:
                    break
                time.sleep(1)


# ----------------------------------------------------------------------------------- o dado pessoal


@dataclass(frozen=True)
class Pessoal:
    """O que não pode sair. Do que é da conta, o texto exato, em minúsculas."""

    da_conta: list[bytes]
    # Os padrões que o clone de quem mantém o projeto também não deixa ir para o git. São para o que
    # nós escrevemos: num binário ou no código de outros, eles acertam por acaso.
    no_nosso_texto: list[re.Pattern[bytes]]


def o_pessoal() -> Pessoal:
    ditos = {str(Path.home()), socket.gethostname().removesuffix(".local"), getpass.getuser()}
    ditos |= {conferir_envio.ajuste("user.email"), conferir_envio.ajuste("user.name")}
    textos = [dito.lower() for dito in ditos if len(dito) >= MENOR_NOME]
    formas = [texto.encode(forma) for texto in textos for forma in ("utf-8", "utf-16-be")]
    marcas = [marca.lower() for marca in dono_do_dmg.marcas_da_conta()]
    padroes = []
    if conferir_envio.ajuste("apkruntime.proibidos"):
        proibidos = conferir_envio.padroes_proibidos()
        padroes = [re.compile(padrao.pattern.encode(), re.I) for padrao in proibidos]
    return Pessoal(formas + marcas, padroes)


def achar(pedacos: Iterable[bytes], textos: list[bytes]) -> bytes | None:
    """O primeiro dos textos que aparece, em maiúsculas ou não."""
    resto = b""
    for pedaco in pedacos:
        visto = resto + pedaco.lower()
        for texto in textos:
            if texto in visto:
                return texto
        resto = visto[-SOBRA:]
    return None


def pedacos_de(arquivo: Path) -> Iterator[bytes]:
    abrir = lzma.open if arquivo.suffix == ".xz" else Path.open
    with abrir(arquivo, "rb") as aberto:
        while pedaco := aberto.read(PEDACO):
            yield pedaco


def conferir_o_dado_pessoal(versao: Versao, pessoal: Pessoal) -> None:
    nossos = [versao.lista, versao.pasta / "instalar.sh", versao.pasta / "AVISOS.txt"]
    for arquivo in nossos:
        texto = arquivo.read_bytes()
        for padrao in pessoal.no_nosso_texto:
            if achado := padrao.search(texto):
                raise ErroDeVersao(dado_pessoal(arquivo.name, achado[0]))
    for arquivo in (*nossos, *versao.fontes):
        if texto := achar(pedacos_de(arquivo), pessoal.da_conta):
            raise ErroDeVersao(dado_pessoal(arquivo.name, texto))
    with dono_do_dmg.disco(versao.dmg, "-readonly", "-noverify") as volume:
        if texto := achar(pedacos_de(volume), pessoal.da_conta):
            raise ErroDeVersao(dado_pessoal(versao.dmg.name, texto))


def dado_pessoal(nome: str, achado: bytes) -> str:
    return f"{nome} tem dado pessoal de quem o montou: {achado!r}"


# ----------------------------------------------------------------------------------------- o índice


def indice(versao: Versao, resumos: dict[str, str]) -> str:
    """Na ordem de enviar: a lista é a última, porque anuncia a versão a quem já tem uma."""
    nomes = sorted(resumos, key=lambda nome: (nome == versao.lista.name, nome.lower()))
    largura = max(map(len, nomes))
    linhas = [f"APK Runtime {versao.numero}, do commit {versao.commit}", ""]
    for nome in nomes:
        tamanho = (versao.pasta / nome).stat().st_size
        linhas.append(f"{nome:{largura}}  {tamanho:>10}  {resumos[nome]}")
    return "\n".join(linhas) + "\n"


def conferir(versao: Versao, pessoal: Pessoal) -> str:
    conferir_os_nomes(versao)
    arquivos = [item for item in versao.pasta.iterdir() if item.name != INDICE]
    resumos = {arquivo.name: juntar_fontes.sha256_de(arquivo) for arquivo in arquivos}
    conferir_as_partes(versao, resumos)
    conferir_o_instalar(versao, resumos)
    if resumos[versao.fonte_do_chromium.name] != juntar_fontes.CHROMIUM.sha256:
        raise ErroDeVersao("o fonte do Chromium não é o que ele publica")
    avisos = hashlib.sha256((versao.pacote / "AVISOS.txt").read_bytes()).hexdigest()
    if resumos["AVISOS.txt"] != avisos:
        raise ErroDeVersao("o AVISOS.txt não é o do pacote")
    conferir_o_runtime(versao)
    conferir_o_dado_pessoal(versao, pessoal)
    return indice(versao, resumos)


def principal(argumentos: list[str]) -> int:
    if len(argumentos) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    versao = Versao(Path(argumentos[0]), RAIZ / "saida" / "pacote")
    try:
        texto = conferir(versao, o_pessoal())
    except ErroDeVersao as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 1
    (versao.pasta / INDICE).write_text(texto, encoding="utf-8")
    print(texto, end="")
    print("ok    nada falta, nada sobra e nenhum arquivo tem dado pessoal de quem montou a versão")
    return 0


if __name__ == "__main__":
    sys.exit(principal(sys.argv[1:]))
