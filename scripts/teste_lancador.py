# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do Instalador com o app de verdade nas metas D6.7, D6.9 e D6.11 do Degrau 6: o Lançador que
abre o hello-kotlin como app do macOS, a Atualização manual que preserva os dados, e a remoção que
não deixa nada.

Roda o comando apk-runtime do pacote do Runtime com raiz de Instalações, pasta de Lançadores e
chaveiro temporários: a pasta padrão, ~/Applications e o chaveiro do usuário não são tocados. O
Lançador é aberto pelo executável dele, com a janela de teste, que não toma o foco nem aparece no
Dock; quem ele é para o macOS vem do lsappinfo.

O Lançador do produto não recebe opção que mude código, pasta ou chaveiro. Os testes que precisam
delas usam uma cópia do pacote com o Lançador compilado com LANCADOR_DE_TESTE, que o pacote não
leva."""

from __future__ import annotations

import contextlib
import ctypes
import os
import plistlib
import re
import signal
import struct
import subprocess
import sys
import tempfile
import time
import unittest
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import apk_de_teste
from chaveiro_de_teste import chaveiro_padrao, criar_chaveiro, security
from teste_instalador import COMANDO, PACOTE
from teste_janela import APK, RAIZ, REFERENCIAS, app_em_primeiro_plano, pids_do_grupo
from teste_vm_art import servicos_no_android

PRAZO_S = 90
IDENTIFICADOR = f"apkruntime.app.{PACOTE}"
ROTULO_NOVO = "Olá/novo 😀"
LIBSANDBOX = ctypes.CDLL("/usr/lib/libsandbox.1.dylib")
LIBSANDBOX.sandbox_check.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int]
FILTRO_DE_CAMINHO = 1  # SANDBOX_FILTER_PATH
FILTRO_DE_SERVICO = 2  # SANDBOX_FILTER_GLOBAL_NAME


def runtime_de_teste(pasta: Path) -> Path:
    """Uma cópia do pacote do Runtime, por clone, em que o Lançador aceita as opções dos testes."""
    runtime = pasta / "Runtime"
    subprocess.run(["cp", "-cR", str(COMANDO.parent), str(runtime)], check=True)
    trocar_lancador(runtime)
    return runtime


def trocar_lancador(runtime: Path) -> None:
    lancador = runtime / "system/bin/lancador"
    subprocess.run(
        [
            *("clang", "-O1", "-Wall", "-Wextra", "-Werror", "-DLANCADOR_DE_TESTE"),
            *("-I", str(RAIZ / "crates/host/include"), "-framework", "CoreFoundation"),
            *("-o", str(lancador), str(RAIZ / "glue/processo/lancador.c")),
        ],
        check=True,
    )


class ComInstalador(unittest.TestCase):
    def setUp(self) -> None:
        for caminho in (COMANDO, APK):
            if not caminho.exists():
                self.fail(f"{caminho} ausente: rode scripts/testar")
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name).resolve()
        self.raiz = self.pasta / "Instalacoes"
        self.lancadores = self.pasta / "Lancadores"
        self.chaveiro = self.pasta / "teste.keychain-db"
        self.apk_runtime = COMANDO

    def comando(self, *argumentos: str | Path) -> tuple[int, str]:
        r = subprocess.run(
            [
                *(
                    str(self.apk_runtime),
                    "--raiz",
                    str(self.raiz),
                    "--lancadores",
                    str(self.lancadores),
                ),
                *("--chaveiro", str(self.chaveiro), *map(str, argumentos)),
            ],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            check=False,
            timeout=PRAZO_S,
        )
        return r.returncode, r.stdout

    def certo(self, *argumentos: str | Path) -> str:
        codigo, saida = self.comando(*argumentos)
        self.assertEqual(codigo, 0, saida)
        return saida

    def recusado(self, motivo: str, *argumentos: str | Path) -> None:
        codigo, saida = self.comando(*argumentos)
        self.assertEqual(codigo, 1, saida)
        self.assertIn(motivo, saida)


def pixels(png: bytes) -> tuple[int, dict[tuple[int, int], tuple[int, ...]]]:
    """O lado e alguns pixels RGBA de um PNG quadrado de 8 bits: os cantos, o meio e a borda."""
    posicao, dados, lado = 8, b"", 0
    while posicao < len(png):
        tamanho, tipo = struct.unpack(">I4s", png[posicao : posicao + 8])
        corpo = png[posicao + 8 : posicao + 8 + tamanho]
        if tipo == b"IHDR":
            lado, _, bits, cor = struct.unpack(">IIBB", corpo[:10])
            assert (bits, cor) == (8, 6), "o PNG não é RGBA de 8 bits"
        elif tipo == b"IDAT":
            dados += corpo
        posicao += 12 + tamanho
    linhas, bruto, largura = [], zlib.decompress(dados), 4 * lado
    anterior = bytearray(largura)
    for y in range(lado):
        filtro = bruto[y * (largura + 1)]
        linha = bytearray(bruto[y * (largura + 1) + 1 : (y + 1) * (largura + 1)])
        for x in range(largura):
            a = linha[x - 4] if x >= 4 else 0
            b, c = anterior[x], anterior[x - 4] if x >= 4 else 0
            p = a + b - c
            paeth = min((a, b, c), key=lambda v: abs(p - v))
            linha[x] = (linha[x] + (0, a, b, (a + b) // 2, paeth)[filtro]) & 0xFF
        linhas.append(linha)
        anterior = linha
    onde = ((0, 0), (lado - 1, lado - 1), (lado // 2, lado // 2), (lado // 2, lado // 5))
    return lado, {(x, y): tuple(linhas[y][4 * x : 4 * x + 4]) for x, y in onde}


class Lancador(ComInstalador):
    def usar(self, app: Path) -> str:
        """Abre o Lançador com o roteiro do usuário, que clica, digita, compara a janela com as
        imagens de referência, que mostram o nome original do app, e a fecha. Devolve o log."""
        servicos, classpath = servicos_no_android()
        referencias = "/data/local/tmp/referencias"
        comando = [str(app / "Contents/MacOS/lancador"), "--janela-de-teste", *servicos]
        comando += ["--raiz-leitura", f"{referencias}={REFERENCIAS}", "--"]
        comando += ["-cp", classpath, "apkruntime.servicos.RoteiroDoUsuario"]
        comando += [f"/data/app/{PACOTE}/base.apk", referencias]
        comando += [f"/data/data/{PACOTE}/cache/fotos"]
        r = subprocess.run(
            comando,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=PRAZO_S,
            check=False,
        )
        self.assertEqual((r.returncode, len(r.stdout.splitlines())), (0, 4), r.stderr[-4000:])
        return r.stderr

    def quem_e(self, app: Path, *opcoes: str) -> str:
        """Abre o Lançador, confere o que se recusa com o app aberto, encerra o app e devolve o que
        o macOS diz do processo."""
        comando = [str(app / "Contents/MacOS/lancador"), "--janela-de-teste", *opcoes]
        log = self.pasta / "log.txt"
        with (
            log.open("w", encoding="utf-8") as saida,
            subprocess.Popen(
                comando,
                stdin=subprocess.DEVNULL,
                stdout=saida,
                stderr=saida,
                start_new_session=True,
            ) as processo,
        ):
            try:
                limite = time.monotonic() + PRAZO_S
                while "Activity.onResume" not in log.read_text(encoding="utf-8"):
                    self.assertIsNone(processo.poll(), log.read_text(encoding="utf-8")[-3000:])
                    self.assertLess(time.monotonic(), limite, "a Activity não foi retomada")
                    time.sleep(0.05)
                self.assertNotIn(app_em_primeiro_plano(), pids_do_grupo(processo.pid))
                self.assertEqual(
                    LIBSANDBOX.sandbox_check(processo.pid, None, 0),
                    1,
                    "o processo está sem sandbox",
                )
                self.conferir_escrita(processo.pid, app)
                self.conferir_acessibilidade(processo.pid, "--acessibilidade" in opcoes)
                do_macos = subprocess.run(
                    ["lsappinfo", "info", "-only", "name,bundleid", str(processo.pid)],
                    capture_output=True,
                    text=True,
                    check=True,
                ).stdout
                outro = subprocess.run(comando, capture_output=True, text=True, check=False)
                aberto = f"lançador: {PACOTE} está aberto\n"
                self.assertEqual((outro.returncode, outro.stderr), (1, aberto))
                self.recusado("está aberto", "atualizar", PACOTE, APK)
                self.recusado("está aberto", "voltar", PACOTE)
                self.recusado("está aberto", "remover", PACOTE)
            except BaseException:
                processo.kill()
                raise
            processo.send_signal(signal.SIGTERM)
            self.assertEqual(processo.wait(timeout=PRAZO_S), 0)
        self.assertEqual(pids_do_grupo(processo.pid), set())
        return do_macos

    def conferir_caminho_relativo(self, app: Path) -> None:
        """O Lançador não procura o Runtime na pasta de quem o abriu."""
        abertura = app / "Contents/Resources/abertura.plist"
        original = abertura.read_bytes()
        runtime = Path(plistlib.loads(original)["runtime"])
        relativa = {**plistlib.loads(original), "runtime": runtime.name}
        abertura.write_bytes(plistlib.dumps(relativa))
        r = subprocess.run(
            [str(app / "Contents/MacOS/lancador"), "--sem-janela"],
            cwd=runtime.parent,
            capture_output=True,
            text=True,
            check=False,
            timeout=PRAZO_S,
        )
        abertura.write_bytes(original)
        motivo = "lançador: o caminho do APK Runtime neste Lançador não é absoluto.\n"
        self.assertEqual((r.returncode, r.stderr), (1, motivo))

    def conferir_acessibilidade(self, pid: int, aberta: bool) -> None:
        """O app só pergunta quem pode ler a janela dele quando um teste pede. O serviço da câmera,
        do microfone, dos contatos e das pastas fica fechado nos dois casos."""
        servicos = {b"com.apple.tccd.system": aberta, b"com.apple.tccd": False}
        for servico, permitido in servicos.items():
            negado = LIBSANDBOX.sandbox_check(
                pid, b"mach-lookup", FILTRO_DE_SERVICO, ctypes.c_char_p(servico)
            )
            self.assertEqual(negado, 0 if permitido else 1, servico)

    def conferir_escrita(self, pid: int, app: Path) -> None:
        """O app aberto não grava nada do Lançador, que diz de que pasta o Runtime é carregado."""

        def negado(operacao: bytes, caminho: Path) -> bool:
            alvo = ctypes.c_char_p(str(caminho).encode())
            return LIBSANDBOX.sandbox_check(pid, operacao, FILTRO_DE_CAMINHO, alvo) == 1

        recursos = app / "Contents/Resources"
        abertura = recursos / "abertura.plist"
        self.assertTrue(abertura.is_file())
        self.assertFalse(negado(b"file-read-data", abertura))
        # O sandbox_check só responde por arquivo que existe. Este o app grava ao abrir.
        dados = self.raiz / PACOTE / "dados/shared_prefs/hello.xml"
        self.assertTrue(dados.is_file())
        for operacao in (b"file-write-data", b"file-write-create", b"file-write-unlink"):
            self.assertFalse(negado(operacao, dados), operacao)
            for caminho in (abertura, recursos, app / "Contents/MacOS/lancador", app):
                self.assertTrue(negado(operacao, caminho), (operacao, caminho))

    def test_abrir_atualizar_e_remover(self) -> None:
        self.apk_runtime = runtime_de_teste(self.pasta) / COMANDO.name
        criar_chaveiro(self, self.chaveiro)
        app = self.lancadores / "Hello Kotlin.app"
        self.assertIn(f"Lançador em {app}\n", self.certo("instalar", APK))
        self.conferir_icone(app)
        self.conferir_caminho_relativo(app)

        self.assertIn("Activity.onCreate (execução 1)", self.usar(app))
        do_macos = self.quem_e(app)
        self.assertIn('"LSDisplayName"="Hello Kotlin"', do_macos)
        self.assertIn(f'"CFBundleIdentifier"="{IDENTIFICADOR}"', do_macos)

        # A versão nova muda o nome, com emoji como o aapt2 o grava, e mantém os dados do app.
        nova = apk_de_teste.assinar(
            apk_de_teste.montar(self.pasta, ROTULO_NOVO, 2),
            self.pasta / "nova.apk",
            apk_de_teste.chave_de_depuracao(),
        )
        saida = self.certo("atualizar", PACOTE, nova)
        self.assertIn("da versão 1.0 para a 2.0, com os dados preservados", saida)
        self.assertEqual(self.certo("listar"), f"{PACOTE}\t2.0\t{ROTULO_NOVO}\n")
        self.assertEqual([p.name for p in self.lancadores.iterdir()], ["Olá-novo 😀.app"])
        novo = self.lancadores / "Olá-novo 😀.app"
        self.assertIn(f'"LSDisplayName"="{ROTULO_NOVO}"', self.quem_e(novo, "--acessibilidade"))
        log = (self.pasta / "log.txt").read_text(encoding="utf-8")
        self.assertIn("Activity.onCreate (execução 3)", log)

        self.assertIn("da versão 2.0 para a 1.0", self.certo("voltar", PACOTE))
        self.assertEqual(list(self.lancadores.iterdir()), [app])
        self.assertIn("Activity.onCreate (execução 4)", self.usar(app))

        item = ("-s", IDENTIFICADOR, "-a", "conta", "-w", "valor")
        security("add-generic-password", *item, chaveiro=self.chaveiro)
        self.certo("remover", PACOTE)
        self.assertEqual(list(self.raiz.iterdir()), [])
        self.assertEqual(list(self.lancadores.iterdir()), [])
        busca = ("find-generic-password", "-s", IDENTIFICADOR)
        self.assertNotEqual(security(*busca, chaveiro=self.chaveiro, check=False).returncode, 0)

    def conferir_icone(self, app: Path) -> None:
        """O ícone do hello-kotlin: transparente nos cantos, com o ponto verde no meio do círculo
        branco e o verde do quadrado em volta."""
        icns = (app / "Contents/Resources/icone.icns").read_bytes()
        posicao, imagens = 8, {}
        while posicao < len(icns):
            tipo, tamanho = struct.unpack(">4sI", icns[posicao : posicao + 8])
            imagens[tipo] = icns[posicao + 8 : posicao + tamanho]
            posicao += tamanho
        self.assertEqual(len(imagens), 8)
        lado, cores = pixels(imagens[b"ic13"])
        self.assertEqual(lado, 256)
        verde = (0x2E, 0x7D, 0x32, 0xFF)
        esperado = {(0, 0): (0, 0, 0, 0), (255, 255): (0, 0, 0, 0)}
        self.assertEqual(cores, {**esperado, (128, 128): verde, (128, 51): verde})


class JitNoApp(ComInstalador):
    """O JIT num app instalado, dentro do sandbox. Se o macOS recusar a memória dele, o app segue no
    nterp, mais lento, e nada mais avisa."""

    PROGRAMA = ("-cp", "/system/framework/servicos.jar", "apkruntime.servicos.ProcessoDoApp")

    def abrir(self, *opcoes: str) -> str:
        """Abre o app com as opções da VM, espera a Activity e devolve o log."""
        registro = self.pasta / "jit.txt"
        with registro.open("w", encoding="utf-8") as erros:
            processo = subprocess.Popen(
                [
                    *(str(self.apk_runtime), "--raiz", str(self.raiz)),
                    *("--lancadores", str(self.lancadores)),
                    *("--chaveiro", str(self.chaveiro), "executar", PACOTE, "--janela-de-teste"),
                    *("--", "-verbose:jit", *opcoes, *self.PROGRAMA),
                    f"/data/app/{PACOTE}/base.apk",
                ],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=erros,
                start_new_session=True,
            )
        limite = time.monotonic() + PRAZO_S
        try:
            while "Activity.onCreate (execução" not in (log := registro.read_text("utf-8")):
                self.assertIsNone(processo.poll(), log[-3000:])
                self.assertLess(time.monotonic(), limite, log[-3000:])
                time.sleep(0.05)
        finally:
            with contextlib.suppress(ProcessLookupError):
                os.killpg(processo.pid, signal.SIGTERM)
            processo.wait(timeout=PRAZO_S)
            # O comando sai antes do app, que só então solta a Instalação.
            while pids_do_grupo(processo.pid):
                self.assertLess(time.monotonic(), limite, "o app não saiu")
                time.sleep(0.05)
        return log

    def test_o_app_abre_com_o_jit_e_cada_opcao_o_desliga(self) -> None:
        self.apk_runtime = runtime_de_teste(self.pasta) / COMANDO.name
        criar_chaveiro(self, self.chaveiro)
        self.certo("instalar", APK)
        for opcoes, com_jit in (((), True), (("-Xusejit:false",), False), (("-Xint",), False)):
            with self.subTest(opcoes=opcoes):
                self.assertEqual("Created JitMemoryRegion" in self.abrir(*opcoes), com_jit)


class LancadorDoProduto(ComInstalador):
    """O Lançador que o pacote leva, com o chaveiro de login de um usuário de teste: o macOS o acha
    pelo HOME, e a pasta pessoal aqui é temporária."""

    def setUp(self) -> None:
        super().setUp()
        self.casa = self.pasta / "casa"
        chaveiros = self.casa / "Library/Keychains"
        chaveiros.mkdir(parents=True)
        (self.casa / "Library/Preferences").mkdir()
        self.chaveiro = chaveiros / "login.keychain-db"
        self.ambiente = {**os.environ, "HOME": str(self.casa)}
        criar_chaveiro(self, self.chaveiro, self.ambiente)
        for lista in ("list-keychains", "default-keychain"):
            security(lista, "-d", "user", "-s", chaveiro=self.chaveiro, ambiente=self.ambiente)
        # Sem isto conferido, o Lançador poderia gravar no chaveiro de quem roda o teste.
        self.assertEqual(chaveiro_padrao(self.ambiente), str(self.chaveiro))
        self.certo("instalar", APK)
        self.app = self.lancadores / "Hello Kotlin.app"
        self.executavel = self.app / "Contents/MacOS/lancador"

    def test_abre_o_app_com_a_chave_do_cofre_no_chaveiro_do_usuario(self) -> None:
        log = self.pasta / "log.txt"
        with (
            log.open("w", encoding="utf-8") as saida,
            subprocess.Popen(
                [str(self.executavel), "--sem-janela"],
                env=self.ambiente,
                stdin=subprocess.DEVNULL,
                stdout=saida,
                stderr=saida,
            ) as processo,
        ):
            try:
                limite = time.monotonic() + PRAZO_S
                while "Activity.onResume" not in log.read_text(encoding="utf-8"):
                    self.assertIsNone(processo.poll(), log.read_text(encoding="utf-8")[-3000:])
                    self.assertLess(time.monotonic(), limite, "a Activity não foi retomada")
                    time.sleep(0.05)
            except BaseException:
                processo.kill()
                raise
            processo.send_signal(signal.SIGTERM)
            self.assertEqual(processo.wait(timeout=PRAZO_S), 0)
        self.assertNotIn("cofre de chaves", log.read_text(encoding="utf-8"))
        busca = ("find-generic-password", "-s", IDENTIFICADOR)
        item = security(*busca, chaveiro=self.chaveiro, ambiente=self.ambiente).stdout
        self.assertIn("APK Runtime: chaves do app", item)

    def test_nao_aceita_o_que_mude_codigo_pasta_ou_chaveiro(self) -> None:
        servicos, classpath = servicos_no_android()
        programa = ["-cp", classpath, "apkruntime.servicos.RoteiroDoCofre"]
        for opcoes in (
            ["--chaveiro"],
            ["--chaveiro", str(self.chaveiro)],
            servicos,
            ["--", *programa],
            ["--sem-janela", "--", *programa],
            ["--sem-janela", *servicos],
            ["--sem-janela", "--chaveiro"],
            ["-cp"],
            ["--raiz-leitura"],
            ["--acessibilidade"],
            ["--sem-janela", "--acessibilidade"],
        ):
            with self.subTest(opcoes=opcoes):
                r = subprocess.run(
                    [str(self.executavel), *opcoes],
                    env=self.ambiente,
                    stdin=subprocess.DEVNULL,
                    capture_output=True,
                    text=True,
                    check=False,
                    timeout=PRAZO_S,
                )
                self.assertEqual(r.returncode, 1, r.stderr[-2000:])
                self.assertIn("lançador: o Lançador só aceita o modo da janela", r.stderr)
        self.assertNotIn("com_opcoes", self.executavel.read_bytes().decode("latin-1"))
        pedidas = plistlib.loads((self.app / "Contents/Resources/abertura.plist").read_bytes())
        # O nome do arquivo é do Instalador: o programa do Lançador não o lê.
        self.assertEqual(pedidas.pop("arquivo"), self.app.name)
        self.assertNotIn(b"arquivo", self.executavel.read_bytes())
        self.assertEqual(sorted(pedidas), ["instalacao", "runtime"])


class Assinatura(ComInstalador):
    """A conferência da assinatura com o que o apksigner do SDK grava."""

    def test_esquemas_e_chaves_do_apksigner(self) -> None:
        minha = apk_de_teste.chave_de_depuracao()
        sem = apk_de_teste.SEM_ASSINATURA
        chaves = {
            "RSA de 4096 bits": apk_de_teste.chave_nova(self.pasta, "RSA", 4096),
            "curva P-256": apk_de_teste.chave_nova(self.pasta, "EC", 256),
        }
        self.recusado("APK sem assinatura", "instalar", sem)
        so_jar = ["--v1-signing-enabled", "true", "--v2-signing-enabled", "false"]
        so_jar += ["--v3-signing-enabled", "false", "--min-sdk-version", "21"]
        jar = apk_de_teste.assinar(sem, self.pasta / "jar.apk", minha, *so_jar)
        self.recusado("assinado só pelo esquema 1", "instalar", jar)
        for nome, chave in chaves.items():
            for esquema in ("v2", "v3"):
                outro = {"v2": "v3", "v3": "v2"}[esquema]
                apk = self.pasta / f"{esquema}.apk"
                apk_de_teste.assinar(sem, apk, chave, f"--{outro}-signing-enabled", "false")
                with self.subTest(chave=nome, esquema=esquema):
                    raiz = ["--raiz", str(self.pasta / f"{esquema}-{chave.deposito.stem}")]
                    comando = [str(COMANDO), *raiz, "instalar", str(apk)]
                    r = subprocess.run(comando, capture_output=True, text=True, check=False)
                    self.assertEqual(r.returncode, 0, r.stderr)
        subprocess.run([str(COMANDO), "--raiz", str(self.raiz), "instalar", str(APK)], check=True)
        de_outro = apk_de_teste.assinar(sem, self.pasta / "o.apk", chaves["curva P-256"])
        self.recusado("assinado por outra chave", "atualizar", PACOTE, de_outro)
        alterado = bytearray(APK.read_bytes())
        meio = re.search(rb"classes\.dex", alterado)
        assert meio
        alterado[meio.end() + 5000] ^= 1
        (self.pasta / "alterado.apk").write_bytes(alterado)
        self.recusado("não é o que foi assinado", "atualizar", PACOTE, self.pasta / "alterado.apk")


if __name__ == "__main__":
    unittest.main()
