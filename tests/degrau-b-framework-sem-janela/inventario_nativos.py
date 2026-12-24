# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Inventário dos métodos nativos do framework para a meta B.2 do Degrau B.

Lê o framework convertido na B.1 (as classes do android-all que vão para o framework.jar) e o boot
classpath compilado, e cruza três coisas:

- os métodos nativos que o framework declara, por classe;
- as classes que a biblioteca de runtime de hospedeiro do AOSP atende no macOS: os fontes do
  `libandroid_runtime` e do `libhwui` para o hospedeiro darwin, lidos dos `Android.bp` pelo
  `blueprint.py` do projeto, e toda classe do framework com método nativo cujo nome aparece como
  texto num deles (o nome que a função de registro passa ao JNI); os mapas de
  `core/jni/platform/host/HostRuntime.cpp` e `libs/hwui/apex/LayoutlibLoader.cpp` dão as classes
  que o registro pede pelo nome, com o bloco `#ifdef __linux__` separado;
- os métodos nativos alcançados, por chamada direta, a partir dos métodos do caminho até uma
  Activity em `onResume` (ENTRADAS). Cada chamada segue para o método que a resolução da JVM acha
  pelo tipo declarado, sem expandir para as sobrescritas; o inicializador estático entra quando a
  classe é instanciada, ou tem campo ou método estático usado. É leitura estática aproximada: sobra
  o que fica em ramo que não roda, e falta o que só se alcança por sobrescrita, reflexão ou retorno
  de chamada.

