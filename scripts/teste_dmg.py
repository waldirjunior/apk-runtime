# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do arquivo para baixar (meta DI.9 do Degrau I, ADR 0049): o DMG de scripts/gerar-dmg,
do que a pessoa vê nele até um app aberto pelo Runtime que veio dentro.

O volume é montado com -nobrowse numa pasta temporária, fora de /Volumes, e desmontado no fim,
também quando o teste falha. HOME, Runtimes, Instalações, Lançadores e chaveiro são temporários. A
janela é a do pacote, aberta pelo programa compilado para os testes, que não aparece e não toma o
foco (scripts/teste_painel.py).

O que só uma pessoa vê, numa conta nova do macOS: a pergunta do Gatekeeper, o "Abrir Mesmo Assim"
dos Ajustes, a cópia escondida de onde o macOS abre um app que ninguém arrastou e o DMG aberto no
Finder."""

from __future__ import annotations

import ctypes
import hashlib
import os
import plistlib
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import dono_do_dmg
import pasta_do_dmg
from teste_instalador import COMANDO, PACOTE
from teste_janela import APK, RAIZ, pids_do_grupo
from teste_lancador import trocar_lancador
from teste_painel import FOTOS, NOME, ComJanela, JanelaDeTeste, Tela
from teste_runtime import sem_preparo

DMGS = RAIZ / "saida" / "dmg"
DESENHAR = DMGS / "desenhar"
QUARENTENA = "com.apple.quarantine"
MARCA = "0083;00000000;Teste;00000000-0000-0000-0000-000000000000"
PRAZO_DA_PRIMEIRA_S = 180
VAZIA = "Nenhum app instalado"
FORA_DO_LUGAR = "arraste-o para a pasta Aplicativos"
ICONE_DE_APLICATIVOS = (
    "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/ApplicationsFolderIcon.icns"
)

SERVICOS = pasta_do_dmg.SERVICOS
SERVICOS.PtrToHand.argtypes = [ctypes.c_char_p, ctypes.c_void_p, ctypes.c_long]
SERVICOS.FSResolveAliasWithMountFlags.argtypes = [*[ctypes.c_void_p] * 4, ctypes.c_ulong]
SERVICOS.FSRefMakePath.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_uint32]
SEM_PERGUNTAR = 1  # kResolveAliasFileNoUI


def o_dmg() -> Path:
    achados = sorted(DMGS.glob("*.dmg"))
    if len(achados) != 1:
        raise AssertionError(f"{DMGS}: falta o DMG, rode scripts/gerar-dmg")
    return achados[0]


def montar_o_dmg(caso: unittest.TestCase, pasta: Path) -> Path:
    """Cada teste monta um clone: o macOS não monta o mesmo arquivo duas vezes ao mesmo tempo."""
    clone = pasta / "baixado.dmg"
    subprocess.run(["cp", "-c", str(o_dmg()), str(clone)], check=True)
    return montar(caso, clone, pasta / "volume", "-readonly", "-noverify")


def montar(caso: unittest.TestCase, imagem: Path, ponto: Path, *opcoes: str) -> Path:
    """Monta sem aparecer no Finder e desmonta quando o teste acabar, como quer que ele acabe."""
    ponto.mkdir(parents=True, exist_ok=True)
    comando = ["hdiutil", "attach", "-nobrowse", "-noautoopen", *opcoes]
    comando += ["-mountpoint", str(ponto), str(imagem)]
    subprocess.run(comando, stdout=subprocess.DEVNULL, check=True)
    caso.addCleanup(desmontar, ponto)
    return ponto


def desmontar(ponto: Path) -> None:
    for forcado in ([], ["-force"]):
        if not os.path.ismount(ponto):
            return
        subprocess.run(["hdiutil", "detach", "-quiet", *forcado, str(ponto)], check=False)
    if os.path.ismount(ponto):
        raise AssertionError(f"{ponto} continua montado")


def resolver(alias: bytes) -> Path:
    alca = ctypes.c_void_p()
    referencia, mudou = (ctypes.c_ubyte * 80)(), ctypes.c_ubyte()
    erro = SERVICOS.PtrToHand(alias, ctypes.byref(alca), len(alias))
    erro = erro or SERVICOS.FSResolveAliasWithMountFlags(
        None, alca, referencia, ctypes.byref(mudou), SEM_PERGUNTAR
    )
    caminho = ctypes.create_string_buffer(1024)
    erro = erro or SERVICOS.FSRefMakePath(referencia, caminho, len(caminho))
    if erro:
        raise AssertionError(f"o alias não leva a arquivo nenhum (erro {erro})")
    return Path(os.fsdecode(caminho.value))


def marcados(pasta: Path) -> list[str]:
    saida = subprocess.run(
        ["xattr", "-r", "-l", str(pasta)],
        capture_output=True,
        text=True,
        errors="replace",
        check=True,
    ).stdout
    return [linha for linha in saida.splitlines() if QUARENTENA in linha]


class OArquivo(unittest.TestCase):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name).resolve()
        self.volume = montar_o_dmg(self, self.pasta)
        self.app = self.volume / pasta_do_dmg.APP

    def test_o_que_a_pessoa_ve_ao_abrir_o_dmg(self) -> None:
        a_vista = {p.name for p in self.volume.iterdir() if not p.name.startswith(".")}
        self.assertEqual(a_vista, {pasta_do_dmg.APP, pasta_do_dmg.DESTINO})
        self.assertEqual(os.readlink(self.volume / pasta_do_dmg.DESTINO), "/Applications")

        cru = (self.volume / ".DS_Store").read_bytes()
        for meu in (Path.home().name, str(RAIZ), "Macintosh HD", "/private/"):
            for codificado in (meu.encode(), meu.encode("utf-16-be")):
                self.assertNotIn(codificado, cru, "o .DS_Store guarda algo desta máquina")
        lido = pasta_do_dmg.ler(cru)
        for nome, centro in pasta_do_dmg.CENTROS.items():
            lugar = lido[nome, "Iloc"]
            achado = (int.from_bytes(lugar[:4], "big"), int.from_bytes(lugar[4:8], "big"))
            self.assertEqual(achado, centro)
        janela = plistlib.loads(lido[".", "bwsp"])
        self.assertFalse(janela["ShowToolbar"] or janela["ShowSidebar"])
        icones = plistlib.loads(lido[".", "icvp"])
        self.assertEqual(icones["backgroundType"], 2)
        # Aqui o volume está noutro lugar que não o de quando o alias foi feito. Com outro teste ao
        # mesmo tempo, há mais de um volume igual, e serve o fundo de qualquer um.
        fundo = resolver(icones["backgroundImageAlias"])
        self.assertEqual(fundo.parts[-3:], (self.volume / pasta_do_dmg.FUNDO).parts[-3:])
        self.montagem(lido, icones)

    def montagem(self, lido: dict[tuple[str, str], bytes], icones: dict[str, object]) -> None:
        """A janela do Finder refeita com o que o DMG diz, para olhar. Não é uma foto dela."""
        itens = []
        for nome, icone in (
            (pasta_do_dmg.APP, self.app / "Contents/Resources/icone.icns"),
            (pasta_do_dmg.DESTINO, ICONE_DE_APLICATIVOS),
        ):
            lugar = lido[nome, "Iloc"]
            centro = [str(int.from_bytes(lugar[i : i + 4], "big")) for i in (0, 4)]
            itens += [str(icone), *centro, nome.removesuffix(".app")]
        FOTOS.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            [
                *(str(DESENHAR), "montagem", str(FOTOS / "dmg.png")),
                *(str(self.volume / pasta_do_dmg.FUNDO), str(icones["iconSize"])),
                *(pasta_do_dmg.VOLUME, *itens),
            ],
            check=True,
        )

    def test_nao_leva_a_conta_de_quem_o_gerou(self) -> None:
        """No volume cru, que quem o baixa pode ler. Montado, o macOS mostra outro dono."""
        imagem = self.pasta / "cru.dmg"
        subprocess.run(["cp", "-c", str(o_dmg()), str(imagem)], check=True)
        with dono_do_dmg.disco(imagem, "-readonly", "-noverify") as volume:
            with volume.open("rb") as aberto:
                donos = list(dono_do_dmg.Volume(aberto).donos())
            self.assertGreater(len(donos), 100)
            for dono in donos:
                self.assertNotEqual(dono.uid, os.getuid())
                self.assertNotEqual(dono.gid, os.getgid())
            self.assertEqual(dono_do_dmg.marcas_em(volume), [])

    def test_o_app_e_o_do_pacote_assinado_por_inteiro(self) -> None:
        subprocess.run(["codesign", "--verify", "--strict", str(o_dmg())], check=True)
        conferido = subprocess.run(
            ["codesign", "--verify", "--strict", "--deep", str(self.app)],
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(conferido.returncode, 0, conferido.stderr)
        dito = subprocess.run(
            ["codesign", "--display", "--verbose", str(self.app)],
            capture_output=True,
            text=True,
            check=True,
        ).stderr
        self.assertRegex(dito, r"flags=\S*\(\S*\bruntime\b")
        info = plistlib.loads((self.app / "Contents/Info.plist").read_bytes())
        runtime = self.app / "Contents/Resources/Runtime"
        self.assertEqual(
            info["CFBundleShortVersionString"], (runtime / "versao").read_text("utf-8").strip()
        )
        self.assertEqual(
            (runtime / "commit").read_bytes(), (COMANDO.parent / "commit").read_bytes()
        )
        congelado = (RAIZ / "compilacao/pacote/lancador.sha256").read_text("utf-8").strip()
        lancador = (runtime / "system/bin/lancador").read_bytes()
        self.assertEqual(hashlib.sha256(lancador).hexdigest(), congelado)


class PrimeiraAbertura(ComJanela):
    def setUp(self) -> None:
        super().setUp()
        self.volume = montar_o_dmg(self, self.pasta)
        self.do_dmg = self.volume / pasta_do_dmg.APP
        self.atual = self.runtimes / "atual"

    def arrastar(self) -> Path:
        """O app copiado para uma pasta de Aplicativos, com o programa e o Lançador dos testes."""
        aplicativos = self.pasta / "Aplicativos"
        aplicativos.mkdir()
        subprocess.run(["cp", "-R", str(self.do_dmg), str(aplicativos)], check=True)
        app = aplicativos / pasta_do_dmg.APP
        shutil.copy2(self.programa, app / "Contents/MacOS/janela")
        self.runtime = app / "Contents/Resources/Runtime"
        trocar_lancador(self.runtime)
        self.apk_runtime = self.runtime / COMANDO.name
        return app / "Contents/MacOS/janela"

    def numerar(self, runtime: Path, numero: str) -> None:
        (runtime / "versao").write_text(f"{numero}\n", encoding="utf-8")

    def em_vigor(self) -> str:
        return (self.atual / "versao").read_text(encoding="utf-8").strip()

    def pronta(self, janela: JanelaDeTeste, texto: str = VAZIA) -> Tela:
        limite = time.monotonic() + PRAZO_DA_PRIMEIRA_S
        while not (tela := janela.ler()).diz(texto):
            self.assertLess(time.monotonic(), limite, f"{texto}: {tela.textos()}")
            time.sleep(0.1)
        return tela

    def fechar(self, janela: JanelaDeTeste) -> None:
        janela.processo.stdin.write("fechar\n")
        janela.processo.stdin.flush()
        self.assertEqual(janela.processo.wait(timeout=30), 0)
        self.assertEqual(pids_do_grupo(janela.processo.pid), set())

    def test_do_dmg_ao_app_aberto(self) -> None:
        programa = self.arrastar()
        # Como a cópia de um DMG que o navegador baixou. O que o teste executa ou carrega de dentro
        # do app fica sem a marca: rodá-lo com ela, sem a pessoa ter deixado, abriria o aviso do
        # macOS na tela.
        subprocess.run(["xattr", "-r", "-w", QUARENTENA, MARCA, str(self.runtime)], check=True)
        for executado in ("system/lib64/libjanela.dylib", COMANDO.name):
            subprocess.run(["xattr", "-d", QUARENTENA, str(self.runtime / executado)], check=True)
        self.assertGreater(len(marcados(self.runtime)), 50)

        janela = JanelaDeTeste(self, programa)
        tela = janela.esperar(lambda t: t.diz("Preparando o APK Runtime"), "o preparo à vista")
        self.assertFalse(tela.ligado("Escolher APK…"))
        self.assertFalse(tela.diz(FORA_DO_LUGAR))
        self.assertFalse(janela.fazer(f"arrastar {APK}"))
        janela.fotografar("6-preparo")
        self.pronta(janela)
        self.assertEqual(janela.fazer("anuncios")[0], "Preparando o APK Runtime")
        self.assertEqual(marcados(self.atual.resolve()), [])
        self.assertEqual(self.em_vigor(), (self.runtime / "versao").read_text("utf-8").strip())

        # O app instalado e aberto sai do Runtime instalado, e não do que está dentro do .app.
        self.assertTrue(janela.fazer(f"arrastar {APK}"))
        janela.esperar(lambda t: t.ligado("Instalar"), "a folha do APK")
        janela.fazer("clicar Instalar")
        janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "o app na lista")
        abertura = self.lancadores / f"{NOME}.app/Contents/Resources/abertura.plist"
        self.assertIn(str(self.atual).encode(), abertura.read_bytes())
        self.abrir_o_app(janela, f"clicar Abrir {NOME}")
        self.fechar(janela)

        # Da segunda vez não há o que preparar, e o que há dentro do .app nem é preciso.
        shutil.rmtree(self.runtime / "system/lib64")
        janela = JanelaDeTeste(self, programa)
        janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "a lista, sem preparo")
        self.assertEqual(janela.fazer("anuncios"), [])
        self.assertEqual(self.certo("listar"), f"{PACOTE}\t1.0\t{NOME}\n")

    def test_aberto_direto_do_dmg_ele_pede_para_ser_arrastado_e_funciona(self) -> None:
        # O programa de teste fica fora do volume, que não aceita escrita, e o Runtime é o de lá.
        ao_lado = self.programa.parent / "Runtime"
        ao_lado.symlink_to(self.do_dmg / "Contents/Resources/Runtime")
        janela = JanelaDeTeste(self, self.programa)
        self.assertTrue(self.pronta(janela).diz(FORA_DO_LUGAR))
        janela.fotografar("7-fora-do-lugar")
        janela.fazer("clicar Fechar")
        janela.esperar(lambda t: not t.diz(FORA_DO_LUGAR), "o recado fechado")
        self.fechar(janela)
        # O Runtime instalado não depende do volume.
        desmontar(self.volume)
        ao_lado.unlink()
        janela = JanelaDeTeste(self, self.programa)
        janela.esperar(lambda t: t.diz(VAZIA), "a lista, sem o DMG")

    def test_o_runtime_que_ja_havia(self) -> None:
        programa = self.arrastar()
        sem_preparo(self.runtime)
        self.numerar(self.runtime, "0.9.0")
        self.fechar(self.aberta(programa))
        self.assertEqual(self.em_vigor(), "0.9.0")

        # Um mais novo que o do app fica onde está.
        self.numerar(self.atual, "0.10.0")
        janela = self.aberta(programa)
        self.assertEqual(janela.fazer("anuncios"), [])
        self.fechar(janela)
        self.assertEqual(self.em_vigor(), "0.10.0")

        # Sem um pedaço, ou sem nada, ele volta a ser instalado, com o andamento à vista.
        for item in ("system/lib64/libjanela.dylib", "system/framework/framework.jar"):
            (self.atual / item).unlink()
            janela = self.aberta(programa)
            self.assertIn("Consertando o APK Runtime", janela.fazer("anuncios"))
            self.fechar(janela)
            self.assertTrue((self.atual / item).is_file())
            self.assertEqual(self.em_vigor(), "0.9.0")
        shutil.rmtree(self.atual.resolve())
        janela = self.aberta(programa)
        self.assertIn("Preparando o APK Runtime", janela.fazer("anuncios"))
        self.fechar(janela)

        # O de um app mais novo entra no lugar, e o de antes fica guardado para voltar.
        self.numerar(self.runtime, "0.11.0")
        janela = self.aberta(programa)
        self.assertIn("Atualizando o APK Runtime", janela.fazer("anuncios"))
        self.fechar(janela)
        self.assertEqual(self.em_vigor(), "0.11.0")
        self.certo("--runtimes", self.runtimes, "runtime", "voltar")
        self.assertEqual(self.em_vigor(), "0.9.0")
        janela = self.aberta(programa)
        self.assertEqual(janela.fazer("anuncios"), [])
        self.assertEqual(self.em_vigor(), "0.9.0")

    def aberta(self, programa: Path) -> JanelaDeTeste:
        janela = JanelaDeTeste(self, programa)
        self.pronta(janela)
        return janela

    def test_interrompida_no_meio_ela_recomeca(self) -> None:
        programa = self.arrastar()
        sem_preparo(self.runtime)
        janela = JanelaDeTeste(self, programa)
        limite = time.monotonic() + PRAZO_DA_PRIMEIRA_S
        while not self.pela_metade():
            self.assertLess(time.monotonic(), limite, "a cópia não começou")
            time.sleep(0.002)
        os.kill(janela.processo.pid, signal.SIGKILL)
        janela.processo.wait(timeout=30)
        self.assertFalse(self.atual.exists(), "a cópia acabou antes de ser interrompida")
        self.assertTrue(self.pela_metade())
        self.fechar(self.aberta(programa))
        self.assertTrue(self.atual.is_dir())
        self.assertEqual(self.pela_metade(), [])

    def pela_metade(self) -> list[Path]:
        return list(self.runtimes.glob(".temporaria-*"))

    def test_disco_cheio(self) -> None:
        programa = self.arrastar()
        sem_preparo(self.runtime)
        imagem = self.pasta / "disco.sparseimage"
        subprocess.run(
            [
                *("hdiutil", "create", "-quiet", "-type", "SPARSE", "-fs", "APFS"),
                *("-size", "900m", "-volname", "Teste do APK Runtime", str(imagem)),
            ],
            check=True,
        )
        montar(self, imagem, self.runtimes)
        ocupa = self.runtimes / "ocupa"
        subprocess.run(["mkfile", "600m", str(ocupa)], check=True)
        janela = JanelaDeTeste(self, programa)
        tela = self.pronta(janela, "O APK Runtime não ficou pronto")
        motivo = next(t for t in tela.textos() if "disco" in t)
        dito = r"^Falta espaço no disco: .* ocupa \d+ MB; libere espaço e tente de novo\.$"
        self.assertRegex(motivo, dito)
        self.assertFalse(tela.ligado("Escolher APK…"))
        self.assertFalse(self.atual.exists())
        self.assertEqual(self.pela_metade(), [])
        janela.fotografar("8-disco-cheio")
        ocupa.unlink()
        janela.fazer("clicar Tentar de novo")
        self.pronta(janela)
        self.assertTrue(self.atual.is_dir())
        self.fechar(janela)


if __name__ == "__main__":
    unittest.main()
