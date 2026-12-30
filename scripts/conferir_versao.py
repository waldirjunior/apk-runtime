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
  - nas partes do Runtime, descomprimidas, que são também os arquivos do DMG;
  - nos fontes, descomprimidos, com o dono de cada arquivo;
  - nos .jar, .apk e .zip que há nas partes e nos fontes, também num dentro de outro;
  - na lista, no instalar.sh e nos avisos.

O que não deu para procurar é dito no fim, como o que há num .gz, .xz ou .bz2. Os .pak do Chromium
não são abertos: vêm prontos do CEF. O fonte do Chromium é o que ele publica, com o SHA-256 dele, e
não passou pelo nosso build."""

from __future__ import annotations

import getpass
import hashlib
import io
import json
import lzma
import os
import plistlib
import re
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
import unicodedata
import zipfile
import zlib
from collections.abc import Iterable, Iterator
from contextlib import contextmanager
from dataclasses import dataclass, field
from itertools import zip_longest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import conferir_envio
import dono_do_dmg
import juntar_fontes
import preencher_instalar

RAIZ = Path(__file__).resolve().parent.parent
INDICE = "INDICE.txt"
DMG = "APK-Runtime-{numero}.dmg"
LISTA = "APK-Runtime-{numero}-macos-aarch64.lista"
APP = "APK Runtime.app"
RUNTIME = f"{APP}/Contents/Resources/Runtime"
PROGRAMA = f"{APP}/Contents/MacOS/janela"
ATALHO = "Aplicativos"
PUBLICAR = RAIZ / "saida/cargo/target/release/publicar"
COMECO_DE_ZIP = b"PK\x03\x04"
# Os comprimidos que não são abertos, pelo começo de cada um.
NAO_ABERTOS = {
    ".gz": re.compile(rb"\x1f\x8b\x08"),
    ".xz": re.compile(rb"\xfd7zXZ\x00"),
    ".bz2": re.compile(rb"BZh[1-9]1AY&SY"),
}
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

    @property
    def gerado(self) -> Path:
        """Onde scripts/gerar-dmg deixa o que pôs no DMG."""
        return self.pacote.with_name("dmg")

    def do_pacote(self) -> dict[str, str]:
        """O que scripts/empacotar anotou de cada arquivo do Runtime: o SHA-256 e a marca."""
        registro = self.pacote.with_name(f"{self.pacote.name}.sha256")
        linhas = registro.read_text(encoding="utf-8").splitlines()
        return {nome: dito for dito, nome in (linha.split("  ", 1) for linha in linhas)}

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


def conferir_a_assinatura_da_lista(versao: Versao) -> None:
    comando = [str(PUBLICAR), "conferir", str(versao.pacote), str(versao.lista)]
    dito = subprocess.run(comando, capture_output=True, text=True, check=False)
    if dito.returncode:
        raise ErroDeVersao(dito.stderr.strip())


def conferir_o_instalar(versao: Versao, app: Path) -> None:
    """Letra por letra, o molde preenchido para este DMG."""
    certo = preencher_instalar.preencher(versao.dmg, app).splitlines()
    achado = (versao.pasta / "instalar.sh").read_text(encoding="utf-8").splitlines()
    for numero, (linha, certa) in enumerate(zip_longest(achado, certo), 1):
        if linha != certa:
            raise ErroDeVersao(f"o instalar.sh não é o deste DMG: linha {numero}: {linha!r}")


def conferir_o_runtime(versao: Versao, no_dmg: dict[str, str]) -> None:
    """O Runtime de dentro do DMG, o das partes e o do pacote são o mesmo, arquivo por arquivo, e
    com a mesma marca de executável."""
    na_lista = {
        arquivo["nome"]: retrato(arquivo["sha256"], arquivo["executavel"])
        for parte in versao.partes().values()
        for arquivo in parte["arquivos"]
    }
    do_pacote = versao.do_pacote()
    for onde, achados in (("na lista", na_lista), ("no DMG", no_dmg)):
        diferentes = {nome for nome, _ in do_pacote.items() ^ achados.items()}
        if diferentes:
            raise ErroDeVersao(f"o Runtime {onde} não é o do pacote: {sorted(diferentes)[0]}")


def retrato(resumo: str, executavel: bool) -> str:
    """Como scripts/empacotar o anota."""
    return resumo + ("+x" if executavel else "")


def conferir_o_dmg(versao: Versao) -> None:
    with volume_montado(versao.dmg) as volume:
        conferir_o_volume(versao, volume)


def conferir_o_volume(versao: Versao, volume: Path) -> None:
    app = volume / APP
    conferir_o_que_ha_no_volume(versao, volume)
    conferir_o_runtime(versao, retratos_em(volume / RUNTIME))
    comando = ["codesign", "--verify", "--strict", "--deep", str(app)]
    dito = subprocess.run(comando, capture_output=True, text=True, check=False)
    if dito.returncode:
        raise ErroDeVersao(f"a assinatura do app no DMG não confere: {dito.stderr.strip()}")
    certo = plistlib.loads((RAIZ / "compilacao/dmg/Info.plist").read_bytes())
    certo["CFBundleShortVersionString"] = certo["CFBundleVersion"] = versao.numero
    if plistlib.loads((app / "Contents/Info.plist").read_bytes()) != certo:
        raise ErroDeVersao("o Info.plist do app no DMG não é o desta versão")
    for nome in fora_do_runtime() - {ATALHO}:
        if (volume / nome).read_bytes() != (versao.gerado / nome).read_bytes():
            raise ErroDeVersao(f"no DMG, {nome} não é o que scripts/gerar-dmg fez")
    conferir_o_instalar(versao, app)


def retratos_em(pasta: Path) -> dict[str, str]:
    return {
        arquivo.relative_to(pasta).as_posix(): retrato(
            juntar_fontes.sha256_de(arquivo), eh_executavel(arquivo)
        )
        for arquivo in pasta.rglob("*")
        if arquivo.is_file()
    }


def eh_executavel(arquivo: Path) -> bool:
    return bool(arquivo.stat().st_mode & 0o111)


def fora_do_runtime() -> set[str]:
    """O que o DMG acrescenta ao pacote."""
    registro = json.loads((RAIZ / "compilacao/licencas/pecas.json").read_text(encoding="utf-8"))
    return {regra["caminho"] for regra in registro["dmg"]}


def conferir_o_que_ha_no_volume(versao: Versao, volume: Path) -> None:
    """Nada a mais e nada a menos, também entre as pastas, e tudo com o tipo e a marca certos."""
    esperados = dict.fromkeys(fora_do_runtime(), "arquivo")
    esperados |= {ATALHO: "atalho para /Applications", PROGRAMA: "programa"}
    for nome, dito in versao.do_pacote().items():
        esperados[f"{RUNTIME}/{nome}"] = "programa" if dito.endswith("+x") else "arquivo"
    pastas = {str(pasta) for nome in esperados for pasta in Path(nome).parents} - {"."}
    esperados |= dict.fromkeys(pastas, "pasta")
    achados = {item.relative_to(volume).as_posix(): tipo_de(item) for item in volume.rglob("*")}
    for nome in sorted(esperados.keys() | achados.keys()):
        esperado, achado = esperados.get(nome), achados.get(nome)
        if esperado != achado:
            falta, sobra = f"é {achado}, e não {esperado}", f"há {achado} a mais"
            problema = "falta" if achado is None else sobra if esperado is None else falta
            raise ErroDeVersao(f"no DMG, {nome}: {problema}")


def tipo_de(item: Path) -> str:
    if item.is_symlink():
        return f"atalho para {os.readlink(item)}"
    if item.is_dir():
        return "pasta"
    return "programa" if eh_executavel(item) else "arquivo"


@contextmanager
def volume_montado(dmg: Path) -> Iterator[Path]:
    """O volume do DMG, só para leitura e fora da vista."""
    with tempfile.TemporaryDirectory() as pasta:
        ponto = Path(pasta).resolve() / "volume"
        ponto.mkdir()
        comando = ["hdiutil", "attach", "-quiet", "-readonly", "-nobrowse", "-noautoopen"]
        comando += ["-mountpoint", str(ponto), str(dmg)]
        if subprocess.run(comando, check=False).returncode:
            raise ErroDeVersao(f"{dmg.name} não monta")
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
    """O que não pode sair. Do que é da conta, o texto exato, como `formas` o escreve."""

    da_conta: list[bytes]
    # Os padrões que o clone de quem mantém o projeto também não deixa ir para o git. São para o que
    # nós escrevemos: num binário ou no código de outros, eles acertam por acaso.
    no_nosso_texto: list[re.Pattern[bytes]]
    # O que não deu para procurar, e por quê.
    faltou: list[str] = field(default_factory=list)


def formas(texto: str) -> set[bytes]:
    """O texto como ele pode estar num arquivo. As letras de A a Z vão em minúsculas, como `achar`
    as lê; as com acento, das duas formas, e com ele junto da letra ou, como no HFS+, separado."""
    return {
        unicodedata.normalize(forma, caixa).encode(codigo).lower()
        for caixa in (texto, texto.lower(), texto.upper())
        for forma in ("NFC", "NFD")
        for codigo in ("utf-8", "utf-16-le", "utf-16-be")
    }


def do_git(nome: str) -> list[str]:
    """Os valores da configuração deste clone e os da conta, que valem quando ele não diz outro."""
    comando = ["git", "config", "--get-all", nome]
    return subprocess.run(
        comando, cwd=RAIZ, capture_output=True, text=True, check=False
    ).stdout.splitlines()


def o_pessoal() -> Pessoal:
    do_mac = socket.gethostname().removesuffix(".local")
    ditos = {
        "a pasta da conta": [str(Path.home())],
        "o nome da conta": [getpass.getuser()],
        # Há rede que põe o domínio dela no nome.
        "o nome do Mac": [*{do_mac, do_mac.split(".")[0]}],
        "o e-mail do git": do_git("user.email"),
        "o nome do git": do_git("user.name"),
    }
    da_conta, faltou = set(dono_do_dmg.marcas_da_conta()), []
    for qual, valores in ditos.items():
        if not any(valores):
            faltou.append(f"{qual}, que a configuração não diz")
        for valor in filter(None, valores):
            if len(valor) < MENOR_NOME:
                faltou.append(f"{qual}, que tem menos de {MENOR_NOME} letras e aparece por acaso")
            else:
                da_conta |= formas(valor)
    padroes = []
    if conferir_envio.ajuste("apkruntime.proibidos"):
        proibidos = conferir_envio.padroes_proibidos()
        padroes = [re.compile(padrao.pattern.encode(), re.I) for padrao in proibidos]
    else:
        faltou.append("os padrões de apkruntime.proibidos, que este clone não tem")
    return Pessoal(sorted(da_conta), padroes, faltou)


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


def dentro_do_zip(nome: str, dados: bytes, faltou: list[str]) -> Iterator[tuple[str, bytes]]:
    """O nome e o conteúdo de cada arquivo de um .jar, .apk ou .zip, e dos que há dentro dele. O que
    não é um deles não tem nenhum. Os nomes estão em claro no próprio .zip."""
    for tipo, comeco in NAO_ABERTOS.items():
        if comeco.match(dados):
            faltou.append(f"o que há em {nome}, que é um {tipo}")
    # Um .zip pode ter outra coisa antes, como um programa que se abre sozinho.
    if not (dados.startswith(COMECO_DE_ZIP) or zipfile.is_zipfile(io.BytesIO(dados))):
        return
    try:
        with zipfile.ZipFile(io.BytesIO(dados)) as aberto:
            for item in aberto.infolist():
                de_dentro, conteudo = f"{nome}/{item.filename}", aberto.read(item)
                yield de_dentro, conteudo
                yield from dentro_do_zip(de_dentro, conteudo, faltou)
    # Com senha, cortado ou comprimido de um jeito que o Python não lê.
    except (zipfile.BadZipFile, zlib.error, RuntimeError, NotImplementedError, EOFError) as erro:
        faltou.append(f"o que há em {nome}, que não abre: {erro}")


def arquivos_da_parte(versao: Versao, nome: str) -> Iterator[tuple[str, bytes]]:
    """O nome e o conteúdo de cada arquivo dela, depois de conferido com a lista."""
    guardados = memoryview((versao.pasta / nome).read_bytes())
    for arquivo in versao.partes()[nome]["arquivos"]:
        guardado, guardados = guardados[: arquivo["guardado"]], guardados[arquivo["guardado"] :]
        conteudo = zlib.decompress(guardado, wbits=-zlib.MAX_WBITS)
        if hashlib.sha256(conteudo).hexdigest() != arquivo["sha256"]:
            raise ErroDeVersao(f"{nome} não tem o {arquivo['nome']} que a lista diz")
        yield f"{nome}/{arquivo['nome']}", conteudo
    if guardados:
        raise ErroDeVersao(f"{nome} tem mais do que a lista diz")


def arquivos_do_fonte(fonte: Path) -> Iterator[tuple[str, bytes]]:
    with tarfile.open(fonte, "r|xz") as tar:
        for membro in tar:
            # O alvo de um link é outro arquivo do mesmo fonte, e o nome dele já foi visto.
            if membro.isreg() and (aberto := tar.extractfile(membro)):
                yield f"{fonte.name}/{membro.name}", aberto.read()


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
    for nome in versao.partes():
        for arquivo, conteudo in arquivos_da_parte(versao, nome):
            procurar_dentro(arquivo, conteudo, pessoal)
    for fonte in versao.fontes:
        for arquivo, conteudo in arquivos_do_fonte(fonte):
            procurar_dentro(arquivo, conteudo, pessoal)
    with dono_do_dmg.disco(versao.dmg, "-readonly", "-noverify") as volume:
        if texto := achar(pedacos_de(volume), pessoal.da_conta):
            raise ErroDeVersao(dado_pessoal(versao.dmg.name, texto))


def procurar_dentro(nome: str, dados: bytes, pessoal: Pessoal) -> None:
    for onde, conteudo in ((nome, dados), *dentro_do_zip(nome, dados, pessoal.faltou)):
        if texto := achar([conteudo], pessoal.da_conta):
            raise ErroDeVersao(dado_pessoal(onde, texto))


def dado_pessoal(nome: str, achado: bytes) -> str:
    return f"{nome} tem dado pessoal de quem o montou: {achado!r}"


# ----------------------------------------------------------------------------------------- o índice


def indice(versao: Versao, resumos: dict[str, str]) -> str:
    """A lista fica no fim, porque é a última a enviar: ela anuncia a versão a quem já tem uma."""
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
    conferir_a_assinatura_da_lista(versao)
    if resumos[versao.fonte_do_chromium.name] != juntar_fontes.CHROMIUM.sha256:
        raise ErroDeVersao("o fonte do Chromium não é o que ele publica")
    avisos = hashlib.sha256((versao.pacote / "AVISOS.txt").read_bytes()).hexdigest()
    if resumos["AVISOS.txt"] != avisos:
        raise ErroDeVersao("o AVISOS.txt não é o do pacote")
    conferir_o_dmg(versao)
    conferir_o_dado_pessoal(versao, pessoal)
    return indice(versao, resumos)


def principal(argumentos: list[str]) -> int:
    if len(argumentos) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    versao = Versao(Path(argumentos[0]), RAIZ / "saida" / "pacote")
    pessoal = o_pessoal()
    try:
        texto = conferir(versao, pessoal)
    except ErroDeVersao as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 1
    (versao.pasta / INDICE).write_text(texto, encoding="utf-8")
    print(texto, end="")
    print("ok    nada falta, nada sobra e tudo é desta versão")
    print("ok    nenhum dado pessoal de quem montou a versão, no que foi procurado")
    for faltou in pessoal.faltou:
        print(f"AVISO não foi procurado {faltou}")
    return 0


if __name__ == "__main__":
    sys.exit(principal(sys.argv[1:]))
