# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes da meta B.2 do Degrau B: os nativos do framework no libandroid_runtime do Runtime.

- O par Java/JNI: cada método nativo que as fontes de JNI do libandroid_runtime registram (as de
  frameworks/base/core/jni da lista compilacao/fontes-do-core-jni.txt, as de jni/ e apex/ do libhwui
  que o build compila e as da cola glue/jni) e cada
  campo e método Java que elas procuram (Get*MethodID, Get*FieldID) existem nas classes do framework
  convertido e do boot classpath, com a mesma assinatura. As diferenças toleradas são as de
  tests/degrau-b-framework-sem-janela/jni-sem-par.txt, cada uma com o motivo. É o teste que segura o
  par quando a origem do framework ou a tag do frameworks/base mudar.
- O programa tests/degrau-b-framework-sem-janela/b2/NativosDoFramework.java, que carrega o
  libandroid_runtime pelo System.loadLibrary e chama nativos de android.os, android.util,
  android.content.res e android.graphics (com os de YuvImage, fora do Runtime, falhando pelo
  nome), por scripts/executar-art --framework.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import arquivo_de_classe as ac
import blueprint as bp
import framework as fw
from teste_vm_art import TESTE, compilar_contra_o_framework, executar_art, raiz_de_teste

RAIZ = Path(__file__).resolve().parent.parent
FRAMEWORK = RAIZ / "saida" / "art" / "framework" / "classes.jar"
BOOT_CLASSPATH = RAIZ / "saida" / "art" / "boot-classpath" / "jar"
AOSP = RAIZ / "saida" / "art" / "aosp"
CORE_JNI = AOSP / "frameworks" / "base" / "core" / "jni"
SUBSTITUTOS_BP = RAIZ / "compilacao" / "blueprint" / "substitutos.bp"
# Fontes do libhwui que o build deixa de fora (compilacao/CMakeLists.txt, com o motivo).
FORA_DO_LIBHWUI = {"frameworks/base/libs/hwui/jni/YuvToJpegEncoder.cpp"}
COLA = RAIZ / "glue" / "jni"
CONSTRUCAO = RAIZ / "saida" / "art" / "build"
CABECALHOS_DO_LIBUTILS = (
    "system/core/libutils",
    "system/core/libcutils",
    "system/logging/liblog",
    "system/libbase",
)
TESTES = RAIZ / "tests" / "degrau-b-framework-sem-janela"
PRAZO_S = 120
SAIDA_ESPERADA = """\
android.os Build: SDK_INT=36 RELEASE=16 MODEL=APK Runtime ID=BLR2.250402.052
android.os SystemClock: monotônico
android.os Parcel: 56 bytes ida e volta
android.os Parcel: binder, descritor e token de interface
android.os Binder: identidade de chamada do processo
android.os MessageQueue: imediata,de outra thread,atrasada
android.util Log, EventLog e Trace; android.text AndroidCharacter (ICU)
android.content.res ApkAssets e AssetManager: assets/ola.txt = ola dos assets
android.graphics Bitmap e Canvas: cor desenhada lida de volta
android.graphics YuvImage: UnsatisfiedLinkError em android.graphics.YuvImage.nativeCompressToJpeg
"""

_COMENTARIO = re.compile(r"//[^\n]*|/\*.*?\*/", re.S)
_LITERAIS_ADJACENTES = re.compile(r'"\s+"')
_CLASSE = re.compile(r'"((?:android|com/android|java|javax|dalvik|libcore)/[\w/$]+)"')
_REGISTRO = re.compile(r'(?:\{|METODO\()\s*"(\w+)"\s*,\s*"([^"]+)"')
_PROCURA = re.compile(
    r'Get(?:Static)?(Method|Field)ID(?:OrDie)?\(\s*(?:env\s*,\s*)?[^,()]+,\s*"([\w<>$]+)"\s*,'
    r'\s*"([^"]+)"'
)


