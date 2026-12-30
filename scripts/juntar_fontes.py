#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Junta em saida/fontes-do-binario/ os fontes que vão na mesma página do binário
(docs/guardrails.md, G1; meta DI.11). Não envia nada a lugar nenhum.

  juntar_fontes.py                 o do Runtime e da biblioteca Java, e o do CEF, já baixado
  juntar_fontes.py --sem-cef       só o do Runtime e da biblioteca Java, para conferir o resto
  juntar_fontes.py --baixar-cef    baixa antes o fonte do CEF e do Chromium: cerca de 1 GB

O primeiro arquivo tem o repositório no commit de que o pacote saiu, com os patches e os scripts que
compilam, e o libcore e o art/openjdkjvm do AOSP, sem mudança, nos commits do fontes.json. É o que a
GPLv2 pede para o ojluni e o openjdkjvm, e a MPL, para o nosso código. O programa confere que todo
arquivo sob a GPLv2 que o build compilou está nele.

O do CEF são dois: o do Chromium na versão do pacote, como o projeto Chromium o publica, sem os
dados de teste, e o do CEF no commit do pacote, com os patches dele. É o que a LGPL e a MPL
pedem."""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import re
import subprocess
import sys
import tarfile
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import licencas_do_build as build
import licencas_do_pacote as licencas

RAIZ = Path(__file__).resolve().parent.parent
DESTINO = Path("saida") / "fontes-do-binario"
BAIXADOS = Path("saida") / "fontes-do-cef"
# Do AOSP, o que os binários com partes sob a GPLv2 levam: o core-oj.jar e a libopenjdk saem do
# libcore, e a libopenjdkjvm, do art/openjdkjvm. Os testes não entram em nenhum dos dois.
DO_AOSP = {"libcore": (), "art": ("openjdkjvm", "NOTICE")}
SEM_OS_TESTES = re.compile(
    r"(?:^|/)(?:tests?|benchmarks|harmony-tests|jsr166-tests|test-rules|testing|expectations)/"
)
COMMIT_DO_CEF = "89004482e7003e635a6178275ac8c294c1512103"
REPOSITORIO_DO_CEF = "https://github.com/chromiumembedded/cef.git"
LIMITE_DO_GITHUB = 2 * 1024**3
LEIA_ME = """Fontes do APK Runtime {commit}

apk-runtime/   o repositório do projeto neste commit: o nosso código, sob a MPL-2.0, os patches
               (patches/) e os scripts que baixam, compilam e montam o pacote (scripts/)
aosp/          o libcore e o art/openjdkjvm do Android Open Source Project, sem mudança, nos commits
               de apk-runtime/fontes.json. O ojluni e o openjdkjvm estão sob a GPLv2 com Classpath
               Exception, com o texto em apk-runtime/patches/libcore/LICENSE

Para compilar, siga o README de apk-runtime/. Ele baixa do AOSP os outros projetos, que não estão
sob licença que peça o fonte junto.

---

apk-runtime/   the project repository at this commit: our code, under the MPL-2.0, the patches and
               the scripts that download, build and package everything
aosp/          libcore and art/openjdkjvm from the Android Open Source Project, unmodified, at
               the commits in apk-runtime/fontes.json. ojluni and openjdkjvm are under the GPLv2
               with the Classpath Exception; the text is in apk-runtime/patches/libcore/LICENSE

