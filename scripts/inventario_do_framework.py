#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""De onde vem cada pacote do framework.jar e cada arquivo do framework-res.apk, e sob que licença
(docs/pesquisa/licencas-do-pacote.md).

  inventario_do_framework.py    refaz compilacao/licencas/framework.tsv e os avisos dos projetos, em
                                compilacao/licencas/framework/

O android-all do Robolectric não traz fonte. Cada classe guarda o nome do arquivo de que saiu
(SourceFile), e o pacote dela diz a pasta. Com os dois, este programa acha o arquivo nos projetos do
AOSP da tag do lançamento, lê a licença no cabeçalho dele e confere que o fonte tem o nome de cada
campo e método da classe. Código gerado (AIDL, HIDL, proto, aconfig, sysprop, XSD) é ligado ao
arquivo que o gera.

Baixa só as listas de arquivos e os arquivos citados, por clone parcial, em saida/licencas/aosp/.
Roda uma vez por versão do android-all, e não na verificação: ela confere o pacote contra o
resultado (scripts/licencas_do_pacote.py). Pede scripts/compilar-framework antes."""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import zipfile
from collections import Counter, defaultdict
from collections.abc import Iterable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "compilacao" / "ferramentas"))

import arquivo_de_classe as ac
import licencas_do_build as build
from licencas_do_pacote import avisos_proprios, comentarios

RAIZ = Path(__file__).resolve().parent.parent
TAG = "android-16.0.0_r1"
REMOTO = "https://android.googlesource.com/"
TRABALHO = RAIZ / "saida" / "licencas" / "aosp"
FRAMEWORK = RAIZ / "saida" / "art" / "framework"
DESTINO = RAIZ / "compilacao" / "licencas"
CABECALHO = ("arquivo", "pacote", "itens", "projeto", "licenca", "prova")
# As provas, da mais forte à mais fraca.
FONTE = "fonte"  # o arquivo da classe, com o nome de cada membro dela
GERADO = "gerado"  # o arquivo de que um gerador do AOSP a tira
LEITURA = "leitura"  # nenhum arquivo casado: o projeto é deduzido pelo pacote

APACHE, BSD, MIT, UNICODE = "Apache-2.0", "BSD-3-Clause", "MIT", "Unicode-3.0"
DOMINIO_PUBLICO = "domínio público"
# Os projetos da tag de onde o framework sai, na ordem de preferência quando um arquivo está em mais
# de um. A licença é a que o projeto declara, para o arquivo que não a diz; depois, os arquivos de
# aviso dele. Sem nenhum, ou o projeto só tem a declaração do AOSP, que é a Apache-2.0, ou o aviso
# vem de scripts/licencas_do_pacote.py (o do ICU, da árvore que o build usa, e o do Chromium).
PROJETOS: dict[str, tuple[str, ...]] = {
    "frameworks/base": (APACHE, "NOTICE"),
    "frameworks/libs/modules-utils": (APACHE,),
    "external/protobuf": (BSD, "LICENSE"),
    "external/cronet": (BSD,),
    "external/guava": (APACHE, "NOTICE"),
    "external/exoplayer": (APACHE, "LICENSE"),
    "external/bouncycastle": (MIT, "NOTICE"),
    "external/libphonenumber": (APACHE, "NOTICE"),
    "external/apache-commons-compress": (APACHE, "NOTICE.txt"),
    "external/xz-java": (DOMINIO_PUBLICO, "COPYING"),
    "external/brotli": (MIT, "LICENSE"),
    "external/cbor-java": (APACHE, "LICENSE"),
    "external/jsr305": (BSD, "NOTICE"),
    "external/tagsoup": (APACHE, "LICENSE"),
    "external/icu": (UNICODE,),
    "external/rappor": (APACHE, "LICENSE"),
    "external/perfetto": (APACHE,),
    "external/rust/beto-rust": (APACHE, "LICENSE"),
    "external/error_prone": (APACHE,),
    "frameworks/opt/net/ims": (BSD, "LICENSE_BSD"),
    "frameworks/opt/telephony": (APACHE,),
    "frameworks/proto_logging": (APACHE,),
    "frameworks/av": (APACHE,),
    "frameworks/native": (APACHE,),
    "frameworks/hardware/interfaces": (APACHE,),
    "frameworks/libs/systemui": (APACHE,),
    "hardware/interfaces": (APACHE,),
    "packages/modules/AdServices": (APACHE,),
    "packages/modules/AppSearch": (APACHE,),
    "packages/modules/Bluetooth": (APACHE,),
    "packages/modules/ConfigInfrastructure": (APACHE,),
    "packages/modules/Connectivity": (APACHE,),
    "packages/modules/CrashRecovery": (APACHE,),
    "packages/modules/DeviceLock": (APACHE,),
    "packages/modules/DnsResolver": (APACHE,),
    "packages/modules/HealthFitness": (APACHE,),
    "packages/modules/IPsec": (APACHE,),
    "packages/modules/Media": (APACHE,),
    "packages/modules/NetworkStack": (APACHE,),
    "packages/modules/NeuralNetworks": (APACHE,),
    "packages/modules/Nfc": (APACHE,),
    "packages/modules/OnDevicePersonalization": (APACHE,),
    "packages/modules/Permission": (APACHE,),
    "packages/modules/Profiling": (APACHE,),
    "packages/modules/Scheduling": (APACHE,),
    "packages/modules/SdkExtensions": (APACHE,),
    "packages/modules/StatsD": (APACHE,),
    "packages/modules/UprobeStats": (APACHE,),
    "packages/modules/Uwb": (APACHE,),
    "packages/modules/Virtualization": (APACHE,),
    "packages/modules/Wifi": (APACHE,),
    "packages/modules/adb": (APACHE,),
    "packages/modules/common": (APACHE,),
    "packages/apps/Launcher3": (APACHE,),
    "packages/apps/Settings": (APACHE,),
    "packages/providers/MediaProvider": (APACHE,),
    "packages/services/Car": (APACHE,),
    "packages/services/Telecomm": (APACHE,),
    "packages/services/Telephony": (APACHE,),
    "build/make": (APACHE,),
    "art": (APACHE,),
    "system/apex": (APACHE,),
    "system/chre": (APACHE,),
    "system/connectivity/wificond": (APACHE,),
    "system/core": (APACHE,),
    "system/extras": (APACHE,),
    "system/gsid": (APACHE,),
    "system/hardware/interfaces": (APACHE,),
    "system/libhidl": (APACHE,),
    "system/libsysprop": (APACHE,),
    "system/logging": (APACHE,),
    "system/memory/mmd": (APACHE,),
    "system/security": (APACHE,),
    "system/tools/hidl": (APACHE,),
    "system/update_engine": (APACHE,),
    "system/vold": (APACHE,),
    "tools/platform-compat": (APACHE,),
}
ENDERECOS = {
    "build/make": "platform/build",
    "tools/platform-compat": "tools/platform-compat",
}
# O build do AOSP muda o pacote do que cada módulo embute (jarjar): o começo de cá e o do fonte.
MUDADOS = (
    ("android/net/connectivity/", ""),
    ("android/net/http/internal/", ""),
    ("com/android/internal/net/org/bouncycastle", "com/android/internal/org/bouncycastle"),
    ("com/android/internal/org/bouncycastle", "org/bouncycastle"),
    ("android/media/internal/guava_common", "com/google/common"),
    ("android/media/internal/exo", "com/google/android/exoplayer2"),
    ("android/media/internal/", "com/android/media/"),
    ("android/media/internal/", "com/android/modules/"),
    ("com/android/framework/protobuf", "com/google/protobuf"),
    ("com/android/internal/telephony/protobuf", "com/google/protobuf"),
    ("android/internal/framework/protobuf", "com/google/protobuf"),
    ("com/android/phone/ecc/nano", "com/google/protobuf/nano"),
    ("com/android/i18n/phonenumbers", "com/google/i18n/phonenumbers"),
    ("com/android/internal/telephony/phonenumbers", "com/google/i18n/phonenumbers"),
    ("com/android/internal/telephony/util", "com/android/net/module/util"),
    ("com/android/internal/telephony/util", "com/android/internal/util"),
    ("com/android/internal/telephony/", "com/android/modules/utils/"),
    ("com/android/internal/telephony", "android/util"),
    ("com/android/internal/telephony", "com/android/internal/util"),
    ("com/android/internal/util/jobs", "com/android/internal/util"),
    ("com/android/internal/net/ipsec/ike/utils", "com/android/internal/util"),
    ("com/android/internal/net/utils/", "com/android/modules/utils/"),
    ("com/android/ims", "com/android/internal/telephony"),
    ("com/android/ims", "com/android/internal/util"),
    ("com/android/ondevicepersonalization/internal/util", "com/android/internal/util"),
    ("com/android/ondevicepersonalization/internal/util", "com/android/modules/utils"),
    ("com/android/wifi/x/", ""),
    ("com/android/bluetooth/jarjar/", ""),
    ("com/android/nfc/x/", ""),
    ("com/android/x/uwb/", ""),
    ("com/android/x/ranging/", ""),
    ("android/permission/jarjar/", ""),
    ("com/android/internal/hidden_from_bootclasspath/", ""),
    ("com/android/internal/profiling/", ""),
    ("com/android/internal/statsd/", ""),
    ("android/provider/x/", ""),
    ("android/provider/internal/modules/", "com/android/modules/"),
    ("android/internal/modules/", "com/android/modules/"),
    ("android/os/ext/util", "com/android/modules/utils/build"),
    ("android/provider/internal/aconfig/storage/", ""),
    ("android/provider/internal/aconfig/storage", "android/aconfig/storage"),
    ("android/internal/aconfig/storage", "android/aconfig/storage"),
    ("android/internal/hidl/", "android/hidl/"),
    ("android/internal/telephony/sysprop", "android/sysprop"),
    ("android/internal/os/profiling", "android/os/profiling"),
    ("android/app/sdksandbox", "com/android/modules/utils/build"),
    ("android/app/sdksandbox/", "com/android/sdksandbox/"),
    ("android/app/appsearch/", "com/android/appsearch/"),
)
# O que nenhum arquivo casado explica, pelo começo do nome.
POR_LEITURA = (
    ("android/net/connectivity/", "external/cronet"),
    ("android/net/http/HttpEngine", "external/cronet"),
    ("android/net/http/", "packages/modules/Connectivity"),
    ("android/provider/internal/aconfig/storage/com/google/errorprone/", "external/error_prone"),
    ("android/app/appsearch/", "packages/modules/AppSearch"),
    ("android/app/sdksandbox/", "packages/modules/AdServices"),
    ("android/adservices/", "packages/modules/AdServices"),
    ("android/internal/os/profiling/", "packages/modules/Profiling"),
    ("android/internal/perfetto/", "external/perfetto"),
    ("android/media/internal/", "packages/modules/Media"),
    ("android/provider/media/", "packages/providers/MediaProvider"),
    ("android/system/virtualmachine/", "packages/modules/Virtualization"),
    ("com/android/internal/hidden_from_bootclasspath/com/android/art/", "art"),
    ("com/android/aconfig_new_storage/", "packages/modules/ConfigInfrastructure"),
    ("com/android/internal/net/", "packages/modules/IPsec"),
    ("com/android/internal/telephony/", "frameworks/opt/telephony"),
    ("com/google/android/rappor/", "external/rappor"),
    ("TestAllocSpeed", "external/xz-java"),
    ("android/", "frameworks/base"),
    ("com/android/", "frameworks/base"),
)
CLASSES_DO_ACONFIG = re.compile(r"(?:Custom|Fake)?FeatureFlags(?:Impl)?|(?:Exported)?Flags")
LISTA_DE_ATOMOS = "frameworks/proto_logging"
GERADORES = (".proto", ".aconfig", ".sysprop", ".logtags")
EXTENSOES = (".java", ".kt", ".aidl", ".hal", ".xsd", "Android.bp", *GERADORES)
FORA_DA_LISTA = re.compile(r"(?:^|/)(?:tests?|testing|testdata|robotests|current/prebuilts)/")
# O que o compilador ou o record do Java criam, sem estar no fonte.
SINTETICO = 0x1000
DO_COMPILADOR = re.compile(r".*[<$]|lambda|access|(?:values|valueOf|serialVersionUID)$")
DO_RECORD = frozenset({"equals", "hashCode", "toString"})
_SPDX = {"BSD": BSD}


@dataclass(frozen=True)
class Arquivo:
    projeto: str
    caminho: str
    blob: str


# ------------------------------------------------------------------------------- os fontes do AOSP


def _git(projeto: str, *argumentos: str, entrada: str | None = None) -> bytes:
    resultado = subprocess.run(
        ["git", "-C", str(TRABALHO / "git" / projeto), *argumentos],
        input=None if entrada is None else entrada.encode(),
        check=False,
        capture_output=True,
    )
    if resultado.returncode:
        erro = resultado.stderr.decode("utf-8", "replace").strip()[-300:]
        raise SystemExit(f"ERRO: {projeto}: git {argumentos[0]}: {erro}")
    return resultado.stdout


def listar(projeto: str) -> list[Arquivo]:
    """Os arquivos do projeto na tag, sem baixar nenhum."""
    lista = TRABALHO / "listas" / f"{projeto}.txt"
    if not lista.is_file():
        (TRABALHO / "git" / projeto).mkdir(parents=True, exist_ok=True)
        _git(projeto, "init", "--quiet", "--bare")
        endereco = REMOTO + ENDERECOS.get(projeto, f"platform/{projeto}")
        for nome, valor in (
            ("url", endereco),
            ("promisor", "true"),
            ("partialclonefilter", "blob:none"),
        ):
            _git(projeto, "config", f"remote.origin.{nome}", valor)
        busca = ("fetch", "--quiet", "--depth", "1", "--filter=blob:none", "--no-tags")
        _git(projeto, *busca, "origin", f"refs/tags/{TAG}")
        lista.parent.mkdir(parents=True, exist_ok=True)
        lista.write_bytes(_git(projeto, "ls-tree", "-r", "FETCH_HEAD"))
    arquivos = []
    for linha in lista.read_text(encoding="utf-8", errors="replace").splitlines():
        dados, _, caminho = linha.partition("\t")
        arquivos.append(Arquivo(projeto, caminho, dados.split()[2]))
    return arquivos


def _ler_do_projeto(projeto: str, blobs: list[str]) -> dict[str, bytes]:
    # As que faltam vêm num pedido só: o `cat-file` buscaria uma por uma.
    situacao = subprocess.run(
        ["git", "-C", str(TRABALHO / "git" / projeto), "cat-file", "--batch-check"],
        input="".join(f"{b}\n" for b in blobs).encode(),
        check=True,
        capture_output=True,
        env={**os.environ, "GIT_NO_LAZY_FETCH": "1"},
    ).stdout.decode()
    presentes = {x.split()[0] for x in situacao.splitlines() if " blob " in x}
    faltam = [b for b in blobs if b not in presentes]
    if faltam:
        opcoes = ("--quiet", "--no-tags", "--no-write-fetch-head", "--filter=blob:none", "--stdin")
        busca = ("-c", "fetch.negotiationAlgorithm=noop", "fetch", *opcoes, "origin")
        _git(projeto, *busca, entrada="".join(f"{b}\n" for b in faltam))
    saida = _git(projeto, "cat-file", "--batch", entrada="".join(f"{b}\n" for b in blobs))
    lidos, posicao = {}, 0
    while posicao < len(saida):
        fim = saida.index(b"\n", posicao)
        blob, _, tamanho = saida[posicao:fim].decode().split()
        lidos[blob] = saida[fim + 1 : fim + 1 + int(tamanho)]
        posicao = fim + int(tamanho) + 2
    return lidos


def ler(arquivos: Iterable[Arquivo]) -> dict[Arquivo, bytes]:
    por_projeto: dict[str, set[str]] = defaultdict(set)
    arquivos = set(arquivos)
    for arquivo in arquivos:
        por_projeto[arquivo.projeto].add(arquivo.blob)
    with ThreadPoolExecutor(6) as varios:
        pedidos = {p: varios.submit(_ler_do_projeto, p, sorted(b)) for p, b in por_projeto.items()}
        lidos = {p: pedido.result() for p, pedido in pedidos.items()}
    return {a: lidos[a.projeto][a.blob] for a in arquivos}


# ------------------------------------------------------------------------------ da classe ao fonte


def pacotes_de_origem(pacote: str) -> list[str]:
    """O pacote e os que ele pode ter no fonte, antes de o build o mudar."""
    achados = [pacote]
    for atual in achados:
        for daqui, do_fonte in MUDADOS:
            if atual.startswith(daqui):
                outro = (do_fonte + atual[len(daqui) :]).strip("/")
                if outro and outro not in achados:
                    achados.append(outro)
    return achados


def _maiuscula(nome: str) -> str:
    return "".join(p[:1].upper() + p[1:] for p in re.split(r"[_\-.]", nome))


def declarados(caminho: str, conteudo: str) -> set[tuple[str, str]]:
    """Os (pacote, classe) que a entrada de um gerador declara. As classes de um aconfig valem todas
    por `Flags`."""
    base = caminho.rpartition("/")[2].rpartition(".")[0]
    limpo = re.sub(r"//[^\n]*|/\*.*?\*/", "", conteudo, flags=re.S)

    def valor(padrao: str, texto: str) -> str:
        achado = re.search(padrao, texto, re.M)
        return achado.group(1) if achado else ""

    if caminho.endswith(".aconfig"):
        pacote = valor(r'^\s*package:\s*"([^"]+)"', conteudo)
        return {(pacote.replace(".", "/"), "Flags")} if pacote else set()
    if caminho.endswith(".sysprop"):
        pacote, _, nome = valor(r'^\s*module:\s*"([^"]+)"', conteudo).rpartition(".")
        return {(pacote.replace(".", "/"), nome)} if nome else set()
    if caminho.endswith(".logtags"):
        pacote = valor(r"^option java_package\s+([\w.]+)", conteudo)
        return {(pacote.replace(".", "/"), base)} if pacote else set()
    do_proto = valor(r"^\s*package\s+([\w.]+)\s*;", limpo)
    pacote = valor(r'java_package\s*=\s*"([^"]+)"', limpo) or do_proto
    nomes = set(re.findall(r"\b(?:message|enum)\s+(\w+)", limpo))
    nomes |= {_maiuscula(base), _maiuscula(base) + "OuterClass"}
    nomes.add(valor(r'java_outer_classname\s*=\s*"([^"]+)"', limpo) or _maiuscula(base))
    achados = {(pacote.replace(".", "/"), nome) for nome in nomes}
    if do_proto:
        enumeracoes = _maiuscula(do_proto.split(".")[-1]) + "ProtoEnums"
        achados.add((do_proto.replace(".", "/"), enumeracoes))
    return achados


class Indice:
    """Acha, nas listas de arquivos dos projetos, o fonte de uma classe."""

    def __init__(self, listas: dict[str, list[Arquivo]]) -> None:
        self.por_nome: dict[str, list[Arquivo]] = defaultdict(list)
        self.gerados: dict[tuple[str, str], list[Arquivo]] = defaultdict(list)
        self.do_xsd: dict[str, list[Arquivo]] = {}
        self.preferencia = {projeto: i for i, projeto in enumerate(listas)}
        geradores, blueprints = [], []
        for arquivo in (a for arquivos in listas.values() for a in arquivos):
            if not arquivo.caminho.endswith(EXTENSOES) or FORA_DA_LISTA.search(arquivo.caminho):
                continue
            self.por_nome[arquivo.caminho.rpartition("/")[2]].append(arquivo)
            if arquivo.caminho.endswith(GERADORES):
                geradores.append(arquivo)
            elif arquivo.caminho.endswith("Android.bp"):
                blueprints.append(arquivo)
        for arquivo, dados in ler(geradores).items():
            for chave in declarados(arquivo.caminho, dados.decode("utf-8", "replace")):
                self.gerados[chave].append(arquivo)
        for arquivo, dados in ler(blueprints).items():
            self._anotar_xsd(arquivo, dados.decode("utf-8", "replace"))

    def _anotar_xsd(self, blueprint: Arquivo, conteudo: str) -> None:
        for bloco in re.findall(r"xsd_config\s*\{(.*?)\n\}", conteudo, re.S):
            pacote = re.search(r'package_name:\s*"([^"]+)"', bloco)
            fonte = re.search(r'srcs:\s*\[\s*"([^"]+)"', bloco)
            if pacote and fonte:
                pasta = blueprint.caminho.rpartition("/")[0]
                caminho = f"{pasta}/{fonte.group(1)}".strip("/")
                candidatos = self.por_nome.get(caminho.rpartition("/")[2], ())
                daqui = (blueprint.projeto, caminho)
                xsd = [a for a in candidatos if (a.projeto, a.caminho) == daqui]
                self.do_xsd[pacote.group(1).replace(".", "/")] = xsd or [blueprint]

    def _no_caminho(self, pacote: str, nome: str) -> list[Arquivo]:
        fim = f"/{pacote}/{nome}"
        return [a for a in self.por_nome.get(nome, ()) if f"/{a.caminho}".endswith(fim)]

    def _hidl(self, pacote: str, base: str) -> list[Arquivo]:
        """android/hardware/radio/V1_0/IRadio sai de radio/1.0/IRadio.hal, ou do types.hal dela."""
        partes = re.match(r"android/(?:hardware|hidl|frameworks|system)/(.+)/V(\d+)_(\d+)$", pacote)
        if not partes:
            return []
        pasta = f"{partes.group(1)}/{partes.group(2)}.{partes.group(3)}"
        nomes = (f"{base}.hal", "types.hal")
        return next(filter(None, (self._no_caminho(pasta, nome) for nome in nomes)), [])

    def _do_gerador(self, pacote: str, base: str) -> list[Arquivo]:
        if achados := self._no_caminho(pacote, f"{base}.aidl") or self._hidl(pacote, base):
            return achados
        chave = "Flags" if CLASSES_DO_ACONFIG.fullmatch(base) else base
        sem_nano = pacote[: -len("/nano")] if pacote.endswith("/nano") else pacote
        achados = self.gerados.get((pacote, chave)) or self.gerados.get((sem_nano, chave))
        return achados or self.do_xsd.get(pacote, [])

    def achar(self, pacote: str, fonte: str) -> tuple[str, list[Arquivo]] | None:
        """A prova e os arquivos que casam, o preferido primeiro."""
        base = fonte.rpartition(".")[0]
        for origem in pacotes_de_origem(pacote):
            for nome in (fonte, f"{base}.kt"):
                if achados := self._no_caminho(origem, nome):
                    return FONTE, self._em_ordem(pacote, achados)
            if achados := self._do_gerador(origem, base):
                return GERADO, self._em_ordem(pacote, achados)
        outra = base.partition("$")[0] if base.endswith("$InspectionCompanion") else ""
        for sufixo in ("Creator", "Jni", "OrBuilder"):
            if base.endswith(sufixo):
                outra = base[: -len(sufixo)]
        if outra and (achado := self.achar(pacote, f"{outra}.java")):
            return GERADO, achado[1]
        if base.endswith("StatsLog"):
            atomos = [a for a in self.por_nome["atoms.proto"] if a.projeto == LISTA_DE_ATOMOS]
            return GERADO, atomos
        iguais = self.por_nome.get(fonte, [])
        if len({a.blob for a in iguais}) == 1:
            return FONTE, self._em_ordem(pacote, iguais)
        return None

    def _em_ordem(self, pacote: str, arquivos: list[Arquivo]) -> list[Arquivo]:
        do_cronet = pacote.startswith("android/net/connectivity/")

        def chave(arquivo: Arquivo) -> tuple[bool, int, str]:
            preferido = do_cronet and arquivo.projeto == "external/cronet"
            return (not preferido, self.preferencia[arquivo.projeto], arquivo.caminho)

        return sorted(arquivos, key=chave)


# ----------------------------------------------------------------------------- o que o fonte prova


def membros_escritos(classe: ac.Classe) -> set[str]:
    """Os nomes de campos e métodos que alguém escreveu, sem os que o compilador cria."""
    return {
        m.nome
        for m in classe.membros
        if not m.acesso & SINTETICO and not DO_COMPILADOR.match(m.nome)
    }


def licencas(conteudo: str, do_projeto: str) -> frozenset[str]:
    """As licenças que os comentários do arquivo dizem ou, sem nenhuma, a do projeto."""
    texto = "\n".join(comentarios(conteudo)).lower()
    achadas = build.restritas(texto) or build.gerais(texto[: build.LIDO])
    return frozenset(_SPDX.get(nome, nome) for nome in achadas) or frozenset({do_projeto})


# ------------------------------------------------------------------------------------ o inventário


def inventariar() -> None:
    if not (FRAMEWORK / "classes.jar").is_file():
        raise SystemExit("ERRO: saida/art/framework ausente: rode scripts/compilar-framework")
    with ThreadPoolExecutor(6) as varios:
        listas = dict(zip(PROJETOS, varios.map(listar, PROJETOS)))
    indice = Indice(listas)

    classes: dict[tuple[str, str], list[tuple[str, ac.Classe]]] = defaultdict(list)
    with zipfile.ZipFile(FRAMEWORK / "classes.jar") as jar:
        for entrada in jar.namelist():
            classe = ac.ler(jar.read(entrada))
            pacote, _, nome = classe.nome.rpartition("/")
            fonte = classe.origem or f"{nome.partition('$')[0]}.java"
            classes[pacote, fonte].append((classe.nome, classe))
    casados = {chave: indice.achar(*chave) for chave in classes}
    conteudos = ler(a for achado in casados.values() if achado for a in achado[1])

    linhas: Counter[tuple[str, ...]] = Counter()
    avisos: dict[str, set[str]] = defaultdict(set)
    por_leitura: list[str] = []
    for (pacote, fonte), do_fonte in classes.items():
        achado = casados[pacote, fonte]
        if achado and achado[0] == FONTE:
            melhor = o_que_tem_os_membros(achado[1], [c for _, c in do_fonte], conteudos)
            achado = (FONTE, [melhor]) if melhor else None
        if achado is None:
            por_leitura.append(f"{pacote}/{fonte}".strip("/"))
            comeco = f"{pacote}/{fonte}".strip("/")
            projeto = next((p for c, p in POR_LEITURA if comeco.startswith(c)), None)
            if projeto is None:
                raise SystemExit(f"ERRO: {comeco}: nenhum projeto do AOSP explica esta classe")
            prova, licenca = LEITURA, frozenset({PROJETOS[projeto][0]})
        else:
            prova, (arquivo, *_) = achado
            projeto = arquivo.projeto
            conteudo = conteudos[arquivo].decode("utf-8", "replace")
            licenca = licencas(conteudo, PROJETOS[projeto][0])
            for aviso in avisos_proprios(conteudo):
                avisos[aviso].add(f"{projeto}/{arquivo.caminho}")
        chave = ("framework.jar", pacote or "-", projeto, " AND ".join(sorted(licenca)), prova)
        linhas[chave] += len(do_fonte)
    linhas += _recursos(listas["frameworks/base"])
    _gravar(linhas, avisos, listas)

    por_prova: Counter[str] = Counter()
    for (*_, prova), itens in linhas.items():
        por_prova[prova] += itens
    print(f"itens por prova: {dict(por_prova)}")
    print(f"projetos: {len({chave[2] for chave in linhas})}")
    print(f"arquivos sem fonte casado, por leitura: {len(por_leitura)}")
    for nome in sorted(por_leitura):
        print(f"  {nome}")


def o_que_tem_os_membros(
    arquivos: list[Arquivo], classes: list[ac.Classe], conteudos: dict[Arquivo, bytes]
) -> Arquivo | None:
    """Entre arquivos de mesmo nome, o primeiro que tem o nome de todos os membros das classes."""
    membros = set().union(*map(membros_escritos, classes))
    for arquivo in arquivos:
        conteudo = conteudos[arquivo].decode("utf-8", "replace")
        ausentes = membros - set(re.findall(r"\w+", conteudo))
        # O compilador do Kotlin cria os acessores, e o do Java, os três métodos de um record.
        if re.search(r"\brecord \w+", conteudo) or "@DataClass" in conteudo:
            ausentes -= DO_RECORD
        if not ausentes or arquivo.caminho.endswith(".kt"):
            return arquivo
    return None


def _recursos(do_base: list[Arquivo]) -> Counter[tuple[str, ...]]:
    """Os arquivos que não são classe: os do framework.jar, que acompanham o pacote deles, e os do
    framework-res.apk, um a um contra frameworks/base/core/res."""
    linhas: Counter[tuple[str, ...]] = Counter()
    base = "frameworks/base"
    with zipfile.ZipFile(FRAMEWORK / "dex" / "framework.jar") as jar:
        for nome in jar.namelist():
            if nome.endswith(".dex"):
                continue
            projeto, licenca, prova = base, APACHE, GERADO
            if nome == "res/debian.mime.types":
                projeto, licenca, prova = "external/mime-support", DOMINIO_PUBLICO, FONTE
            elif nome.startswith("res/"):
                prova = FONTE
            elif "/phonenumbers/" in nome:
                projeto = "external/libphonenumber"
            pasta = nome.rpartition("/")[0]
            linhas["framework.jar", f"{pasta}/*", projeto, licenca, prova] += 1
    do_core_res = {a.caminho for a in do_base if a.caminho.startswith("core/res/")}
    nomes = {c.rpartition("/")[2] for c in do_core_res if c.startswith("core/res/res/")}
    with zipfile.ZipFile(FRAMEWORK / "framework-res.apk") as apk:
        for nome in apk.namelist():
            pasta, _, arquivo = nome.rpartition("/")
            if pasta.startswith("assets"):
                prova = FONTE if f"core/res/{nome}" in do_core_res else LEITURA
            elif arquivo in nomes:
                prova = FONTE
            else:
                # O aapt2 junta os valores no resources.arsc e corta os desenhos aninhados (`$`).
                aninhado = arquivo.startswith("$") and re.sub(
                    r"^\$+|(?:__\d+)+(?=\.xml$)", "", arquivo
                )
                gerado = not pasta or arquivo.endswith(".arsc") or aninhado in nomes
                prova = GERADO if gerado else LEITURA
            linhas["framework-res.apk", pasta or "-", base, APACHE, prova] += 1
    return linhas


def _gravar(
    linhas: Counter[tuple[str, ...]],
    avisos: dict[str, set[str]],
    listas: dict[str, list[Arquivo]],
) -> None:
    with open(DESTINO / "framework.tsv", "w", encoding="utf-8") as tabela:
        tabela.write("\t".join(CABECALHO) + "\n")
        for (arquivo, pacote, *resto), itens in sorted(linhas.items()):
            tabela.write("\t".join((arquivo, pacote, str(itens), *resto)) + "\n")
    textos = DESTINO / "framework"
    shutil.rmtree(textos, ignore_errors=True)
    textos.mkdir()
    usados = {chave[2] for chave in linhas}
    quais = {
        arquivo
        for projeto in usados & set(PROJETOS)
        for arquivo in listas[projeto]
        if arquivo.caminho in PROJETOS[projeto][1:]
    }
    for arquivo, dados in ler(quais).items():
        destino = textos / f"{arquivo.projeto.replace('/', '_')}.txt"
        destino.write_bytes(dados)
    with open(textos / "cabecalhos.txt", "w", encoding="utf-8") as juntos:
        for aviso, arquivos in sorted(avisos.items(), key=lambda par: min(par[1])):
            exemplo = min(arquivos)
            mais = f" e mais {len(arquivos) - 1}" if len(arquivos) > 1 else ""
            juntos.write(f"{exemplo}{mais}:\n\n{aviso}\n\n{'-' * 72}\n\n")


if __name__ == "__main__":
    inventariar()
