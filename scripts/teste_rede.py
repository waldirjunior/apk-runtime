# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste das metas D6.1 e D6.2 do Degrau 6: um app no Runtime fala com a rede e sabe dela.

O apps/hello-rede é instalado pelo comando do Runtime e aberto sob o sandbox dele, sem janela, com
a rede dos testes, que só leva a este computador, e com as autoridades certificadoras do teste,
contra o servidor de scripts/servidor_de_teste.py: HTTPS pelo HttpsURLConnection e pelo OkHttp,
WebSocket com e sem TLS, texto claro onde a networkSecurityConfig deixa, e cada erro com a exceção
que o Android dá. A rede cai e volta por ordem do teste. O contrato do serviço connectivity está em
TestesDaConectividade, e as regras da libc de fachada, em crates/host/src/exportacoes_da_rede.rs.

Nada aqui sai do computador, e nenhum certificado vai para o chaveiro."""

from __future__ import annotations

import re
import socketserver
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from servidor_de_teste import ServidorDeTeste
from teste_instalador import COMANDO
from teste_servicos_do_app import APKS
from teste_vm_art import executar_art, instalacao_de_teste, servicos_no_android

RAIZ = Path(__file__).resolve().parent.parent
APK = RAIZ / "saida" / "apps" / "hello-rede" / "hello-rede.apk"
SEM_INTERNET = APK.with_name("sem-internet.apk")
PACOTE = "apkruntime.hellorede"
PRAZO_S = 120
SEGUNDOS_PARADO = 10
# O app parado com um WebSocket aberto não acorda: o que sobra é da própria VM.
CPU_PARADO_MS = 100
CONVERSA = "texto igual, 200000 bytes iguais, fim 1000 tchau"
SEM_AUTORIDADE = "SSLHandshakeException, por CertPathValidatorException"
PELA_CHAVE = "SSLHandshakeException, por CertificateException"
PROVAS = f"""\
HTTPS pelo HttpsURLConnection: 200 olá, por TLS_AES_256_GCM_SHA384
HTTPS pelo OkHttp: 200 olá, por TLSv1.3
HTTP em texto claro, onde o app permite: 200 olá, por texto claro
HTTP em texto claro, onde não permite: UnknownServiceException
WebSocket sem TLS: {CONVERSA}
WebSocket com TLS: {CONVERSA}
autoridade do usuário, onde o app a aceita: 200 olá, por TLSv1.3
autoridade do usuário, onde não: {SEM_AUTORIDADE}
autoridade desconhecida: {SEM_AUTORIDADE}
certificado recusado no Mac: {PELA_CHAVE}
certificado vencido: SSLHandshakeException, por CertificateExpiredException
certificado de outro nome: SSLPeerUnverifiedException
o mesmo, pelo HttpsURLConnection: SSLPeerUnverifiedException
conexão recusada: ConnectException
tempo esgotado ao conectar: SocketTimeoutException
tempo esgotado ao ler: SocketTimeoutException
nome inexistente: UnknownHostException
WebSocket que fica aberto: aberto
fim"""
AVISOS = """\
rede disponível
rede por Wi-Fi, livre
rede por Wi-Fi, tarifada
rede perdida
rede disponível
rede por outra, livre"""
# A conexão da rede que caiu acaba na hora, com o erro do Android.
PERDA = "perda: WebSocket perdido: SocketException: Software caused connection abort"
AUTORIDADES = """\
ok as autoridades do Mac, com a Apple Root CA
ok um certificado que ela assinou
ok um que ninguém assinou: recusado"""
CONECTIVIDADE = """\
ok a rede ativa, com o transporte, a interface e os endereços dela; outra, nula
ok NetworkInfo: conectada, por Wi-Fi
ok quem se registra recebe a rede que há, se ela serve
ok a mesma rede passa a ser tarifada: só as capacidades mudam
ok a rede cai: perdida, e nenhuma ativa
ok a rede volta: outra, com outro número
ok de uma rede para outra: a padrão só troca, e quem acompanha todas vê a antiga sair
ok quem sai não recebe mais nada
ok um endereço a mais: só a ligação muda; outro no lugar de todos: outra rede
ok uma situação antiga não chega a quem já viu a seguinte
ok ligar o processo e um socket à rede de agora; a uma que caiu, SocketException
ok fechar de outra thread acorda a leitura: SocketException: Socket closed
ok a rede cai, e a leitura acorda: SocketException: Software caused connection abort
ok conectar sem rede: ConnectException
ok um endereço a mais não derruba a conexão
ok outro no lugar do dela derruba: SocketException: Software caused connection abort
ok 200 reconexões sem descritor sobrando
"""


class Eco(socketserver.StreamRequestHandler):
    """Devolve o que recebe, até o outro lado sair, por bem ou por mal."""

    def handle(self) -> None:
        try:
            while dados := self.request.recv(4096):
                self.request.sendall(dados)
        except OSError:
            pass


class Rede(unittest.TestCase):
    def setUp(self) -> None:
        for caminho in (COMANDO, APK, SEM_INTERNET):
            if not caminho.exists():
                self.fail(f"{caminho} ausente: rode scripts/testar")
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.raiz = Path(pasta.name).resolve() / "Instalacoes"

    def comando(self, *argumentos: str) -> tuple[list[str], str]:
        r = subprocess.run(
            [str(COMANDO), "--raiz", str(self.raiz), *argumentos],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=False,
            timeout=PRAZO_S,
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr[-6000:])
        return r.stdout.splitlines(), r.stderr

    def abrir(self, apk: Path, servidor: ServidorDeTeste) -> tuple[list[str], str]:
        self.comando("instalar", str(apk))
        arquivos = self.raiz / PACOTE / "dados" / "files"
        arquivos.mkdir(parents=True)
        (arquivos / "servidor.properties").write_text(servidor.propriedades(), encoding="utf-8")
        servicos, classpath = servicos_no_android()
        return self.comando(
            *("executar", PACOTE, "--sem-janela", "--rede-de-teste"),
            *("--certificados", str(servidor.certificados), *servicos, "--"),
            *("-cp", classpath, "apkruntime.servicos.RoteiroDoHelloRede"),
            *(f"/data/app/{PACOTE}/base.apk", str(SEGUNDOS_PARADO)),
        )

    def test_o_app_com_a_rede_dos_testes(self) -> None:
        with ServidorDeTeste() as servidor:
            saida, log = self.abrir(APK, servidor)
        provas = [linha[len("prova: ") :] for linha in saida if linha.startswith("prova: ")]
        self.assertEqual("\n".join(provas), PROVAS, log[-6000:])
        avisos = [linha[len("aviso: ") :] for linha in saida if linha.startswith("aviso: ")]
        self.assertEqual("\n".join(avisos), AVISOS, log[-6000:])
        self.assertIn(PERDA, saida, log[-6000:])
        [medida] = [linha for linha in saida if linha.startswith("medida: ")]
        print(medida, file=sys.stderr)
        parado = re.fullmatch(rf"medida: CPU .*: (\d+) ms em {SEGUNDOS_PARADO} s", medida)
        assert parado, medida
        self.assertLess(int(parado[1]), CPU_PARADO_MS)

    def test_sem_a_permissao_internet(self) -> None:
        """O mesmo app, sem a permissão no manifesto: nenhum socket, nem para este computador, e a
        exceção do Android que diz o que falta quando ele procura um nome."""
        with ServidorDeTeste() as servidor:
            saida, log = self.abrir(SEM_INTERNET, servidor)
        provas = dict(
            linha[len("prova: ") :].split(": ", 1) for linha in saida if ": " in linha[7:]
        )
        for prova in ("WebSocket sem TLS", "HTTP em texto claro, onde o app permite"):
            self.assertIn("socket failed: EPERM (Operation not permitted)", provas[prova], log)
        self.assertIn(
            "SecurityException: Permission denied (missing INTERNET permission?)",
            provas["nome inexistente"],
            log[-6000:],
        )

    def test_as_autoridades_do_mac(self) -> None:
        """O caminho de quem usa: sem --certificados, o app confia em quem o Mac confia. A cadeia é
        a da assinatura de um programa do macOS, que está no próprio Mac."""
        self.comando("instalar", str(APK))
        with ServidorDeTeste() as servidor:
            pasta = servidor.pasta / "cadeia"
            pasta.mkdir()
            subprocess.run(
                ["codesign", "--display", f"--extract-certificates={pasta}/apple", "/usr/bin/true"],
                check=True,
                capture_output=True,
            )
            servidor.em_der("desconhecido", pasta / "ninguem")
            servicos, classpath = servicos_no_android()
            certificados = "/data/local/tmp/cadeia"
            saida, _ = self.comando(
                *("executar", PACOTE, "--sem-janela", *servicos),
                *("--raiz-leitura", f"{certificados}={pasta}", "--"),
                *("-cp", classpath, "apkruntime.servicos.TestesDasAutoridades"),
                *(f"{certificados}/apple1", f"{certificados}/ninguem"),
            )
        self.assertEqual("\n".join(saida), AUTORIDADES)

    def test_contrato_da_conectividade(self) -> None:
        raizes, classpath = servicos_no_android()
        with (
            tempfile.TemporaryDirectory() as pasta,
            socketserver.ThreadingTCPServer(("127.0.0.1", 0), Eco) as eco,
        ):
            threading.Thread(target=eco.serve_forever, daemon=True).start()
            r = executar_art(
                [
                    *raizes,
                    *instalacao_de_teste(
                        Path(pasta) / "instalacao", APKS / "sem-atividade-de-entrada.apk"
                    ),
                    *("--rede-de-teste", "--framework", "-Xmx128m", "-cp", classpath),
                    "apkruntime.servicos.TestesDaConectividade",
                    "/data/app/apkruntime.hello/base.apk",
                    str(eco.server_address[1]),
                ],
                PRAZO_S,
            )
            eco.shutdown()
        self.assertEqual((r.returncode, r.stdout), (0, CONECTIVIDADE), r.stderr[-4000:])


if __name__ == "__main__":
    unittest.main()
