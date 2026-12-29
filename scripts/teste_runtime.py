# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do Runtime instalado num lugar próprio (ADR 0047), com o hello-kotlin de verdade: instalar,
atualizar com o app aberto, voltar, e o que o app faz quando o Runtime dele some.

As Instalações, os Lançadores, os Runtimes e o chaveiro são de uma pasta temporária. O app abre pelo
Lançador, sem janela ou com a janela de teste, que não toma o foco."""

from __future__ import annotations

import os
import plistlib
import re
import shutil
import signal
import subprocess
import sys
import time
import unittest
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import apk_de_teste
from chaveiro_de_teste import criar_chaveiro
from teste_instalador import COMANDO, PACOTE
from teste_janela import APK, pids_do_grupo
from teste_lancador import PRAZO_S, ComInstalador, runtime_de_teste
from teste_vm_art import servicos_no_android

VERSAO = re.compile(r"Runtime ([0-9a-z-]+) ")
SUMIU = "acompanhante: “Hello Kotlin” fechou porque o APK Runtime sumiu. "


def sem_preparo(pacote: Path) -> None:
    """O macOS leva segundos para conferir o código de cada cópia, e só um teste precisa disso."""
    (pacote / "system/bin/preparar-codigo").write_text("#!/bin/sh\n", encoding="utf-8")


class ComRuntimes(ComInstalador):
    def setUp(self) -> None:
        super().setUp()
        # Com espaços no caminho, como o Application Support do usuário.
        self.runtimes = self.pasta / "Application Support/APK Runtime/Runtime"
        self.pacote = self.pasta / "pacote"
        subprocess.run(["cp", "-cR", str(COMANDO.parent), str(self.pacote)], check=True)
        sem_preparo(self.pacote)
        self.apk_runtime = self.pacote / COMANDO.name
        self.app = self.lancadores / "Hello Kotlin.app"

    def comando(self, *argumentos: str | Path) -> tuple[int, str]:
        return super().comando("--runtimes", self.runtimes, *argumentos)

    def outro_build(self, marca: str) -> None:
        """O pacote passa a ser o de outro build do mesmo commit."""
        with (self.pacote / "system/build.prop").open("a", encoding="utf-8") as propriedades:
            propriedades.write(f"# {marca}\n")

    def instalar_runtime(self) -> str:
        achado = VERSAO.search(self.certo("runtime", "instalar"))
        assert achado
        return achado[1]

    def listados(self) -> list[list[str]]:
        return [linha.split("\t") for linha in self.certo("runtime", "listar").splitlines()]

    def abertura(self) -> dict[str, str]:
        return plistlib.loads((self.app / "Contents/Resources/abertura.plist").read_bytes())

    def identidade(self) -> str:
        programa = self.app / "Contents/MacOS/lancador"
        comando = ["codesign", "--display", "--verbose=3", str(programa)]
        r = subprocess.run(comando, capture_output=True, text=True, check=True)
        return next(s for s in r.stderr.splitlines() if s.startswith("CDHash="))

    @contextmanager
    def aberto(self, *opcoes: str) -> Iterator[subprocess.Popen[bytes]]:
        """O app aberto pelo Lançador, com a Activity retomada; morre no fim, se ainda viver."""
        self.log = self.pasta / "log.txt"
        with (
            self.log.open("wb") as saida,
            subprocess.Popen(
                [str(self.app / "Contents/MacOS/lancador"), *(opcoes or ("--sem-janela",))],
                stdin=subprocess.DEVNULL,
                stdout=saida,
                stderr=saida,
                start_new_session=True,
                env={**os.environ, "HOME": str(self.pasta)},
            ) as processo,
        ):
            try:
                self.esperar("a Activity não foi retomada", processo, "Activity.onResume")
                yield processo
            finally:
                if processo.poll() is None:
                    os.killpg(processo.pid, signal.SIGKILL)
        limite = time.monotonic() + 10
        while pids_do_grupo(processo.pid):
            self.assertLess(time.monotonic(), limite, "processo vivo depois do app")
            time.sleep(0.05)

    def esperar(self, falha: str, processo: subprocess.Popen[bytes], texto: str) -> None:
        limite = time.monotonic() + PRAZO_S
        while texto not in self.dito():
            self.assertIsNone(processo.poll(), self.dito()[-3000:])
            self.assertLess(time.monotonic(), limite, f"{falha}: {self.dito()[-3000:]}")
            time.sleep(0.05)

    def dito(self) -> str:
        return self.log.read_text(encoding="utf-8", errors="replace")

    def fechar(self, processo: subprocess.Popen[bytes]) -> None:
        processo.send_signal(signal.SIGTERM)
        self.assertEqual(processo.wait(timeout=PRAZO_S), 0, self.dito()[-3000:])

    def usada_por(self, processo: subprocess.Popen[bytes]) -> set[str]:
        """As versões do Runtime de que o processo tem arquivo aberto ou mapeado."""
        r = subprocess.run(
            ["lsof", "-a", "-p", str(processo.pid), "-Fn"],
            capture_output=True,
            text=True,
            check=False,
        )
        inicio = f"n{self.runtimes}/"
        caminhos = [s.removeprefix(inicio) for s in r.stdout.splitlines() if s.startswith(inicio)]
        return {caminho.split("/")[0] for caminho in caminhos}


class Versoes(ComRuntimes):
    def test_instalar_faz_o_macos_conferir_o_codigo(self) -> None:
        shutil.copy(COMANDO.parent / "system/bin/preparar-codigo", self.pacote / "system/bin")
        saida = self.certo("runtime", "instalar")
        self.assertIn("o macOS está conferindo o Runtime novo", saida)
        self.assertNotIn("o preparo falhou", saida)

    def test_atualizar_com_o_app_aberto_e_voltar(self) -> None:
        primeira = VERSAO.search(self.certo("instalar", APK))
        assert primeira, "o primeiro app instalado instala o Runtime"
        a = primeira[1]
        atual = str(self.runtimes / "atual")
        abertura, identidade = self.abertura(), self.identidade()
        self.assertEqual(abertura["runtime"], atual)

        with self.aberto() as app:
            self.assertEqual(self.usada_por(app), {a})
            self.outro_build("2")
            b = self.instalar_runtime()
            self.assertEqual(
                self.listados(),
                [[b, "em vigor"], [a, "anterior", "em uso"]],
                "troca com ele aberto",
            )
            self.outro_build("3")
            c = self.instalar_runtime()
            esperado = [[c, "em vigor"], [b, "anterior"], [a, "de saída", "em uso"]]
            self.assertEqual(self.listados(), esperado)
            self.assertEqual(self.usada_por(app), {a})
            self.fechar(app)
        self.assertEqual((self.abertura(), self.identidade()), (abertura, identidade))

        self.instalar_runtime()
        self.assertEqual(self.listados(), [[c, "em vigor"], [b, "anterior"]])
        self.assertFalse((self.runtimes / a).exists())
        # O pacote de onde o Runtime veio pode sumir.
        comando = self.runtimes / "atual" / COMANDO.name
        shutil.rmtree(self.pacote)
        self.apk_runtime = comando
        with self.aberto() as app:
            self.assertEqual(self.usada_por(app), {c})
            self.assertIn(f"{b} de volta, no lugar do {c}", self.certo("runtime", "voltar"))
            self.fechar(app)
        with self.aberto() as app:
            self.assertEqual(self.usada_por(app), {b})
            self.fechar(app)

    def test_lancador_do_runtime_de_outra_pasta_passa_para_o_instalado(self) -> None:
        super(ComRuntimes, self).comando("instalar", APK)
        self.assertEqual(self.abertura()["runtime"], str(self.pacote))
        identidade = self.identidade()
        saida = self.certo("runtime", "instalar")
        self.assertIn("passaram a usar o Runtime instalado: 1\n", saida)
        self.assertEqual(self.abertura()["runtime"], str(self.runtimes / "atual"))
        self.assertEqual(self.identidade(), identidade)
        shutil.rmtree(self.pacote)
        with self.aberto() as app:
            self.fechar(app)

    def test_a_chave_do_cofre_abre_com_um_runtime_de_outro_programa_de_lancador(self) -> None:
        shutil.rmtree(self.pacote)
        de_teste = runtime_de_teste(self.pasta)
        de_teste.rename(self.pacote)
        criar_chaveiro(self, self.chaveiro)
        servicos, classpath = servicos_no_android()
        opcoes = ["--sem-janela", "--chaveiro", str(self.chaveiro), *servicos, "--"]
        opcoes += ["-cp", classpath, "apkruntime.servicos.RoteiroDoCofre"]
        opcoes += [f"/data/app/{PACOTE}/base.apk"]
        self.certo("instalar", APK)
        self.assertIn("gravado\n", self.certo("executar", PACOTE, *opcoes, "gravar", "segredo"))
        identidade = self.identidade()

        lancador = self.pacote / "system/bin/lancador"
        antes = lancador.read_bytes()
        fonte = apk_de_teste.RAIZ / "glue/processo/lancador.c"
        comando = ["clang", "-O0", "-g0", "-DLANCADOR_DE_TESTE", "-DOUTRO_BUILD"]
        comando += ["-I", str(apk_de_teste.RAIZ / "crates/host/include")]
        comando += ["-framework", "CoreFoundation", "-o", str(lancador), str(fonte)]
        subprocess.run(comando, check=True)
        self.assertNotEqual(lancador.read_bytes(), antes)
        self.instalar_runtime()
        self.assertIn("lido: segredo\n", self.certo("executar", PACOTE, *opcoes, "ler"))
        # Refazer o Lançador com o Runtime novo não o troca pelo programa dele.
        self.certo("atualizar", PACOTE, APK)
        self.assertEqual(self.identidade(), identidade)
        self.assertIn("lido: segredo\n", self.certo("executar", PACOTE, *opcoes, "ler"))


class RuntimeQueSome(ComRuntimes):
    """O aviso é de um processo que acompanha o app, fora dele. Aqui ele só vai para a saída de
    erro, e não para a tela, o que pede o Lançador que aceita as opções dos testes."""

    def setUp(self) -> None:
        super().setUp()
        shutil.rmtree(self.pacote)
        runtime_de_teste(self.pasta).rename(self.pacote)
        sem_preparo(self.pacote)
        self.certo("instalar", APK)

    def conferir_o_fim(self, modo: str) -> None:
        """O app pode quebrar antes de receber o pedido de fechar: o que não pode é sumir calado."""

        def mover() -> None:
            self.runtimes.parent.rename(self.pasta / "outro lugar")

        for sumir in (lambda: shutil.rmtree(self.runtimes), mover):
            with self.subTest(movido=sumir is mover):
                self.instalar_runtime()
                with self.aberto(modo, "--so-no-log") as app:
                    # Como quem apaga a pasta pelo Finder: sem perguntar ao Runtime.
                    sumir()
                    app.wait(timeout=PRAZO_S)
                # O log inteiro: quem acompanha o app diz no começo dele por que não pôde.
                self.assertEqual(self.dito().count(SUMIU), 1, self.dito())

    def test_sem_janela_o_app_aberto_fecha_e_diz_por_que(self) -> None:
        self.conferir_o_fim("--sem-janela")

    def test_janela_nativa_o_app_aberto_fecha_e_diz_por_que(self) -> None:
        self.conferir_o_fim("--janela-de-teste")

    def test_o_app_que_o_usuario_fecha_nao_da_aviso(self) -> None:
        with self.aberto("--sem-janela", "--so-no-log") as app:
            self.outro_build("2")
            self.instalar_runtime()
            self.fechar(app)
        self.assertNotIn("acompanhante: ", self.dito())

    def test_abrir_sem_runtime_ou_com_ele_pela_metade_diz_o_motivo(self) -> None:
        atual = self.runtimes / "atual"
        (atual / "system/framework/framework.jar").unlink()
        falta = "está incompleto: falta system/framework/framework.jar\n"
        shutil.copytree(self.runtimes, self.pasta / "guardado", symlinks=True)
        for acao, motivo in ((None, falta), (self.runtimes, f"não está em {atual} ou")):
            if acao:
                shutil.rmtree(acao)
            r = subprocess.run(
                [str(self.app / "Contents/MacOS/lancador"), "--sem-janela"],
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                check=False,
                timeout=PRAZO_S,
            )
            self.assertEqual(r.returncode, 1, r.stderr)
            self.assertIn("lançador: o APK Runtime ", r.stderr)
            self.assertIn(motivo, r.stderr)


if __name__ == "__main__":
    unittest.main()
