#!/usr/bin/env python3
"""Compila o ART e o libcore nativo para x86_64 a partir dos Android.bp, e tenta ligar o libart.so.

A lista de cada módulo sai do Android.bp dele, para o alvo de computador com bionic do AOSP
(linux_bionic em build/soong/cc/config/x86_linux_bionic_host.go). Fonte que não existe, gerador sem
regra ou objeto que falha aparece no relatório: nada sai da conta em silêncio. Os fontes são os de
fontes/aosp, sem patch.

    art_em_elf.py compilar elf|pe PROCESSOS PASTA [sem-fs] [com-uint]
    art_em_elf.py ligar PASTA
    art_em_elf.py libc PASTA
    art_em_elf.py segmentos PASTA

`com-uint` dá ao PE o tipo `uint`, cuja falta já barra 199 arquivos. `sem-fs` usa o bionic/tls.h
desta pasta, -femulated-tls e nenhum canário. `libc` lista o que falta nos shims, e `segmentos`
conta os acessos a %fs e a %gs no código compilado. Precisa do build do ART do macOS (os cabeçalhos
gerados que não dependem do processador), do NDK e do que o LEIA.md manda baixar em saida/windows.
"""

import collections
import json
import re
import shlex
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parents[1]
AOSP = RAIZ / "fontes/aosp"
TRABALHO = RAIZ / "saida/windows"
GERADO_DO_MAC = RAIZ / "saida/art/build/gerado"
NDK = Path.home() / "Library/Android/sdk/ndk/30.0.16248370/toolchains/llvm/prebuilt/darwin-x86_64"
MINGW = TRABALHO / "ferramentas/llvm-mingw-20261215-ucrt-macos-universal/bin"

sys.path.insert(0, str(RAIZ / "compilacao/ferramentas"))
import blueprint  # noqa: E402

blueprint.SISTEMA = "linux_bionic"
blueprint.ARQUITETURA = "x86_64"
blueprint.SECOES_DE_ALVO = tuple(
    [
        "host",
        "linux",
        "not_windows",
        "bionic",
        "linux_bionic",
        "linux_x86_64",
        "linux_bionic_x86_64",
        "host_linux",
    ]
)
blueprint.SECOES_DE_ARQUITETURA = ("x86_64",)

LIBART = [
    "libart-runtime",
    "libart-compiler",
    "libartbase",
    "libdexfile",
    "libdexfile_support",
    "libprofile",
    "libelffile",
    "libartpalette",
    "libnativebridge",
    "libnativeloader",
    "libsigchain",
    "libodrstatslog",
    "libunwindstack",
    "libbase",
    "liblog",
    "libziparchive",
    "libz",
    "liblz4",
    "liblzma",
    "libzstd",
    "libtinyxml2",
    "fmtlib",
    "libcpu_features",
    "libcpu_features-utils",
    "libcpu_features-hwcaps",
]
SEM_RTTI = {
    m for m in LIBART if m.startswith(("libart", "libdex", "libprofile", "libelf", "libsig"))
}
LIBCORE = ("libnativehelper", "libjavacore", "libopenjdk", "libopenjdkjvm", "dalvikvm")
DO_ART = [
    "-O2 -DNDEBUG -fno-exceptions -D__STDC_FORMAT_MACROS -D__STDC_CONSTANT_MACROS",
    "-DART_DEFAULT_GC_TYPE_IS_MS -DART_PAGE_SIZE_AGNOSTIC=1 -DUSE_D8_DESUGAR=1",
    "-DART_STACK_OVERFLOW_GAP_arm=8192 -DART_STACK_OVERFLOW_GAP_arm64=8192",
    "-DART_STACK_OVERFLOW_GAP_riscv64=8192 -DART_STACK_OVERFLOW_GAP_x86=8192",
    "-DART_STACK_OVERFLOW_GAP_x86_64=8192 -DART_FRAME_SIZE_LIMIT=1744",
    "-DART_BASE_ADDRESS=0x70000000 -DART_BASE_ADDRESS_MIN_DELTA=-0x1000000",
    "-DART_BASE_ADDRESS_MAX_DELTA=0x1000000",
    # O AOSP monta o compilador para os dois processadores do aparelho x86_64, e o nodes.h conta com
    # isso: só com x86_64 ele não compila.
    "-DART_ENABLE_CODEGEN_x86 -DART_ENABLE_CODEGEN_x86_64",
    '-DART_CLANG_PATH="x" -DANDROID -D__ANDROID_UNAVAILABLE_SYMBOLS_ARE_WEAK__',
]
OPCOES_DO_ART = [parte for linha in DO_ART for parte in linha.split()]
# Cabeçalhos de dependências que o build do macOS não usa.
INCLUSOES_A_MAIS = {
    "libart-compiler": ("art/disassembler",),
    "libsigchain": ("system/unwinding/libunwindstack/include",),
    "libunwindstack": ("system/libprocinfo/include", "external/zstd/lib"),
}
DO_ACONFIG = (
    "art-aconfig-flags-lib/com_android_art_flags.cc",
    "art-aconfig-rw-flags-lib/com_android_art_rw_flags.cc",
    "libcore-aconfig-flags-native-lib/com_android_libcore.cc",
)


