# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""O aviso de licença no começo de cada arquivo de código: a MPL-2.0 no que é nosso, e a licença de
origem no que foi adaptado de outro projeto (ADR 0048).

  avisos_de_licenca.py             confere todos os arquivos versionados
  avisos_de_licenca.py --gravar    põe o aviso onde falta

Um arquivo adaptado de outro projeto entra em `ADAPTADOS`, com a origem, e no NOTICE. Dados,
imagens, listas e recursos não levam aviso: valem o LICENSE da raiz e o NOTICE. Os patches seguem a
licença do arquivo que alteram (patches/README.md), e third_party/ tem as licenças de lá."""

from __future__ import annotations

import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
MPL = (
    "This Source Code Form is subject to the terms of the Mozilla Public",
    "License, v. 2.0. If a copy of the MPL was not distributed with this",
    "file, You can obtain one at https://mozilla.org/MPL/2.0/.",
)
FORA = ("docs/", "evidencias/", "patches/", "third_party/")
COMENTARIO = {
    **dict.fromkeys(
        (".rs", ".kt", ".kts", ".java", ".c", ".cc", ".cpp", ".h", ".js", ".tsx", ".gradle"), "//"
    ),
    **dict.fromkeys((".py", ".sh", ".cmake"), "#"),
    ".sb": ";",
}
APKSIM = "aglose/apksim (native/)"
AOSP = "the Android Open Source Project"
TEMPLATE = "the React Native template (react-native-community/template)"


@dataclass(frozen=True)
class Origem:
    licenca: str
    projeto: str
    texto: str

    def aviso(self) -> tuple[str, ...]:
        if self.licenca.startswith("MPL-2.0 AND "):
            outra = self.licenca.removeprefix("MPL-2.0 AND ")
            return (*MPL, "", f"Portions adapted from {self.projeto}, under {outra};", self.texto)
        return (
            f"SPDX-License-Identifier: {self.licenca}",
            f"Adapted from {self.projeto}",
            f"and modified by the APK Runtime project; {self.texto}",
        )


def _apache(projeto: str) -> Origem:
    return Origem("Apache-2.0", projeto, "see NOTICE.")


_BIONIC = Origem("MPL-2.0 AND BSD-2-Clause", f"{AOSP} (bionic)", "see third_party/bionic/LICENSE.")
_MODELO = Origem("MIT", TEMPLATE, "see third_party/react-native-template/LICENSE.")
# Na dúvida sobre se um arquivo é derivado, vale a licença de origem. Uma pasta termina em "/".
ADAPTADOS = {
    "crates/loader/src/canario.rs": _apache(APKSIM),
    "crates/loader/src/carregador.rs": _apache(APKSIM),
    "crates/loader/src/elf.rs": _apache(APKSIM),
    "crates/loader/src/modulo.rs": _apache(APKSIM),
    "crates/shims/src/variadicas.rs": _apache(APKSIM),
    "crates/shims/src/variadicas/arm64.rs": _apache(APKSIM),
    "crates/host/src/depuracao.rs": _apache(f"{AOSP} (frameworks/native)"),
    "crates/host/src/parcel.rs": _apache(f"{AOSP} (frameworks/native)"),
    "glue/jni/parcel.cpp": _apache(f"{AOSP} (frameworks/base)"),
    "glue/jni/registro.cpp": _apache(f"{AOSP} (frameworks/base)"),
    "compilacao/blueprint/substitutos.bp": _apache(AOSP),
    "compilacao/ferramentas/aconfig.py": _apache(f"{AOSP} (build/make/tools/aconfig)"),
    "compilacao/ferramentas/sysprop.py": _apache(f"{AOSP} (system/tools/sysprop)"),
    "compilacao/rust/minikin/": _apache(f"{AOSP} (frameworks/minikin)"),
    "compilacao/sistema/etc/font_fallback.xml": _apache(f"{AOSP} (frameworks/base)"),
    "compilacao/sistema/etc/fonts.xml": _apache(f"{AOSP} (frameworks/base)"),
    "compilacao/substitutos/temp_failure_retry.h": Origem(
        "BSD-2-Clause", f"{AOSP} (bionic)", "see third_party/bionic/LICENSE."
    ),
    "crates/shims/src/finais.rs": _BIONIC,
    "crates/shims/src/largos.rs": _BIONIC,
    "crates/shims/src/localidade.rs": _BIONIC,
    "crates/shims/src/sincronia.rs": _BIONIC,
    "crates/shims/src/textos.rs": _BIONIC,
    "crates/shims/src/unicode.rs": Origem(
        "MPL-2.0 AND Unicode-3.0",
        "the Unicode Character Database",
        "see third_party/unicode/LICENSE.",
    ),
    "apps/rn-template/android/": _MODELO,
    "apps/rn-template/babel.config.js": _MODELO,
    "apps/rn-template/index.js": _MODELO,
    "apps/rn-template/metro.config.js": _MODELO,
}


def comentario_de(nome: str, conteudo: str) -> str | None:
    """O começo do comentário de linha do arquivo, `<!--` no XML adaptado, ou nada se ele não leva
    aviso."""
    if nome.startswith(FORA):
        return None
    caminho = Path(nome)
    if caminho.name == "CMakeLists.txt" or conteudo.startswith("#!"):
        return "#"
    if nome in ADAPTADOS and caminho.suffix in {".xml", ".bp"}:
        return "<!--" if caminho.suffix == ".xml" else "//"
    return COMENTARIO.get(caminho.suffix)


def origem_de(nome: str) -> Origem | None:
    for caminho, origem in ADAPTADOS.items():
        if nome == caminho or (caminho.endswith("/") and nome.startswith(caminho)):
            return origem
    return None


def aviso_de(nome: str, comentario: str) -> str:
    origem = origem_de(nome)
    linhas = origem.aviso() if origem else MPL
    if comentario == "<!--":
        return "<!--\n" + "".join(f"    {linha}\n" for linha in linhas) + "-->\n"
    return "".join(f"{comentario} {linha}".rstrip() + "\n" for linha in linhas)


def com_aviso(nome: str, conteudo: str) -> str:
    """O conteúdo com o aviso no lugar: depois da linha do interpretador ou da declaração do XML."""
    comentario = comentario_de(nome, conteudo)
    if comentario is None:
        return conteudo
    aviso = aviso_de(nome, comentario)
    if aviso in conteudo[: len(aviso) + 200]:
        return conteudo
    if conteudo.startswith(("#!", "<?xml")):
        primeira, _, resto = conteudo.partition("\n")
        # O comentário que abre um script continua o aviso; a docstring do Python e o XML, não.
        ligacao = f"{comentario}\n" if resto.startswith(comentario) and comentario == "#" else ""
        return f"{primeira}\n{aviso}{ligacao}{resto}"
    return f"{aviso}\n{conteudo}"


def sem_aviso(ler, arquivos: list[str]) -> list[str]:
    """Os arquivos de código em que o aviso certo falta. `ler` devolve os bytes de um arquivo."""
    faltam = []
    for nome in arquivos:
        dados = ler(nome)
        if b"\0" in dados[:8000]:
            continue
        conteudo = dados.decode("utf-8", "replace")
        if com_aviso(nome, conteudo) != conteudo:
            faltam.append(nome)
    return faltam


def main(argumentos: list[str]) -> int:
    if argumentos not in ([], ["--gravar"]):
        raise SystemExit(__doc__)
    listados = subprocess.run(
        ["git", "-C", str(RAIZ), "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.split("\0")
    arquivos = sorted({n for n in listados if n and (RAIZ / n).is_file()})
    faltam = sem_aviso(lambda nome: (RAIZ / nome).read_bytes(), arquivos)
    for nome in faltam:
        if argumentos:
            caminho = RAIZ / nome
            caminho.write_text(com_aviso(nome, caminho.read_text(encoding="utf-8")), "utf-8")
        print(f"{'aviso posto' if argumentos else 'sem aviso'}: {nome}")
    return 1 if faltam and not argumentos else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
