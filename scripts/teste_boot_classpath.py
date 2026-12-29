# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes do boot classpath compilado do fonte (Degrau 0, D0.3b).

Unitários de compilacao/ferramentas/boot_classpath.py e conferência da árvore gerada por
scripts/compilar-boot-classpath: cada jar tem DEX que passa na verificação de estrutura do
`dexdump` do SDK (checksum e o verificador de DEX do ART, que roda ao abrir o arquivo), define as
classes que o identificam, e nenhuma classe aparece em dois jars.
"""

from __future__ import annotations

import os
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import boot_classpath as bc
from teste_dex_testes import classes_definidas_no_dex

RAIZ = Path(__file__).resolve().parent.parent
DEX = RAIZ / "saida" / "art" / "boot-classpath" / "dex"
CLASSES_QUE_IDENTIFICAM = {
    "core-oj": ("Ljava/lang/Object;", "Ljava/lang/String;", "Ljava/util/HashMap;"),
    "core-libart": (
        "Ldalvik/system/VMRuntime;",
        "Ljava/lang/DexCache;",
        "Lcom/android/libcore/Flags;",
        "Lcom/android/art/flags/Flags;",
    ),
    "okhttp": ("Lcom/android/okhttp/OkHttpClient;",),
    "bouncycastle": ("Lcom/android/org/bouncycastle/jce/provider/BouncyCastleProvider;",),
    "apache-xml": ("Lorg/apache/xalan/Version;",),
    "core-icu4j": ("Landroid/icu/util/ULocale;", "Lcom/android/icu/Flags;"),
    "conscrypt": (
        "Lcom/android/org/conscrypt/OpenSSLProvider;",
        "Lcom/android/org/conscrypt/NativeConstants;",
        "Lcom/android/org/conscrypt/StaticBlocklist;",
        "Lcom/android/org/conscrypt/metrics/ConscryptStatsLog;",
        "Lcom/android/org/conscrypt/flags/Flags;",
        "Lcom/android/org/conscrypt/net/flags/Flags;",
        "Landroid/net/ssl/SSLSockets;",
    ),
}


def classe_minima(nome: str, origem: str | None, referencias: tuple[str, ...] = ()) -> bytes:
    """Arquivo de classe mínimo, só com o que ler_classe lê."""
    constantes: list[bytes] = []

    def utf8(texto: str) -> int:
        dados = texto.encode()
        constantes.append(b"\x01" + struct.pack(">H", len(dados)) + dados)
        return len(constantes)

    def classe(texto: str) -> int:
        indice = utf8(texto)
        constantes.append(b"\x07" + struct.pack(">H", indice))
        return len(constantes)

    esta = classe(nome)
    mae = classe("java/lang/Object")
    for referencia in referencias:
        classe(referencia)
    atributos = b""
    quantidade_de_atributos = 0
    if origem is not None:
        nome_do_atributo = utf8("SourceFile")
        valor = utf8(origem)
        atributos = struct.pack(">HIH", nome_do_atributo, 2, valor)
        quantidade_de_atributos = 1
    corpo = b"\xca\xfe\xba\xbe" + struct.pack(">HHH", 0, 65, len(constantes) + 1)
    corpo += b"".join(constantes)
    corpo += struct.pack(">HHHHHH", 0x21, esta, mae, 0, 0, 0)
    corpo += struct.pack(">H", quantidade_de_atributos) + atributos
    return corpo


class LerClasse(unittest.TestCase):
    def test_origem_e_referencias(self) -> None:
        dados = classe_minima("p/A$B", "A.java", ("[Lq/C;", "[I", "r/D"))
        origem, referencias = bc.ler_classe(dados)
        self.assertEqual(origem, "A.java")
        self.assertEqual(referencias, {"p/A$B", "java/lang/Object", "q/C", "r/D"})

    def test_sem_origem(self) -> None:
        self.assertEqual(bc.ler_classe(classe_minima("p/A", None))[0], None)

    def test_nao_e_classe(self) -> None:
        with self.assertRaises(bc.ErroDeBootClasspath):
            bc.ler_classe(b"PK\x03\x04")


class JarDaClasse(unittest.TestCase):
    def setUp(self) -> None:
        um = bc.Jar("um", ())
        um.fontes = ["/r/libcore/ojluni/src/main/java/java/lang/Object.java"]
        dois = bc.Jar("dois", ())
        dois.fontes = ["/r/libcore/libart/src/main/java/java/lang/DexCache.java"]
        self.indice = bc.indice_de_origem((um, dois))

    def test_pelo_pacote_e_arquivo(self) -> None:
        self.assertEqual(
            bc.jar_da_classe("java/lang/Object.class", "Object.java", self.indice), "um"
        )
        self.assertEqual(
            bc.jar_da_classe("java/lang/DexCache$1.class", "DexCache.java", self.indice), "dois"
        )

    def test_origem_fora_dos_jars(self) -> None:
        self.assertIsNone(
            bc.jar_da_classe("android/annotation/SystemApi.class", "SystemApi.java", self.indice)
        )
        self.assertIsNone(bc.jar_da_classe("outro/Object.class", "Object.java", self.indice))

    def test_mesma_origem_em_dois_jars(self) -> None:
        a = bc.Jar("a", ())
        a.fontes = ["/x/p/A.java"]
        b = bc.Jar("b", ())
        b.fontes = ["/y/p/A.java"]
        with self.assertRaises(bc.ErroDeBootClasspath):
            bc.jar_da_classe("p/A.class", "A.java", bc.indice_de_origem((a, b)))


class FontesGeradas(unittest.TestCase):
    def preparar(self) -> tuple[Path, Path]:
        raiz, gerado = Path(tempfile.mkdtemp()), Path(tempfile.mkdtemp())
        (raiz / "m").mkdir()
        (raiz / "m" / "A.java").write_text("class A {}\n")
        (raiz / "m" / "Android.bp").write_text(
            """
            genrule { name: "gen", out: ["p/B.java"], cmd: "gerar > $(out)" }
            filegroup { name: "grupo", srcs: ["A.java", ":gen"] }
            """
        )
        return raiz, gerado

    def projeto(self, raiz: Path) -> bc.blueprint.Projeto:
        projeto = bc.blueprint.Projeto(raiz)
        projeto.ler("m/Android.bp")
        return projeto

    def test_regra_geradora_vira_o_arquivo_gerado(self) -> None:
        raiz, gerado = self.preparar()
        (gerado / "p").mkdir()
        (gerado / "p" / "B.java").write_text("class B {}\n")
        jar = bc.Jar("j", ("grupo",), gerados=(("gen", "p/B.java"),))
        fontes = bc.fontes_do_jar(self.projeto(raiz), raiz, gerado, jar, bc.blueprint.Contexto())
        self.assertEqual(fontes, [str(raiz / "m" / "A.java"), str(gerado / "p" / "B.java")])

    def test_regra_sem_arquivo_ou_sem_mapeamento(self) -> None:
        raiz, gerado = self.preparar()
        for jar in (bc.Jar("j", ("grupo",)), bc.Jar("j", ("grupo",), gerados=(("gen", "B.java"),))):
            with self.assertRaises(bc.ErroDeBootClasspath, msg=str(jar.gerados)):
                bc.fontes_do_jar(self.projeto(raiz), raiz, gerado, jar, bc.blueprint.Contexto())


class Recursos(unittest.TestCase):
    def test_filtra_fontes_e_mantem_caminho(self) -> None:
        raiz = Path(tempfile.mkdtemp())
        for nome in ("res/a/x.properties", "res/a/Y.java", "res/b.src", "res/c/d.dat"):
            (raiz / nome).parent.mkdir(parents=True, exist_ok=True)
            (raiz / nome).write_text("x")
        jar = bc.Jar("j", (), recursos=(("res", "**/*"),))
        nomes = [nome for _, nome in bc.recursos_do_jar(raiz, jar)]
        self.assertEqual(nomes, ["a/x.properties", "c/d.dat"])

    def test_o_jar_nao_guarda_a_hora_do_build(self) -> None:
        raiz = Path(tempfile.mkdtemp())
        with zipfile.ZipFile(raiz / "classes.jar", "w") as classes:
            classes.writestr("a/A.class", "")
            classes.writestr("a/x.properties", "x")
        zipfile.ZipFile(raiz / "dex.jar", "w").close()
        bc._copiar_recursos(raiz / "classes.jar", raiz / "dex.jar")
        with zipfile.ZipFile(raiz / "dex.jar") as dex:
            [recurso] = dex.infolist()
        self.assertEqual((recurso.filename, recurso.date_time[0]), ("a/x.properties", 1980))


class ArvoreDoBootClasspath(unittest.TestCase):
    def setUp(self) -> None:
        if not DEX.is_dir():
            self.fail(f"{DEX} ausente: rode scripts/compilar-boot-classpath")

    def definidas(self, jar: str) -> set[str]:
        with zipfile.ZipFile(DEX / f"{jar}.jar") as pacote:
            nomes = [n for n in pacote.namelist() if n.endswith(".dex")]
            self.assertIn("classes.dex", nomes, jar)
            classes: set[str] = set()
            for nome in nomes:
                classes |= set(classes_definidas_no_dex(pacote.read(nome)))
        return classes

    def test_classes_que_identificam_cada_jar(self) -> None:
        for jar, classes in CLASSES_QUE_IDENTIFICAM.items():
            definidas = self.definidas(jar)
            for classe in classes:
                self.assertIn(classe, definidas, jar)

    def test_nenhuma_classe_em_dois_jars(self) -> None:
        vistas: dict[str, str] = {}
        for jar in CLASSES_QUE_IDENTIFICAM:
            for classe in self.definidas(jar):
                self.assertNotIn(classe, vistas, f"{classe} em {vistas.get(classe)} e {jar}")
                vistas[classe] = jar

    def test_anotacoes_so_de_compilacao_fora_dos_jars(self) -> None:
        for jar in CLASSES_QUE_IDENTIFICAM:
            for classe in self.definidas(jar):
                self.assertFalse(classe.startswith("Landroid/annotation/"), classe)
                self.assertFalse(classe.startswith("Landroid/compat/annotation/"), classe)

    def test_estrutura_do_dex_no_dexdump(self) -> None:
        dexdump = Path(os.environ["ANDROID_BUILD_TOOLS"]) / "dexdump"
        for jar in CLASSES_QUE_IDENTIFICAM:
            resultado = subprocess.run(
                [str(dexdump), "-c", str(DEX / f"{jar}.jar")],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(resultado.returncode, 0, jar + resultado.stderr[-500:])
            self.assertIn("Checksum verified", resultado.stdout, jar)


if __name__ == "__main__":
    unittest.main()