def ler_projeto() -> blueprint.Projeto:
    projeto = blueprint.Projeto(AOSP)
    lista = (RAIZ / "compilacao/cmake/aosp.cmake").read_text()
    lista = lista.split("set(AOSP_ARQUIVOS_BP", 1)[1].split(")", 1)[0]
    projeto.ler("../../compilacao/blueprint/substitutos.bp")
    for arquivo in (*lista.split(), "external/zstd/Android.bp"):
        projeto.ler(arquivo)
    return projeto


def inclusoes_do_mac() -> dict[str, list[str]]:
    """Diretórios de inclusão de cada módulo no build do macOS, com os fontes sem patch."""
    resultado: dict[str, list[str]] = {}
    for entrada in json.loads((TRABALHO / "compdb.json").read_text()):
        achado = re.search(r"-o CMakeFiles/aosp_([^/]+)\.dir", entrada["command"])
        if achado and achado[1] not in resultado:
            partes = shlex.split(entrada["command"])
            pastas = []
            for i, parte in enumerate(partes):
                if parte == "-I":
                    pastas.append(partes[i + 1])
                elif parte.startswith("-I") and parte != "-I":
                    pastas.append(parte[2:])
            resultado[achado[1]] = [
                p.replace("/saida/art/aosp/", "/fontes/aosp/")
                for p in pastas
                if not re.search(r"substitutos|asm_defines|montagem_macho|/gerado/elf", p)
            ]
    return resultado