def referencias_de_jni(texto: str) -> tuple[set[str], set[tuple[str, str, str]]]:
    """Classes citadas e o que uma fonte de JNI pede ao Java: ("nativo", nome, assinatura) para cada
    entrada de JNINativeMethod, ("método" ou "campo", nome, assinatura) para cada procura."""
    texto = _LITERAIS_ADJACENTES.sub("", _COMENTARIO.sub("", texto))
    classes = set(_CLASSE.findall(texto))
    pedidos = {("nativo", nome, assinatura) for nome, assinatura in _REGISTRO.findall(texto)}
    for tipo, nome, assinatura in _PROCURA.findall(texto):
        pedidos.add(("método" if tipo == "Method" else "campo", nome, assinatura))
    return classes, pedidos


def sem_par(
    classes_citadas: set[str], pedidos: set[tuple[str, str, str]], classes: dict[str, ac.Classe]
) -> set[tuple[str, str, str]]:
    """Pedidos que nenhuma classe citada (ou ancestral dela) tem com o nome e a assinatura."""
    resolvedor = fw.Resolvedor(classes)
    membros = set()
    for citada in classes_citadas:
        for ancestral in resolvedor.ancestrais(citada):
            for membro in classes[ancestral].membros:
                nativo = bool(membro.acesso & fw.ACC_NATIVE)
                membros.add((membro.campo, nativo, membro.nome, membro.descritor))
    faltam = set()
    for tipo, nome, assinatura in pedidos:
        if tipo == "nativo":
            encontrado = (False, True, nome, assinatura) in membros
        else:
            campo = tipo == "campo"
            encontrado = (campo, False, nome, assinatura) in membros or (
                campo,
                True,
                nome,
                assinatura,
            ) in membros
        if not encontrado:
            faltam.add((tipo, nome, assinatura))
    return faltam


def fontes_de_jni_do_libhwui() -> list[Path]:
    """As fontes de jni/ e apex/ do libhwui para o alvo darwin, lidas do Android.bp da árvore
    preparada como o build lê, menos as que o build deixa de fora. Módulo de `defaults` de projeto
    não baixado entra vazio: só a lista de fontes interessa aqui."""
    projeto = bp.Projeto(AOSP)
    projeto.ler(os.path.relpath(SUBSTITUTOS_BP, AOSP))
    projeto.ler("frameworks/base/libs/hwui/Android.bp")
    projeto.ler("external/skia/Android.bp")
    while True:
        try:
            arquivos, _ = projeto.fontes("libhwui", "static", bp.Contexto())
            break
        except bp.ErroDeBlueprint as erro:
            ausente = re.search(r"módulo (\S+) não está", str(erro))
            if ausente is None:
                raise
            projeto.modulos[ausente.group(1)] = bp.Modulo(
                "cc_defaults", {"name": ausente.group(1)}, "substituto/Android.bp"
            )
    pastas = ("frameworks/base/libs/hwui/jni/", "frameworks/base/libs/hwui/apex/")
    return [
        AOSP / a
        for a in arquivos
        if a.startswith(pastas) and a.endswith(".cpp") and a not in FORA_DO_LIBHWUI
    ]


def fontes_de_jni() -> list[Path]:
    linhas = (RAIZ / "compilacao" / "fontes-do-core-jni.txt").read_text().splitlines()
    fontes = [CORE_JNI / linha for linha in linhas if linha and not linha.startswith("#")]
    return fontes + fontes_de_jni_do_libhwui() + sorted(COLA.glob("*.cpp"))


