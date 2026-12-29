# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""APKs de teste a partir do hello-kotlin: a mesma aplicação com outro rótulo, outra versão ou outra
assinatura, montada com o aapt2, o zipalign e o apksigner do SDK, como scripts/compilar-hello-kotlin
faz. As chaves são geradas na hora, menos a de depuração do hello-kotlin, que está em saida/."""

from __future__ import annotations

import os
import shutil
import subprocess
import zipfile
from dataclasses import dataclass
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
APP = RAIZ / "apps" / "hello-kotlin"
SEM_ASSINATURA = RAIZ / "saida/apps/hello-kotlin/hello-kotlin-sem-assinatura.apk"
CHAVE_DE_DEPURACAO = RAIZ / "saida/apps/chave-de-depuracao"
ANDROID_JAR = Path(os.environ["ANDROID_HOME"]) / "platforms/android-36/android.jar"


@dataclass(frozen=True)
class Chave:
    deposito: Path
    senha: str
    nome: str


def ferramenta(nome: str, *argumentos: str | Path) -> None:
    caminho = Path(os.environ["ANDROID_BUILD_TOOLS"]) / nome
    _rodar(caminho, *argumentos)


def _rodar(*comando: str | Path) -> None:
    r = subprocess.run([str(c) for c in comando], capture_output=True, text=True, check=False)
    if r.returncode != 0:
        raise RuntimeError(f"{comando[0]} saiu com {r.returncode}:\n{r.stdout}{r.stderr}")


def chave_de_depuracao() -> Chave:
    senha = (CHAVE_DE_DEPURACAO / "senha").read_text(encoding="utf-8").strip()
    return Chave(CHAVE_DE_DEPURACAO / "chave.jks", senha, "depuracao")


def chave_nova(pasta: Path, algoritmo: str, tamanho: int) -> Chave:
    chave = Chave(pasta / f"{algoritmo}-{tamanho}.jks", "de-teste", "teste")
    _rodar(
        Path(os.environ["JAVA_HOME"]) / "bin/keytool",
        *("-genkeypair", "-keystore", chave.deposito, "-alias", chave.nome),
        *("-keyalg", algoritmo, "-keysize", str(tamanho), "-validity", "1000"),
        *("-dname", "CN=Teste", "-storepass", chave.senha, "-keypass", chave.senha),
    )
    return chave


def assinar(origem: Path, destino: Path, chave: Chave, *opcoes: str) -> Path:
    ferramenta(
        "apksigner",
        *("sign", "--ks", chave.deposito, "--ks-key-alias", chave.nome),
        *("--ks-pass", f"pass:{chave.senha}", "--v4-signing-enabled", "false"),
        *(*opcoes, "--out", destino, origem),
    )
    return destino


def montar(
    pasta: Path,
    rotulo: str,
    versao: int,
    nome_da_versao: str = "",
    pacote: str = "",
    *,
    na_aplicacao: str = "",
) -> Path:
    """O hello-kotlin com outro rótulo e outra versão, sem assinatura; se dados, com outro nome da
    versão, outro pacote e mais elementos no começo do application do manifesto."""
    recursos = pasta / f"res-{versao}"
    valores = recursos / "values"
    valores.mkdir(parents=True)
    textos = (APP / "res/values/strings.xml").read_text(encoding="utf-8")
    (valores / "strings.xml").write_text(textos.replace("Hello Kotlin", rotulo), encoding="utf-8")
    for outra in ("drawable", "layout"):
        shutil.copytree(APP / "res" / outra, recursos / outra)
    compilados, ligado, montado = (pasta / f"{versao}-{n}" for n in ("r.zip", "l.apk", "m.apk"))
    ferramenta("aapt2", "compile", "--dir", recursos, "-o", compilados)
    manifesto = pasta / f"{versao}-AndroidManifest.xml"
    texto = (APP / "AndroidManifest.xml").read_text(encoding="utf-8")
    manifesto.write_text(texto.replace("<activity", f"{na_aplicacao}<activity"), encoding="utf-8")
    ferramenta(
        "aapt2",
        *("link", "-I", ANDROID_JAR, "--manifest", manifesto),
        *("--min-sdk-version", "26", "--target-sdk-version", "36"),
        *("--version-code", str(versao), "--version-name", nome_da_versao or f"{versao}.0"),
        *(("--rename-manifest-package", pacote) if pacote else ()),
        *("-o", ligado, compilados),
    )
    with (
        zipfile.ZipFile(SEM_ASSINATURA) as origem,
        zipfile.ZipFile(ligado, "a", zipfile.ZIP_STORED) as destino,
    ):
        for nome in origem.namelist():
            if nome.endswith(".dex"):
                destino.writestr(nome, origem.read(nome))
    ferramenta("zipalign", "-f", "4", ligado, montado)
    return montado