class Build:
    def __init__(self, modo: str, pasta: Path, opcoes: set[str]) -> None:
        self.modo, self.pasta = modo, pasta
        self.projeto, self.contexto = ler_projeto(), blueprint.Contexto()
        self.inclusoes = inclusoes_do_mac()
        if modo == "elf":
            self.cc = [str(NDK / "bin/clang"), "--target=x86_64-linux-android35", "-U__ANDROID__"]
            self.cc += [
                "-fPIC",
                "-ffunction-sections",
                "-funwind-tables",
                "-fno-omit-frame-pointer",
            ]
            if "sem-fs" in opcoes:
                self.cc += ["-femulated-tls", "-fno-stack-protector", "-isystem", str(AQUI / "tls")]
            else:
                self.cc += ["-fstack-protector-strong"]
            self.cc += ["-isystem", str(TRABALHO / "bionic")]
        else:
            self.cc = [str(MINGW / "x86_64-w64-mingw32-clang")]
            self.cc += ["-Duint=unsigned"] if "com-uint" in opcoes else []

    def comando(self, modulo: str, fonte: Path, saida: Path, tipo: str = "-c") -> list[str]:
        propriedades = self.projeto.propriedades(modulo, "static", self.contexto)
        base = AOSP / Path(self.projeto.modulo(modulo).arquivo).parent
        alvo = re.sub(r"[-.+]", lambda m: {"-": "_", ".": ".", "+": "x"}[m[0]], modulo)
        pastas = [str(self.pasta / "gerado")]
        for campo in ("local_include_dirs", "export_include_dirs", "export_system_include_dirs"):
            pastas += [str(base / p) for p in propriedades.get(campo, [])]
        pastas += self.inclusoes.get(alvo) or self.inclusoes["libart_runtime"]
        pastas += [str(AOSP / p) for p in INCLUSOES_A_MAIS.get(modulo, ())]
        campos = ["cflags"]
        if fonte.suffix == ".S":
            campos.append("asflags")
        elif fonte.suffix == ".c":
            campos.append("conlyflags")
        else:
            campos.append("cppflags")
        opcoes = [p for c in campos for o in propriedades.get(c, []) for p in shlex.split(o)]
        opcoes = [o for o in opcoes if not o.startswith(("-Werror", "-g"))]
        padrao = {".S": [], ".c": ["-std=gnu23"]}.get(fonte.suffix, ["-std=gnu++20", "-fno-rtti"])
        if modulo not in SEM_RTTI and "-fno-rtti" in padrao:
            padrao.remove("-fno-rtti")
        return [
            *self.cc,
            *padrao,
            *OPCOES_DO_ART,
            *opcoes,
            *(f"-I{p}" for p in dict.fromkeys(pastas)),
            f"-I{base}",
            *("-w", "-ferror-limit=0", tipo, "-o", str(saida), str(fonte)),
        ]

    def gerar(self) -> None:
        """asm_defines.h, o nterp e os operator<<, com as ferramentas do próprio ART."""
        gerado = self.pasta / "gerado"
        gerado.mkdir(parents=True, exist_ok=True)
        ferramenta = AOSP / "art/tools/cpp-define-generator"
        # O layout é o mesmo nos dois formatos, e o asm_defines.cc só compila em ELF.
        elf = self if self.modo == "elf" else Build("elf", self.pasta, set())
        montagem = gerado / "asm_defines.s"
        linha = elf.comando("libart-runtime", ferramenta / "asm_defines.cc", montagem, "-S")
        subprocess.run(linha, check=True)
        with (gerado / "asm_defines.h").open("w") as saida:
            subprocess.run(
                [sys.executable, "-I", str(ferramenta / "make_header.py"), str(montagem)],
                stdout=saida,
                check=True,
            )

    def fontes(self, modulo: str) -> tuple[list[Path], list[str]]:
        if modulo == "libart-compiler":
            blueprint.SECOES_DE_ARQUITETURA = ("x86", "x86_64")
        arquivos, referencias = self.projeto.fontes(modulo, "static", self.contexto)
        propriedades = self.projeto.propriedades(modulo, "static", self.contexto)
        blueprint.SECOES_DE_ARQUITETURA = ("x86_64",)
        referencias += propriedades.get("generated_sources", [])
        caminhos, sem_regra = [AOSP / a for a in arquivos], []
        for referencia in referencias:
            gerador = self.projeto.modulo(referencia)
            base = str(Path(gerador.arquivo).parent)
            if referencia.startswith("libart_mterp."):
                saida = self.pasta / "gerado" / gerador.propriedades["out"][0]
                partes = self.projeto.arquivos(referencia, self.contexto)
                gerar = [str(AOSP / "art/runtime/interpreter/mterp/gen_mterp.py"), str(saida)]
                gerar += [str(AOSP / p) for p in partes]
                subprocess.run([sys.executable, *gerar], check=True)
                caminhos.append(saida)
            elif referencia.endswith("_operator_srcs"):
                for cabecalho in self.projeto.arquivos(referencia, self.contexto):
                    nome = cabecalho.replace("/", "_").removesuffix(".h") + ".operator_out.cc"
                    saida = self.pasta / "gerado" / nome
                    gerar = [str(AOSP / "art/tools/generate_operator_out.py"), base, cabecalho]
                    feito = subprocess.run(
                        [sys.executable, "-I", *gerar], cwd=AOSP, capture_output=True, check=True
                    )
                    saida.write_bytes(feito.stdout)
                    caminhos.append(saida)
            else:
                sem_regra.append(referencia)
        return caminhos, sem_regra


