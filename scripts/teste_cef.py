# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do motor das páginas dos WebViews sem o ART (Degrau 4, D4.2): roda
glue/cef/teste_da_pagina.cc, que inicia o CEF na janela de teste do macOS e faz o papel do app, e
confere de fora o que ele não vê.

O programa confere, por dentro, o que a página recebe e devolve. Aqui ficam: a janela com a página
contra a referência versionada; os processos auxiliares, com hardened runtime e sandbox, e nenhum
deles vivo no fim; a CPU de todos com a página parada; os arquivos, só na pasta de dados; o servidor
local sem nenhuma conexão; e o Keychain do usuário sem item novo nem alterado, sinal de que o
Chromium não o abriu e de que o macOS não pediu acesso a ele. A janela não toma o foco.

O mesmo programa roda de novo dentro do perfil de sandbox de um app (ADR 0029), numa Instalação de
caminho comprido como o de verdade: os auxiliares o herdam, no lugar da sandbox do Chromium. Um caso
usa a escala 1 e o outro a 2, a Retina, seja qual for o monitor ligado.

Fora do perfil, cada tentativa de rede do processo é contada (rede/contador.c, na pasta de testes
do Degrau 4), porque o servidor local não veria uma consulta de nome nem um envio a outro lugar. No
fim, o app é aberto de novo com os mesmos dados, morto com SIGKILL e aberto mais uma vez.