Uso: inventario_nativos.py FRAMEWORK_JAR BOOT_CLASSPATH_DIR FRAMEWORKS_BASE
"""

from __future__ import annotations

import re
import struct
import sys
import zipfile
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "compilacao" / "ferramentas"))

import arquivo_de_classe as ac
import blueprint

JARS_DO_BOOT_CLASSPATH = (
    "core-oj",
    "core-libart",
    "okhttp",
    "bouncycastle",
    "apache-xml",
    "core-icu4j",
    "conscrypt",
)
ACC_NATIVE = 0x0100

# Métodos de entrada: o caminho de ActivityThread.main até onResume de uma Activity com layout de
# texto, botão e campo de texto, e o que o app do Degrau usa (recurso de string, SharedPreferences).
ENTRADAS = {
    "android/app/ActivityThread": (
        "main",
        "attach",
        "handleBindApplication",
        "performLaunchActivity",
        "handleLaunchActivity",
        "handleStartActivity",
        "handleResumeActivity",
        "performResumeActivity",
        "getPackageInfoNoCheck",
    ),
    "android/app/ActivityThread$ApplicationThread": ("bindApplication", "scheduleTransaction"),
    "android/app/ActivityThread$H": ("handleMessage",),
    "android/app/LoadedApk": ("makeApplication", "makeApplicationInner", "getClassLoader"),
    "android/app/ContextImpl": (
        "createAppContext",
        "createActivityContext",
        "getSharedPreferences",
        "getSystemService",
    ),
    "android/app/Instrumentation": (
        "newApplication",
        "callApplicationOnCreate",
        "newActivity",
        "callActivityOnCreate",
        "callActivityOnStart",
        "callActivityOnResume",
        "callActivityOnPostCreate",
    ),
    "android/app/Activity": (
        "attach",
        "performCreate",
        "performStart",
        "performResume",
        "setContentView",
        "findViewById",
        "getSharedPreferences",
    ),
    "com/android/internal/policy/PhoneWindow": (
        "<init>",
        "setContentView",
        "installDecor",
        "generateDecor",
        "generateLayout",
    ),
    "com/android/internal/policy/DecorView": ("<init>", "onResourcesLoaded"),
    "android/view/LayoutInflater": ("inflate", "createView", "createViewFromTag", "rInflate"),
    "android/view/View": ("<init>", "measure", "layout"),
    "android/view/ViewGroup": ("<init>", "addView"),
    "android/widget/FrameLayout": ("<init>",),
    "android/widget/LinearLayout": ("<init>",),
    "android/widget/TextView": ("<init>", "setText"),
    "android/widget/Button": ("<init>",),
    "android/widget/EditText": ("<init>",),
    "android/app/SharedPreferencesImpl": ("<init>", "edit", "getString", "getInt"),
    "android/app/SharedPreferencesImpl$EditorImpl": ("commit", "apply", "putString", "putInt"),
    "android/content/res/Resources": ("getString", "getText", "getLayout"),
    "android/app/ResourcesManager": ("getInstance", "getResources", "createBaseTokenResources"),
    "android/view/WindowManagerGlobal": ("getInstance", "addView"),
    "android/view/ViewRootImpl": ("<init>", "setView"),
    "android/os/Looper": ("prepareMainLooper", "loop"),
    "android/os/Handler": ("<init>", "sendMessage", "post", "dispatchMessage"),
}

# Tamanho de cada instrução da JVM sem os operandos variáveis (tableswitch, lookupswitch, wide).
_TAMANHO = [1] * 256
for _op in (0x10, 0x12, *range(0x15, 0x1A), *range(0x36, 0x3B), 0xA9, 0xBC):
    _TAMANHO[_op] = 2
for _op in (0x11, 0x13, 0x14, 0x84, *range(0x99, 0xA9), *range(0xB2, 0xB9), 0xBB, 0xBD):
    _TAMANHO[_op] = 3
for _op in (0xC0, 0xC1, 0xC6, 0xC7):
    _TAMANHO[_op] = 3
_TAMANHO[0xC5] = 4
for _op in (0xB9, 0xBA, 0xC8, 0xC9):
    _TAMANHO[_op] = 5
INVOCACOES = (0xB6, 0xB7, 0xB8, 0xB9)
INVOKESTATIC = 0xB8
INICIALIZAM = (0xB2, 0xB3, 0xBB)  # getstatic, putstatic, new


def instrucoes(codigo: bytes):
    """(código da operação, posição) de cada instrução do bytecode."""
    posicao = 0
    while posicao < len(codigo):
        operacao = codigo[posicao]
        yield operacao, posicao
        if operacao in (0xAA, 0xAB):
            alinhado = (posicao + 4) & ~3
            if operacao == 0xAA:
                baixo, alto = struct.unpack_from(">ii", codigo, alinhado + 4)
                posicao = alinhado + 12 + 4 * (alto - baixo + 1)
            else:
                (pares,) = struct.unpack_from(">i", codigo, alinhado + 4)
                posicao = alinhado + 8 + 8 * pares
        elif operacao == 0xC4:
            posicao += 6 if codigo[posicao + 1] == 0x84 else 4
        else:
            posicao += _TAMANHO[operacao]


def registros_do_hospedeiro(arquivo: Path) -> tuple[set[str], set[str]]:
    """Classes do mapa gRegJNIMap de um arquivo do registro de hospedeiro: (todas, só Linux)."""
    texto = arquivo.read_text()
    mapa = texto[texto.index("gRegJNIMap") :]
    mapa = mapa[: mapa.index("};")]
    todas, so_linux = set(), set()
    dentro_do_linux = False
    for linha in mapa.splitlines():
        if linha.strip().startswith("#ifdef __linux__"):
            dentro_do_linux = True
        elif linha.strip().startswith("#endif"):
            dentro_do_linux = False
        for nome in re.findall(r'\{"([\w.$]+)"', linha):
            classe = nome.replace(".", "/")
            todas.add(classe)
            if dentro_do_linux:
                so_linux.add(classe)
    return todas, so_linux


def fontes_de_hospedeiro(raiz_aosp: Path) -> dict[str, list[str]]:
    """Fontes do libandroid_runtime e do libhwui para o hospedeiro darwin. Módulo de `defaults`
    de projeto não baixado entra vazio: só as listas de fontes interessam aqui."""
    projeto = blueprint.Projeto(raiz_aosp)
    projeto.ler("frameworks/base/core/jni/Android.bp")
    projeto.ler("frameworks/base/libs/hwui/Android.bp")
    fontes = {}
    for modulo, variante in (("libandroid_runtime", "shared"), ("libhwui", "static")):
        while True:
            try:
                arquivos, _ = projeto.fontes(modulo, variante, blueprint.Contexto())
                break
            except blueprint.ErroDeBlueprint as erro:
                ausente = re.search(r"módulo (\S+) não está", str(erro))
                if ausente is None:
                    raise
                projeto.modulos[ausente.group(1)] = blueprint.Modulo(
                    "cc_defaults", {"name": ausente.group(1)}, "substituto/Android.bp"
                )
        fontes[modulo] = arquivos
    return fontes


def classes_citadas(raiz_aosp: Path, arquivos: list[str]) -> set[str]:
    citadas = set()
    for arquivo in arquivos:
        if arquivo.endswith((".cpp", ".c", ".h")):
            texto = (raiz_aosp / arquivo).read_text(errors="replace")
            citadas.update(re.findall(r'"((?:android|com/android)/[\w/$]+)"', texto))
    return citadas


class Alcance:
    def __init__(self, classes: dict[str, ac.Classe]) -> None:
        self.classes = classes
        self.metodos = {
            nome: {(m.nome, m.descritor): m for m in classe.membros if not m.campo}
            for nome, classe in classes.items()
        }

    def resolver(self, dono: str, nome: str, descritor: str) -> str | None:
        pendentes, vistos = [dono], set()
        while pendentes:
            atual = pendentes.pop(0)
            if atual in vistos or atual not in self.classes:
                continue
            vistos.add(atual)
            if (nome, descritor) in self.metodos[atual]:
                return atual
            classe = self.classes[atual]
            pendentes += [classe.superclasse] if classe.superclasse else []
            pendentes += list(classe.interfaces)
        return None

    def nativos(self, entradas: list[tuple[str, str, str]]) -> dict[str, set[str]]:
        vistos: set[tuple[str, str, str]] = set()
        inicializadas: set[str] = set()
        pendentes = list(entradas)
        nativos: dict[str, set[str]] = defaultdict(set)

        def inicializar(classe: str | None) -> None:
            while classe in self.classes and classe not in inicializadas:
                inicializadas.add(classe)
                if ("<clinit>", "()V") in self.metodos[classe]:
                    pendentes.append((classe, "<clinit>", "()V"))
                classe = self.classes[classe].superclasse

        while pendentes:
            metodo = pendentes.pop()
            if metodo in vistos:
                continue
            vistos.add(metodo)
            dono, nome, descritor = metodo
            membro = self.metodos.get(dono, {}).get((nome, descritor))
            if membro is None:
                continue
            if membro.acesso & ACC_NATIVE:
                nativos[dono].add(nome + descritor)
                continue
            if membro.codigo is None:
                continue
            constantes = self.classes[dono].constantes
            for operacao, posicao in instrucoes(membro.codigo):
                if operacao not in INVOCACOES and operacao not in INICIALIZAM:
                    continue
                (indice,) = struct.unpack_from(">H", membro.codigo, posicao + 1)
                alvo = constantes[indice]
                if operacao in INICIALIZAM:
                    inicializar(alvo if isinstance(alvo, str) else alvo.dono)
                    continue
                assert isinstance(alvo, ac.ReferenciaAMembro)
                if alvo.dono.startswith("["):
                    continue
                resolvido = self.resolver(alvo.dono, alvo.nome, alvo.descritor)
                if resolvido is not None:
                    pendentes.append((resolvido, alvo.nome, alvo.descritor))
                    if operacao == INVOKESTATIC:
                        inicializar(resolvido)
        return nativos


def ler_jar(caminho: Path) -> dict[str, ac.Classe]:
    classes = {}
    with zipfile.ZipFile(caminho) as jar:
        for entrada in jar.namelist():
            if entrada.endswith(".class"):
                classe = ac.ler(jar.read(entrada))
                classes[classe.nome] = classe
    return classes


def situacao(classe: str, macos: set[str], so_linux: set[str]) -> str:
    if classe in so_linux:
        return "só Linux"
    if classe in macos:
        return "atendida no macOS"
    return "fora da biblioteca de hospedeiro"


def main(argumentos: list[str]) -> int:
    framework_jar, pasta_do_boot, frameworks_base = (Path(a) for a in argumentos)
    framework = ler_jar(framework_jar)
    boot: dict[str, ac.Classe] = {}
    for jar in JARS_DO_BOOT_CLASSPATH:
        boot.update(ler_jar(pasta_do_boot / f"{jar}.jar"))

    nucleo, nucleo_linux = registros_do_hospedeiro(
        frameworks_base / "core/jni/platform/host/HostRuntime.cpp"
    )
    graficos, graficos_linux = registros_do_hospedeiro(
        frameworks_base / "libs/hwui/apex/LayoutlibLoader.cpp"
    )
    so_linux = nucleo_linux | graficos_linux

    declarados = {
        nome: {m.nome + m.descritor for m in classe.membros if m.acesso & ACC_NATIVE}
        for nome, classe in framework.items()
    }
    declarados = {nome: metodos for nome, metodos in declarados.items() if metodos}
    raiz_aosp = frameworks_base.parent.parent
    fontes = fontes_de_hospedeiro(raiz_aosp)
    macos = {
        c
        for c in classes_citadas(raiz_aosp, [a for lista in fontes.values() for a in lista])
        if c in declarados
    } - so_linux
    total = sum(len(m) for m in declarados.values())
    cobertos = sum(len(m) for nome, m in declarados.items() if nome in macos)
    print("Métodos nativos do framework (B.2)")
    print(f"Framework: {len(declarados)} classes com métodos nativos, {total} métodos")
    print(
        f"Fontes do hospedeiro darwin: libandroid_runtime {len(fontes['libandroid_runtime'])}, "
        f"libhwui {len(fontes['libhwui'])}; classes do framework com nativos citadas neles: "
        f"{len(macos)}"
    )
    print(
        f"Registro pelo nome: {len(nucleo)} classes no núcleo (HostRuntime.cpp), "
        f"{len(graficos)} nos gráficos (LayoutlibLoader.cpp); só no Linux: "
        + ", ".join(sorted(c.replace("/", ".") for c in so_linux))
    )
    registradas_fora = sorted((nucleo | graficos) - set(framework))
    print(
        "  registradas que não são classes do framework: "
        + (", ".join(c.replace("/", ".") for c in registradas_fora) or "nenhuma")
    )
    print(f"Métodos nativos do framework em classes atendidas no macOS: {cobertos} de {total}")

    alcance = Alcance({**boot, **framework})
    entradas = [
        (classe, membro.nome, membro.descritor)
        for classe, nomes in ENTRADAS.items()
        for membro in framework[classe].membros
        if not membro.campo and membro.nome in nomes
    ]
    nativos = alcance.nativos(entradas)
    do_framework = {c: m for c, m in nativos.items() if c in framework}
    do_boot = {c: m for c, m in nativos.items() if c in boot}
    print(
        f"Alcance por chamada direta a partir de {len(entradas)} métodos de "
        f"{len(ENTRADAS)} classes de entrada:"
    )
    por_situacao: dict[str, list[str]] = defaultdict(list)
    for classe in do_framework:
        por_situacao[situacao(classe, macos, so_linux)].append(classe)
    for chave in ("atendida no macOS", "só Linux", "fora da biblioteca de hospedeiro"):
        classes = por_situacao[chave]
        metodos = sum(len(do_framework[c]) for c in classes)
        print(f"  {chave}: {len(classes)} classes, {metodos} métodos nativos alcançados")
    print(
        f"  do boot classpath (nativas do libcore e do ART): {len(do_boot)} classes, "
        f"{sum(len(m) for m in do_boot.values())} métodos"
    )
    print("Classes do framework com nativos alcançados (alcançados/declarados, situação):")
    for classe in sorted(do_framework):
        print(
            f"  {classe.replace('/', '.')} {len(do_framework[classe])}/{len(declarados[classe])} "
            f"{situacao(classe, macos, so_linux)}"
        )
    print("Entradas:")
    for classe, nomes in ENTRADAS.items():
        print(f"  {classe.replace('/', '.')}: {', '.join(nomes)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