def compilar(modo: str, processos: int, pasta: Path, opcoes: set[str]) -> None:
    build = Build(modo, pasta, opcoes)
    build.gerar()
    trabalhos: list[tuple[str, Path, Path]] = []
    total: collections.Counter[str] = collections.Counter()
    problemas: list[str] = []
    for modulo in (*LIBART, *LIBCORE):
        arquivos, sem_regra = build.fontes(modulo)
        problemas += [f"{modulo}: gerador {r} sem regra" for r in sem_regra]
        total[modulo] += len(sem_regra)
        objetos = pasta / ("libart" if modulo in LIBART else "libcore") / modulo
        objetos.mkdir(parents=True, exist_ok=True)
        nomes: collections.Counter[str] = collections.Counter()
        for fonte in arquivos:
            nomes[fonte.name] += 1
            trabalhos.append((modulo, fonte, objetos / f"{fonte.name}.{nomes[fonte.name]}.o"))
    objetos = pasta / "libart/aconfig"
    objetos.mkdir(exist_ok=True)
    for nome in DO_ACONFIG:
        fonte = GERADO_DO_MAC / "aconfig" / nome
        trabalhos.append(("aconfig", fonte, objetos / f"{fonte.name}.o"))

    def rodar(trabalho: tuple[str, Path, Path]) -> tuple[str, Path, str | None]:
        modulo, fonte, saida = trabalho
        linha = build.comando("libart-runtime" if modulo == "aconfig" else modulo, fonte, saida)
        # O objeto de uma execução anterior com a mesma linha serve.
        anterior = saida.with_suffix(".linha")
        if saida.exists() and anterior.exists() and anterior.read_text() == shlex.join(linha):
            return modulo, fonte, None
        saida.unlink(missing_ok=True)
        feito = subprocess.run(linha, capture_output=True, text=True, check=False)
        if feito.returncode == 0:
            anterior.write_text(shlex.join(linha))
        return modulo, fonte, feito.stderr if feito.returncode else None

    certos: collections.Counter[str] = collections.Counter()
    with ThreadPoolExecutor(processos) as fila:
        for modulo, fonte, erro in fila.map(rodar, trabalhos):
            total[modulo] += 1
            certos[modulo] += erro is None
            if erro is not None:
                linhas = [x for x in erro.splitlines() if "error" in x] or erro.splitlines()[-1:]
                resumo = re.sub(r"^\S*/", "", linhas[0])
                problemas.append(f"{modulo}: {fonte.name}: {len(linhas)} erros; {resumo[:150]}")
    for modulo in total:
        print(f"{modo} {modulo}: {certos[modulo]} de {total[modulo]}")
    for nome, grupo in (("libart", (*LIBART, "aconfig")), ("libcore nativo", LIBCORE)):
        print(f"{modo} {nome}: {sum(certos[m] for m in grupo)} de {sum(total[m] for m in grupo)}")
    print(*problemas, sep="\n")


def ligar(pasta: Path) -> None:
    objetos = sorted(str(o) for o in (pasta / "libart").rglob("*.o"))
    if not objetos:
        raise SystemExit(f"{pasta}: nenhum objeto para ligar")
    saida = pasta / "libart.so"
    linha = [
        str(NDK / "bin/clang++"),
        "--target=x86_64-linux-android35",
        "-shared",
        "-static-libstdc++",
    ]
    linha += ["-Wl,-soname,libart.so", "-Wl,-z,max-page-size=65536", "-Wl,--error-limit=0"]
    linha += ["-o", str(saida), *objetos]
    feito = subprocess.run([*linha, "-Wl,-z,defs"], capture_output=True, text=True, check=False)
    faltam = sorted(set(re.findall(r"undefined (?:\w+ )?symbol: (.*)", feito.stderr)))
    outros = [x for x in feito.stderr.splitlines() if "error:" in x and "undefined" not in x]
    print(f"objetos: {len(objetos)}; ligação completa: {'sim' if feito.returncode == 0 else 'não'}")
    print(f"símbolos que faltam: {len(faltam)}", *(f"  {s}" for s in faltam), sep="\n")
    print(f"outros erros do ligador: {len(outros)}", *outros[:20], sep="\n")
    linha.append("-Wl,--unresolved-symbols=ignore-all")
    feito = subprocess.run(linha, capture_output=True, text=True, check=False)
    print(f"aceitando os que faltam, a biblioteca sai: {'sim' if feito.returncode == 0 else 'não'}")
    if feito.returncode:
        print(feito.stderr[:2000])
        return
    print(f"tamanho sem símbolos de depuração: {saida.stat().st_size / 1e6:.1f} MB")
    ler = [str(NDK / "bin/llvm-readelf"), "-lW", str(saida)]
    cabecalhos = subprocess.run(ler, capture_output=True, text=True, check=True).stdout
    print(*(x.strip() for x in cabecalhos.splitlines() if re.match(r" +(LOAD|TLS)", x)), sep="\n")
    ler = [str(NDK / "bin/llvm-nm"), "-D", "--undefined-only", str(saida)]
    pedidos = subprocess.run(ler, capture_output=True, text=True, check=True).stdout.splitlines()
    fracos = sorted(x.split()[-1] for x in pedidos if x.split()[0] in "wv")
    print(f"pede de fora {len(pedidos)} símbolos, e aceita sem {len(fracos)} deles (fracos):")
    print(*(f"  {x}" for x in fracos), sep="\n")