Um terceiro caso abre e fecha o motor várias vezes, com a GPU ainda no primeiro quadro da página.
"""

from __future__ import annotations

import os
import plistlib
import re
import select
import shutil
import signal
import socket
import sqlite3
import struct
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import zlib
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_janela import app_em_primeiro_plano, cpu_por_processo, pids_do_grupo
from teste_sandbox import PERFIL, SONDA

RAIZ = Path(__file__).resolve().parent.parent
MONTADO = RAIZ / "saida" / "cef" / "bin"
REFERENCIAS = RAIZ / "tests" / "degrau-4-webview" / "referencias"
PRAZO_S = 120
PRAZO_DOS_ORFAOS_S = 5
FECHAMENTOS = 12
FECHAMENTOS_JUNTOS = 3
# Parada, a página não tem trabalho periódico. Os segundos medidos começam 2 s depois da última
# carga e ainda pegam a limpeza de memória do Chromium.
CPU_EM_REPOUSO_MAXIMA = 0.01
# O desenho é do Skia do Chromium na GPU e o texto, da fonte do sistema: uma borda de letra pode
# mudar de um nível de cor com o driver, e nenhuma outra coisa muda.
NIVEIS_TOLERADOS = 3
PIXELS_TOLERADOS = 0.001
# O armazenamento é o serviço do Chromium que não roda no processo do app.
CONTADOR = RAIZ / "tests" / "degrau-4-webview" / "rede" / "contador.c"
# O que a página do teste mostra, digita, erra e escreve no console, e que não é para guardar.
NAO_VAI_AO_DISCO = ("Ação útil", "ação é útil", "segredo-do-erro", "segredo-do-console")
ARMAZENAMENTO = "storage.mojom.StorageService"
AUXILIARES = ("renderer", ARMAZENAMENTO)
# O Chromium pergunta ao macOS, no início, se a máquina é gerenciada; não há como desligar.
CONSULTA_DO_CHROMIUM = "/usr/bin/profiles status -type enrollment"


def ler_png(caminho: Path) -> tuple[int, int, bytes]:
    """A largura, a altura e os pixels RGB de um PNG de 8 bits por canal, sem entrelaçamento."""
    dados = caminho.read_bytes()
    posicao, comprimidos, largura, altura = 8, b"", 0, 0
    while posicao < len(dados):
        tamanho, tipo = struct.unpack_from(">I4s", dados, posicao)
        corpo = dados[posicao + 8 : posicao + 8 + tamanho]
        if tipo == b"IHDR":
            largura, altura, *formato = struct.unpack(">IIBBBBB", corpo)
            if formato != [8, 2, 0, 0, 0]:
                raise ValueError(f"{caminho}: PNG fora do formato das referências: {formato}")
        elif tipo == b"IDAT":
            comprimidos += corpo
        posicao += tamanho + 12
    linhas = zlib.decompress(comprimidos)
    passo = largura * 3 + 1
    if any(linhas[y * passo] for y in range(altura)):
        raise ValueError(f"{caminho}: PNG com filtro de linha, que as referências não usam")
    return largura, altura, b"".join(linhas[y * passo + 1 : (y + 1) * passo] for y in range(altura))


def gravar_png(caminho: Path, largura: int, altura: int, rgb: bytes) -> None:
    def pedaco(tipo: bytes, corpo: bytes) -> bytes:
        soma = zlib.crc32(tipo + corpo)
        return struct.pack(">I", len(corpo)) + tipo + corpo + struct.pack(">I", soma)

    linhas = b"".join(b"\0" + rgb[y * largura * 3 : (y + 1) * largura * 3] for y in range(altura))
    caminho.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + pedaco(b"IHDR", struct.pack(">IIBBBBB", largura, altura, 8, 2, 0, 0, 0))
        + pedaco(b"IDAT", zlib.compress(linhas, 9))
        + pedaco(b"IEND", b"")
    )


def rgb_de_rgba(pixels: bytes) -> bytes:
    rgb = bytearray(len(pixels) // 4 * 3)
    rgb[0::3], rgb[1::3], rgb[2::3] = pixels[0::4], pixels[1::4], pixels[2::4]
    return bytes(rgb)


def rgb_de_bgra(pixels: bytes) -> bytes:
    rgb = bytearray(len(pixels) // 4 * 3)
    rgb[0::3], rgb[1::3], rgb[2::3] = pixels[2::4], pixels[1::4], pixels[0::4]
    return bytes(rgb)


def diferentes(uma: bytes, outra: bytes) -> tuple[int, int]:
    """Quantos pixels passam de NIVEIS_TOLERADOS em algum canal, e a maior diferença."""
    maior = [max(abs(a - b) for a, b in zip(uma[c::3], outra[c::3])) for c in range(3)]
    fora = {
        i
        for c in range(3)
        for i, (a, b) in enumerate(zip(uma[c::3], outra[c::3]))
        if abs(a - b) > NIVEIS_TOLERADOS
    }
    return len(fora), max(maior)


def item_do_keychain() -> str:
    """Os atributos do item em que o Chromium guarda a chave dele, sem ler o segredo, o que não abre
    pedido de acesso; vazio se o item não existe."""
    return subprocess.run(
        ["security", "find-generic-password", "-s", "Chromium Safe Storage"],
        capture_output=True,
        text=True,
        check=False,
    ).stdout


def fora_da_instalacao() -> set[str]:
    """As pastas do usuário em que o CEF e o AppKit gravariam em nome do motor."""
    biblioteca = Path.home() / "Library"
    nomes = re.compile(r"apkruntime|teste-da-pagina|^CEF$", re.I)
    return {
        str(item)
        for pasta in ("Application Support", "Caches", "Logs", "Preferences", "HTTPStorages")
        if (biblioteca / pasta).is_dir()
        for item in (biblioteca / pasta).iterdir()
        if nomes.search(item.name)
    }


class ServidorLocal:
    """Uma porta local que conta as conexões que recebe."""

    def __init__(self) -> None:
        self.conexoes = 0
        self._soquete = socket.create_server(("127.0.0.1", 0))
        self.porta = self._soquete.getsockname()[1]
        threading.Thread(target=self._atender, daemon=True).start()

    def _atender(self) -> None:
        while True:
            try:
                conexao, _ = self._soquete.accept()
            except OSError:
                return
            self.conexoes += 1
            conexao.close()

    def fechar(self) -> None:
        self._soquete.close()


class Observador:
    """Os processos que o motor cria, do começo ao fim, pela linha de comando de cada um."""

    def __init__(self, app: int) -> None:
        self.comandos: dict[int, str] = {}
        self.frentes: set[int] = set()
        self.paginas_juntas = 0
        self._app = app
        self._fim = threading.Event()
        self._executor = ThreadPoolExecutor(1)
        self._observacao = self._executor.submit(self._observar)

    def _observar(self) -> None:
        while not self._fim.wait(0.02):
            grupo = pids_do_grupo(self._app)
            if novos := grupo - {self._app} - self.comandos.keys():
                self._ler(novos)
            paginas = [p for p in grupo if papel(self.comandos.get(p, "")) == "renderer"]
            self.paginas_juntas = max(self.paginas_juntas, len(paginas))
            if (frente := app_em_primeiro_plano()) in grupo:
                self.frentes.add(frente)

    def _ler(self, novos: set[int]) -> None:
        pids = ",".join(map(str, novos | {self._app}))
        saida = subprocess.run(
            ["ps", "-ww", "-o", "pid=,command=", "-p", pids],
            capture_output=True,
            text=True,
            check=False,
        ).stdout
        lidos = {int(pid): c for pid, c in (i.split(None, 1) for i in saida.splitlines())}
        proprio = lidos.pop(self._app, None)
        # Antes do exec o filho ainda tem a linha do app, e depois da saída só o nome entre
        # parênteses.
        self.comandos |= {p: c for p, c in lidos.items() if c != proprio and c[0] != "("}

    def parar(self) -> None:
        self._fim.set()
        self._executor.shutdown()
        self._observacao.result()


def area_de_teste(pid: int) -> str:
    """O texto da área de transferência com nome próprio que o hospedeiro usa na janela de teste."""
    script = (
        'use framework "AppKit"\n'
        "set area to current application's NSPasteboard's pasteboardWithName:"
        f'"apkruntime.teste.{pid}"\n'
        'return (area\'s stringForType:"public.utf8-plain-text") as text'
    )
    r = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, check=True)
    return r.stdout.rstrip("\n")


def papel(comando: str) -> str:
    """O tipo de um auxiliar do CEF, ou a linha inteira de um programa que não é auxiliar."""
    tipo = re.search(r"--type=(\S+)", comando)
    servico = re.search(r"--utility-sub-type=(\S+)", comando)
    return (servico or tipo).group(1) if tipo else comando.strip()


class Motor(unittest.TestCase):
    def setUp(self) -> None:
        self.assertTrue(
            (MONTADO / "teste-da-pagina").is_file(), "motor ausente: rode scripts/compilar-cef"
        )
        self.pasta = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, self.pasta)
        self.servidor = ServidorLocal()
        self.addCleanup(self.servidor.fechar)

    def ambiente(self, sistema: Path, temporaria: Path) -> dict[str, str]:
        fachada = (
            f"raiz\tleitura\t/system\t{sistema}\n"
            f"raiz\tescrita\t/data/dalvik-cache\t{temporaria}\nuid\t2000"
        )
        return {"APKRUNTIME_FACHADA": fachada, "HOME": "/data/local/tmp", "PATH": "/usr/bin:/bin"}

    def rodar(
        self,
        montado: Path,
        dados: Path,
        ambiente: dict[str, str],
        escala: int,
        antes: tuple[str, ...] = (),
    ) -> dict:
        """Roda o programa e junta o que ele imprime com o que se vê dele de fora."""
        visto: dict = {"linhas": [], "cpu": []}
        (dados / "app_webview").mkdir(parents=True)
        with (self.pasta / "erros.txt").open("w") as erros:
            processo = subprocess.Popen(
                [
                    *antes,
                    str(montado / "teste-da-pagina"),
                    str(montado / "cef"),
                    str(dados / "app_webview"),
                    str(dados / "janela.rgba"),
                    str(self.servidor.porta),
                    str(escala),
                ],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=erros,
                env=ambiente,
                start_new_session=True,
            )
        assert processo.stdin is not None and processo.stdout is not None
        visto["app"] = processo.pid
        observador = Observador(processo.pid)
        prazo = time.monotonic() + PRAZO_S
        pendente = b""
        try:
            while True:
                if time.monotonic() > prazo:
                    raise TimeoutError("\n".join(visto["linhas"]))
                if not select.select([processo.stdout], [], [], 1)[0]:
                    continue
                bloco = os.read(processo.stdout.fileno(), 65536)
                if not bloco:
                    break
                *completas, pendente = (pendente + bloco).split(b"\n")
                for linha in completas:
                    visto["linhas"].append(linha.decode())
                    if linha in (b"parado", b"fim do repouso"):
                        visto["cpu"].append((time.monotonic(), cpu_por_processo(processo.pid)))
                    if linha == b"fim do repouso":
                        processo.stdin.write(b"\n")
                        processo.stdin.close()
            visto["codigo"] = processo.wait(timeout=10)
        finally:
            if processo.poll() is None:
                os.killpg(processo.pid, signal.SIGKILL)
                processo.wait()
            observador.parar()
            processo.stdin.close()
            processo.stdout.close()
        visto["comandos"], visto["frentes"] = observador.comandos, observador.frentes
        visto["paginas_juntas"] = observador.paginas_juntas
        fim = time.monotonic() + 5
        while pids_do_grupo(processo.pid) and time.monotonic() < fim:
            time.sleep(0.05)
        visto["restantes"] = pids_do_grupo(processo.pid)
        contexto = "\n".join(visto["linhas"]) + "\n"
        contexto += (self.pasta / "erros.txt").read_text(errors="replace")[-4000:]
        self.assertEqual(visto["codigo"], 0, contexto)
        self.assertNotIn("FALHA", contexto)
        self.assertIn("ok    o motor encerrou", visto["linhas"], contexto)
        return visto

    def conferir_auxiliares(self, visto: dict) -> list[str]:
        """Só os dois auxiliares ficam com a página, e as linhas de comando de todos."""
        comandos = visto["comandos"]
        parados = visto["cpu"][0][1].keys() - {visto["app"]}
        self.assertEqual(
            sorted(papel(comandos.get(p, "não visto")) for p in parados), sorted(AUXILIARES)
        )
        vistos = Counter(map(papel, comandos.values()))
        self.assertLessEqual(vistos.keys(), {*AUXILIARES, CONSULTA_DO_CHROMIUM})
        self.assertEqual(vistos[ARMAZENAMENTO], 1)
        # O da página pode terminar enquanto a de erro está no lugar dela, e a carga seguinte abre
        # outro.
        self.assertLessEqual(visto["paginas_juntas"], 2, "o da página, e o da página de erro")
        return [c for c in comandos.values() if papel(c) in AUXILIARES]

    def test_pagina_na_janela_nativa(self) -> None:
        keychain, fora = item_do_keychain(), fora_da_instalacao()
        temporaria, dados = self.pasta / "tmp", self.pasta / "dados"
        temporaria.mkdir()
        contador = self.pasta / "contador.dylib"
        subprocess.run(["clang", "-dynamiclib", "-o", str(contador), str(CONTADOR)], check=True)
        ambiente = {
            **self.ambiente(RAIZ / "compilacao" / "sistema", temporaria),
            "DYLD_INSERT_LIBRARIES": str(contador),
            "CONTADOR_DA_REDE": str(self.pasta / "rede.txt"),
        }
        visto = self.rodar(MONTADO, dados, ambiente, escala=1)

        with self.subTest("nada fica rodando, e nada toma o foco"):
            self.assertEqual(visto["restantes"], set())
            self.assertEqual(visto["frentes"], set())
        with self.subTest("dois processos auxiliares, na sandbox"):
            for comando in self.conferir_auxiliares(visto):
                self.assertNotIn("--no-sandbox", comando)
        with self.subTest("hardened runtime no auxiliar"):
            assinatura = subprocess.run(
                ["codesign", "-dv", str(MONTADO / "cef" / "auxiliar-do-cef")],
                capture_output=True,
                text=True,
                check=True,
            ).stderr
            self.assertRegex(assinatura, r"flags=0x[0-9a-f]+\([^)]*runtime[^)]*\)")
        with self.subTest("nenhuma conexão, envio nem consulta de nome"):
            contado = (self.pasta / "rede.txt").read_text().splitlines()
            self.assertIn("contando ", contado)
            self.assertEqual([c for c in contado if not c.startswith(("contando ", "rota "))], [])
        with self.subTest("a cópia feita na página fica na área de transferência de teste"):
            self.assertEqual(area_de_teste(visto["app"]), "do terminal")
        with self.subTest("nem o conteúdo da página nem o endereço dela ficam no disco"):
            self.conferir_disco(dados / "app_webview")
        with self.subTest("os dados da página e os auxiliares, com o app morto no meio"):
            self.reabrir_e_matar(dados, ambiente)
        with self.subTest("rede fechada, Keychain intocado e arquivos só na Instalação"):
            self.assertEqual(self.servidor.conexoes, 0)
            self.assertEqual(item_do_keychain(), keychain)
            self.assertEqual(fora_da_instalacao(), fora)
        with self.subTest("página parada"):
            (t0, antes), (t1, depois) = visto["cpu"]
            # O processo de armazenamento sai sozinho quando fica sem uso.
            gasto = sum(cpu - antes.get(pid, 0) for pid, cpu in depois.items())
            fracao = gasto / (t1 - t0)
            print(f"medida: CPU do app e dos auxiliares com a página parada: {fracao:.2%}")
            self.assertLessEqual(fracao, CPU_EM_REPOUSO_MAXIMA)
        with self.subTest("a janela igual à referência"):
            self.comparar(visto["linhas"], (dados / "janela.rgba").read_bytes())

    def conferir_disco(self, perfil: Path) -> None:
        arquivos = [f for f in perfil.rglob("*") if f.is_file()]
        for texto in NAO_VAI_AO_DISCO:
            formas = (texto.encode(), texto.encode("utf-16-le"))
            achados = [f.name for f in arquivos if any(b in f.read_bytes() for b in formas)]
            self.assertEqual(achados, [], texto)
        historico = sqlite3.connect(perfil / "Default" / "History")
        self.addCleanup(historico.close)
        self.assertEqual(historico.execute("select url from urls").fetchall(), [])

    def reabrir_e_matar(self, dados: Path, ambiente: dict[str, str]) -> None:
        for matar in (True, False):
            processo = subprocess.Popen(
                [
                    *(str(MONTADO / "teste-da-pagina"), str(MONTADO / "cef")),
                    *(str(dados / "app_webview"), "", "0", "1", "reabrir"),
                ],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                env=ambiente,
                text=True,
                start_new_session=True,
            )
            assert processo.stdin is not None and processo.stdout is not None
            linhas = list(iter(processo.stdout.readline, "pronto\n"))
            self.assertEqual([i for i in linhas if i.startswith("FALHA")], [])
            self.assertGreater(len(pids_do_grupo(processo.pid)), 1, "a página tem auxiliar")
            if matar:
                processo.kill()
            else:
                processo.stdin.write("\n")
            processo.stdin.close()
            self.assertEqual(processo.wait(timeout=10), -signal.SIGKILL if matar else 0)
            fim = time.monotonic() + PRAZO_DOS_ORFAOS_S
            while (restam := pids_do_grupo(processo.pid)) and time.monotonic() < fim:
                time.sleep(0.05)
            processo.stdout.close()
            self.assertEqual(restam, set(), "auxiliares vivos depois do app")

    def test_fechar_com_um_quadro_a_caminho(self) -> None:
        """O motor encerra com a GPU ainda no primeiro quadro da página. Sem esperar por ela, caía
        em 99 de 108 execuções."""
        temporaria = self.pasta / "tmp"
        temporaria.mkdir()
        ambiente = self.ambiente(RAIZ / "compilacao" / "sistema", temporaria)

        def abrir_e_fechar(vez: int) -> tuple[int, str]:
            dados = self.pasta / f"dados-{vez}"
            dados.mkdir()
            fim = subprocess.run(
                [
                    *(str(MONTADO / "teste-da-pagina"), str(MONTADO / "cef")),
                    *(str(dados), "", "0", "1", "fechar"),
                ],
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                env=ambiente,
                check=False,
                timeout=PRAZO_S,
                start_new_session=True,
            )
            return fim.returncode, fim.stdout + fim.stderr[-2000:]

        with ThreadPoolExecutor(FECHAMENTOS_JUNTOS) as juntos:
            fins = list(juntos.map(abrir_e_fechar, range(FECHAMENTOS)))
        self.assertEqual([codigo for codigo, _ in fins], [0] * FECHAMENTOS, fins)
        for _, saida in fins:
            self.assertIn("ok    o motor encerrou", saida)

    def test_no_sandbox_de_um_app(self) -> None:
        # O perfil só deixa ler o Runtime e a Instalação: o que o teste usa vai para dentro deles.
        runtime = self.pasta / "runtime"
        subprocess.run(["cp", "-cR", str(MONTADO), str(runtime)], check=True)
        shutil.copytree(RAIZ / "compilacao" / "sistema", runtime / "sistema")
        sonda = runtime / "sonda"
        frameworks = ("-framework", "Security", "-framework", "CoreFoundation")
        subprocess.run(["clang", "-o", str(sonda), str(SONDA), *frameworks], check=True)
        nome = "um.app.de.teste.com.nome.comprido"
        instalacao = self.pasta / "Library/Application Support/APK Runtime/Instalacoes" / nome
        dados, temporaria = instalacao / "dados", instalacao / "temporaria"
        for criar in (dados, instalacao / "dados-de-aparelho", temporaria):
            criar.mkdir(parents=True)
        parametros = {
            "RUNTIME": runtime,
            "INSTALACAO": instalacao,
            "TEMPORARIA": temporaria,
            "LANCADOR": runtime,
            "IDENTIFICADOR": f"apkruntime.app.{nome}",
        }
        pacote = temporaria / "pacote-do-cef"
        pacote.mkdir()
        with (pacote / "Info.plist").open("wb") as info:
            plistlib.dump({"CFBundleIdentifier": parametros["IDENTIFICADOR"]}, info)
        no_perfil = [f"{chave}={valor}" for chave, valor in parametros.items()]
        ambiente = {
            **self.ambiente(runtime / "sistema", temporaria),
            "APKRUNTIME_PACOTE_DO_SANDBOX": str(pacote),
            "MAC_CHROMIUM_TMPDIR": str(temporaria),
        }
        antes = (str(sonda), "--perfil", str(PERFIL), *no_perfil, "--", "--exec")
        visto = self.rodar(runtime, dados, ambiente, 2, antes)
        self.assertEqual(visto["restantes"], set())
        self.assertEqual(self.servidor.conexoes, 0)
        for comando in self.conferir_auxiliares(visto):
            self.assertIn("--no-sandbox", comando)
        with self.subTest("a janela igual à referência"):
            self.comparar(visto["linhas"], (dados / "janela.rgba").read_bytes())

    def comparar(self, linhas: list[str], pixels: bytes) -> None:
        [foto] = [linha for linha in linhas if linha.startswith("foto ")]
        largura, altura = map(int, foto.removeprefix("foto ").split("x"))
        rgb = rgb_de_rgba(pixels)
        referencia = REFERENCIAS / f"motor-{largura}x{altura}.png"
        obtida = RAIZ / "saida" / "cef" / referencia.name
        gravar_png(obtida, largura, altura, rgb)
        self.assertTrue(referencia.is_file(), f"sem a referência {referencia}; a obtida: {obtida}")
        self.assertEqual(ler_png(referencia)[:2], (largura, altura))
        quantos, maior = diferentes(rgb, ler_png(referencia)[2])
        print(f"medida: janela contra a referência: {quantos} pixels fora, maior diferença {maior}")
        self.assertLessEqual(quantos, largura * altura * PIXELS_TOLERADOS, f"obtida: {obtida}")


if __name__ == "__main__":
    unittest.main()
