# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes do pacote do Runtime (scripts/empacotar; ADR 0007, ADR 0012): a pasta é autocontida e
relocável.

- Nenhum binário do pacote guarda caminho desta máquina (a raiz do projeto, a pasta do usuário), e
  cada um acha as dependências relativas a quem o carrega (`@rpath`, `@loader_path`) ou no sistema.
- O pacote copiado para outra pasta, num caminho que não é o do build, roda de lá, só com um
  ambiente mínimo (sem variável que aponte para a pasta de build): o conjunto DEX de D0.1 e o
  programa da B.1, que resolve android.app.ActivityThread no framework.
- Tudo está assinado, e os programas têm hardened runtime, como a notarização pede.
- O executável do Lançador é o congelado (ADR 0049): a assinatura de cada app depende dele.
"""

from __future__ import annotations

import hashlib
import json
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_framework_art import PROGRAMA as PROGRAMA_DA_B1
from teste_framework_art import SAIDA_ESPERADA as SAIDA_DA_B1
from teste_framework_art import compilar_programa

RAIZ = Path(__file__).resolve().parent.parent
PACOTE = RAIZ / "saida" / "pacote"
DEX_TESTES = RAIZ / "saida" / "dex-testes"
ORIGEM_DOS_DEX = RAIZ / "apps" / "dex-testes"
CEF = Path("system/bin/cef")
FRAMEWORK_DO_CEF = CEF / "Chromium Embedded Framework.framework"
PRAZO_S = 120
LANCADOR_CONGELADO = RAIZ / "compilacao" / "pacote" / "lancador.sha256"
MH_EXECUTE = 2
MACH_O = (b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe")


def binarios(pasta: Path) -> list[Path]:
    return [
        p
        for p in sorted(pasta.rglob("*"))
        if p.is_file() and not p.is_symlink() and p.read_bytes()[:4] in MACH_O
    ]


def tipo_do_mach_o(binario: Path) -> int:
    with binario.open("rb") as arquivo:
        return struct.unpack("<4I", arquivo.read(16))[3]


def comandos_de_carga(binario: Path) -> list[tuple[str, str]]:
    """(comando, caminho) de LC_RPATH, LC_LOAD_DYLIB e LC_ID_DYLIB do binário."""
    saida = subprocess.run(
        ["otool", "-l", str(binario)], capture_output=True, text=True, check=True
    ).stdout
    comandos, atual = [], None
    for linha in saida.splitlines():
        partes = linha.split()
        if partes[:1] == ["cmd"]:
            atual = partes[1]
        elif partes[:1] in (["path"], ["name"]) and atual in (
            "LC_RPATH",
            "LC_LOAD_DYLIB",
            "LC_ID_DYLIB",
        ):
            comandos.append((atual, partes[1]))
    return comandos


def carga_aceita(binario: Path, comando: str, caminho: str) -> bool:
    """Se o comando de carga de um binário, dado pelo lugar dele no pacote, não depende de onde o
    pacote está. O identificador próprio de uma biblioteca da distribuição do CEF, que vai como ela
    a publica, pode ser relativo à pasta: quem a carrega usa o caminho do arquivo."""
    if caminho.startswith(("@rpath/", "@loader_path", "@executable_path")):
        return True
    if comando == "LC_LOAD_DYLIB":
        return caminho.startswith(("/usr/lib/", "/System/Library/"))
    return comando == "LC_ID_DYLIB" and caminho.startswith("./") and CEF in binario.parents


def executar(pacote: Path, argumentos: list[str]) -> subprocess.CompletedProcess[str]:
    """O lançador do pacote, com o ambiente mínimo de um usuário: sem variável do build."""
    return subprocess.run(
        [str(pacote / "executar"), *argumentos],
        env={"PATH": "/usr/bin:/bin", "TMPDIR": tempfile.gettempdir()},
        capture_output=True,
        text=True,
        timeout=PRAZO_S,
        check=False,
    )


class PacoteDoRuntime(unittest.TestCase):
    def setUp(self) -> None:
        if not (PACOTE / "executar").is_file():
            self.fail(f"{PACOTE} ausente: rode scripts/empacotar")

    def test_nenhum_caminho_desta_maquina_nos_binarios(self) -> None:
        marcas = [str(RAIZ).encode(), str(Path.home()).encode()]
        encontrados = binarios(PACOTE)
        self.assertGreater(len(encontrados), 30)
        for binario in encontrados:
            dados = binario.read_bytes()
            for marca in marcas:
                self.assertFalse(marca in dados, f"{binario.relative_to(PACOTE)} guarda {marca!r}")

    def test_dependencias_relativas_ou_do_sistema(self) -> None:
        for binario in binarios(PACOTE):
            no_pacote = binario.relative_to(PACOTE)
            for comando, caminho in comandos_de_carga(binario):
                self.assertTrue(
                    carga_aceita(no_pacote, comando, caminho), f"{no_pacote}: {comando} {caminho}"
                )

    def test_tudo_assinado_e_os_programas_com_hardened_runtime(self) -> None:
        programas = 0
        for arquivo in [*binarios(PACOTE), PACOTE / FRAMEWORK_DO_CEF]:
            no_pacote = str(arquivo.relative_to(PACOTE))
            conferido = subprocess.run(
                ["codesign", "--verify", "--strict", str(arquivo)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(conferido.returncode, 0, conferido.stderr)
            if arquivo.is_dir() or tipo_do_mach_o(arquivo) != MH_EXECUTE:
                continue
            programas += 1
            dito = subprocess.run(
                ["codesign", "--display", "--verbose", str(arquivo)],
                capture_output=True,
                text=True,
                check=True,
            ).stderr
            self.assertRegex(dito, r"flags=\S*\(\S*\bruntime\b", no_pacote)
            self.assertRegex(dito, r"(?m)^Identifier=apkruntime\.[a-z.-]+$", no_pacote)
        self.assertEqual(programas, 9)

    def test_o_lancador_e_o_congelado(self) -> None:
        congelado = LANCADOR_CONGELADO.read_text(encoding="utf-8").strip()
        atual = hashlib.sha256((PACOTE / "system/bin/lancador").read_bytes()).hexdigest()
        self.assertEqual(
            atual,
            congelado,
            "o executável do Lançador mudou. Os apps que já existem ficam com o antigo, e o macOS "
            "trata o refeito com este como outro app (ADR 0049). Volte ao que era, ou leve a troca "
            "ao dono do projeto.",
        )

    def test_o_pacote_diz_a_versao(self) -> None:
        versao = (PACOTE / "versao").read_text(encoding="utf-8")
        self.assertRegex(versao, r"\A\d+\.\d+\.\d+\n\Z")

    def test_so_o_identificador_de_biblioteca_do_cef_e_relativo_a_pasta(self) -> None:
        do_cef, nossa = CEF / "Libraries" / "libx.dylib", Path("system/lib64/libx.dylib")
        self.assertTrue(carga_aceita(do_cef, "LC_ID_DYLIB", "./libx.dylib"))
        self.assertFalse(carga_aceita(nossa, "LC_ID_DYLIB", "./libx.dylib"))
        self.assertFalse(carga_aceita(do_cef, "LC_LOAD_DYLIB", "./liby.dylib"))
        self.assertFalse(carga_aceita(do_cef, "LC_RPATH", "./"))
        for comando in ("LC_ID_DYLIB", "LC_LOAD_DYLIB", "LC_RPATH"):
            self.assertFalse(carga_aceita(do_cef, comando, "/opt/x/libx.dylib"))

    def test_copiado_para_outra_pasta_roda_de_la(self) -> None:
        pasta = Path(tempfile.mkdtemp(prefix="outro-lugar-")).resolve()
        self.addCleanup(shutil.rmtree, pasta)
        copia = pasta / "Runtime do APK"
        subprocess.run(["cp", "-c", "-R", str(PACOTE), str(copia)], check=True)

        manifesto = json.loads((ORIGEM_DOS_DEX / "programas.json").read_text())
        testes = "/data/local/tmp/teste"
        for programa in manifesto["programas"]:
            nome = programa["classe"].rsplit(".", 1)[1]
            with self.subTest(programa=nome):
                raizes = ["--raiz-leitura", f"{testes}={DEX_TESTES}"]
                substituicoes = {
                    "{biblioteca_jni}": f"{testes}/{manifesto['biblioteca_jni']}",
                    "{pasta_vazia}": "/data/local/tmp/vazia",
                }
                originais = programa.get("argumentos", [])
                if "{pasta_vazia}" in originais:
                    vazia = Path(tempfile.mkdtemp(dir=pasta))
                    raizes += ["--raiz", f"/data/local/tmp/vazia={vazia}"]
                argumentos = [substituicoes.get(a, a) for a in originais]
                opcoes = programa.get("opcoes_da_vm", [])
                if not any(o.startswith("-Xmx") for o in opcoes):
                    opcoes = ["-Xmx64m", *opcoes]
                resultado = executar(
                    copia,
                    [
                        *raizes,
                        *opcoes,
                        "-cp",
                        f"{testes}/{manifesto['pacote_dex']}",
                        programa["classe"],
                        *argumentos,
                    ],
                )
                esperado = (ORIGEM_DOS_DEX / "esperado" / f"{nome}.txt").read_text(encoding="utf-8")
                self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
                self.assertEqual(resultado.stdout, esperado, resultado.stderr[-2000:])

        programas = pasta / "programas"
        programas.mkdir()
        dex = compilar_programa(PROGRAMA_DA_B1, programas)
        resultado = executar(
            copia,
            [
                "--raiz-leitura",
                f"{testes}={programas}",
                "--framework",
                "-Xmx64m",
                "-cp",
                f"{testes}/{dex.name}",
                "b1.ResolverActivityThread",
            ],
        )
        self.assertEqual(resultado.returncode, 0, resultado.stderr[-2000:])
        self.assertEqual(resultado.stdout, SAIDA_DA_B1, resultado.stderr[-2000:])


if __name__ == "__main__":
    unittest.main()
