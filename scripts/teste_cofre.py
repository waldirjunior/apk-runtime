# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D5.5 do Degrau 5: o cofre de chaves do Android sobre o Keychain (ADR 0030).

Dentro do Runtime, o AndroidKeyStore do framework faz o que o expo-secure-store pede, contra
services/src/testeNoRuntime/.../TestesDoCofre.kt. De ponta a ponta, com o app aberto pelo Lançador e
sob o sandbox: um valor cifrado sobrevive a fechar e abrir o app e a atualizar o APK, outra
Instalação não o lê nem com os arquivos da primeira, outro Lançador não recebe a chave, nada do
que o app grava tem um segredo, e a remoção apaga a chave do Keychain. O chaveiro é um de teste: o
do usuário não é tocado."""

from __future__ import annotations

import plistlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import apk_de_teste
from chaveiro_de_teste import SENHA, criar_chaveiro, security
from teste_instalador import COMANDO, PACOTE
from teste_janela import APK, RAIZ
from teste_lancador import ComInstalador, runtime_de_teste
from teste_vm_art import executar_art, servicos_no_android

OUTRO_APK = RAIZ / "saida" / "apps" / "hello-jni" / "hello-jni.apk"
OUTRO = "apkruntime.hellojni"
VALOR = "segredo ç 123"
CASOS = 18
PRAZO_S = 90


class NoRuntime(unittest.TestCase):
    def test_o_android_key_store_do_framework(self) -> None:
        servicos, classpath = servicos_no_android()
        with tempfile.TemporaryDirectory() as pasta:
            opcoes = [*servicos, "--raiz", f"/data/local/tmp/cofre={pasta}", "--uid", "10001"]
            programa = ["-cp", classpath, "apkruntime.servicos.TestesDoCofre"]
            r = executar_art(
                [*opcoes, "--framework", "-Xmx128m", *programa, "/data/local/tmp/cofre"], PRAZO_S
            )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr[-6000:])
        linhas = r.stdout.splitlines()
        self.assertEqual(linhas[-1], "cofre de chaves: fim")
        self.assertEqual(sum(linha.startswith("ok ") for linha in linhas), CASOS)


class PeloLancador(ComInstalador):
    def setUp(self) -> None:
        super().setUp()
        self.apk_runtime = runtime_de_teste(self.pasta) / COMANDO.name
        criar_chaveiro(self, self.chaveiro)

    def opcoes(self, pacote: str, *pedido: str) -> list[str]:
        servicos, classpath = servicos_no_android()
        return [
            *("--sem-janela", "--chaveiro", str(self.chaveiro), *servicos, "--", "-cp", classpath),
            *("apkruntime.servicos.RoteiroDoCofre", f"/data/app/{pacote}/base.apk", *pedido),
        ]

    def roteiro(self, pacote: str, *pedido: str) -> str:
        """Abre o app pelo comando do Runtime, que usa o Lançador dele, e devolve o que ele diz."""
        codigo, saida = self.comando("executar", pacote, *self.opcoes(pacote, *pedido))
        self.assertEqual(codigo, 0, saida[-6000:])
        ditos = ("gravado", "segredo em", "lido: ", "sem chave")
        return next((s for s in saida.splitlines() if s.startswith(ditos)), saida[-3000:])

    def nao_abre(self, pacote: str, motivo: str) -> None:
        """O app abre, e o cofre dele diz por que não."""
        codigo, saida = self.comando("executar", pacote, *self.opcoes(pacote, "ler"))
        self.assertNotEqual(codigo, 0)
        self.assertIn("o cofre de chaves não abriu: ", saida)
        self.assertIn(motivo, saida)

    def no_keychain(self, pacote: str) -> bool:
        busca = ("find-generic-password", "-s", f"apkruntime.app.{pacote}")
        return security(*busca, chaveiro=self.chaveiro, check=False).returncode == 0

    def test_o_valor_e_do_app_e_dura_ate_a_remocao(self) -> None:
        self.certo("instalar", APK)
        self.certo("instalar", OUTRO_APK)
        self.assertFalse(self.no_keychain(PACOTE), "a chave nasce na primeira abertura")
        self.assertEqual(self.roteiro(PACOTE, "ler"), "sem chave")
        self.assertEqual(self.roteiro(PACOTE, "gravar", VALOR), "gravado")
        self.assertEqual(self.roteiro(PACOTE, "ler"), f"lido: {VALOR}")
        self.assertTrue(self.no_keychain(PACOTE))
        # A outra Instalação não vê nada, nem com o cofre e o valor cifrado da primeira.
        self.assertEqual(self.roteiro(OUTRO, "ler"), "sem chave")
        for item in ("cofre/chaves.json", "dados/valor-cifrado"):
            shutil.copyfile(self.raiz / PACOTE / item, self.raiz / OUTRO / item)
        copiadas = self.raiz / OUTRO / "cofre/chaves.json"
        antes = copiadas.read_bytes()
        self.nao_abre(OUTRO, "não é a que fez as chaves guardadas do app")
        self.assertEqual(copiadas.read_bytes(), antes)

        nova = apk_de_teste.assinar(
            apk_de_teste.montar(self.pasta, "Outro nome", 2),
            self.pasta / "nova.apk",
            apk_de_teste.chave_de_depuracao(),
        )
        # Um app do Mac com o nome novo: o Lançador muda de nome, e a chave continua dele.
        (self.lancadores / "Outro nome.app/Contents").mkdir(parents=True)
        self.certo("atualizar", PACOTE, nova)
        self.assertTrue((self.lancadores / "Outro nome (Android).app/Contents/MacOS").is_dir())
        self.assertEqual(self.roteiro(PACOTE, "ler"), f"lido: {VALOR}")

        self.certo("remover", PACOTE)
        self.assertFalse(self.no_keychain(PACOTE))
        self.assertTrue(self.no_keychain(OUTRO), "a remoção só apaga o que é do app")
        self.certo("instalar", APK)
        self.assertEqual(self.roteiro(PACOTE, "ler"), "sem chave")

    def test_keychain_trancado_nao_parece_falta_de_chave(self) -> None:
        """O framework diz ao app que a chave não existe quando o serviço falha, e o
        expo-secure-store apagaria o valor. Destrancado, o valor ainda está lá."""
        self.certo("instalar", APK)
        self.assertEqual(self.roteiro(PACOTE, "gravar", VALOR), "gravado")
        security("lock-keychain", chaveiro=self.chaveiro)
        self.nao_abre(PACOTE, "o chaveiro está trancado")
        security("unlock-keychain", "-p", SENHA, chaveiro=self.chaveiro)
        self.assertEqual(self.roteiro(PACOTE, "ler"), f"lido: {VALOR}")

    def test_outro_lancador_nao_recebe_a_chave(self) -> None:
        """O Lançador de outro app, apontado para a Instalação deste. A camada de hospedeiro desliga
        os diálogos da Security antes de pedir o item."""
        self.certo("instalar", APK)
        self.certo("instalar", OUTRO_APK)
        self.assertEqual(self.roteiro(PACOTE, "gravar", VALOR), "gravado")
        outro = self.lancadores / "Hello JNI.app"
        abertura = outro / "Contents/Resources/abertura.plist"
        dele = plistlib.loads(abertura.read_bytes())
        deste = {**dele, "instalacao": str(self.raiz / PACOTE)}
        abertura.write_bytes(plistlib.dumps(deste))
        r = subprocess.run(
            [str(outro / "Contents/MacOS/lancador"), *self.opcoes(PACOTE, "ler")],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=False,
            timeout=PRAZO_S,
        )
        self.assertNotEqual(r.returncode, 0)
        self.assertNotIn(VALOR, r.stdout)
        self.assertIn("o Keychain não entrega a chave mestra a este Lançador", r.stderr)
        self.assertEqual(self.roteiro(PACOTE, "ler"), f"lido: {VALOR}")

    def test_item_posto_antes_da_primeira_chave_nao_vale(self) -> None:
        self.certo("instalar", APK)
        item = ["-s", f"apkruntime.app.{PACOTE}", "-a", "chave-mestra"]
        plantar = ("add-generic-password", "-A", *item, "-l", "plantado", "-w", "x" * 32)
        security(*plantar, chaveiro=self.chaveiro)
        self.assertEqual(self.roteiro(PACOTE, "gravar", VALOR), "gravado")
        achado = security("find-generic-password", *item, chaveiro=self.chaveiro).stdout
        self.assertNotIn("plantado", achado)
        self.assertEqual(self.roteiro(PACOTE, "ler"), f"lido: {VALOR}")

    def test_app_sem_chaves_fica_com_a_mesma_mestra(self) -> None:
        self.certo("instalar", APK)
        busca = ("find-generic-password", "-s", f"apkruntime.app.{PACOTE}")
        criacoes = []
        for _ in range(2):
            self.assertEqual(self.roteiro(PACOTE, "ler"), "sem chave")
            achado = security(*busca, chaveiro=self.chaveiro).stdout
            criacoes.append([s for s in achado.splitlines() if "cdat" in s])
        self.assertTrue(criacoes[0])
        self.assertEqual(criacoes[0], criacoes[1])

    def test_chave_que_sumiu_do_keychain_nao_apaga_o_cofre(self) -> None:
        self.certo("instalar", APK)
        self.assertEqual(self.roteiro(PACOTE, "gravar", VALOR), "gravado")
        guardadas = self.raiz / PACOTE / "cofre/chaves.json"
        antes = guardadas.read_bytes()
        apagar = ("delete-generic-password", "-s", f"apkruntime.app.{PACOTE}")
        security(*apagar, chaveiro=self.chaveiro)
        self.nao_abre(PACOTE, "não está mais no Keychain")
        self.assertFalse(self.no_keychain(PACOTE), "uma chave nova não abriria nada")
        self.assertEqual(guardadas.read_bytes(), antes)


if __name__ == "__main__":
    unittest.main()