class ReferenciasDeJni(unittest.TestCase):
    def test_registros_e_procuras(self) -> None:
        texto = """
            static const char* const kClasse = "android/os/Exemplo";
            static const JNINativeMethod gMetodos[] = {
                // {"comentado", "()V", nullptr},
                {"nativeA", "(J)"
                            "V", (void*)a},
                METODO("nativeB", "()I", b),
            };
            void f(JNIEnv* env, jclass c) {
                GetStaticMethodIDOrDie(env, c, "callback", "(I)V");
                env->GetFieldID(c, "mPtr", "J");
                jniThrowException(env, "java/lang/RuntimeException", "x");
            }
        """
        classes, pedidos = referencias_de_jni(texto)
        self.assertEqual(classes, {"android/os/Exemplo", "java/lang/RuntimeException"})
        self.assertEqual(
            pedidos,
            {
                ("nativo", "nativeA", "(J)V"),
                ("nativo", "nativeB", "()I"),
                ("método", "callback", "(I)V"),
                ("campo", "mPtr", "J"),
            },
        )

    def test_sem_par_procura_na_classe_e_nos_ancestrais(self) -> None:
        def classe(nome, superclasse, membros):
            return ac.Classe(
                nome, superclasse, (), 0x21, None, membros, frozenset(), (), frozenset()
            )

        classes = {
            "java/lang/Object": classe("java/lang/Object", None, ()),
            "android/os/Base": classe(
                "android/os/Base", "java/lang/Object", (ac.Membro(True, "mPtr", "J", 2),)
            ),
            "android/os/Exemplo": classe(
                "android/os/Exemplo",
                "android/os/Base",
                (
                    ac.Membro(False, "nativeA", "(J)V", 0x108),
                    ac.Membro(False, "comum", "()V", 1),
                ),
            ),
        }
        pedidos = {
            ("nativo", "nativeA", "(J)V"),
            ("campo", "mPtr", "J"),
            ("nativo", "comum", "()V"),
            ("método", "nativeA", "(I)V"),
        }
        self.assertEqual(
            sem_par({"android/os/Exemplo"}, pedidos, classes),
            {("nativo", "comum", "()V"), ("método", "nativeA", "(I)V")},
        )


class ParJavaJni(unittest.TestCase):
    def test_so_as_diferencas_conhecidas(self) -> None:
        if not FRAMEWORK.is_file():
            self.fail(f"{FRAMEWORK} ausente: rode scripts/compilar-framework")
        classes: dict[str, ac.Classe] = {}
        for jar in [*sorted(BOOT_CLASSPATH.glob("*.jar")), FRAMEWORK]:
            classes.update(fw.ler_classes_do_jar(jar))
        encontradas = set()
        for fonte in fontes_de_jni():
            citadas, pedidos = referencias_de_jni(fonte.read_text(errors="replace"))
            citadas &= set(classes)
            for tipo, nome, assinatura in sem_par(citadas, pedidos, classes):
                encontradas.add(f"{fonte.name}\t{tipo}\t{nome}\t{assinatura}")
        linhas = (TESTES / "jni-sem-par.txt").read_text().splitlines()
        esperadas = {x for x in linhas if x and not x.startswith("#")}
        self.assertEqual(sorted(encontradas), sorted(esperadas))


