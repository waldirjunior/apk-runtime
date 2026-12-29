# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes da meta B.1 do Degrau B: o ART do macOS carrega o boot classpath completo do Android 16,
com o framework do `android-all` convertido para DEX.

Unitários de compilacao/ferramentas/framework.py, de compilacao/ferramentas/rastreamento.py, com as
classes do `android-all`, e da leitura de membros e referências de
compilacao/ferramentas/arquivo_de_classe.py; conferência da saída de scripts/compilar-framework
(DEX sem compressão e alinhado, nenhuma classe do boot classpath repetida no framework, a lista
exata de referências sem definição); e dois programas em tests/degrau-b-framework-sem-janela/b1/,
que rodam por scripts/executar-art --framework: ResolverActivityThread, que resolve
`android.app.ActivityThread`, e CarregarClasses, que carrega cada classe do framework e confere que
só as da lista conhecida falham.
"""

from __future__ import annotations

import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import arquivo_de_classe as ac
import framework as fw
import rastreamento
from teste_dex_testes import classes_definidas_no_dex
from teste_vm_art import TESTE, executar_art, raiz_de_teste

RAIZ = Path(__file__).resolve().parent.parent
SAIDA = RAIZ / "saida" / "art" / "framework"
DEX_DO_BOOT_CLASSPATH = RAIZ / "saida" / "art" / "boot-classpath" / "dex"
TESTES = RAIZ / "tests" / "degrau-b-framework-sem-janela"
PROGRAMA = TESTES / "b1" / "ResolverActivityThread.java"
ANDROID_ALL = next((RAIZ / "fontes/maven/org.robolectric").glob("android-all-16-*.jar"))
SAIDA_ESPERADA = "android.app.ActivityThread resolvida no boot classpath\n"
PRAZO_S = 120


def arquivo_de_classe(
    nome: str,
    *,
    superclasse: str = "java/lang/Object",
    interfaces: tuple[str, ...] = (),
    acesso: int = 0x21,
    membros: tuple[tuple[bool, str, str, int], ...] = (),
    referencias: tuple[tuple[int, str, str, str], ...] = (),
    codigo: dict[str, bytes] | None = None,
) -> bytes:
    """Arquivo de classe com membros declarados (campo?, nome, descritor, acesso), referências
    (etiqueta 9, 10 ou 11, dono, nome, descritor) no pool de constantes e o bytecode dos métodos
    citados em `codigo`, pelo nome."""
    constantes: list[bytes] = []

    def entrada(dados: bytes) -> int:
        constantes.append(dados)
        return len(constantes)

    def utf8(texto: str) -> int:
        dados = texto.encode()
        return entrada(b"\x01" + struct.pack(">H", len(dados)) + dados)

    def classe(texto: str) -> int:
        return entrada(b"\x07" + struct.pack(">H", utf8(texto)))

    esta = classe(nome)
    mae = classe(superclasse)
    indices_de_interface = [classe(i) for i in interfaces]
    for etiqueta, dono, nome_do_membro, descritor in referencias:
        nome_e_tipo = entrada(b"\x0c" + struct.pack(">HH", utf8(nome_do_membro), utf8(descritor)))
        entrada(bytes([etiqueta]) + struct.pack(">HH", classe(dono), nome_e_tipo))
    corpo_dos_membros = []
    for campo in (True, False):
        deste_tipo = [m for m in membros if m[0] == campo]
        dados = struct.pack(">H", len(deste_tipo))
        for _, nome_do_membro, descritor, acesso_do_membro in deste_tipo:
            bytecode = (codigo or {}).get(nome_do_membro) if not campo else None
            dados += struct.pack(
                ">HHHH",
                acesso_do_membro,
                utf8(nome_do_membro),
                utf8(descritor),
                0 if bytecode is None else 1,
            )
            if bytecode is not None:
                corpo_do_code = struct.pack(">HHI", 2, 2, len(bytecode)) + bytecode
                corpo_do_code += struct.pack(">HH", 0, 0)
                dados += struct.pack(">HI", utf8("Code"), len(corpo_do_code)) + corpo_do_code
        corpo_dos_membros.append(dados)
    corpo = b"\xca\xfe\xba\xbe" + struct.pack(">HHH", 0, 65, len(constantes) + 1)
    corpo += b"".join(constantes)
    corpo += struct.pack(">HHH", acesso, esta, mae)
    corpo += struct.pack(">H", len(indices_de_interface))
    corpo += b"".join(struct.pack(">H", i) for i in indices_de_interface)
    corpo += b"".join(corpo_dos_membros) + struct.pack(">H", 0)
    return corpo


def classe(
    nome: str,
    *,
    superclasse: str | None = "java/lang/Object",
    interfaces: tuple[str, ...] = (),
    interface: bool = False,
    membros: tuple[ac.Membro, ...] = (),
    referencias: tuple[ac.ReferenciaAMembro, ...] = (),
    classes: frozenset[str] = frozenset(),
    tipos: frozenset[str] = frozenset(),
) -> ac.Classe:
    return ac.Classe(
        nome=nome,
        superclasse=superclasse,
        interfaces=interfaces,
        acesso=0x601 if interface else 0x21,
        origem=None,
        membros=membros,
        classes_referenciadas=classes | {r.dono for r in referencias},
        referencias_a_membros=referencias,
        tipos_dos_descritores=tipos,
    )


def metodo(nome: str, descritor: str = "()V", acesso: int = ac.ACC_PUBLIC) -> ac.Membro:
    return ac.Membro(False, nome, descritor, acesso)


def chamada(dono: str, nome: str, descritor: str = "()V", de_interface: bool = False):
    return ac.ReferenciaAMembro(False, dono, nome, descritor, de_interface)


class LerMembrosEReferencias(unittest.TestCase):
    def test_membros_hierarquia_e_referencias(self) -> None:
        dados = arquivo_de_classe(
            "p/A",
            superclasse="p/Base",
            interfaces=("p/I",),
            membros=((True, "x", "I", 0x2), (False, "f", "(Lp/X;[[Lq/Y;J)V", 0x1)),
            referencias=(
                (9, "q/B", "y", "Ljava/lang/String;"),
                (10, "q/B", "g", "()I"),
                (11, "q/J", "h", "()V"),
            ),
            codigo={"f": b"\xb1"},
        )
        lida = ac.ler(dados)
        self.assertEqual(lida.nome, "p/A")
        self.assertEqual(lida.superclasse, "p/Base")
        self.assertEqual(lida.interfaces, ("p/I",))
        self.assertFalse(lida.interface)
        self.assertEqual(
            lida.membros,
            (ac.Membro(True, "x", "I", 0x2), ac.Membro(False, "f", "(Lp/X;[[Lq/Y;J)V", 0x1)),
        )
        self.assertEqual(
            lida.referencias_a_membros,
            (
                ac.ReferenciaAMembro(True, "q/B", "y", "Ljava/lang/String;"),
                ac.ReferenciaAMembro(False, "q/B", "g", "()I"),
                ac.ReferenciaAMembro(False, "q/J", "h", "()V", de_interface=True),
            ),
        )
        self.assertEqual(lida.classes_referenciadas, {"p/A", "p/Base", "p/I", "q/B", "q/J"})
        self.assertEqual(lida.tipos_dos_descritores, {"p/X", "q/Y", "java/lang/String"})
        self.assertEqual([m.codigo for m in lida.membros], [None, b"\xb1"])
        constantes = list(lida.constantes.values())
        self.assertIn("p/A", constantes)
        self.assertIn(ac.ReferenciaAMembro(False, "q/J", "h", "()V", de_interface=True), constantes)

    def test_nao_e_classe(self) -> None:
        with self.assertRaises(ac.ErroDeArquivoDeClasse):
            ac.ler(b"PK\x03\x04")


class Separacao(unittest.TestCase):
    def setUp(self) -> None:
        self.pacotes = fw.pacotes_do_boot_classpath(
            {
                "core-oj": {"java/lang/Object", "java/lang/String"},
                "core-libart": {"java/lang/Daemons", "libcore/io/Libcore"},
                "core-icu4j": {"android/icu/impl/ICUData"},
            }
        )

    def test_pacote_repartido_entre_jars(self) -> None:
        self.assertEqual(self.pacotes["java/lang"], "core-oj+core-libart")
        self.assertEqual(self.pacotes["libcore/io"], "core-libart")

    def test_classes(self) -> None:
        classes, _, fora = fw.separar(
            [
                "android/app/Activity.class",
                "libcore/io/Libcore.class",
                "libcore/io/Libcore$1.class",
                "java/lang/Daemons.class",
                "android/app/",
            ],
            self.pacotes,
            {"libcore/io/Libcore": "core-libart", "java/lang/Daemons": "core-libart"},
        )
        self.assertEqual(classes, ["android/app/Activity.class"])
        self.assertEqual(
            fora,
            [
                fw.ClasseFora("libcore/io/Libcore", "core-libart", mesmo_nome=True),
                fw.ClasseFora("libcore/io/Libcore$1", "core-libart", mesmo_nome=False),
                fw.ClasseFora("java/lang/Daemons", "core-libart", mesmo_nome=True),
            ],
        )

    def test_peca_com_licenca_fora_do_g1_sai_com_os_recursos_dela(self) -> None:
        fica = [
            "android/app/Activity.class",
            "javax/annotation/Nullable.class",
            "com/android/server/SystemServer.class",
            "android/media/internal/guava_common/net/HostAndPort.class",
        ]
        sai = [
            "javax/annotation/concurrent/GuardedBy.class",
            "android/net/connectivity/javax/annotation/concurrent/Immutable.class",
            "com/android/server/permission/jarjar/kotlin/math/MathKt.class",
            "com/android/server/permission/jarjar/kotlin/kotlin.kotlin_builtins",
            "org/apache/commons/math/util/FastMath.class",
            "android/media/internal/guava_thirdparty/publicsuffix/PublicSuffixPatterns.class",
            "android/media/internal/guava_common/net/InternetDomainName.class",
            "android/media/internal/guava_common/net/HostSpecifier.class",
        ]
        self.assertEqual(fw.sem_as_pecas_fora_do_g1([*fica, *sai]), fica)

    def test_peca_que_sumiu_do_android_all_para_a_montagem(self) -> None:
        with self.assertRaisesRegex(fw.ErroDeFramework, "javax/annotation/concurrent/"):
            fw.conferir_pecas_fora_do_g1(["android/app/Activity.class"])

    def test_dados_dos_tipos_de_arquivo_vao_com_a_classe_que_os_le(self) -> None:
        entradas = [
            "android/content/type/DefaultMimeMapFactory.class",
            "res/debian.mime.types",
            "res/android.mime.types",
            "res/vendor.mime.types",
            "res/layout/simple_list_item_1.xml",
        ]
        _, recursos, _ = fw.separar(entradas, self.pacotes, {})
        self.assertEqual(recursos, entradas[1:4])
        self.assertEqual([e for e in entradas if fw.do_framework_res(e)], entradas[4:])

    def test_recurso_pertence_ao_pacote_mais_proximo_com_classes(self) -> None:
        _, recursos, _ = fw.separar(
            [
                "android/app/Activity.class",
                "com/android/i18n/phonenumbers/Util.class",
                "android/app/Activity.uau",
                "com/android/i18n/phonenumbers/data/PhoneNumberMetadataProto_BR",
                "android/icu/impl/data/icudt76b/root.res",
                "libcore/io/x.properties",
                "res/layout/simple_list_item_1.xml",
                "assets/images/clock_font.png",
                "native/mac/arm64/libandroid_runtime.dylib",
                "icu/icudt76l.dat",
                "resources.arsc",
                "build.prop",
            ],
            self.pacotes,
            {},
        )
        self.assertEqual(
            recursos,
            [
                "android/app/Activity.uau",
                "com/android/i18n/phonenumbers/data/PhoneNumberMetadataProto_BR",
            ],
        )


class Referencias(unittest.TestCase):
    def setUp(self) -> None:
        self.boot = {
            c.nome: c
            for c in (
                classe(
                    "java/lang/Object",
                    superclasse=None,
                    membros=(metodo("hashCode", "()I"), metodo("clone", "()Ljava/lang/Object;", 4)),
                ),
                classe(
                    "java/lang/Runnable", interface=True, membros=(metodo("run", acesso=0x401),)
                ),
                classe(
                    "java/lang/Thread",
                    interfaces=("java/lang/Runnable",),
                    membros=(metodo("start"), metodo("segredo", acesso=ac.ACC_PRIVATE)),
                ),
                classe("java/lang/Daemon", superclasse="java/lang/Thread"),
                classe(
                    "java/lang/invoke/MethodHandle",
                    membros=(
                        metodo("invokeExact", "([Ljava/lang/Object;)Ljava/lang/Object;", 0x191),
                    ),
                ),
                classe("libcore/io/Os", membros=(metodo("interno", acesso=0),)),
            )
        }
        self.pacotes = fw.pacotes_do_boot_classpath({"core-oj": set(self.boot)})

    def problemas(
        self, *referencias: ac.ReferenciaAMembro, classes=frozenset(), tipos=frozenset()
    ) -> set[str]:
        framework = {
            "android/app/A": classe(
                "android/app/A", referencias=referencias, classes=classes, tipos=tipos
            )
        }
        return set(fw.referencias_sem_definicao(framework, self.boot, self.pacotes))

    def test_resolve_por_superclasse_interface_e_object(self) -> None:
        self.assertEqual(
            self.problemas(
                chamada("java/lang/Daemon", "start"),
                chamada("java/lang/Daemon", "run"),
                chamada("java/lang/Runnable", "hashCode", "()I", de_interface=True),
                chamada("java/lang/invoke/MethodHandle", "invokeExact", "(II)V"),
            ),
            set(),
        )

    def test_ausentes(self) -> None:
        self.assertEqual(
            self.problemas(
                chamada("java/lang/Thread", "parar"),
                ac.ReferenciaAMembro(True, "java/lang/Thread", "nome", "Ljava/lang/String;"),
                classes=frozenset({"java/lang/Sumida", "android/app/Outra"}),
                tipos=frozenset({"libcore/io/Ausente", "javax/lang/model/element/Modifier"}),
            ),
            {
                "método java/lang/Thread.parar()V",
                "campo java/lang/Thread.nome:Ljava/lang/String;",
                "classe java/lang/Sumida",
                "classe libcore/io/Ausente",
            },
        )

    def test_inacessiveis(self) -> None:
        self.assertEqual(
            self.problemas(
                chamada("java/lang/Thread", "segredo"),
                chamada("libcore/io/Os", "interno"),
                chamada("java/lang/Thread", "clone", "()Ljava/lang/Object;"),
            ),
            {
                "método java/lang/Thread.segredo()V inacessível",
                "método libcore/io/Os.interno()V inacessível",
            },
        )

    def test_tipo_de_dono_trocado(self) -> None:
        self.assertEqual(
            self.problemas(
                chamada("java/lang/Runnable", "run"),
                chamada("java/lang/Thread", "start", de_interface=True),
            ),
            {
                "método java/lang/Runnable.run()V citado como de classe",
                "método java/lang/Thread.start()V citado como de interface",
            },
        )

    def test_quem_cita_fica_registrado(self) -> None:
        framework = {
            nome: classe(nome, referencias=(chamada("java/lang/Thread", "parar"),))
            for nome in ("android/app/A", "android/os/B")
        }
        self.assertEqual(
            fw.referencias_sem_definicao(framework, self.boot, self.pacotes),
            {"método java/lang/Thread.parar()V": {"android/app/A", "android/os/B"}},
        )


class GravarAlinhado(unittest.TestCase):
    def test_sem_compressao_e_alinhado(self) -> None:
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        origem = pasta / "d8.jar"
        conteudo = {
            "classes.dex": b"dex\n039\0" + bytes(100),
            "a/b.txt": b"x",
            "classes2.dex": b"y",
        }
        with zipfile.ZipFile(origem, "w", zipfile.ZIP_DEFLATED) as jar:
            for nome, dados in conteudo.items():
                jar.writestr(nome, dados)
        destino = pasta / "framework.jar"
        fw.gravar_alinhado(origem, destino)
        with zipfile.ZipFile(destino) as jar:
            self.assertEqual({i.filename: jar.read(i) for i in jar.infolist()}, conteudo)
            for info in jar.infolist():
                self.assertEqual(info.compress_type, zipfile.ZIP_STORED, info.filename)
        bruto = destino.read_bytes()
        with zipfile.ZipFile(destino) as jar:
            for info in jar.infolist():
                nome_e_extra = struct.unpack_from("<HH", bruto, info.header_offset + 26)
                inicio = info.header_offset + 30 + sum(nome_e_extra)
                self.assertEqual(inicio % fw.ALINHAMENTO_DO_DEX, 0, info.filename)
                self.assertEqual(bruto[inicio : inicio + info.file_size], conteudo[info.filename])


class Rastreamento(unittest.TestCase):
    """A retirada tem de parar a montagem se uma versão nova do framework mudar o que ela supõe."""

    def setUp(self) -> None:
        with zipfile.ZipFile(ANDROID_ALL) as jar:
            self.opcoes = jar.read(f"{rastreamento.OPCOES}.class")
            self.classes = {n: jar.read(f"{n}.class") for n in rastreamento.COMANDOS}

    def trocar(self, dados: bytes, antes: bytes, depois: bytes) -> bytes:
        self.assertEqual(len(antes), len(depois))
        self.assertIn(antes, dados)
        return dados.replace(antes, depois)

    def test_a_opcao_do_android_16_e_a_constante_false(self) -> None:
        rastreamento.conferir_opcao(self.opcoes)

    def test_opcao_ligada_ou_ausente_para_a_montagem(self) -> None:
        opcao = next(m for m in ac.ler(self.opcoes).membros if m.nome == rastreamento.OPCAO)
        # A opção é um entre muitos métodos iguais: aqui todos passam a devolver true.
        ligada = self.trocar(self.opcoes, opcao.codigo, b"\x04\xac")
        sem_ela = self.trocar(self.opcoes, b"perfettoSdkTracingV2", b"perfettoSdkTracingV3")
        for dados in (ligada, sem_ela):
            with self.assertRaisesRegex(rastreamento.ErroDeRastreamento, "constante false"):
                rastreamento.conferir_opcao(dados)

    def test_so_os_comandos_de_rastreamento_mudam(self) -> None:
        for nome, dados in self.classes.items():
            retirado = rastreamento.retirar(dados)
            antes, depois = ac.ler(dados), ac.ler(retirado)
            mudaram = {
                a.nome for a, b in zip(antes.membros, depois.membros) if a.codigo != b.codigo
            }
            self.assertEqual(mudaram, set(rastreamento.COMANDOS[nome]))
            self.assertEqual(len(retirado), len(dados))
            for i, byte in enumerate(retirado):
                self.assertIn(byte, (0, dados[i]))

    def test_comando_que_nao_casa_para_a_montagem(self) -> None:
        fila = self.classes["android/os/MessageQueue"]
        casos = {
            "já retirado": (rastreamento.retirar(fila), "comandos de rastreamento em {}"),
            "outro método": (
                self.trocar(fila, b"traceMessageCount", b"traceMessageTotal"),
                "traceMessageTotal",
            ),
            "chamada que pode ter efeito": (
                self.trocar(fila, b"uptimeMillis", b"mudarOTempo_"),
                "chamada de android/os/SystemClock.mudarOTempo_",
            ),
            # lsub, em `when - SystemClock.uptimeMillis()`, vira ldiv, que pode lançar exceção.
            "instrução que pode ter efeito": (
                self.trocar(fila, b"\x65\xb6", b"\x6d\xb6"),
                "instrução 0x6d",
            ),
        }
        for caso, (dados, motivo) in casos.items():
            with (
                self.subTest(caso),
                self.assertRaisesRegex(rastreamento.ErroDeRastreamento, re.escape(motivo)),
            ):
                rastreamento.retirar(dados)

    def test_o_framework_montado_vem_sem_eles(self) -> None:
        with zipfile.ZipFile(SAIDA / "classes.jar") as jar:
            for nome, dados in self.classes.items():
                self.assertEqual(jar.read(f"{nome}.class"), rastreamento.retirar(dados), nome)


class SaidaDoFramework(unittest.TestCase):
    def setUp(self) -> None:
        if not (SAIDA / "dex" / "framework.jar").is_file():
            self.fail(f"{SAIDA}/dex/framework.jar ausente: rode scripts/compilar-framework")

    def definidas(self, jar: Path) -> set[str]:
        with zipfile.ZipFile(jar) as pacote:
            classes: set[str] = set()
            for nome in pacote.namelist():
                if nome.endswith(".dex"):
                    classes |= set(classes_definidas_no_dex(pacote.read(nome)))
        return classes

    def test_dex_sem_compressao_e_alinhado(self) -> None:
        jar = SAIDA / "dex" / "framework.jar"
        bruto = jar.read_bytes()
        with zipfile.ZipFile(jar) as pacote:
            dex = [i for i in pacote.infolist() if i.filename.endswith(".dex")]
            self.assertIn("classes.dex", [i.filename for i in dex])
            for info in dex:
                self.assertEqual(info.compress_type, zipfile.ZIP_STORED, info.filename)
                nome_e_extra = struct.unpack_from("<HH", bruto, info.header_offset + 26)
                self.assertEqual((info.header_offset + 30 + sum(nome_e_extra)) % 4, 0)

    def test_framework_sem_classe_do_boot_classpath(self) -> None:
        framework = self.definidas(SAIDA / "dex" / "framework.jar")
        self.assertIn("Landroid/app/ActivityThread;", framework)
        for jar in sorted(DEX_DO_BOOT_CLASSPATH.glob("*.jar")):
            repetidas = framework & self.definidas(jar)
            self.assertEqual(repetidas, set(), f"{jar.name}: {sorted(repetidas)[:5]}")

    def test_sem_nativos_nem_framework_res(self) -> None:
        with zipfile.ZipFile(SAIDA / "dex" / "framework.jar") as pacote:
            res = {nome for nome in pacote.namelist() if nome.startswith("res/")}
            self.assertEqual(res, set(fw.DADOS_DO_MIMEMAP))
            for nome in pacote.namelist():
                self.assertFalse(nome.startswith(("native/", "assets/", "icu/")), nome)
                self.assertNotIn(nome, ("resources.arsc", "AndroidManifest.xml", "build.prop"))

    def test_sem_as_pecas_fora_do_g1(self) -> None:
        classes = self.definidas(SAIDA / "dex" / "framework.jar")
        for peca in fw.FORA_DO_G1:
            self.assertEqual([c for c in classes if c.startswith(f"L{peca}")], [], peca)

    def test_referencias_sem_definicao_sao_as_conhecidas(self) -> None:
        def alvos(arquivo: Path) -> list[str]:
            linhas = arquivo.read_text().splitlines()
            return sorted(x.split("\t")[0] for x in linhas if x and not x.startswith("#"))

        self.assertEqual(
            alvos(SAIDA / "referencias-sem-definicao.txt"),
            alvos(TESTES / "referencias-sem-definicao.txt"),
        )


def compilar_programa(fonte: Path, pasta: Path) -> Path:
    """Compila um programa de teste contra a API pública do Android 36 e o converte para DEX, como
    o conjunto DEX de D0.1; devolve o jar de DEX."""
    android_jar = Path(os.environ["ANDROID_HOME"]) / "platforms" / "android-36" / "android.jar"
    classes = pasta / "classes"
    classes.mkdir()
    subprocess.run(
        [
            "javac",
            "-source",
            "8",
            "-target",
            "8",
            "-bootclasspath",
            str(android_jar),
            "-Xlint:-options",
            "-d",
            str(classes),
            str(fonte),
        ],
        check=True,
    )
    dex = pasta / "programa.jar"
    subprocess.run(
        [
            str(Path(os.environ["ANDROID_BUILD_TOOLS"]) / "d8"),
            "--release",
            "--min-api",
            "36",
            "--lib",
            str(android_jar),
            "--output",
            str(dex),
            *sorted(str(c) for c in classes.rglob("*.class")),
        ],
        check=True,
        capture_output=True,
    )
    return dex


class ProgramaNoArt(unittest.TestCase):
    def setUp(self) -> None:
        self.pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.pasta)


class ResolverActivityThread(ProgramaNoArt):
    def setUp(self) -> None:
        super().setUp()
        self.dex = compilar_programa(PROGRAMA, self.pasta)

    def test_activity_thread_resolve(self) -> None:
        resultado = executar_art(
            [
                *raiz_de_teste(self.pasta),
                "--framework",
                "-Xmx64m",
                "-cp",
                f"{TESTE}/{self.dex.name}",
                "b1.ResolverActivityThread",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
        self.assertEqual(resultado.stdout, SAIDA_ESPERADA, resultado.stderr[-2000:])

    def test_sem_o_framework_nao_resolve(self) -> None:
        resultado = executar_art(
            [
                *raiz_de_teste(self.pasta),
                "-Xmx64m",
                "-cp",
                f"{TESTE}/{self.dex.name}",
                "b1.ResolverActivityThread",
            ],
            PRAZO_S,
        )
        self.assertNotEqual(resultado.returncode, 0)
        self.assertIn("ClassNotFoundException: android.app.ActivityThread", resultado.stderr)


class CarregarOFramework(ProgramaNoArt):
    def test_so_as_classes_conhecidas_nao_carregam(self) -> None:
        dex = compilar_programa(TESTES / "b1" / "CarregarClasses.java", self.pasta)
        with zipfile.ZipFile(SAIDA / "classes.jar") as jar:
            nomes = sorted(n[: -len(".class")] for n in jar.namelist() if n.endswith(".class"))
        lista = self.pasta / "classes.txt"
        lista.write_text("".join(f"{nome}\n" for nome in nomes))
        resultado = executar_art(
            [
                *raiz_de_teste(self.pasta),
                "--framework",
                "-Xmx64m",
                "-cp",
                f"{TESTE}/{dex.name}",
                "b1.CarregarClasses",
                f"{TESTE}/{lista.name}",
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
        linhas = resultado.stdout.splitlines()
        falhas = sorted(linha.split()[1] for linha in linhas if linha.startswith("falha "))
        esperadas = sorted(
            linha
            for linha in (TESTES / "classes-que-nao-carregam.txt").read_text().splitlines()
            if linha and not linha.startswith("#")
        )
        self.assertEqual(falhas, esperadas)
        self.assertEqual(linhas[-1], f"carregadas {len(nomes) - len(esperadas)}")


if __name__ == "__main__":
    unittest.main()
