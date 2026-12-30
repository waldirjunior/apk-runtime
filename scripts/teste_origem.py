# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta DI.7 do Degrau do Instalador: a origem de versões (ADR 0049), com o comando
apk-runtime do pacote, a rede do sistema e um servidor deste computador no lugar do GitHub.

O servidor responde como a API do GitHub e anota cada pedido, com os cabeçalhos. A pasta temporária
e a pessoal do comando são do teste: o que ele deixasse em disco apareceria nelas. A lógica, caso a
caso e sem rede, está em crates/instalador/src/origem/testes.rs."""

from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from apk_de_teste import RAIZ, assinar, chave_de_depuracao, chave_nova, montar

COMANDO = RAIZ / "saida" / "pacote" / "apk-runtime"
PACOTE = "apkruntime.hello"
REPOSITORIO = "/repos/dono/repo"
COLADO = "https://github.com/dono/repo/releases/tag/app-v0.0.75"
PRAZO_S = 60
MEGA = 1 << 20


class Resposta:
    """O que o servidor manda. Com `cai_em`, a conexão fecha depois desses bytes do corpo. Com
    `segura`, a segunda metade do corpo só vai depois do sinal."""

    def __init__(
        self,
        corpo: bytes = b"",
        estado: int = 200,
        cabecalhos: dict[str, str] | None = None,
        cai_em: int | None = None,
    ) -> None:
        self.corpo, self.estado, self.cai_em = corpo, estado, cai_em
        self.cabecalhos = cabecalhos or {}
        self.segura: threading.Event | None = None


class Servidor:
    def __init__(self) -> None:
        self.respostas: dict[str, Resposta] = {}
        self.pedidos: list[tuple[str, dict[str, str]]] = []
        servidor = self

        class Tratador(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def do_GET(self) -> None:
                servidor.pedidos.append((self.path, dict(self.headers.items())))
                resposta = servidor.respostas.get(self.path, Resposta(b"{}", 404))
                self.send_response(resposta.estado)
                self.send_header("Content-Length", str(len(resposta.corpo)))
                for nome, valor in resposta.cabecalhos.items():
                    self.send_header(nome, valor)
                self.end_headers()
                corpo = resposta.corpo[: resposta.cai_em]
                metade = len(corpo) // 2 if resposta.segura else 0
                try:
                    self.wfile.write(corpo[:metade])
                    if resposta.segura:
                        resposta.segura.wait(PRAZO_S)
                    self.wfile.write(corpo[metade:])
                except (BrokenPipeError, ConnectionResetError):
                    self.close_connection = True
                if resposta.cai_em is not None:
                    self.close_connection = True

            def log_message(self, *_: object) -> None:
                pass

        self.http = ThreadingHTTPServer(("127.0.0.1", 0), Tratador)
        self.http.daemon_threads = True
        self.endereco = f"http://127.0.0.1:{self.http.server_port}"
        self.thread = threading.Thread(target=self.http.serve_forever, daemon=True)
        self.thread.start()

    def fechar(self) -> None:
        self.http.shutdown()
        self.http.server_close()
        self.thread.join()

    def caminhos(self) -> list[str]:
        """Os caminhos pedidos desde a última pergunta."""
        caminhos = [caminho for caminho, _ in self.pedidos]
        self.pedidos.clear()
        return caminhos

    def responder(self, caminho: str, corpo: object, **resto: object) -> None:
        dados = corpo if isinstance(corpo, bytes) else json.dumps(corpo).encode()
        self.respostas[caminho] = Resposta(dados, **resto)  # type: ignore[arg-type]

    def tags(self, *tags: str) -> None:
        lista = [{"ref": f"refs/tags/{t}", "object": {"sha": "0" * 40}} for t in tags]
        self.responder(f"{REPOSITORIO}/git/matching-refs/tags/app-v", lista)

    def publicar(self, tag: str, arquivos: dict[str, bytes], resumo: str | None = None) -> None:
        """Como no GitHub, o endereço do arquivo redireciona para o lugar onde ele está guardado."""
        assets = []
        for nome, dados in arquivos.items():
            caminho, guardado = (
                f"/dono/repo/releases/download/{tag}/{nome}",
                f"/guardado/{tag}/{nome}",
            )
            onde = {"Location": self.endereco + guardado}
            self.responder(caminho, b"", estado=302, cabecalhos=onde)
            self.responder(guardado, dados)
            assets.append(
                {
                    "name": nome,
                    "state": "uploaded",
                    "size": len(dados),
                    "digest": f"sha256:{resumo or hashlib.sha256(dados).hexdigest()}",
                    "browser_download_url": self.endereco + caminho,
                }
            )
        versao = {"tag_name": tag, "prerelease": True, "body": "Olá 😀", "assets": assets}
        self.responder(f"{REPOSITORIO}/releases/tags/{tag}", versao)


class Origem(unittest.TestCase):
    pasta_da_classe: tempfile.TemporaryDirectory[str]
    apks: dict[str, Path]

    @classmethod
    def setUpClass(cls) -> None:
        if not COMANDO.exists():
            raise AssertionError(f"{COMANDO} ausente: rode scripts/testar")
        cls.pasta_da_classe = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.pasta_da_classe.cleanup)
        pasta = Path(cls.pasta_da_classe.name)
        minha, outra = chave_de_depuracao(), chave_nova(pasta, "EC", 256)
        novo = montar(pasta, "Olá 100", 100, "0.0.100")
        cls.apks = {
            "75": assinar(montar(pasta, "Olá 75", 75, "0.0.75"), pasta / "75.apk", minha),
            "100": assinar(novo, pasta / "100.apk", minha),
            "outra chave": assinar(novo, pasta / "chave.apk", outra),
            "outro pacote": assinar(
                montar(pasta, "Outro", 101, pacote="br.com.outro"), pasta / "outro.apk", minha
            ),
            "mais antigo": assinar(montar(pasta, "Olá 74", 74), pasta / "74.apk", minha),
        }

    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name).resolve()
        for nome in ("tmp", "casa"):
            (self.pasta / nome).mkdir()
        self.instalacao = self.pasta / "Instalacoes" / PACOTE
        self.servidor = Servidor()
        self.addCleanup(self.servidor.fechar)
        self.certo("instalar", str(self.apks["75"]))
        self.servidor.publicar("app-v0.0.75", {"app-0.0.75.apk": self.apks["75"].read_bytes()})

    def comando(self, *argumentos: str) -> subprocess.CompletedProcess[str]:
        lugares = ("--raiz", str(self.pasta / "Instalacoes"), "--github", self.servidor.endereco)
        casa = str(self.pasta / "casa")
        ambiente = {"HOME": casa, "CFFIXED_USER_HOME": casa, "TMPDIR": str(self.pasta / "tmp")}
        return subprocess.run(
            [str(COMANDO), *lugares, *argumentos],
            capture_output=True,
            text=True,
            check=False,
            timeout=PRAZO_S,
            env={**os.environ, **ambiente},
        )

    def certo(self, *argumentos: str) -> str:
        r = self.comando(*argumentos)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout

    def errado(self, *argumentos: str) -> str:
        r = self.comando(*argumentos)
        self.assertEqual((r.returncode, r.stdout), (1, ""), r.stderr)
        return r.stderr

    def ligar(self) -> None:
        self.certo("origem", "ligar", PACOTE, COLADO)
        self.servidor.caminhos()

    def oferecer(self, dados: bytes, resumo: str | None = None) -> None:
        """Liga o app e publica estes bytes como a versão 0.0.100."""
        self.ligar()
        self.servidor.tags("app-v0.0.75", "app-v0.0.100")
        self.servidor.publicar("app-v0.0.100", {"app-0.0.100.apk": dados}, resumo)

    def recusa(self) -> str:
        """O motivo de a atualização não acontecer, com o app e o disco como estavam."""
        registro = (self.instalacao / "instalacao.json").read_bytes()
        erro = self.errado("origem", "atualizar", PACOTE)
        self.assertEqual((self.instalacao / "instalacao.json").read_bytes(), registro)
        self.assertEqual((self.instalacao / "base.apk").read_bytes(), self.apks["75"].read_bytes())
        self.assertFalse((self.instalacao / "anterior.apk").exists())
        self.nada_ficou()
        return erro

    def nada_ficou(self) -> None:
        for nome in ("tmp", "casa"):
            self.assertEqual(sorted((self.pasta / nome).rglob("*")), [], nome)

    def test_liga_procura_atualiza_e_desliga(self) -> None:
        self.assertEqual(
            self.certo("origem", "ligar", PACOTE, COLADO),
            "repositório: dono/repo\nversões: as que começam com app-v\n"
            f"arquivo: app-{{versao}}.apk\n{PACOTE} ligado a esta origem\n",
        )
        dados = self.instalacao / "dados" / "guardado"
        dados.write_text("meu", encoding="utf-8")
        # As outras tags são de outro produto do repositório, e a ordem é pelo número.
        self.servidor.tags(
            "app-v0.0.100", "app-v0.0.75", "app-v0.0.9", "app-vitrine-9.0", "desktop-v9.0"
        )
        self.servidor.publicar("app-v0.0.100", {"app-0.0.100.apk": self.apks["100"].read_bytes()})
        self.servidor.caminhos()

        self.assertIn(
            "saiu a versão 0.0.100 (prévia), em app-0.0.100.apk",
            self.certo("origem", "procurar", PACOTE),
        )
        pedidos = self.servidor.caminhos()
        self.assertEqual(
            pedidos,
            [
                f"{REPOSITORIO}/git/matching-refs/tags/app-v",
                f"{REPOSITORIO}/releases/tags/app-v0.0.100",
            ],
            "procurar não baixa nada",
        )

        self.assertEqual(
            self.certo("origem", "atualizar", PACOTE),
            f"{PACOTE} atualizado: da versão 0.0.75 para a 0.0.100, com os dados preservados\n",
        )
        baixado = "/app-v0.0.100/app-0.0.100.apk"
        self.assertEqual(
            self.servidor.caminhos(),
            [*pedidos, f"/dono/repo/releases/download{baixado}", f"/guardado{baixado}"],
        )
        self.assertEqual((self.instalacao / "base.apk").read_bytes(), self.apks["100"].read_bytes())
        self.assertEqual(dados.read_text(encoding="utf-8"), "meu")
        nenhuma = f"{PACOTE}: nenhuma versão mais nova que a instalada, 0.0.100\n"
        self.assertEqual(self.certo("origem", "atualizar", PACOTE), nenhuma)
        self.assertEqual(self.servidor.caminhos(), pedidos[:1])

        self.assertIn("desligado de dono/repo", self.certo("origem", "desligar", PACOTE))
        self.assertIn("não está ligado", self.errado("origem", "procurar", PACOTE))
        self.assertEqual(self.servidor.caminhos(), [])
        self.nada_ficou()

    def test_nada_no_pedido_diz_quem_e_a_pessoa_nem_o_computador(self) -> None:
        self.oferecer(self.apks["100"].read_bytes())
        self.certo("origem", "atualizar", PACOTE)
        self.assertEqual(len(self.servidor.pedidos), 4)
        comuns = {
            "Host": self.servidor.endereco.removeprefix("http://"),
            "User-Agent": "APK-Runtime",
            "Accept-Language": "*",
            "Accept-Encoding": "identity",
            "Connection": "keep-alive",
        }
        da_api = {"Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2026-03-10"}
        for caminho, cabecalhos in self.servidor.pedidos:
            do_arquivo = {"Accept": "application/octet-stream"}
            mais = da_api if caminho.startswith("/repos/") else do_arquivo
            self.assertEqual(cabecalhos, {**comuns, **mais}, caminho)

    def test_sem_pedido_da_pessoa_nao_ha_conexao(self) -> None:
        self.oferecer(self.apks["100"].read_bytes())
        self.certo("listar")
        self.certo("atualizar", PACOTE, str(self.apks["100"]))
        self.certo("voltar", PACOTE)
        self.certo("remover", PACOTE)
        self.assertIn("não está instalado", self.errado("origem", "ligar", PACOTE, COLADO))
        self.assertEqual(self.servidor.caminhos(), [])

    def test_o_apk_que_nao_e_do_app_e_recusado(self) -> None:
        for nome, motivo in (
            ("outra chave", "assinado por outra chave"),
            ("outro pacote", "é o APK de br.com.outro"),
            ("mais antigo", "mais antiga que a instalada"),
        ):
            with self.subTest(nome):
                self.oferecer(self.apks[nome].read_bytes())
                self.assertIn(motivo, self.recusa())

    def test_o_resumo_errado_e_um_download_errado(self) -> None:
        self.oferecer(self.apks["100"].read_bytes(), resumo="0" * 64)
        self.assertIn("veio errado, e foi apagado", self.recusa())

    def test_a_rede_que_cai_no_meio(self) -> None:
        dados = self.apks["100"].read_bytes()
        self.oferecer(dados)
        guardado = self.servidor.respostas["/guardado/app-v0.0.100/app-0.0.100.apk"]
        guardado.cai_em = len(dados) // 2
        self.assertIn("a conexão com o GitHub caiu no meio", self.recusa())
        guardado.cai_em = None
        self.certo("origem", "atualizar", PACOTE)

    def test_o_limite_de_pedidos_diz_quanto_esperar(self) -> None:
        self.ligar()
        fim = str(int(time.time()) + 600)
        limite = {"X-RateLimit-Remaining": "0", "X-RateLimit-Reset": fim}
        caminho = f"{REPOSITORIO}/git/matching-refs/tags/app-v"
        self.servidor.responder(caminho, {}, estado=403, cabecalhos=limite)
        self.assertIn("tente de novo em 10 minutos", self.recusa())
        self.assertEqual(self.servidor.caminhos(), [caminho])
        self.assertIn("tente de novo em ", self.errado("origem", "procurar", PACOTE))
        self.assertEqual(self.servidor.caminhos(), [], "até lá, o GitHub não é procurado")

    def test_a_resposta_enorme_ou_malformada(self) -> None:
        self.ligar()
        caminho = f"{REPOSITORIO}/git/matching-refs/tags/app-v"
        for corpo, motivo in (
            (b"[" + b" " * 9 * MEGA + b"]", "passou de 8388608 bytes"),
            (b"[" * MEGA, "não foi entendida"),
            (b"<html>", "não foi entendida"),
            (b"\xff\xfe", "não foi entendida"),
        ):
            with self.subTest(motivo, corpo=corpo[:6]):
                self.servidor.responder(caminho, corpo)
                self.assertIn(motivo, self.recusa())
        # O arquivo que passa do tamanho anunciado é cortado ali.
        self.oferecer(self.apks["100"].read_bytes())
        guardado = self.servidor.respostas["/guardado/app-v0.0.100/app-0.0.100.apk"]
        guardado.corpo += b"x" * 32 * MEGA
        self.assertIn("a resposta passou de ", self.recusa())

    def test_o_redirecionamento_para_outro_site_nao_e_seguido(self) -> None:
        self.oferecer(self.apks["100"].read_bytes())
        outro = Servidor()
        self.addCleanup(outro.fechar)
        outro.respostas["/a.apk"] = Resposta(self.apks["100"].read_bytes())
        caminho = "/dono/repo/releases/download/app-v0.0.100/app-0.0.100.apk"
        fora = f"{outro.endereco}/a.apk"
        self.servidor.responder(caminho, b"", estado=302, cabecalhos={"Location": fora})
        self.assertIn(f"um endereço que não é dele, e nada foi pedido lá: {fora}", self.recusa())
        self.assertEqual(outro.caminhos(), [])

    def test_o_endereco_que_nao_serve_e_o_uso_errado(self) -> None:
        for endereco in ("https://exemplo.com/a", "https://github.com/dono/repo"):
            self.assertIn("releases/tag/", self.errado("origem", "ligar", PACOTE, endereco))
        for argumentos in (("ligar", PACOTE), ("procurar",), ("outro",), ()):
            r = self.comando("origem", *argumentos)
            self.assertEqual(r.returncode, 2, argumentos)
            self.assertIn("uso: apk-runtime", r.stderr)
        self.assertEqual(self.servidor.caminhos(), [])

    def test_o_comando_nao_carrega_a_parte_do_host_que_nao_usa(self) -> None:
        r = subprocess.run(["otool", "-L", COMANDO], capture_output=True, text=True, check=True)
        bibliotecas = set(re.findall(r"/([^/ ]+) \(compat", r.stdout))
        self.assertLessEqual(
            bibliotecas,
            {
                "Foundation",
                "CoreFoundation",
                "libobjc.A.dylib",
                "libSystem.B.dylib",
                "libiconv.2.dylib",
            },
        )
        avisos = (COMANDO.parent / "AVISOS.txt").read_text(encoding="utf-8")
        [dele] = re.findall(r"^apk-runtime\n    (.+)$", avisos, re.M)
        self.assertIn("objc2-foundation ", dele)
        self.assertNotIn("objc2-app-kit ", dele)


if __name__ == "__main__":
    unittest.main()
