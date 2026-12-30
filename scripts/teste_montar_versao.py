# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste de uma versão montada por inteiro (scripts/montar-versao) e do caminho de quem a recebe: do
instalar.sh dela até o hello-kotlin instalado e aberto.

A versão sai de uma cópia desta árvore, com um commit só dela e uma chave gerada na hora num
chaveiro temporário, e do pacote que está em saida/. O fonte do CEF e o do Chromium são de mentira,
porque o de verdade tem 1 GB. As pastas do Mac e o GitHub são os de teste_instalar_sh.py, e a
janela, a de teste_painel.py."""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import conferir_versao
import juntar_fontes
from chaveiro_de_teste import criar_chaveiro_ate
from conferir_versao import ErroDeVersao, Pessoal, Versao
from teste_dmg import VAZIA, marcados
from teste_instalador import COMANDO, PACOTE
from teste_instalar_sh import ABRIR, APP, PRAZO_S, comecar, ferramenta
from teste_janela import APK, RAIZ
from teste_lancador import trocar_lancador
from teste_origem import Servidor
from teste_painel import NOME, ComJanela, JanelaDeTeste
from teste_versoes import DO_BUILD, PUBLICAR, publicar

# O que a versão refaz. O resto de saida/ e as fontes são os desta árvore.
REFEITOS = {"pacote", "pacote.sha256", "dmg", "versoes", "fontes-do-binario", "fontes-do-cef"}
PRAZO_DE_MONTAR_S = 600
# O fonte da versão leva este arquivo, e por isso o que se procura nos outros não está escrito nele.
DE_MENTIRA = hashlib.sha256(b"fonte").hexdigest().encode()
SO_NO_DMG = b"<key>resources/" + b"runtime/avisos.txt</key>"


def setUpModule() -> None:
    ComVersaoMontada.montar_uma_vez()


class ComVersaoMontada(unittest.TestCase):
    """A mesma versão para todos os testes do módulo, que não a mudam."""

    @classmethod
    def montar_uma_vez(cls) -> None:
        for caminho in (DO_BUILD / "commit", PUBLICAR, APK):
            if not caminho.exists():
                raise AssertionError(f"{caminho} ausente: rode scripts/testar")
        pasta = tempfile.TemporaryDirectory()
        unittest.addModuleCleanup(pasta.cleanup)
        cls.comum = Path(pasta.name).resolve()
        cls.chaveiro_da_chave = cls.comum / "versoes.keychain-db"
        criar_chaveiro_ate(unittest.addModuleCleanup, cls.chaveiro_da_chave)
        cls.arvore = cls.comum / "arvore"
        cls.copiar_a_arvore()
        cls.fazer_o_pacote()
        feito = cls.montar("--primeira")
        if feito.returncode:
            raise AssertionError(feito.stdout[-3000:] + feito.stderr)
        cls.numero = (cls.pacote / "versao").read_text(encoding="utf-8").strip()
        cls.pasta_da_versao = cls.arvore / "saida/versoes" / cls.numero
        cls.versao = Versao(cls.pasta_da_versao, cls.pacote)

    @classmethod
    def copiar_a_arvore(cls) -> None:
        listar = ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"]
        nomes = subprocess.run(listar, cwd=RAIZ, capture_output=True, text=True, check=True).stdout
        for nome in filter(None, nomes.split("\0")):
            if (RAIZ / nome).exists():
                (cls.arvore / nome).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(RAIZ / nome, cls.arvore / nome, follow_symlinks=False)
        (cls.arvore / "saida").mkdir()
        (cls.arvore / "fontes").symlink_to(RAIZ / "fontes")
        for item in (RAIZ / "saida").iterdir():
            if item.name not in REFEITOS:
                (cls.arvore / "saida" / item.name).symlink_to(item)
        cls.por_os_fontes_de_mentira()
        # O build registrou os fontes pelo caminho inteiro, que é o desta árvore.
        cls.trocar(
            "scripts/licencas_do_pacote.py",
            "        self.raiz, self.pacote = raiz, pacote\n",
            '        raiz = Path(os.environ["DO_BUILD"])\n'
            "        self.raiz, self.pacote = raiz, pacote\n",
        )
        cls.chave = publicar(cls.chaveiro_da_chave, "chave-nova").stdout.strip()
        with (cls.arvore / "compilacao/pacote/chaves-das-versoes").open("a") as chaves:
            chaves.write(f"{cls.chave}\n")
        cls.git("init", "--quiet")
        # O .gitignore espera uma pasta, e aqui ela é uma ligação.
        (cls.arvore / ".git/info/exclude").write_text("/fontes\n", encoding="utf-8")
        cls.git("add", "--all")
        cls.git("commit", "--quiet", "--message", "Uma versão")

    @classmethod
    def por_os_fontes_de_mentira(cls) -> None:
        pasta = cls.arvore / juntar_fontes.BAIXADOS
        pasta.mkdir()
        for nome in (juntar_fontes.nome_do_fonte_do_cef(), juntar_fontes.CHROMIUM.arquivo):
            with tarfile.open(pasta / nome, "w:xz") as tar:
                info = tarfile.TarInfo(f"{nome}/LEIA-ME")
                info.size = len(DE_MENTIRA)
                tar.addfile(info, io.BytesIO(DE_MENTIRA))
        cls.chromium = juntar_fontes.sha256_de(pasta / juntar_fontes.CHROMIUM.arquivo)
        cls.trocar("scripts/juntar_fontes.py", juntar_fontes.CHROMIUM.sha256, cls.chromium)

    @classmethod
    def trocar(cls, nome: str, de: str, para: str) -> None:
        arquivo = cls.arvore / nome
        texto = arquivo.read_text(encoding="utf-8")
        if texto.count(de) != 1:
            raise AssertionError(f"{nome} mudou: {de!r} não está nele uma vez só")
        arquivo.write_text(texto.replace(de, para), encoding="utf-8")

    @classmethod
    def git(cls, *argumentos: str) -> str:
        quem = ("-c", "user.name=Teste", "-c", "user.email=teste@localhost")
        comando = ["git", *quem, "-c", "core.hooksPath=/dev/null", *argumentos]
        return subprocess.run(
            comando, cwd=cls.arvore, capture_output=True, text=True, check=True
        ).stdout

    @classmethod
    def fazer_o_pacote(cls) -> None:
        """O de scripts/empacotar neste commit: só o commit, as chaves e os avisos são outros."""
        cls.pacote = cls.arvore / "saida/pacote"
        subprocess.run(["cp", "-cR", str(DO_BUILD), str(cls.pacote)], check=True)
        chaves = cls.arvore / "compilacao/pacote/chaves-das-versoes"
        shutil.copyfile(chaves, cls.pacote / "chaves-das-versoes")
        (cls.pacote / "commit").write_text(cls.git("rev-parse", "HEAD"), encoding="utf-8")
        # Os avisos dizem de que commit é o fonte.
        licencas = cls.arvore / "scripts/licencas_do_pacote.py"
        subprocess.run([sys.executable, str(licencas), "--gerar"], check=True, env=cls.ambiente())
        publicar(cls.chaveiro_da_chave, "registrar", cls.pacote).check_returncode()

    @classmethod
    def montar(cls, *opcoes: str | Path) -> subprocess.CompletedProcess[str]:
        chaveiro = ("--chaveiro", cls.chaveiro_da_chave, "--sem-perguntar")
        return subprocess.run(
            [str(parte) for parte in (cls.arvore / "scripts/montar-versao", *chaveiro, *opcoes)],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            check=False,
            timeout=PRAZO_DE_MONTAR_S,
            env=cls.ambiente(),
        )

    @classmethod
    def ambiente(cls) -> dict[str, str]:
        return {**os.environ, "DO_BUILD": str(RAIZ)}


class Montada(ComVersaoMontada):
    def test_tem_tudo_o_que_a_pagina_da_versao_leva(self) -> None:
        commit = self.git("rev-parse", "HEAD")[:12]
        comeco = f"APK-Runtime-{self.numero}"
        do_sistema = f"{comeco}-macos-aarch64"
        esperados = {
            "AVISOS.txt",
            "INDICE.txt",
            "instalar.sh",
            f"apk-runtime-fontes-{commit}.tar.xz",
            juntar_fontes.nome_do_fonte_do_cef(),
            juntar_fontes.CHROMIUM.arquivo,
            f"{comeco}.dmg",
            f"{do_sistema}.lista",
            *(f"{do_sistema}-{p}.parte" for p in ("android", "apk-runtime", "art", "chromium")),
        }
        self.assertEqual({item.name for item in self.pasta_da_versao.iterdir()}, esperados)
        self.assertEqual(list((self.arvore / "saida/versoes").glob(".*")), [])

        titulo, vazia, *linhas = (self.pasta_da_versao / "INDICE.txt").read_text().splitlines()
        self.assertEqual(titulo, f"APK Runtime {self.numero}, do commit {self.versao.commit}")
        self.assertEqual(vazia, "")
        ditos = [linha.split() for linha in linhas]
        self.assertEqual({nome for nome, _, _ in ditos}, esperados - {"INDICE.txt"})
        self.assertEqual(ditos[-1][0], f"{do_sistema}.lista", "a lista é a última a subir")
        for nome, tamanho, resumo in ditos:
            dados = (self.pasta_da_versao / nome).read_bytes()
            self.assertEqual((int(tamanho), resumo), (len(dados), self.resumo(dados)), nome)

    def resumo(self, dados: bytes) -> str:
        return hashlib.sha256(dados).hexdigest()

    def test_o_numero_que_nao_passa_do_de_antes_nao_mexe_na_ja_montada(self) -> None:
        """Quem esquece de mudar o número pode apontar a lista da pasta que ia ser refeita."""
        antes = self.montadas()
        for opcoes, motivo in (
            (("--anterior", self.versao.lista), "não passa do da última versão"),
            ((), "falta --anterior LISTA"),
        ):
            with self.subTest(motivo):
                feito = self.montar(*opcoes)
                self.assertNotEqual(feito.returncode, 0)
                self.assertIn(motivo, feito.stderr)
                self.assertEqual(self.montadas(), antes)

    def montadas(self) -> dict[str, int]:
        pasta = self.arvore / "saida/versoes"
        return {str(item): item.stat().st_ino for item in pasta.rglob("*")}


class Conferida(ComVersaoMontada):
    """Cada defeito numa cópia da versão, que por clone não ocupa disco."""

    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.copia = Path(pasta.name) / "versao"
        subprocess.run(["cp", "-cR", str(self.pasta_da_versao), str(self.copia)], check=True)
        certo = juntar_fontes.CHROMIUM
        juntar_fontes.CHROMIUM = juntar_fontes.FonteDoChromium(certo.arquivo, self.chromium, 0)
        self.addCleanup(setattr, juntar_fontes, "CHROMIUM", certo)

    def conferir(self, pessoal: Pessoal | None = None) -> str:
        versao = Versao(self.copia, self.pacote)
        return conferir_versao.conferir(versao, pessoal or conferir_versao.o_pessoal())

    def recusada(self, motivo: str, pessoal: Pessoal | None = None) -> None:
        with self.assertRaisesRegex(ErroDeVersao, motivo):
            self.conferir(pessoal)

    def test_a_que_foi_montada_passa(self) -> None:
        self.assertEqual(self.conferir(), (self.copia / "INDICE.txt").read_text(encoding="utf-8"))

    def test_o_que_falta_e_o_que_sobra(self) -> None:
        for arquivo in sorted(self.copia.iterdir()):
            if arquivo.name != "INDICE.txt":
                with self.subTest(arquivo.name):
                    guardado = arquivo.rename(self.copia.parent / arquivo.name)
                    self.recusada(f"falta: .*{re.escape(arquivo.name)}")
                    guardado.rename(arquivo)
        (self.copia / "notas.txt").write_text("minhas", encoding="utf-8")
        self.recusada("não é desta versão: notas.txt")

    def test_o_que_e_de_outra_versao(self) -> None:
        dmg = self.versao.dmg.name
        [parte] = self.copia.glob("*-art.parte")
        for nome, motivo in (
            (parte.name, "não é o que a lista diz"),
            (dmg, "o instalar.sh não é o deste DMG: linha .*sha256="),
            ("AVISOS.txt", "o AVISOS.txt não é o do pacote"),
            (juntar_fontes.CHROMIUM.arquivo, "o fonte do Chromium não é o que ele publica"),
        ):
            with self.subTest(nome):
                certo = (self.copia / nome).read_bytes()
                (self.copia / nome).write_bytes(certo[:-1] + bytes([certo[-1] ^ 1]))
                self.recusada(motivo)
                (self.copia / nome).write_bytes(certo)

    def test_a_lista_so_vale_como_foi_assinada_e_igual_ao_pacote(self) -> None:
        lista = self.copia / self.versao.lista.name
        assinatura, texto = lista.read_text(encoding="utf-8").split("\n", 1)
        lista.write_text(f"00ff\n{texto}", encoding="utf-8")
        self.recusada("não é uma lista assinada")
        no_dmg = Versao(self.copia, self.pacote).do_pacote()
        for campo, valor in (("sha256", "0" * 64), ("executavel", None)):
            with self.subTest(campo):
                dita = json.loads(texto)
                arquivo = dita["partes"][0]["arquivos"][0]
                arquivo[campo] = not arquivo[campo] if valor is None else valor
                lista.write_text(f"{assinatura}\n{json.dumps(dita)}", encoding="utf-8")
                self.recusada("ou mudou depois")
                # Também assinada, ela tem de ser a deste pacote.
                with self.assertRaisesRegex(ErroDeVersao, "o Runtime na lista não é o do pacote"):
                    conferir_versao.conferir_o_runtime(Versao(self.copia, self.pacote), no_dmg)

    def test_o_dado_pessoal_em_qualquer_lugar(self) -> None:
        """No lugar do dado, um texto que está em cada arquivo e em nenhum dos lidos antes."""
        for texto, onde in (
            (b'"formato": "apk-runtime versao', self.versao.lista.name),
            (b"aplicativos=/applications", "instalar.sh"),
            (b"apache license", "AVISOS.txt"),
            (b"def juntar_do_runtime", self.versao.fontes[0].name),
            (DE_MENTIRA, self.versao.fontes[1].name),
            (SO_NO_DMG, self.versao.dmg.name),
        ):
            with self.subTest(onde):
                motivo = f"^{re.escape(onde)} tem dado pessoal"
                self.recusada(motivo, Pessoal([texto], []))
        self.recusada("^instalar.sh tem dado", Pessoal([], [re.compile(rb"hdiutil att")]))


class OCaminhoInteiro(ComVersaoMontada, ComJanela):
    """O Mac que nunca viu o projeto, da linha ao app aberto."""

    def setUp(self) -> None:
        super().setUp()
        for nome in ("Aplicativos", "tmp"):
            (self.pasta / nome).mkdir()
        ferramenta(self.pasta, "open", ABRIR)
        self.app = self.pasta / "Aplicativos" / APP
        self.atual = self.runtimes / "atual"
        self.servidor = Servidor()
        self.addCleanup(self.servidor.fechar)
        dmg = self.versao.dmg
        self.servidor.responder(f"/{dmg.name}", dmg.read_bytes())

    def rodar_a_linha(self) -> None:
        texto = (self.pasta_da_versao / "instalar.sh").read_text(encoding="utf-8")
        processo = comecar(texto, self.pasta, self.servidor.endereco)
        saida, erro = processo.communicate(timeout=PRAZO_S)
        # O open de mentira deixa um processo no lugar da janela, que o script esperou ver.
        with contextlib.suppress(ProcessLookupError):
            os.killpg(processo.pid, signal.SIGKILL)
        self.assertEqual((processo.returncode, erro), (0, ""), saida)
        self.assertEqual(marcados(self.app), [])
        # A janela que não aparece e o Lançador que aceita as opções dos testes.
        shutil.copy2(self.programa, self.app / "Contents/MacOS/janela")
        trocar_lancador(self.app / "Contents/Resources/Runtime")

    def abrir_a_janela(self, texto: str) -> JanelaDeTeste:
        janela = JanelaDeTeste(self, self.app / "Contents/MacOS/janela")
        limite = time.monotonic() + PRAZO_S
        while not janela.ler().diz(texto):
            self.assertLess(time.monotonic(), limite, texto)
            time.sleep(0.1)
        return janela

    def test_da_linha_ao_hello_kotlin_aberto_e_de_novo_por_cima(self) -> None:
        self.rodar_a_linha()
        janela = self.abrir_a_janela(VAZIA)
        self.assertEqual((self.atual / "commit").read_text("utf-8").strip(), self.versao.commit)
        self.assertTrue(janela.fazer(f"arrastar {APK}"))
        janela.esperar(lambda t: t.ligado("Instalar"), "a folha do APK")
        janela.fazer("clicar Instalar")
        janela.esperar(lambda t: t.ligado(f"Abrir {NOME}"), "o app na lista")
        self.abrir_o_app(janela, f"clicar Abrir {NOME}")
        abertura = self.lancadores / f"{NOME}.app/Contents/Resources/abertura.plist"
        self.assertIn(str(self.atual).encode(), abertura.read_bytes())
        self.assertEqual(marcados(self.pasta), [], "nada tem a quarentena")

        # Com a janela aberta, a linha não troca nada.
        texto = (self.pasta_da_versao / "instalar.sh").read_text(encoding="utf-8")
        processo = comecar(texto, self.pasta, self.servidor.endereco)
        _, erro = processo.communicate(timeout=PRAZO_S)
        self.assertEqual(processo.returncode, 1)
        self.assertIn("O APK Runtime está aberto.", erro)
        self.fechar(janela)

        # De novo por cima: o app instalado, os dados e o Runtime em vigor ficam.
        self.apk_runtime = self.atual / COMANDO.name
        dados = self.raiz / PACOTE / "dados/shared_prefs/hello.xml"
        antes, em_vigor = dados.read_bytes(), self.atual.resolve()
        de_antes = self.app.stat().st_ino
        self.rodar_a_linha()
        self.assertNotEqual(self.app.stat().st_ino, de_antes)
        self.assertEqual((dados.read_bytes(), self.atual.resolve()), (antes, em_vigor))
        self.assertEqual(self.certo("listar"), f"{PACOTE}\t1.0\t{NOME}\n")
        dados.unlink()
        janela = self.abrir_a_janela("Versão 1.0")
        self.abrir_o_app(janela, f"clicar Abrir {NOME}")
        self.fechar(janela)

    def fechar(self, janela: JanelaDeTeste) -> None:
        janela.processo.stdin.write("fechar\n")
        janela.processo.stdin.flush()
        self.assertEqual(janela.processo.wait(timeout=30), 0)


if __name__ == "__main__":
    unittest.main()