To build, follow the README in apk-runtime/.
"""


class ErroDeFontes(Exception):
    pass


@dataclass(frozen=True)
class FonteDoChromium:
    arquivo: str
    sha256: str
    tamanho: int

    @property
    def endereco(self) -> str:
        return f"https://commondatastorage.googleapis.com/chromium-browser-official/{self.arquivo}"


# O SHA-256 é o que o Chromium publica, no arquivo .hashes ao lado deste.
CHROMIUM = FonteDoChromium(
    "chromium-158.0.8127.108-lite.tar.xz",
    "cf436ce96b24bbe60bd76c6812bd3e274459382aca82a17833d93c8632e2cf82",
    991_071_312,
)


def git(pasta: Path, *argumentos: str) -> bytes:
    resultado = subprocess.run(
        ["git", "-C", str(pasta), *argumentos], check=False, capture_output=True
    )
    if resultado.returncode:
        erro = resultado.stderr.decode("utf-8", "replace").strip()
        raise ErroDeFontes(f"git {argumentos[0]} em {pasta.name}: {erro}")
    return resultado.stdout


def arquivos_do_commit(
    pasta: Path, commit: str, caminhos: tuple[str, ...] = ()
) -> Iterator[tuple[tarfile.TarInfo, bytes]]:
    pacote = git(pasta, "archive", "--format=tar", commit, *caminhos)
    with tarfile.open(fileobj=io.BytesIO(pacote)) as tar:
        for membro in tar:
            if membro.isfile():
                aberto = tar.extractfile(membro)
                yield membro, aberto.read() if aberto else b""
            elif membro.issym():
                yield membro, b""


def commit_do_pacote(raiz: Path) -> str:
    registrado = raiz / "saida" / "pacote" / "commit"
    if not registrado.is_file():
        raise ErroDeFontes("saida/pacote ausente: rode scripts/empacotar")
    commit = registrado.read_text(encoding="utf-8").strip()
    if commit.endswith("-modificado"):
        raise ErroDeFontes(
            "o pacote saiu de uma árvore com mudanças sem commit, e nenhum fonte corresponde a "
            "ele: faça o commit e rode scripts/empacotar"
        )
    return commit


def juntar_do_runtime(raiz: Path, commit: str, destino: Path) -> set[str]:
    """Grava o arquivo com o repositório e o AOSP, e devolve os nomes que ele tem."""
    fontes = json.loads(git(raiz, "show", f"{commit}:fontes.json"))
    do_aosp = {p["caminho"]: p["commit"] for p in fontes["aosp"]["projetos"]}
    data = int(git(raiz, "show", "--no-patch", "--format=%ct", commit))
    nomes: set[str] = set()

    with tarfile.open(destino, "w:xz", format=tarfile.PAX_FORMAT) as tar:

        def acrescentar(nome: str, dados: bytes, modo: int = 0o644, link: str = "") -> None:
            info = tarfile.TarInfo(f"{destino.name.removesuffix('.tar.xz')}/{nome}")
            info.mtime, info.mode = data, modo
            if link:
                info.type, info.linkname = tarfile.SYMTYPE, link
            else:
                info.size = len(dados)
            tar.addfile(info, io.BytesIO(dados))
            nomes.add(nome)

        acrescentar("LEIA-ME.txt", LEIA_ME.format(commit=commit).encode())
        for membro, dados in arquivos_do_commit(raiz, commit):
            acrescentar(f"apk-runtime/{membro.name}", dados, membro.mode, membro.linkname)
        for projeto, caminhos in DO_AOSP.items():
            pasta = raiz / "fontes" / "aosp" / projeto
            for membro, dados in arquivos_do_commit(pasta, do_aosp[projeto], caminhos):
                if not SEM_OS_TESTES.search(membro.name):
                    nome = f"aosp/{projeto}/{membro.name}"
                    acrescentar(nome, dados, membro.mode, membro.linkname)
    return nomes


def sob_a_gpl(raiz: Path) -> set[str]:
    """Os arquivos do AOSP sob a GPLv2 com Classpath Exception que o build compilou."""
    conferencia = licencas.Conferencia(raiz, raiz / "saida" / "pacote")
    achados = set()
    for peca in DO_AOSP:
        for fonte in conferencia.composicao.fontes[peca]:
            if conferencia.arvore in fonte.parents and fonte.is_file():
                with fonte.open("rb") as aberto:
                    comeco = aberto.read(build.LIDO).decode("utf-8", "replace").lower()
                if build.CLASSPATH in build.restritas(comeco):
                    achados.add(fonte.relative_to(conferencia.arvore).as_posix())
    return achados


def criados_por_patch(raiz: Path) -> set[str]:
    """Os arquivos do AOSP que só existem depois de um patch nosso, e por isso vão em patches/."""
    criados = set()
    for patch in (raiz / "patches").rglob("*.patch"):
        projeto = patch.parent.relative_to(raiz / "patches").as_posix()
        texto = patch.read_text(encoding="utf-8", errors="replace")
        for caminho in re.findall(r"^--- /dev/null\n\+\+\+ b/(\S+)", texto, re.M):
            criados.add(f"{projeto}/{caminho}")
    return criados


# ------------------------------------------------------------------------------------------- o CEF


def versao_do_cef(raiz: Path) -> tuple[str, str]:
    """O commit do CEF, abreviado, e a versão do Chromium do pacote registrado em fontes.json."""
    registro = json.loads((raiz / "fontes.json").read_text(encoding="utf-8"))
    [cef] = [b["caminho"] for b in registro["binarios"] if b["caminho"].startswith("cef/")]
    partes = re.search(r"\+g([0-9a-f]+)\+chromium-([\d.]+)_", cef)
    if partes is None:
        raise ErroDeFontes(f"não reconheço a versão em {cef}")
    return partes.group(1), partes.group(2)


def conferir_versao_do_cef(raiz: Path) -> None:
    commit, chromium = versao_do_cef(raiz)
    if not COMMIT_DO_CEF.startswith(commit) or f"-{chromium}-" not in CHROMIUM.arquivo:
        raise ErroDeFontes(
            f"o pacote é o CEF {commit} com o Chromium {chromium}, e este programa tem o fonte de "
            f"{COMMIT_DO_CEF[:7]} e {CHROMIUM.arquivo}: atualize o commit, o nome, o SHA-256 e o "
            "tamanho"
        )


def nome_do_fonte_do_runtime(commit: str) -> str:
    return f"apk-runtime-fontes-{commit[:12]}.tar.xz"


def nome_do_fonte_do_cef() -> str:
    return f"cef-{COMMIT_DO_CEF[:12]}.tar.xz"


def baixar_cef(raiz: Path) -> None:
    pasta = raiz / BAIXADOS
    pasta.mkdir(parents=True, exist_ok=True)
    chromium = pasta / CHROMIUM.arquivo
    if not chromium.is_file() or sha256_de(chromium) != CHROMIUM.sha256:
        comando = ["curl", "--fail", "--location", "--silent", "--show-error", "--continue-at", "-"]
        comando += ["--output", str(chromium), CHROMIUM.endereco]
        if subprocess.run(comando, check=False).returncode:
            raise ErroDeFontes(f"o download de {CHROMIUM.endereco} falhou")
    do_cef = pasta / nome_do_fonte_do_cef()
    if not do_cef.is_file():
        clone = pasta / "cef.git"
        clone.mkdir(exist_ok=True)
        git(clone, "init", "--quiet", "--bare")
        git(clone, "fetch", "--quiet", "--depth", "1", REPOSITORIO_DO_CEF, COMMIT_DO_CEF)
        formato = ("-c", "tar.tar.xz.command=xz -6 -T2")
        prefixo = f"--prefix={do_cef.name.removesuffix('.tar.xz')}/"
        saida = ("--format=tar.xz", f"--output={do_cef}")
        git(clone, *formato, "archive", prefixo, *saida, COMMIT_DO_CEF)


def fontes_do_cef(raiz: Path) -> list[Path]:
    pasta = raiz / BAIXADOS
    arquivos = [pasta / CHROMIUM.arquivo, pasta / nome_do_fonte_do_cef()]
    faltam = [a.name for a in arquivos if not a.is_file()]
    if faltam:
        raise ErroDeFontes(
            f"falta o fonte do CEF ({', '.join(faltam)}), que vai com o binário: rode com "
            f"--baixar-cef, que baixa {CHROMIUM.tamanho / 1e6:.0f} MB do Chromium e o CEF"
        )
    if sha256_de(arquivos[0]) != CHROMIUM.sha256:
        raise ErroDeFontes(f"{CHROMIUM.arquivo} com SHA-256 diferente do que o Chromium publica")
    return arquivos


def sha256_de(caminho: Path) -> str:
    resumo = hashlib.sha256()
    with caminho.open("rb") as aberto:
        while bloco := aberto.read(1 << 20):
            resumo.update(bloco)
    return resumo.hexdigest()


# ------------------------------------------------------------------------------------------- juntar


def juntar(raiz: Path, com_cef: bool) -> list[Path]:
    commit = commit_do_pacote(raiz)
    conferir_versao_do_cef(raiz)
    do_cef = fontes_do_cef(raiz) if com_cef else []
    destino = raiz / DESTINO
    destino.mkdir(parents=True, exist_ok=True)
    for antigo in destino.iterdir():
        antigo.unlink()
    do_runtime = destino / nome_do_fonte_do_runtime(commit)
    nomes = juntar_do_runtime(raiz, commit, do_runtime)
    compilados = sob_a_gpl(raiz)
    if not compilados:
        raise ErroDeFontes("o build não registrou nenhum arquivo sob a GPLv2: rode scripts/testar")
    faltam = {c for c in compilados - criados_por_patch(raiz) if f"aosp/{c}" not in nomes}
    if faltam:
        raise ErroDeFontes(f"arquivos sob a GPLv2 fora do fonte publicado: {sorted(faltam)[:5]}")
    print(f"ok    os {len(compilados)} arquivos sob a GPLv2 que o build compilou estão no fonte")
    arquivos = [do_runtime]
    for origem in do_cef:
        arquivo = destino / origem.name
        # Um clone do APFS, que não ocupa disco.
        subprocess.run(["cp", "-c", str(origem), str(arquivo)], check=True)
        arquivos.append(arquivo)
    for arquivo in arquivos:
        if arquivo.stat().st_size > LIMITE_DO_GITHUB:
            raise ErroDeFontes(f"{arquivo.name} passa de 2 GiB, o limite do GitHub por arquivo")
    somas = "".join(f"{sha256_de(arquivo)}  {arquivo.name}\n" for arquivo in arquivos)
    (destino / "SHA256SUMS").write_text(somas, encoding="utf-8")
    return arquivos


def main(argumentos: list[str] | None = None) -> int:
    analisador = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    qual = analisador.add_mutually_exclusive_group()
    qual.add_argument("--sem-cef", action="store_true")
    qual.add_argument("--baixar-cef", action="store_true")
    opcoes = analisador.parse_args(argumentos)
    try:
        if opcoes.baixar_cef:
            conferir_versao_do_cef(RAIZ)
            baixar_cef(RAIZ)
        arquivos = juntar(RAIZ, com_cef=not opcoes.sem_cef)
    except (ErroDeFontes, licencas.ErroDeLicenca) as erro:
        print(f"ERRO: {erro}", file=sys.stderr)
        return 1
    for arquivo in arquivos:
        print(f"{arquivo.stat().st_size / 1e6:8.1f} MB  {DESTINO / arquivo.name}")
    if opcoes.sem_cef:
        print("info  incompleto: falta o fonte do CEF, sem o qual o binário não pode ser publicado")
    return 0


if __name__ == "__main__":
    sys.exit(main())
