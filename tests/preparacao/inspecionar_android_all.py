# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Lista o que o android-all do Robolectric contém: pacotes, peças do boot classpath, nativos,
dados, versão do build e sinais de instrumentação. Uso: inspecionar_android_all.py JAR"""

from __future__ import annotations

import collections
import struct
import sys
import zipfile

PECAS = (
    ("java.lang.Object (ojluni, core-oj)", "java/lang/Object.class"),
    ("java.util.HashMap (ojluni, core-oj)", "java/util/HashMap.class"),
    ("sun.misc.Unsafe (ojluni, core-oj)", "sun/misc/Unsafe.class"),
    ("java.lang.Daemons (libcore/libart, core-libart)", "java/lang/Daemons.class"),
    ("dalvik.system.VMRuntime (core-libart)", "dalvik/system/VMRuntime.class"),
    ("libcore.io.Libcore (core-libart)", "libcore/io/Libcore.class"),
    ("android.icu.util.ULocale (ICU4J, core-icu4j)", "android/icu/util/ULocale.class"),
    (
        "com.android.org.conscrypt.OpenSSLProvider (Conscrypt)",
        "com/android/org/conscrypt/OpenSSLProvider.class",
    ),
    ("com.android.okhttp.OkHttpClient (OkHttp)", "com/android/okhttp/OkHttpClient.class"),
    (
        "com.android.org.bouncycastle (Bouncy Castle do boot classpath)",
        "com/android/org/bouncycastle/jce/provider/BouncyCastleProvider.class",
    ),
    ("org.apache.xalan (apache-xml)", "org/apache/xalan/Version.class"),
    ("android.app.Activity (framework.jar)", "android/app/Activity.class"),
    ("com.android.server.SystemServer (services.jar)", "com/android/server/SystemServer.class"),
)
EXTENSOES_DE_DADOS_ICU = {"res", "cnv", "brk", "nrm", "icu", "dict", "spp", "cfu", "uau"}


def main(caminho: str) -> int:
    jar = zipfile.ZipFile(caminho)
    nomes = jar.namelist()
    classes = [n for n in nomes if n.endswith(".class")]
    print(f"Entradas: {len(nomes)}; classes: {len(classes)}")

    print("\nPeças do boot classpath e do framework (presente ou ausente):")
    for descricao, entrada in PECAS:
        print(f"  {'presente' if entrada in nomes else 'ausente ':8} {descricao}")

    print("\nClasses em java.*, javax.* e sun.*:")
    for prefixo in ("java/", "javax/", "sun/"):
        grupo = sorted(n for n in classes if n.startswith(prefixo))
        print(f"  {prefixo:7} {len(grupo)}")
    for nome in sorted(n for n in classes if n.startswith("java/")):
        print(f"    {nome[:-6].replace('/', '.')}")

    print("\nClasses por pacote (três níveis, 40 maiores):")
    contagem = collections.Counter("/".join(n.split("/")[:3]) for n in classes)
    for pacote, total in contagem.most_common(40):
        print(f"  {total:6} {pacote.replace('/', '.')}")

    print("\nBibliotecas nativas:")
    for nome in sorted(n for n in nomes if n.endswith((".so", ".dylib", ".dll"))):
        print(f"  {nome} ({jar.getinfo(nome).file_size} bytes)")

    extensoes = collections.Counter(
        n.rsplit(".", 1)[-1]
        for n in nomes
        if not n.endswith(("/", ".class")) and "." in n.rsplit("/", 1)[-1]
    )
    dados_icu = sum(t for e, t in extensoes.items() if e in EXTENSOES_DE_DADOS_ICU)
    print(f"\nArquivos que não são classe, por extensão (20 maiores): {extensoes.most_common(20)}")
    print(f"Arquivos de dados do ICU: {dados_icu}")
    print(f"Kotlin embutido: {sorted(n for n in nomes if n.endswith('.kotlin_module'))}")

    versoes = collections.Counter(struct.unpack(">H", jar.read(n)[6:8])[0] for n in classes)
    print(f"\nVersões de class file (major): {dict(sorted(versoes.items()))}")

    marcas = (b"__robo_data__", b"$$robo$$", b"org/robolectric")
    instrumentadas = sum(1 for n in classes if any(m in jar.read(n) for m in marcas))
    print(f"Classes com marca de instrumentação do Robolectric: {instrumentadas}")

    print("\nbuild.prop:")
    for linha in jar.read("build.prop").decode().splitlines():
        if linha.startswith(
            (
                "ro.build.id",
                "ro.build.version.sdk",
                "ro.build.version.release",
                "ro.build.version.security_patch",
            )
        ):
            print(f"  {linha}")
    print(f"\nMETA-INF/MANIFEST.MF: {jar.read('META-INF/MANIFEST.MF').decode().strip()!r}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