def pedidos_da_libc(pasta: Path) -> None:
    """O que os objetos pedem da libc, da libm e da libdl do NDK, e o que os shims ainda não têm."""

    def nomes(*argumentos: str) -> set[str]:
        linha = [str(NDK / "bin/llvm-nm"), "--quiet", "--just-symbol-name", *argumentos]
        texto = subprocess.run(linha, capture_output=True, text=True, check=True).stdout
        return {x.split("@")[0] for x in texto.split() if not x.endswith(":")}

    objetos = [str(o) for o in pasta.rglob("*.o")]
    pedidos = nomes("--undefined-only", *objetos) - nomes("--defined-only", *objetos)
    ndk = NDK / "sysroot/usr/lib/x86_64-linux-android/35"
    do_sistema = nomes("-D", "--defined-only", *(str(ndk / f"lib{n}.so") for n in ("c", "m", "dl")))
    lista = (RAIZ / "tests/degrau-2-biblioteca-nativa/simbolos-do-orca-mobile.txt").read_text()
    dos_shims = set(re.findall(r"^\w[^\t#]*\t(\w+)", lista, re.M))
    usados = pedidos & do_sistema
    faltam = sorted(usados - dos_shims)
    print(f"da libc, libm e libdl: {len(usados)}; os shims têm {len(usados - set(faltam))}")
    print(f"faltam {len(faltam)}:", " ".join(faltam))


def segmentos(pasta: Path) -> None:
    def contar(objeto: Path) -> tuple[collections.Counter[str], collections.Counter[str]]:
        desmontar = [str(NDK / "bin/llvm-objdump"), "-dr", "--no-show-raw-insn", str(objeto)]
        texto = subprocess.run(desmontar, capture_output=True, text=True, check=True).stdout
        contas: collections.Counter[str] = collections.Counter()
        for acesso in re.findall(r"%fs:(\S*)", texto):
            tipo = {"0x28,": "canário", "0x0,": "espaços da thread"}.get(acesso, f"outro {acesso}")
            contas[f"%fs {tipo}"] += 1
        contas["%gs"] += len(re.findall(r"%gs:", texto))
        for relocacao in re.findall(r"R_X86_64_(TLS\w+|GOTTPOFF|TPOFF\w+|DTPOFF\w+)", texto):
            contas[f"relocação {relocacao}"] += 1
        contas["__emutls_get_address"] += texto.count("__emutls_get_address")
        onde = {f"{objeto.parent.name}/{objeto.name}": contas["%gs"]}
        return contas, collections.Counter(onde)

    objetos = sorted(pasta.rglob("*.o"))
    if not objetos:
        raise SystemExit(f"{pasta}: nenhum objeto")
    soma: collections.Counter[str] = collections.Counter()
    onde: collections.Counter[str] = collections.Counter()
    with ThreadPoolExecutor(5) as fila:
        for contas, arquivo in fila.map(contar, objetos):
            soma += contas
            onde += arquivo
    print(f"objetos: {len(objetos)}", *(f"{v:7} {k}" for k, v in soma.most_common()), sep="\n")
    print("%gs por arquivo:", *(f"{v:7} {k}" for k, v in onde.most_common(8)), sep="\n")


def main() -> None:
    acao, *resto = sys.argv[1:]
    if acao == "compilar":
        modo, processos, pasta, *opcoes = resto
        compilar(modo, int(processos), Path(pasta).resolve(), set(opcoes))
    elif acao == "ligar":
        ligar(Path(resto[0]).resolve())
    elif acao == "libc":
        pedidos_da_libc(Path(resto[0]).resolve())
    elif acao == "segmentos":
        segmentos(Path(resto[0]).resolve())
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
