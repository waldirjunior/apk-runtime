# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do que scripts/conferir_versao.py recusa, sobre uma versão pequena, feita na hora, de uma
pessoa inventada. A versão de verdade, assinada e inteira, está em teste_montar_versao.py."""

from __future__ import annotations

import bz2
import getpass
import gzip
import hashlib
import io
import json
import lzma
import os
import plistlib
import re
import shutil
import socket
import subprocess
import sys
import tarfile
import tempfile
import unicodedata
import unittest
import zipfile
import zlib
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import conferir_versao
import preencher_instalar
from conferir_versao import APP, RAIZ, RUNTIME, ErroDeVersao, Pessoal, Versao

NUMERO = "9.9.9"
PASTA = "/Users/" + "fulanodetal"
NOME = "João Fulanes"
NO_PACOTE = {
    "versao": f"{NUMERO}\n".encode(),
    "commit": b"a" * 40 + b"\n",
    "AVISOS.txt": b"avisos\n",
    "apk-runtime": b"#!/bin/sh\nexit 2\n",
    "system/lib/um.jar": b"no lugar de um jar",
}
PROGRAMAS = {"apk-runtime"}


def resumo(dados: bytes) -> str:
    return hashlib.sha256(dados).hexdigest()


def zipado(nome: str, conteudo: bytes) -> bytes:
    """Comprimido, para o conteúdo não aparecer como ele é."""
    guardado = io.BytesIO()
    with zipfile.ZipFile(guardado, "w", zipfile.ZIP_DEFLATED) as aberto:
        aberto.writestr(nome, conteudo * 20)
    return guardado.getvalue()


class ComVersao(unittest.TestCase):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name).resolve()
        self.versao = Versao(self.pasta / "versao", self.pasta / "saida/pacote")
        self.versao.pasta.mkdir()
        self.por_o_pacote(NO_PACOTE)

    def por_o_pacote(self, arquivos: dict[str, bytes]) -> None:
        """O pacote, com o registro dele, e a parte e a lista que saem dele."""
        guardados, itens, registro = [], [], []
        for nome, dados in arquivos.items():
            arquivo = self.versao.pacote / nome
            arquivo.parent.mkdir(parents=True, exist_ok=True)
            arquivo.write_bytes(dados)
            arquivo.chmod(0o755 if nome in PROGRAMAS else 0o644)
            compressor = zlib.compressobj(wbits=-zlib.MAX_WBITS)
            guardados.append(compressor.compress(dados) + compressor.flush())
            marca = "+x" if nome in PROGRAMAS else ""
            registro.append(f"{resumo(dados)}{marca}  {nome}\n")
            item = {"nome": nome, "sha256": resumo(dados), "executavel": nome in PROGRAMAS}
            itens.append({**item, "guardado": len(guardados[-1])})
        self.versao.pacote.with_name("pacote.sha256").write_text("".join(registro), "utf-8")
        self.versao.lista.write_text(
            "assinatura\n" + json.dumps({"partes": [{"nome": "tudo", "arquivos": itens}]}), "utf-8"
        )
        [self.parte] = self.versao.partes()
        (self.versao.pasta / self.parte).write_bytes(b"".join(guardados))


class OVolume(ComVersao):
    """O que há no DMG, montado: aqui, uma pasta com o mesmo desenho."""

    def setUp(self) -> None:
        super().setUp()
        self.volume = self.pasta / "volume"
        self.app = self.volume / APP
        self.runtime = self.volume / RUNTIME
        (self.app / "Contents/MacOS").mkdir(parents=True)
        self.janela = self.app / "Contents/MacOS/janela"
        shutil.copyfile("/usr/bin/true", self.janela)
        self.janela.chmod(0o755)
        shutil.copytree(self.versao.pacote, self.runtime)
        (self.app / "Contents/Resources/icone.icns").write_bytes(b"icone")
        self.por_o_info(NUMERO)
        (self.volume / ".background").mkdir()
        (self.volume / ".background/fundo.tiff").write_bytes(b"fundo")
        (self.volume / ".DS_Store").write_bytes(b"janela")
        (self.volume / "Aplicativos").symlink_to("/Applications")
        self.assinar()
        # Como scripts/gerar-dmg, que guarda o que pôs no DMG.
        sem_o_runtime = shutil.ignore_patterns("Runtime")
        shutil.copytree(self.volume, self.versao.gerado, symlinks=True, ignore=sem_o_runtime)
        self.versao.dmg.write_bytes(b"o DMG")
        self.instalar = self.versao.pasta / "instalar.sh"
        self.certo = preencher_instalar.preencher(self.versao.dmg, self.app)
        self.instalar.write_text(self.certo, "utf-8")

    def por_o_info(self, numero: str) -> None:
        info = plistlib.loads((RAIZ / "compilacao/dmg/Info.plist").read_bytes())
        info |= {"CFBundleShortVersionString": numero, "CFBundleVersion": numero}
        (self.app / "Contents/Info.plist").write_bytes(plistlib.dumps(info))

    def assinar(self) -> None:
        comando = ["codesign", "--force", "--sign", "-", str(self.app)]
        subprocess.run(comando, check=True, capture_output=True)

    def recusado(self, motivo: str) -> None:
        with self.assertRaisesRegex(ErroDeVersao, motivo):
            conferir_versao.conferir_o_volume(self.versao, self.volume)

    def test_o_certo_passa(self) -> None:
        conferir_versao.conferir_o_volume(self.versao, self.volume)

    def test_o_instalar_que_nao_e_o_molde_preenchido(self) -> None:
        for de, para in (
            (
                "https://github.com/waldirjunior/apk-runtime/releases",
                "https://github.com/outra/apk-runtime/releases",
            ),
            ("  baixar\n", "  baixar\n  touch /tmp/a-mais\n"),
            ("tamanho_do_app='", "tamanho_do_app='1"),
            ("macos_minimo='14.4'", "macos_minimo='99.9'"),
            ('\n  principal "$@"\n}\n', "\n}\n"),
            ('\n  principal "$@"\n}\n', '\n  principal "$@"\n}\ntouch /tmp/a-mais\n'),
        ):
            with self.subTest(para):
                self.assertEqual(self.certo.count(de), 1)
                self.instalar.write_text(self.certo.replace(de, para), "utf-8")
                self.recusado("^o instalar.sh não é o deste DMG: linha ")

    def test_o_que_falta_sobra_ou_e_de_outro_tipo(self) -> None:
        a_mais = self.runtime / "link"
        for mudar, desfazer, motivo in (
            (lambda: self.guardar(self.janela), self.devolver, "MacOS/janela: falta"),
            (
                lambda: (self.volume / "notas.txt").write_text("minhas"),
                (self.volume / "notas.txt").unlink,
                "notas.txt: há arquivo a mais",
            ),
            (
                (self.volume / "vazia").mkdir,
                (self.volume / "vazia").rmdir,
                "vazia: há pasta a mais",
            ),
            (
                lambda: a_mais.symlink_to("/tmp"),
                a_mais.unlink,
                "Runtime/link: há atalho para /tmp a mais",
            ),
            (
                lambda: (self.runtime / "apk-runtime").chmod(0o644),
                lambda: (self.runtime / "apk-runtime").chmod(0o755),
                "apk-runtime: é arquivo, e não programa",
            ),
            (
                lambda: (self.runtime / "commit").chmod(0o755),
                lambda: (self.runtime / "commit").chmod(0o644),
                "commit: é programa, e não arquivo",
            ),
        ):
            with self.subTest(motivo):
                mudar()
                self.recusado(motivo)
                desfazer()
        conferir_versao.conferir_o_volume(self.versao, self.volume)
        (self.volume / "Aplicativos").unlink()
        (self.volume / "Aplicativos").symlink_to("/tmp")
        self.recusado("Aplicativos: é atalho para /tmp, e não atalho para /Applications")

    def guardar(self, arquivo: Path) -> None:
        self.guardado = (arquivo.rename(self.pasta / "guardado"), arquivo)

    def devolver(self) -> None:
        guardado, arquivo = self.guardado
        guardado.rename(arquivo)

    def test_o_runtime_de_outro_pacote(self) -> None:
        (self.runtime / "commit").write_bytes(b"b" * 40 + b"\n")
        self.assinar()
        self.recusado("^o Runtime no DMG não é o do pacote: commit$")

    def test_a_assinatura_que_nao_confere(self) -> None:
        (self.app / "Contents/Resources/icone.icns").write_bytes(b"outro")
        self.recusado("^a assinatura do app no DMG não confere: ")

    def test_o_que_nao_e_do_gerar_dmg_mesmo_assinado(self) -> None:
        for nome in (
            f"{APP}/Contents/MacOS/janela",
            f"{APP}/Contents/Resources/icone.icns",
            ".background/fundo.tiff",
            ".DS_Store",
        ):
            with self.subTest(nome):
                certo = (self.volume / nome).read_bytes()
                outro = Path("/usr/bin/false").read_bytes() if nome.endswith("janela") else b"outro"
                (self.volume / nome).write_bytes(outro)
                self.assinar()
                self.recusado("^no DMG, .* não é o que scripts/gerar-dmg fez$")
                (self.volume / nome).write_bytes(certo)
        self.assinar()
        conferir_versao.conferir_o_volume(self.versao, self.volume)

    def test_o_app_que_diz_outro_numero(self) -> None:
        self.por_o_info("1.0.0")
        self.assinar()
        self.recusado("^o Info.plist do app no DMG não é o desta versão$")


class ODadoPessoal(ComVersao):
    dmg_sem_nada: bytes

    @classmethod
    def setUpClass(cls) -> None:
        with tempfile.TemporaryDirectory() as pasta:
            cls.dmg_sem_nada = cls.fazer_dmg(Path(pasta) / "um.dmg", "nada").read_bytes()

    def setUp(self) -> None:
        super().setUp()
        for nome in ("instalar.sh", "AVISOS.txt"):
            (self.versao.pasta / nome).write_bytes(b"nada")
        self.por_os_fontes(b"nada")
        self.versao.dmg.write_bytes(self.dmg_sem_nada)
        self.pessoal = Pessoal(
            sorted(conferir_versao.formas(PASTA) | conferir_versao.formas(NOME)), []
        )

    def por_os_fontes(self, conteudo: bytes) -> None:
        for fonte in self.versao.fontes:
            with tarfile.open(fonte, "w:xz") as tar:
                item = tarfile.TarInfo("pasta/arquivo")
                item.size = len(conteudo)
                tar.addfile(item, io.BytesIO(conteudo))

    @staticmethod
    def fazer_dmg(dmg: Path, nome: str) -> Path:
        """Um DMG com um arquivo com esse nome."""
        with tempfile.TemporaryDirectory() as pasta:
            (Path(pasta) / nome).write_text("nada", "utf-8")
            criar = ["hdiutil", "create", "-quiet", "-ov", "-fs", "HFS+", "-format", "UDZO"]
            volume = ["-volname", "Teste do APK Runtime", "-srcfolder", pasta]
            subprocess.run([*criar, *volume, str(dmg)], check=True)
        return dmg

    def procurar(self) -> None:
        conferir_versao.conferir_o_dado_pessoal(self.versao, self.pessoal)

    def achado(self, onde: str) -> None:
        with self.assertRaisesRegex(ErroDeVersao, f"^{re.escape(onde)} tem dado pessoal"):
            self.procurar()

    def test_sem_nenhum_passa(self) -> None:
        self.procurar()
        self.assertEqual(self.pessoal.faltou, [])

    def test_nas_partes_descomprimidas_e_nos_zips_delas(self) -> None:
        dentro = zipado("classes.dex", PASTA.encode())
        for conteudo, onde in (
            (PASTA.encode(), ""),
            (dentro, "/classes.dex"),
            (zipado("base.apk", dentro), "/base.apk/classes.dex"),
            (zipado("a.zip", zipado(f"{PASTA}/a", b"x")), "/a.zip"),
        ):
            with self.subTest(onde):
                self.por_o_pacote({**NO_PACOTE, "system/lib/um.jar": conteudo})
                self.achado(f"{self.parte}/system/lib/um.jar{onde}")

    def test_num_zip_dos_fontes(self) -> None:
        self.por_os_fontes(zipado("de dentro", PASTA.encode()))
        self.achado(f"{self.versao.fontes[0].name}/pasta/arquivo/de dentro")

    def test_num_zip_com_outra_coisa_antes(self) -> None:
        self.por_os_fontes(b"#!/bin/sh\n" + zipado("de dentro", PASTA.encode()))
        self.achado(f"{self.versao.fontes[0].name}/pasta/arquivo/de dentro")

    def test_o_comprimido_que_nao_e_aberto_e_dito(self) -> None:
        for tipo, comprimir in (
            (".gz", gzip.compress),
            (".xz", lzma.compress),
            (".bz2", bz2.compress),
        ):
            with self.subTest(tipo):
                self.pessoal.faltou.clear()
                comprimido = comprimir(b"dentro")
                self.por_o_pacote(
                    {**NO_PACOTE, "system/lib/um.jar": zipado("a", b"x"), "outro": comprimido}
                )
                self.por_os_fontes(comprimido)
                self.procurar()
                self.assertEqual(
                    self.pessoal.faltou,
                    [
                        f"o que há em {onde}, que é um {tipo}"
                        for onde in (
                            f"{self.parte}/outro",
                            *(f"{fonte.name}/pasta/arquivo" for fonte in self.versao.fontes),
                        )
                    ],
                )

    def test_um_link_num_fonte(self) -> None:
        for tipo in (tarfile.SYMTYPE, tarfile.LNKTYPE):
            with self.subTest(tipo):
                with tarfile.open(self.versao.fontes[0], "w:xz") as tar:
                    item = tarfile.TarInfo("alvo")
                    tar.addfile(item, io.BytesIO())
                    link = tarfile.TarInfo("link")
                    link.type, link.linkname = tipo, "alvo"
                    tar.addfile(link)
                self.procurar()

    def test_com_acento_em_todas_as_formas(self) -> None:
        for nome in (NOME, NOME.upper(), NOME.lower()):
            for forma in ("NFC", "NFD"):
                for codigo in ("utf-8", "utf-16-le", "utf-16-be"):
                    with self.subTest((nome, forma, codigo)):
                        escrito = unicodedata.normalize(forma, nome).encode(codigo)
                        dados = [b"\xff" + escrito + b"\xff"]
                        self.assertIsNotNone(conferir_versao.achar(dados, self.pessoal.da_conta))
        # O HFS+ separa o acento da letra nos nomes.
        self.fazer_dmg(self.versao.dmg, f"de {NOME}")
        self.achado(self.versao.dmg.name)

    def test_o_zip_que_nao_abre_e_dito(self) -> None:
        inteiro = zipado("a", b"x")
        self.por_o_pacote({**NO_PACOTE, "system/lib/um.jar": inteiro[: len(inteiro) // 2]})
        self.procurar()
        [faltou] = self.pessoal.faltou
        self.assertIn(f"o que há em {self.parte}/system/lib/um.jar, que não abre", faltou)

    def test_a_parte_que_nao_e_a_da_lista(self) -> None:
        parte = self.versao.pasta / self.parte
        certa = parte.read_bytes()
        parte.write_bytes(certa + b"a mais")
        with self.assertRaisesRegex(ErroDeVersao, "tem mais do que a lista diz"):
            self.procurar()
        self.por_o_pacote({**NO_PACOTE, "commit": b"b" * 40 + b"\n"})
        outra = parte.read_bytes()
        self.por_o_pacote(NO_PACOTE)
        parte.write_bytes(outra)
        with self.assertRaisesRegex(ErroDeVersao, "não tem o commit que a lista diz"):
            self.procurar()

    def test_cortado_entre_dois_pedacos(self) -> None:
        pedacos = [b"aaa Pessoa@exe", b"mplo bbb"]
        self.assertEqual(conferir_versao.achar(pedacos, [b"pessoa@exemplo"]), b"pessoa@exemplo")
        self.assertIsNone(conferir_versao.achar(pedacos, [b"outra"]))


class QuemMontou(unittest.TestCase):
    """O que se procura, tirado de um Mac e de uma configuração do git inventados."""

    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name)
        subprocess.run(["git", "init", "--quiet", str(self.pasta)], check=True)
        self.do_git(".git/config", "")

    def do_git(self, arquivo: str, texto: str) -> None:
        with (self.pasta / arquivo).open("a", encoding="utf-8") as aberto:
            aberto.write(texto)

    def procurado(self, do_mac: str) -> tuple[Pessoal, str]:
        """O que se procura e, para comparar, tudo junto em UTF-8."""
        ambiente = {
            "GIT_CONFIG_GLOBAL": str(self.pasta / "da-conta"),
            "GIT_CONFIG_SYSTEM": "/dev/null",
        }
        with (
            mock.patch.object(conferir_versao, "RAIZ", self.pasta),
            mock.patch.object(socket, "gethostname", lambda: do_mac),
            mock.patch.object(getpass, "getuser", lambda: "fulanodetal"),
            mock.patch.object(Path, "home", classmethod(lambda _: Path(PASTA))),
            mock.patch.object(conferir_versao.conferir_envio, "ajuste", lambda _: ""),
            mock.patch.dict(os.environ, ambiente),
        ):
            pessoal = conferir_versao.o_pessoal()
        return pessoal, "\n".join(t.decode("utf-8", "replace") for t in pessoal.da_conta)

    def test_o_nome_do_mac_com_o_dominio_da_rede_e_sem_ele(self) -> None:
        for do_mac in ("maquina.empresa.com", "maquina.local"):
            with self.subTest(do_mac):
                textos = self.procurado(do_mac)[1].splitlines()
                self.assertIn("maquina", textos)
                self.assertIn(do_mac.removesuffix(".local"), textos)

    def test_o_nome_e_o_email_da_conta_e_os_do_clone(self) -> None:
        self.do_git("da-conta", "[user]\nemail = da@conta.org\nname = Da Conta\n")
        self.do_git(".git/config", "[user]\nemail = do@clone.org\n")
        pessoal, textos = self.procurado("maquina")
        for texto in ("da@conta.org", "do@clone.org", "da conta", PASTA.lower()):
            self.assertIn(texto, textos.splitlines())
        self.assertNotIn("git", "".join(pessoal.faltou))

    def test_o_que_nao_da_para_procurar_e_dito(self) -> None:
        pessoal, textos = self.procurado("mac")
        self.assertEqual(
            pessoal.faltou,
            [
                "o nome do Mac, que tem menos de 4 letras e aparece por acaso",
                "o e-mail do git, que a configuração não diz",
                "o nome do git, que a configuração não diz",
                "os padrões de apkruntime.proibidos, que este clone não tem",
            ],
        )
        self.assertNotIn("mac", textos.splitlines())


class OGuia(ComVersao):
    """Os comandos do guia de publicar, nas duas línguas."""

    guias = tuple(RAIZ / f"docs/{pasta}/publicar-uma-versao.md" for pasta in ("guias", "en/guides"))

    def test_o_comando_que_compara_com_o_indice(self) -> None:
        arquivos = [item for item in self.versao.pasta.iterdir() if item.is_file()]
        resumos = {arquivo.name: resumo(arquivo.read_bytes()) for arquivo in arquivos}
        indice = conferir_versao.indice(self.versao, resumos)
        (self.versao.pasta / "INDICE.txt").write_text(indice, "utf-8")
        for guia in self.guias:
            texto = guia.read_text("utf-8")
            [comando] = re.findall(r"^awk .*INDICE\.txt.*$", texto, re.M)
            # A mesma pasta em que o passo de antes baixa.
            [pasta] = re.findall(r"release download .* --dir (\S+)$", texto, re.M)
            raiz = self.pasta / guia.parent.name
            baixada = raiz / pasta
            shutil.copytree(self.versao.pasta, baixada)

            def comparar(comando: str = comando, raiz: Path = raiz) -> int:
                ambiente = {"PATH": "/usr/bin:/bin", "pasta": str(self.versao.pasta)}
                shell = ["/bin/bash", "-c", comando]
                return subprocess.run(
                    shell, cwd=raiz, env=ambiente, capture_output=True, check=False
                ).returncode

            with self.subTest(guia.parent.name):
                self.assertEqual(comparar(), 0)
                parte = baixada / self.parte
                certa = parte.read_bytes()
                parte.write_bytes(certa + b"x")
                self.assertNotEqual(comparar(), 0)
                parte.unlink()
                self.assertNotEqual(comparar(), 0)
                parte.write_bytes(certa)

    def test_nada_sai_por_outra_conta_nem_sem_conferir_as_notas(self) -> None:
        for guia in self.guias:
            with self.subTest(guia.parent.name):
                texto = guia.read_text("utf-8")
                comandos = re.findall(
                    r"^.*\brelease (?:create|upload|download|edit) .*$", texto, re.M
                )
                self.assertGreaterEqual(len(comandos), 5)
                for comando in comandos:
                    self.assertRegex(comando, r"(?:^|&& )scripts/gh-do-projeto release ")
                [com_notas] = [comando for comando in comandos if "--notes" in comando]
                [notas] = re.findall(r" --notes-file (\S+)", com_notas)
                conferidas = f"python3 scripts/conferir_envio.py --texto {notas} && "
                self.assertTrue(com_notas.startswith(conferidas), com_notas)

    def test_publicar_e_um_bloco_so_dele(self) -> None:
        """Colados juntos, os outros passos chegariam nele também com um arquivo estragado."""
        for guia in self.guias:
            with self.subTest(guia.parent.name):
                blocos = re.findall(r"^```sh\n(.*?)^```$", guia.read_text("utf-8"), re.M | re.S)
                [publicar] = [bloco for bloco in blocos if "--draft=false" in bloco]
                comandos = [linha for linha in publicar.splitlines() if not linha.startswith("#")]
                self.assertEqual(len(comandos), 1)


if __name__ == "__main__":
    unittest.main()
