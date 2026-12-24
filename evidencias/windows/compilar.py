#!/usr/bin/env python3
"""Quantos arquivos das bibliotecas do Android compilam sem patch, para ELF ou PE x86_64.

Vale só para as bibliotecas gráficas. A lista vem do build do macOS, e no ART ela esconde o que muda
de nome entre os processadores: para ele, use art_em_elf.py, que parte dos Android.bp.

Uso, da raiz do projeto, depois de scripts/compilar-art e de `ninja -t compdb` do build dele em
saida/windows/compdb.json:

    compilar.py elf|pe GRUPO[,GRUPO...] PROCESSOS [objetos] [hospedeiro]

`objetos` gera o objeto em saida/windows/obj, em vez de só conferir. `hospedeiro` tira o
__ANDROID__, como o AOSP faz nas bibliotecas gráficas de computador. Os fontes são os de
fontes/aosp, sem patch.
"""

import collections
import json
import os
import re
import shlex
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
TRABALHO = RAIZ / "saida/windows"
NDK = Path.home() / "Library/Android/sdk/ndk/30.0.16248370/toolchains/llvm/prebuilt/darwin-x86_64"
MINGW = TRABALHO / "ferramentas/llvm-mingw-20261215-ucrt-macos-universal"
FORA = re.compile(
    r"-Werror.*|-mmacosx.*|-DMACOSX.*|-fdebug-.*|-ffile-prefix-map.*|-M[DTF]|-fvisibility=protected"
    r"|-Wframe.*|-DART_ENABLE_CODEGEN_arm64|-D_DARWIN.*|-D_ALLBSD_SOURCE|-g.*"
)
COM_VALOR = ("-arch", "-MT", "-MF", "-o", "-isysroot", "-c")


def comando(entrada: dict, modo: str, opcoes: set[str]) -> tuple[list[str], str]:
    partes = shlex.split(entrada["command"])[1:]
    mantidas = []
    while partes:
        parte = partes.pop(0)
        sem_host = parte == "-isystem" and "crates/host" in partes[0] and "hospedeiro" not in opcoes
        substituto = parte == "-include" and "compilacao/substitutos" in partes[0]
        if parte in COM_VALOR or sem_host or substituto:
            partes.pop(0)
        elif not FORA.fullmatch(parte) and "compilacao/substitutos" not in parte:
            mantidas.append(parte.replace("/saida/art/aosp/", "/fontes/aosp/"))
    fonte = entrada["file"].replace("/saida/art/aosp/", "/fontes/aosp/")
    fonte = fonte.replace("/arch/arm64/", "/arch/x86_64/").replace("_arm64.", "_x86_64.")
    c = fonte.endswith(".c")
    if modo == "elf":
        base = [str(NDK / "bin" / ("clang" if c else "clang++")), "--target=x86_64-linux-android35"]
        base += ["-U__ANDROID__"] if "hospedeiro" in opcoes else []
        base += ["-isystem", str(TRABALHO / "bionic")]
    else:
        base = [str(MINGW / "bin" / f"x86_64-w64-mingw32-{'clang' if c else 'clang++'}")]
    fim = ["-DART_ENABLE_CODEGEN_x86_64", "-w", "-ferror-limit=0"]
    if "objetos" in opcoes:
        objeto = TRABALHO / "obj" / f"{entrada['grupo']}-{Path(fonte).name}.o"
        base.append(f"-I{TRABALHO / 'gerado'}")
        fim += ['-DART_CLANG_PATH="x"', "-DELF_ST_TYPE=ELF64_ST_TYPE"]
        fim += ["-O1", "-c", "-o", str(objeto)]
    else:
        fim.append("-fsyntax-only")
    return [*base, *mantidas, *fim, fonte], fonte


def main() -> None:
    modo, grupos, processos, *resto = sys.argv[1:]
    opcoes = set(resto)
    (TRABALHO / "obj").mkdir(exist_ok=True)
    lista = []
    for entrada in json.loads((TRABALHO / "compdb.json").read_text()):
        achado = re.search(r"-o CMakeFiles/(?:aosp_)?([^/]+)\.dir", entrada["command"])
        if not achado or achado[1] not in grupos.split(","):
            continue
        if entrada["file"].endswith((".c", ".cc", ".cpp")):
            lista.append(entrada | {"grupo": achado[1]})

    def compilar(entrada: dict) -> tuple[str, str, int | None, str]:
        linha, fonte = comando(entrada, modo, opcoes)
        if not os.path.exists(fonte):
            return entrada["grupo"], fonte, None, ""
        feito = subprocess.run(
            linha, cwd=RAIZ / "saida/art/build", capture_output=True, text=True, check=False
        )
        return entrada["grupo"], fonte, feito.returncode, feito.stderr

    certos, total, erros = collections.Counter(), collections.Counter(), collections.Counter()
    with ThreadPoolExecutor(int(processos)) as fila:
        for grupo, fonte, codigo, saida in fila.map(compilar, lista):
            nome = fonte.replace(f"{RAIZ}/fontes/aosp/", "")
            if codigo is None:
                print(f"{grupo}: {nome}: não existe para x86_64")
                continue
            total[grupo] += 1
            certos[grupo] += codigo == 0
            if codigo:
                linhas = [x for x in saida.splitlines() if " error: " in x]
                erros.update(re.sub(r"^\S*?([^/]+:\d+):\d+: ", r"\1 ", x) for x in linhas)
    for grupo in total:
        print(f"{modo} {grupo}: {certos[grupo]} de {total[grupo]}")
    print(f"{modo} total: {certos.total()} de {total.total()}")
    for erro, vezes in erros.most_common(25):
        print(f"{vezes:5} {erro}")


if __name__ == "__main__":
    main()
