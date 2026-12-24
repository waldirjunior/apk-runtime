# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""O servidor de teste da rede (Degrau 6, D6.1), só neste computador: gera na hora as autoridades e
os certificados, com o openssl do macOS, e abre o Servidor.java, que atende até o fim do `with`.

`certificados` é a pasta que o Runtime recebe no lugar da confiança do Mac (ADR 0043). Nada vai para
o chaveiro."""

from __future__ import annotations

import hashlib
import os
import subprocess
import tempfile
from datetime import datetime, timedelta, timezone
from pathlib import Path
from types import TracebackType

RAIZ = Path(__file__).resolve().parent.parent
SERVIDOR = RAIZ / "tests" / "degrau-6-primeira-entrega" / "servidor" / "Servidor.java"
OPENSSL = "/usr/bin/openssl"
JAVA_17 = Path(
    os.environ.get("JAVA_HOME", "/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home")
)
PRAZO_S = 30
CHAVE_NOVA = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256"]
CHAVE_NOVA += ["-pkeyopt", "ec_param_enc:named_curve", "-nodes"]
# De cada porta com TLS: a autoridade que assina, os nomes e em quantos dias vence.
CERTIFICADOS = {
    "certo": ("sistema", "DNS:localhost,IP:127.0.0.1", 30),
    "vencido": ("sistema", "DNS:localhost", -1),
    "outro": ("sistema", "DNS:outro.invalid", 30),
    "recusado": ("sistema", "DNS:localhost", 30),
    "usuario": ("usuario", "DNS:localhost,DNS:usuario.invalid", 30),
    "desconhecido": ("ninguem", "DNS:localhost", 30),
}


class ServidorDeTeste:
    def __enter__(self) -> ServidorDeTeste:
        self._pasta = tempfile.TemporaryDirectory()
        self.pasta = Path(self._pasta.name).resolve()
        self.certificados = self.pasta / "certificados"
        self._gerar()
        self._processo = subprocess.Popen(
            [str(JAVA_17 / "bin" / "java"), str(SERVIDOR), str(self.pasta / "portas")],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
        )
        assert self._processo.stdout
        self.portas: dict[str, int] = {}
        for linha in self._processo.stdout:
            nome, _, valor = linha.strip().partition("=")
            if nome == "pronto":
                return self
            self.portas[nome] = int(valor)
        self.__exit__(None, None, None)
        raise RuntimeError(f"o servidor de teste não abriu: {self._processo.returncode}")

    def __exit__(
        self,
        tipo: type[BaseException] | None,
        erro: BaseException | None,
        pilha: TracebackType | None,
    ) -> None:
        self._processo.communicate(timeout=PRAZO_S)
        self._pasta.cleanup()

    def propriedades(self) -> str:
        """As portas, no formato do java.util.Properties."""
        return "".join(f"{nome}={porta}\n" for nome, porta in self.portas.items())

    def em_der(self, nome: str, destino: Path) -> None:
        """Grava o certificado de uma porta em DER."""
        pem = self.pasta / "portas" / f"{nome}.pem"
        self._openssl("x509", "-in", pem, "-outform", "DER", "-out", destino)

    def _openssl(self, *argumentos: str | Path, entrada: bytes | None = None) -> bytes:
        r = subprocess.run(
            [OPENSSL, *map(str, argumentos)], input=entrada, capture_output=True, check=False
        )
        if r.returncode != 0:
            raise RuntimeError(f"openssl {argumentos[0]}: {r.stderr.decode()}")
        return r.stdout

    def _gerar(self) -> None:
        autoridades, portas = self.pasta / "autoridades", self.pasta / "portas"
        for pasta in (autoridades, portas):
            pasta.mkdir()
        for nome in ("sistema", "usuario", "recusados"):
            (self.certificados / nome).mkdir(parents=True)
        for nome in ("sistema", "usuario", "ninguem"):
            self._openssl(
                *("req", "-x509", *CHAVE_NOVA, "-sha256", "-days", "30"),
                *("-subj", f"/O=APK Runtime/CN=Autoridade de teste: {nome}"),
                *(
                    "-keyout",
                    autoridades / f"{nome}.chave.pem",
                    "-out",
                    autoridades / f"{nome}.pem",
                ),
            )
            if nome != "ninguem":
                # O nome do arquivo é por onde o Android procura a autoridade.
                pem = autoridades / f"{nome}.pem"
                resumo = self._openssl("x509", "-in", pem, "-noout", "-subject_hash_old")
                destino = self.certificados / nome / f"{resumo.decode().strip()}.0"
                self._openssl("x509", "-in", pem, "-outform", "DER", "-out", destino)
        # O `openssl ca`, e não o `x509 -req`, porque só ele dá as duas datas de um vencido.
        configuracao = self.pasta / "ca.cnf"
        (self.pasta / "emitidos").write_text("", encoding="utf-8")
        (self.pasta / "serie").write_text("01\n", encoding="utf-8")
        agora = datetime.now(timezone.utc)
        for nome, (autoridade, nomes, dias) in CERTIFICADOS.items():
            configuracao.write_text(
                "[ca]\ndefault_ca=esta\n[esta]\n"
                f"database={self.pasta}/emitidos\nserial={self.pasta}/serie\n"
                f"new_certs_dir={self.pasta}\ndefault_md=sha256\npolicy=politica\n"
                "[politica]\ncommonName=supplied\n"
                f"[extensoes]\nsubjectAltName={nomes}\nextendedKeyUsage=serverAuth\n",
                encoding="utf-8",
            )
            pedido = self.pasta / "pedido.pem"
            self._openssl(
                *("req", "-new", *CHAVE_NOVA, "-subj", f"/CN={nome}", "-out", pedido),
                *("-keyout", portas / f"{nome}.chave.pem"),
            )
            inicio, fim = agora - timedelta(days=60), agora + timedelta(days=dias)
            self._openssl(
                *("ca", "-batch", "-notext", "-config", configuracao, "-extensions", "extensoes"),
                *("-startdate", f"{inicio:%y%m%d%H%M%SZ}", "-enddate", f"{fim:%y%m%d%H%M%SZ}"),
                *("-cert", autoridades / f"{autoridade}.pem"),
                *("-keyfile", autoridades / f"{autoridade}.chave.pem"),
                *("-in", pedido, "-out", portas / f"{nome}.pem"),
            )
        publica = self._openssl("x509", "-in", portas / "recusado.pem", "-noout", "-pubkey")
        der = self._openssl("pkey", "-pubin", "-outform", "DER", entrada=publica)
        lista = self.certificados / "recusados" / "pubkey_sha256_blocklist.txt"
        lista.write_text(hashlib.sha256(der).hexdigest(), encoding="utf-8")
