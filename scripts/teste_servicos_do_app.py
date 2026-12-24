# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes do que o Orca Mobile pediu e o Runtime não tinha (Degrau 5): os serviços falsos novos ou
ampliados, o SQLite do framework, o cofre de chaves sem o Lançador e o processo sem rede.

Roda dentro do Runtime os programas TestesDosServicosDoApp, TestesDoSqlite, TestesDoCofreSemLancador
e TestesSemRede, de services/src/testeNoRuntime, sobre os APKs de scripts/compilar-hello-kotlin. O
do cofre também confere, do lado do hospedeiro, que nenhum arquivo apareceu na Instalação."""

from __future__ import annotations

import shutil
import socket
import sys
import tempfile
import threading
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_vm_art import executar_art, instalacao_de_teste, servicos_no_android

RAIZ = Path(__file__).resolve().parent.parent
APKS = RAIZ / "saida" / "apps" / "hello-kotlin"
PACOTE = "apkruntime.hello"
PRAZO_S = 120
SERVICOS = """\
ok permissões do manifesto: a normal e a do próprio app, concedidas; perigosa, de assinatura e de \
quem falta, negadas
ok checkPermission: a decisão do app; a que o manifesto não pede e a de outro pacote, negadas
ok getApplicationInfo: os meta-data só com GET_META_DATA
ok getPackageInfo(GET_PERMISSIONS): as concedidas marcadas
ok resolveContentProvider: o provedor do app pela autoridade; outra, nulo
ok queryIntentReceivers e queryIntentContentProviders: os do manifesto, do mais prioritário ao menos
ok resolveIntent: a Activity do app que aceita a intenção; endereço da web, o navegador do Mac
ok getInstallSourceInfo: nenhuma loja instalou o app
ok transmissão: aos receptores do manifesto e uma vez a cada registrado
ok transmissão: ao componente pedido; a pacote ausente ou sem a permissão exigida, a ninguém
ok transmissão: receptor removido não recebe
ok conectividade: nenhuma rede, nem ativa nem outra, e sem proxy
ok conectividade: quem acompanha as redes é registrado, cada um com o seu número
ok android.net.IConnectivityManager.requestNetwork(tipo REQUEST) não atendido pelo Runtime
ok conectividade: sem ACCESS_NETWORK_STATE, SecurityException
ok ConnectivityManager do framework: o processo não está ligado a rede nenhuma
ok notificações desligadas para o app
ok canais de notificação: criar, mudar o nome, ler e apagar
ok delegado de notificações guardado e tirado; ler e tirar as publicadas, que não há, não falha
ok android.app.INotificationManager.enqueueNotificationWithTag não atendido pelo Runtime
ok trava de processador: guardada e solta
ok android.os.IPowerManager.acquireWakeLock(nível 10) não atendido pelo Runtime
ok startActivity de um endereço da web: ao navegador, e barrado sem o app na frente ou sem ação do \
usuário
ok startActivity: sem app que atenda, a intenção não é resolvida
ok android.app.IActivityTaskManager.startActivity(outra Activity do app) não atendido pelo Runtime
ok android.app.IActivityManager.broadcastIntentWithFeature(ordenada, guardada ou com resultado) \
não atendido pelo Runtime
ok registerReceiver: nenhuma transmissão guardada
ok memória: a do Mac, e o processo em primeiro plano
ok saídas do processo: nenhuma registrada, e o resumo do app no limite do Android
"""
SQLITE = """\
ok gravadas 3000 linhas numa transação; a desfeita não apaga nada
ok nome repetido: SQLiteConstraintException
ok ordem do idioma (LOCALIZED), pelo ICU: [abelha, Água, zebra, Zorro]
ok lidas de volta: inteiro, texto fora do ASCII, fração e bytes
ok banco fechado, aberto de novo, íntegro, e apagado
"""
SEM_LANCADOR = (
    "java.lang.IllegalStateException: "
    "o cofre de chaves não abriu: o app não foi aberto pelo Lançador dele"
)
COFRE = f"""\
ok provedor AndroidKeyStore, de android.security.keystore2.AndroidKeyStoreProvider, aberto
ok gerar uma chave: {SEM_LANCADOR}
ok ler uma chave: {SEM_LANCADOR}
ok procurar uma chave: {SEM_LANCADOR}
ok listar as chaves: {SEM_LANCADOR}
ok apagar uma chave: {SEM_LANCADOR}
ok nada foi gravado
"""
REDE = """\
ok InetAddress.getAllByName: Unable to resolve host "servidor.invalid": \
No address associated with nodename
ok URL.openStream: Unable to resolve host "servidor.invalid": No address associated with nodename
ok Socket.connect: rede inalcançável, em IPv4 e IPv6
ok SocketChannel.connect: rede inalcançável, em IPv4 e IPv6
ok DatagramSocket.send: rede inalcançável, em IPv4 e IPv6
ok DatagramChannel.send: rede inalcançável, em IPv4 e IPv6
ok nome de um endereço de fora: o próprio endereço
ok este computador: TCP e UDP por loopback
ok escutar: recusado, em qualquer porta e neste computador
"""


class ServicosDoApp(unittest.TestCase):
    def rodar(
        self, programa: str, apk: str, *argumentos: str, opcoes: tuple[str, ...] = ()
    ) -> tuple[str, str, Path]:
        if not (APKS / apk).is_file():
            self.fail(f"{APKS / apk} ausente: rode scripts/compilar-hello-kotlin")
        pasta = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, pasta)
        raizes, classpath = servicos_no_android()
        resultado = executar_art(
            [
                *raizes,
                *instalacao_de_teste(pasta / "instalacao", APKS / apk),
                "--framework",
                *opcoes,
                "-Xmx128m",
                "-cp",
                classpath,
                f"apkruntime.servicos.{programa}",
                *argumentos,
            ],
            PRAZO_S,
        )
        self.assertEqual(resultado.returncode, 0, resultado.stdout + resultado.stderr[-4000:])
        return resultado.stdout, resultado.stderr, pasta / "instalacao"

    def test_contratos(self) -> None:
        apk = "sem-atividade-de-entrada.apk"
        saida, log, _ = self.rodar("TestesDosServicosDoApp", apk, f"/data/app/{PACOTE}/base.apk")
        self.assertEqual(saida, SERVICOS, log[-3000:])

    def conferir_sqlite(self, *opcoes: str) -> None:
        saida, log, _ = self.rodar("TestesDoSqlite", "hello-kotlin.apk", PACOTE, opcoes=opcoes)
        self.assertEqual(saida, SQLITE, log[-3000:])

    def test_sqlite(self) -> None:
        self.conferir_sqlite()

    def test_sqlite_no_processo_com_janela_nativa(self) -> None:
        # Esse processo troca a zona de alocação padrão; o dalvikvm, não.
        self.conferir_sqlite("--janela-de-teste")

    def test_cofre_sem_o_lancador(self) -> None:
        apk = f"/data/app/{PACOTE}/base.apk"
        saida, log, instalacao = self.rodar("TestesDoCofreSemLancador", "hello-kotlin.apk", apk)
        self.assertEqual(saida, COFRE, log[-3000:])
        self.assertNotIn("não registrado: android.system.keystore2", log)
        gravados = [p for p in instalacao.rglob("*") if p.is_file()]
        self.assertEqual({p.name for p in gravados}, {"base.apk", "instalacao.json"})

    def test_sem_rede(self) -> None:
        with (
            socket.create_server(("127.0.0.1", 0)) as tcp,
            socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as udp,
        ):
            udp.bind(("127.0.0.1", 0))

            def responder_tcp() -> None:
                conexao, _ = tcp.accept()
                with conexao:
                    conexao.sendall(bytes([conexao.recv(1)[0] + 1]))

            def responder_udp() -> None:
                dados, de = udp.recvfrom(1)
                udp.sendto(bytes([dados[0] + 1]), de)

            for responder in (responder_tcp, responder_udp):
                threading.Thread(target=responder, daemon=True).start()
            portas = [str(s.getsockname()[1]) for s in (tcp, udp)]
            saida, log, _ = self.rodar("TestesSemRede", "hello-kotlin.apk", PACOTE, *portas)
        self.assertEqual(saida, REDE, log[-3000:])


if __name__ == "__main__":
    unittest.main()