class NativosDoFramework(unittest.TestCase):
    def setUp(self) -> None:
        self.pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.pasta)

    def test_nativos_de_os_util_e_content_res(self) -> None:
        dex = compilar_contra_o_framework(TESTES / "b2" / "NativosDoFramework.java", self.pasta)
        assets = self.pasta / "assets.zip"
        with zipfile.ZipFile(assets, "w") as zip_:
            zip_.writestr("assets/ola.txt", "ola dos assets\n")
        resultado = executar_art(
            [
                *raiz_de_teste(self.pasta),
                "--framework",
                "-Xmx64m",
                "-cp",
                f"{TESTE}/{dex.name}",
                "b2.NativosDoFramework",
                f"{TESTE}/{assets.name}",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        self.assertEqual(resultado.stdout, SAIDA_ESPERADA, resultado.stderr[-3000:])


class PropriedadesDoSistema(unittest.TestCase):
    def test_regras_do_init(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        dex = compilar_contra_o_framework(TESTES / "b2" / "PropriedadesDoSistema.java", pasta)
        (pasta / "build.prop").write_text(
            "# comentário\n"
            "ro.teste.fixa=primeiro\n"
            "linha sem igual\n"
            "teste.mutavel=primeiro\n"
            "ro.teste.fixa=segundo\n"
            "  teste.mutavel = último  \n"
        )
        resultado = executar_art(
            [
                *raiz_de_teste(pasta),
                "--raiz-leitura",
                f"/system/build.prop={pasta / 'build.prop'}",
                "--framework",
                "-Xmx64m",
                "-cp",
                f"{TESTE}/{dex.name}",
                "b2.PropriedadesDoSistema",
                "ro.teste.fixa",
                "teste.mutavel",
                "linha sem igual",
                "ro.build.version.sdk",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        self.assertEqual(
            resultado.stdout,
            "ro.teste.fixa=primeiro\n"
            "teste.mutavel=último\n"
            "linha sem igual=(ausente)\n"
            "ro.build.version.sdk=(ausente)\n",
        )


class Composicao(unittest.TestCase):
    def test_transacoes_e_falhas_pelo_nome(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        dex = compilar_contra_o_framework(TESTES / "b6" / "Composicao.java", pasta)
        resultado = executar_art(
            [
                *raiz_de_teste(pasta),
                "--framework",
                "-Xmx64m",
                "-cp",
                f"{TESTE}/{dex.name}",
                "b6.Composicao",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        self.assertEqual(
            resultado.stdout,
            "ok transações vazias criadas, juntadas e aplicadas\n"
            "ok transações liberadas\n"
            "ok setter sobre SurfaceControl inválido: java.lang.NullPointerException\n"
            "ok nativo não atendido falha pelo nome: nativeGetGPUContextPriority\n",
        )


class Relogios(unittest.TestCase):
    def test_o_tempo_desde_que_ligou_nao_vem_da_hora_do_mac(self) -> None:
        """Os relógios do libutils com os do macOS injetados: não depende de a hora deste Mac ter
        sido acertada."""
        libutils = AOSP / "system/core/libutils"
        cabecalhos = [AOSP / p / "include" for p in CABECALHOS_DO_LIBUTILS]
        with tempfile.TemporaryDirectory() as pasta:
            programa = Path(pasta) / "relogio_injetado"
            subprocess.run(
                [
                    *("clang++", "-std=c++20", "-Wall", "-Werror"),
                    "-Dclock_gettime=relogio_injetado",
                    *(f"-I{c}" for c in cabecalhos),
                    *("-o", str(programa), str(TESTES / "b2" / "relogio_injetado.cpp")),
                    *(str(libutils / f) for f in ("SystemClock.cpp", "Timers.cpp")),
                    *("-L", str(CONSTRUCAO), "-llog", "-lbase", "-Wl,-rpath," + str(CONSTRUCAO)),
                ],
                check=True,
            )
            saida = subprocess.check_output([str(programa)], text=True)
        self.assertEqual(
            saida.splitlines(),
            ["acordado 100000 ms", "desde que ligou 107000 ms", "desde que ligou 107000000000 ns"],
        )

    def test_relogios_do_framework_e_do_art(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        dex = compilar_contra_o_framework(TESTES / "b2" / "Relogios.java", pasta)
        # O que o Mac dormiu desde que ligou é a diferença entre os dois.
        do_macos = [time.CLOCK_UPTIME_RAW, time.CLOCK_MONOTONIC_RAW]
        antes = [time.clock_gettime_ns(relogio) for relogio in do_macos]
        resultado = executar_art(
            [
                *raiz_de_teste(pasta),
                "--framework",
                "-Xmx64m",
                "-cp",
                f"{TESTE}/{dex.name}",
                "b2.Relogios",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-3000:])
        depois = [time.clock_gettime_ns(relogio) for relogio in do_macos]
        *conferencias, leituras = resultado.stdout.splitlines()
        self.assertEqual(
            conferencias,
            [
                "ok nenhum dos três recua em 2000 leituras",
                "ok uptimeMillis é o System.nanoTime em milissegundos",
                "ok elapsedRealtimeNanos soma o tempo dormido ao System.nanoTime",
                "ok 200 ms de espera contam igual nos dois relógios",
            ],
        )
        for lido, de, ate in zip(leituras.split(), antes, depois):
            self.assertTrue(de <= int(lido) <= ate, f"{leituras}: {lido} fora de {de} a {ate}")
        # Os relógios do próprio ART (patches/art/0032): sem o tempo de CPU da thread, o ART
        # avisava em toda execução.
        self.assertNotIn("ThreadCpuNanoTime() unimplemented", resultado.stderr)


if __name__ == "__main__":
    unittest.main()
