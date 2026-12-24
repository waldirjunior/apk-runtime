# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta D6.8 do Degrau 6: o sandbox de um app (ADR 0029), regra por regra.

A sonda (tests/degrau-2-biblioteca-nativa/sandbox/sonda.c) aplica a si mesma o perfil do Runtime
(crates/host/src/sandbox/perfil.sb), como o processo do app faz, e tenta cada operação. Cada regra
tem um caso permitido e um negado, e a mesma lista roda sem sandbox: o que o perfil nega precisa
funcionar lá, ou a recusa não provaria nada. Que o app de verdade roda dentro dele está em
teste_lancador.py. Nada fora da pasta temporária do teste é escrito."""

from __future__ import annotations

import os
import socket
import subprocess
import tempfile
import unittest
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
SONDA = RAIZ / "tests/degrau-2-biblioteca-nativa/sandbox/sonda.c"
PERFIL = RAIZ / "crates/host/src/sandbox/perfil.sb"
IDENTIFICADOR = "apkruntime.app.de.teste"


class Sandbox(unittest.TestCase):
    def setUp(self) -> None:
        # Curta, para o caminho de um soquete caber em 104 bytes.
        pasta = tempfile.TemporaryDirectory(prefix="sb", dir="/private/tmp")
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name)
        self.sonda = self.pasta / "runtime/sonda"
        for criar in (
            "runtime",
            "tmp",
            "fora",
            "App.app",
            "minha/dados-de-aparelho",
            "minha/cofre",
        ):
            (self.pasta / criar).mkdir(parents=True)
        for app in ("minha", "outra"):
            (self.pasta / app / "dados").mkdir(parents=True)
            for arquivo in ("base.apk", "instalacao.json", "em-uso", "dados/a"):
                (self.pasta / app / arquivo).write_text("x", encoding="utf-8")
        (self.pasta / "minha/certificados/sistema").mkdir(parents=True)
        (self.pasta / "minha/certificados/sistema/a.0").write_text("x", encoding="utf-8")
        (self.pasta / "runtime/a").write_text("x", encoding="utf-8")
        (self.pasta / "App.app/a").write_text("x", encoding="utf-8")
        subprocess.run(
            [
                *("clang", "-O1", "-Wall", "-Wextra", "-Werror", "-o", str(self.sonda)),
                *(str(SONDA), "-framework", "Security", "-framework", "CoreFoundation"),
            ],
            check=True,
        )
        (self.pasta / "fora/programa").write_bytes(self.sonda.read_bytes())
        (self.pasta / "fora/programa").chmod(0o755)

    def respostas(self, operacoes: list[str], com_perfil: bool) -> dict[str, bool]:
        comando = [str(self.sonda)]
        if com_perfil:
            parametros = {
                "RUNTIME": self.pasta / "runtime",
                "INSTALACAO": self.pasta / "minha",
                "TEMPORARIA": self.pasta / "tmp",
                "LANCADOR": self.pasta / "App.app",
                "IDENTIFICADOR": IDENTIFICADOR,
            }
            comando += ["--perfil", str(PERFIL)]
            comando += [f"{nome}={valor}" for nome, valor in parametros.items()]
            comando += ["--"]
        r = subprocess.run(
            [*comando, *operacoes],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            check=True,
            timeout=60,
        )
        primeira, *linhas = r.stdout.splitlines()
        self.assertEqual(primeira, f"processo sob sandbox: {'sim' if com_perfil else 'não'}")
        respostas = {
            operacao: [linha for linha in linhas if linha.startswith(f"{operacao}: ")]
            for operacao in operacoes
        }
        self.assertTrue(all(len(lista) == 1 for lista in respostas.values()), r.stdout)
        return {operacao: lista == [f"{operacao}: ok"] for operacao, lista in respostas.items()}

    def test_cada_regra_tem_um_caso_permitido_e_um_negado(self) -> None:
        p = self.pasta
        soquete = p / "fora/s"
        with (
            socket.create_server(("127.0.0.1", 0)) as servidor,
            socket.socket(socket.AF_UNIX) as de_fora,
            socket.socket(socket.AF_UNIX) as da_temporaria,
        ):
            de_fora.bind(str(soquete))
            da_temporaria.bind(str(p / "tmp/s"))
            for local in (de_fora, da_temporaria):
                local.listen()
            regras = {
                "o Runtime, só para leitura": (
                    [f"le={p}/runtime/a", f"executa={p}/runtime/sonda"],
                    [f"escreve={p}/runtime/a", f"executa={p}/fora/programa", "executa=/bin/bash"],
                ),
                "o Lançador, só para leitura": (
                    [f"le={p}/App.app/a"],
                    [f"escreve={p}/App.app/a", f"lista={p}"],
                ),
                "a própria Instalação, com escrita só nos dados": (
                    [
                        f"le={p}/minha/base.apk",
                        f"le={p}/minha/instalacao.json",
                        f"escreve={p}/minha/dados/a",
                        f"escreve={p}/minha/dados/novo",
                        f"escreve={p}/minha/dados-de-aparelho/novo",
                        f"escreve={p}/minha/cofre/novo",
                        f"escreve={p}/tmp/novo",
                    ],
                    [
                        f"escreve={p}/minha/base.apk",
                        f"escreve={p}/minha/instalacao.json",
                        f"escreve={p}/minha/em-uso",
                        f"escreve={p}/minha/novo",
                        f"troca-por-link={p}/minha/dados-de-aparelho",
                        f"troca-por-link={p}/minha/cofre",
                    ],
                ),
                "nenhuma outra Instalação nem a pasta do usuário": (
                    [],
                    [
                        f"le={p}/outra/base.apk",
                        f"le={p}/outra/dados/a",
                        f"escreve={p}/outra/dados/a",
                        f"lista={Path.home()}",
                        f"lista={Path.home()}/Library",
                        "lista=/Applications",
                        "le=/etc/hosts",
                    ],
                ),
                "rede só de saída": (
                    [
                        f"conecta={servidor.getsockname()[1]}",
                        f"envia-udp={servidor.getsockname()[1]}",
                        "resolve=localhost",
                        "avisos-da-rede=127.0.0.1",
                    ],
                    [
                        *("escuta=127.0.0.1", "escuta=0.0.0.0"),
                        *("liga-udp=127.0.0.1", "liga-udp=0.0.0.0"),
                    ],
                ),
                "a confiança do macOS, só pela cópia que o app não muda": (
                    [f"le={p}/minha/certificados/sistema/a.0"],
                    [
                        f"escreve={p}/minha/certificados/sistema/a.0",
                        f"escreve={p}/minha/certificados/sistema/novo",
                        f"troca-por-link={p}/minha/certificados",
                        "confianca",
                    ],
                ),
                "soquete local só na pasta temporária": (
                    [f"conecta-local={p}/tmp/s"],
                    [f"conecta-local={soquete}"],
                ),
                "serviços do macOS só pelo nome": (
                    ["procura-xpc=com.apple.MTLCompilerService"],
                    ["procura-xpc=com.apple.WebKit.Networking"],
                ),
                "nada pede permissão ao usuário, nem a acessibilidade lê a janela": (
                    [],
                    [
                        "procura-mach=com.apple.tccd",
                        "procura-mach=com.apple.tccd.system",
                        "procura-mach=com.apple.universalaccessAuthWarn",
                    ],
                ),
                "nada abre pelo macOS, nem endereço da web (ADR 0031)": ([], ["abre-pelo-macos"]),
                "nenhuma preferência de outro app": (
                    [],
                    ["le-preferencia=com.apple.finder"],
                ),
                "a porta de encontro do CEF, e nenhuma outra": (
                    [f"registra-mach={IDENTIFICADOR}.MachPortRendezvousServer.{os.getpid()}"],
                    [f"registra-mach={IDENTIFICADOR}.outra"],
                ),
                "sinal só para si e para os filhos": ([], [f"sinaliza={os.getpid()}"]),
                "memória executável por MAP_JIT": (["jit"], []),
            }
            # O agente de chaves SSH do usuário, se a sessão tem um.
            if os.environ.get("SSH_AUTH_SOCK"):
                regras["soquete local só na pasta temporária"][1].append(
                    "conecta-local=ambiente:SSH_AUTH_SOCK"
                )
            operacoes = [o for caso in regras.values() for lista in caso for o in lista]
            com_perfil = self.respostas(operacoes, com_perfil=True)
            sem_sandbox = self.respostas(operacoes, com_perfil=False)
        for regra, (permitidos, negados) in regras.items():
            for operacao in permitidos:
                with self.subTest(regra=regra, permitido=operacao):
                    self.assertTrue(com_perfil[operacao])
            for operacao in negados:
                with self.subTest(regra=regra, negado=operacao):
                    self.assertFalse(com_perfil[operacao])
                    self.assertTrue(sem_sandbox[operacao], "não funciona nem sem sandbox")

    def test_o_keychain_do_usuario_fica_fora_do_alcance(self) -> None:
        """Sem controle: a chave do app é lida pelo Lançador antes do perfil, e este teste não grava
        no Keychain do usuário."""
        operacoes = [
            "login-le=apk-runtime-teste-que-nao-existe",
            f"le={Path.home()}/Library/Keychains/login.keychain-db",
        ]
        self.assertEqual(
            self.respostas(operacoes, com_perfil=True), dict.fromkeys(operacoes, False)
        )


if __name__ == "__main__":
    unittest.main()
