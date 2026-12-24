# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste dos endereços da web que o app abre no navegador do Mac (ADR 0031): o app roda dentro do
sandbox, aberto pelo Lançador, e quem recebe os endereços, fora dele, é um programa deste teste, que
só os anota.

O programa do Runtime que abre o navegador de verdade é rodado aqui sem um app na frente, caso em
que ele recusa qualquer endereço: nada abre."""

from __future__ import annotations

import os
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_instalador import COMANDO, PACOTE
from teste_janela import APK
from teste_lancador import PRAZO_S, ComInstalador, runtime_de_teste
from teste_vm_art import servicos_no_android

PROGRAMA = COMANDO.parent / "system/bin/acompanhante"
# Com o último argumento, ele só diz o que abriria.
ACOMPANHANTE = [str(PROGRAMA), str(COMANDO.parent), "App de teste", "--so-no-log"]


def vivo(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    return True


def encerrar(pid: int) -> None:
    if vivo(pid):
        os.kill(pid, signal.SIGKILL)


class PeloApp(ComInstalador):
    def test_so_sai_o_que_vem_do_usuario_e_quem_recebe_acaba_com_o_app(self) -> None:
        self.apk_runtime = runtime_de_teste(self.pasta) / COMANDO.name
        self.certo("instalar", APK)
        mandados = self.pasta / "mandados"
        falso = self.pasta / "navegador-falso"
        falso.write_text(f'#!/bin/bash\ncat >"{mandados}"\necho fim >>"{mandados}"\n')
        falso.chmod(0o755)
        servicos, classpath = servicos_no_android()
        saida = self.certo(
            *("executar", PACOTE, "--sem-janela", "--acompanhante", falso, *servicos),
            *("--", "-cp", classpath, "apkruntime.servicos.RoteiroDoNavegador"),
            f"/data/app/{PACOTE}/base.apk",
        )
        self.assertIn("roteiro do navegador: fim", saida)
        esperado = [
            "https://exemplo.invalid/do-clique",
            "http://exemplo.invalid/da-tecla?a=%C3%A7#d",
            "fim",
        ]
        limite = time.monotonic() + PRAZO_S
        while not mandados.read_text(encoding="utf-8").endswith("fim\n"):
            self.assertLess(time.monotonic(), limite, "o navegador falso não terminou com o app")
            time.sleep(0.05)
        self.assertEqual(mandados.read_text(encoding="utf-8").splitlines(), esperado)


class ProgramaDoRuntime(unittest.TestCase):
    """O pai do programa, que ele toma pelo app, é este teste, que nunca está na frente."""

    def mandar(self, entrada: str) -> tuple[int, str]:
        r = subprocess.run(
            ACOMPANHANTE,
            input=entrada,
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=False,
            timeout=PRAZO_S,
        )
        self.assertEqual(r.stdout, "")
        return r.returncode, r.stderr

    def test_confere_de_novo_o_que_o_app_manda(self) -> None:
        recusados = (
            "file:///etc/hosts",
            "orca://pair",
            "https://usuario:senha@exemplo.invalid/",
            "http://localhost:8080/",
            "http://127.1/",
            "http://meu-mac.local/",
            "http://192.168.0.1/",
            "",
        )
        codigo, erros = self.mandar("\n".join(("https://exemplo.invalid/", *recusados, "")))
        self.assertEqual(codigo, 0)
        fora, *enderecos = erros.splitlines()
        self.assertEqual(fora, "acompanhante: o app não está em primeiro plano")
        endereco = "acompanhante: não é um endereço público http ou https sem credencial"
        self.assertEqual(enderecos, [endereco] * len(recusados))

    def test_pedidos_sem_parar_nao_criam_processos_e_esperam_a_vez(self) -> None:
        with (
            tempfile.TemporaryFile("w+", encoding="utf-8") as erros,
            subprocess.Popen(
                ACOMPANHANTE, stdin=subprocess.PIPE, stderr=erros, text=True
            ) as processo,
        ):
            assert processo.stdin
            processo.stdin.write("https://exemplo.invalid/\n" * 1000)
            filhos = set()
            inicio = time.monotonic()
            while time.monotonic() - inicio < 2:
                busca = ["pgrep", "-P", str(processo.pid)]
                achados = subprocess.run(busca, capture_output=True, text=True, check=False).stdout
                filhos.update(achados.split())
                time.sleep(0.01)
            processo.kill()
            erros.seek(0)
            atendidos = len(erros.readlines())
        self.assertEqual(filhos, set())
        self.assertGreater(atendidos, 0)
        self.assertLess(atendidos, 25)

    def test_termina_com_o_app_mesmo_com_o_pipe_aberto_em_outro_processo(self) -> None:
        """Este teste faz as vezes de um filho que o app deixou, com o pipe na mão."""
        leitura, escrita = os.pipe()
        self.addCleanup(os.close, escrita)
        comando = ["/bin/bash", "-c", f'"$0" "$@" <&{leitura} & echo $!; wait', *ACOMPANHANTE]
        with subprocess.Popen(
            comando, stdout=subprocess.PIPE, text=True, pass_fds=[leitura]
        ) as app:
            os.close(leitura)
            assert app.stdout
            navegador = int(app.stdout.readline())
            self.addCleanup(encerrar, navegador)
            time.sleep(0.5)
            self.assertTrue(vivo(navegador), "terminou antes do app")
            app.kill()
        limite = time.monotonic() + 10
        while vivo(navegador):
            self.assertLess(time.monotonic(), limite, "continua vivo sem o app")
            time.sleep(0.02)

    def test_termina_num_pedido_sem_fim(self) -> None:
        for entrada in ("https://exemplo.invalid/", "https://exemplo.invalid/" + "a" * 9000 + "\n"):
            codigo, erros = self.mandar(entrada)
            self.assertEqual(codigo, 1)
            self.assertIn("um pedido grande demais ou pela metade", erros)


if __name__ == "__main__":
    unittest.main()
