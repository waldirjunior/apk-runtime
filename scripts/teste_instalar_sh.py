# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste do instalar.sh, a linha que instala o APK Runtime (compilacao/dmg/instalar.sh), com o DMG
de scripts/gerar-dmg e um servidor deste computador no lugar do GitHub.

O script entra pela entrada padrão, como na linha, e com o /bin/bash do macOS. A pasta Aplicativos,
a pessoal e a temporária são do teste, por --de-teste, que ele recebe em toda execução: sem ela, o
script escreveria na pasta Aplicativos do Mac. O open é sempre um de mentira, e nenhuma janela abre.
O caminho até um app aberto está em teste_montar_versao.py.

O que só um Mac limpo mostra: o app aberto pelo macOS, a regra de uma empresa que o recuse e a
permissão que o macOS pode pedir a um Terminal que troca um app."""

from __future__ import annotations

import contextlib
import os
import plistlib
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from collections.abc import Callable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_dmg import DMGS, marcados, montar, o_dmg
from teste_origem import Servidor

INSTALAR = DMGS / "instalar.sh"
APP = "APK Runtime.app"
QUARENTENA = "com.apple.quarantine"
PRAZO_S = 180
# Chamado com o caminho do app, anota-o e deixa um processo com o nome do programa dele.
ABRIR = """printf '%s\\n' "$1" >>"$PASTA/abertos"
(exec -a "$1/Contents/MacOS/janela" sleep 20) >/dev/null 2>&1 &
"""


def comecar(texto: str, pasta: Path, endereco: str, *opcoes: str) -> subprocess.Popen[str]:
    """O script, com as pastas do Mac dentro da dada: Aplicativos, casa, tmp e ferramentas."""
    # Quem é posto em segundo plano por um shell herda o Ctrl+C desligado, e o passaria adiante.
    signal.signal(signal.SIGINT, signal.default_int_handler)
    casa = str(pasta / "casa")
    processo = subprocess.Popen(
        ["/bin/bash", "-s", "--", "--de-teste", str(pasta), endereco, *opcoes],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        errors="replace",
        start_new_session=True,
        env={
            **os.environ,
            "HOME": casa,
            "CFFIXED_USER_HOME": casa,
            "TMPDIR": str(pasta / "tmp"),
        },
    )
    assert processo.stdin
    processo.stdin.write(texto)
    processo.stdin.close()
    processo.stdin = None
    return processo


def ferramenta(pasta: Path, nome: str, corpo: str) -> None:
    """Um programa que o script acha antes do que o macOS tem com esse nome."""
    arquivo = pasta / "ferramentas" / nome
    arquivo.parent.mkdir(parents=True, exist_ok=True)
    arquivo.write_text(f"#!/bin/bash\nPASTA='{pasta}'\n{corpo}\n", encoding="utf-8")
    arquivo.chmod(0o755)


class ComInstalar(unittest.TestCase):
    dmg: bytes

    @classmethod
    def setUpClass(cls) -> None:
        if not INSTALAR.is_file():
            raise AssertionError(f"{INSTALAR} ausente: rode scripts/gerar-dmg")
        cls.dmg = o_dmg().read_bytes()

    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        # Com espaço no caminho, como a de quem tem um no nome.
        self.pasta = Path(pasta.name).resolve() / "um teste"
        for nome in ("Aplicativos", "ferramentas", "casa", "tmp"):
            (self.pasta / nome).mkdir(parents=True)
        self.aplicativos = self.pasta / "Aplicativos"
        self.pessoal = self.pasta / "casa/Applications"
        self.app = self.aplicativos / APP
        self.ferramenta("open", ABRIR)
        self.idioma("pt-BR")
        self.servidor = Servidor()
        self.addCleanup(self.servidor.fechar)
        self.servir(self.dmg)

    def servir(self, dados: bytes, **resto: object) -> None:
        self.servidor.responder(f"/{o_dmg().name}", dados, **resto)

    def ferramenta(self, nome: str, corpo: str) -> None:
        ferramenta(self.pasta, nome, corpo)

    def idioma(self, qual: str) -> None:
        self.ferramenta("defaults", f'printf \'(\\n    "{qual}",\\n    "en-US"\\n)\\n\'')

    def comecar(self, *opcoes: str, texto: str | None = None) -> subprocess.Popen[str]:
        texto = texto or INSTALAR.read_text(encoding="utf-8")
        processo = comecar(texto, self.pasta, self.servidor.endereco, *opcoes)
        self.addCleanup(self.terminar, processo)
        return processo

    def terminar(self, processo: subprocess.Popen[str]) -> None:
        with contextlib.suppress(ProcessLookupError, PermissionError):
            os.killpg(processo.pid, signal.SIGKILL)
        processo.communicate()

    def rodar(self, *opcoes: str, texto: str | None = None) -> tuple[int, str, str]:
        processo = self.comecar(*opcoes, texto=texto)
        saida, erro = processo.communicate(timeout=PRAZO_S)
        return processo.returncode, saida, erro

    def certo(self, *opcoes: str) -> str:
        codigo, saida, erro = self.rodar(*opcoes)
        self.assertEqual((codigo, erro), (0, ""), saida)
        self.nada_sobrou()
        return saida

    def recusado(self, motivo: str, *opcoes: str) -> str:
        """Uma frase com o motivo, e tudo como estava. Devolve o que foi dito até ali."""
        antes = self.instalado()
        codigo, saida, erro = self.rodar(*opcoes)
        self.assertEqual(codigo, 1, saida + erro)
        self.assertIn(motivo, erro)
        # O curl também diz o que houve com ele.
        nossas = [linha for linha in erro.splitlines() if not linha.startswith("curl: ")]
        self.assertEqual(len(nossas), 1, erro)
        self.assertEqual(self.instalado(), antes)
        self.nada_sobrou()
        return saida

    def instalado(self) -> dict[str, tuple[int, int]]:
        """O que há nas duas pastas de aplicativos, com o inode: um app trocado tem outro."""
        achado = {}
        for pasta in (self.aplicativos, self.pessoal):
            for item in [pasta, *sorted(pasta.glob("*")), *sorted(pasta.glob(".*"))]:
                if item.exists() or item.is_symlink():
                    dito = item.lstat()
                    achado[str(item)] = (dito.st_ino, dito.st_mode)
        return achado

    def nada_sobrou(self) -> None:
        self.assertEqual(list((self.pasta / "tmp").iterdir()), [])
        for pasta in (self.aplicativos, self.pessoal):
            self.assertEqual(list(pasta.glob(".apk-runtime*")), [])
        self.assertFalse(self.montado(), "o DMG ficou montado")

    def montado(self) -> bool:
        dito = subprocess.run(["mount"], capture_output=True, text=True, check=True).stdout
        return f" on {self.pasta / 'tmp'}" in dito

    def por_um_app(self, onde: Path, identificador: str) -> None:
        (onde / "Contents/MacOS").mkdir(parents=True)
        info = plistlib.dumps({"CFBundleIdentifier": identificador})
        (onde / "Contents/Info.plist").write_bytes(info)
        (onde / "Contents/antigo").write_text("sou o de antes", encoding="utf-8")

    def esperar(self, condicao: Callable[[], object], motivo: str) -> None:
        limite = time.monotonic() + PRAZO_S
        while not condicao():
            self.assertLess(time.monotonic(), limite, motivo)
            time.sleep(0.01)


class Instala(ComInstalar):
    def conferir_o_app(self, app: Path) -> None:
        subprocess.run(["codesign", "--verify", "--strict", "--deep", str(app)], check=True)
        self.assertEqual(marcados(app), [])
        self.assertFalse((app / "Contents/antigo").exists())

    def test_instala_e_abre(self) -> None:
        saida = self.certo()
        versao = o_dmg().stem.removeprefix("APK-Runtime-")
        self.assertIn(f"Pronto: o APK Runtime {versao} está em {self.app}.", saida)
        self.conferir_o_app(self.app)
        abertos = (self.pasta / "abertos").read_text(encoding="utf-8")
        self.assertEqual(abertos, f"{self.app}\n")
        self.assertEqual(self.servidor.caminhos(), [f"/{o_dmg().name}"], "só o DMG é baixado")
        self.assertFalse(self.pessoal.exists())
        self.assertEqual(list((self.pasta / "casa").iterdir()), [])

    def test_troca_o_de_antes_sem_abrir_e_fala_ingles(self) -> None:
        self.por_um_app(self.app, "apkruntime.instalador")
        self.idioma("es-ES")
        saida = self.certo("--no-open")
        self.assertIn("Done: APK Runtime ", saida)
        self.assertNotRegex(saida, "Pronto|Baixando|Instalando")
        self.conferir_o_app(self.app)
        self.assertFalse((self.pasta / "abertos").exists())

    def test_sem_poder_escrever_na_do_mac_vai_para_a_pessoal(self) -> None:
        self.aplicativos.chmod(0o555)
        self.addCleanup(self.aplicativos.chmod, 0o755)
        self.assertIn(f"está em {self.pessoal / APP}.", self.certo("--sem-abrir"))
        self.conferir_o_app(self.pessoal / APP)
        # Se depois ela puder escrever na outra, não fica com dois.
        self.aplicativos.chmod(0o755)
        self.assertIn(f"está em {self.pessoal / APP}.", self.certo("--sem-abrir"))
        self.assertFalse(self.app.exists())

    def test_o_mac_que_nao_abre_o_app(self) -> None:
        self.ferramenta("open", "exit 1")
        codigo, _, erro = self.rodar()
        self.assertEqual(codigo, 1)
        self.assertEqual(
            erro,
            f"Ele está em {self.app}, mas o Mac não o abriu. Se o Mac é de uma empresa, a regra "
            "pode ser dela.\n",
        )
        self.conferir_o_app(self.app)
        self.nada_sobrou()


class Recusa(ComInstalar):
    """Cada recusa diz o motivo numa frase e deixa tudo como estava."""

    def test_o_mac_que_nao_serve(self) -> None:
        for nome, corpo, motivo in (
            ("uname", "echo Linux", "só funciona em Mac."),
            ("sysctl", "echo 0", "Apple Silicon"),
            ("sysctl", "exit 1", "Apple Silicon"),
            ("sw_vers", "echo 14.3.9", "pede o macOS 14.4 ou mais novo, e este Mac tem o 14.3.9."),
            ("sw_vers", "echo 13.9", "pede o macOS 14.4"),
        ):
            with self.subTest(corpo):
                self.ferramenta(nome, corpo)
                self.recusado(motivo)
                (self.pasta / "ferramentas" / nome).unlink()
        self.assertEqual(self.servidor.caminhos(), [], "nada foi baixado")
        # O servidor sem o arquivo é o que mostra que estas passam.
        self.servidor.respostas.clear()
        for versao in ("14.4", "14.10", "15.0", "26"):
            with self.subTest(versao):
                self.ferramenta("sw_vers", f"echo {versao}")
                self.recusado("O download não terminou")

    def test_o_download_cortado(self) -> None:
        self.servir(self.dmg, cai_em=len(self.dmg) // 2)
        self.recusado("O download não terminou, e nada foi instalado.")

    def test_o_arquivo_que_nao_e_o_desta_versao(self) -> None:
        self.servir(self.dmg[:-1] + bytes([self.dmg[-1] ^ 1]))
        self.recusado("o SHA-256 não confere. Nada foi instalado.")
        self.servir(self.dmg + b"x")
        self.recusado("O download não terminou")

    def test_o_disco_sem_espaco(self) -> None:
        imagem = self.pasta / "disco.sparseimage"
        criar = ("hdiutil", "create", "-quiet", "-type", "SPARSE", "-fs", "APFS", "-size", "300m")
        subprocess.run([*criar, "-volname", "Teste do APK Runtime", str(imagem)], check=True)
        montar(self, imagem, self.aplicativos)
        self.recusado("Falta espaço no disco de")
        # No mesmo disco, o download e o app somam.
        tamanhos = re.findall(r"tamanho_do_(\w+)='(\d+)'", INSTALAR.read_text(encoding="utf-8"))
        dmg, app = (int(dict(tamanhos)[nome]) // 1000 for nome in ("dmg", "app"))
        linha = "echo Filesystem; echo /dev/disk9 1 1"
        for livres, motivo in (
            (dmg + app * 11 // 10 - 1000, "Falta espaço no disco de"),
            (dmg + app * 11 // 10 + 1000, "O download não terminou"),
        ):
            with self.subTest(livres):
                self.servidor.respostas.clear()
                self.ferramenta("df", f"{linha} {livres} 1% /")
                self.recusado(motivo)

    def test_sem_nenhuma_pasta_em_que_escrever(self) -> None:
        casa = self.pasta / "casa"
        for pasta in (self.aplicativos, casa):
            pasta.chmod(0o555)
            self.addCleanup(pasta.chmod, 0o755)
        self.recusado("Você não pode escrever em")

    def test_o_app_de_outro_no_lugar(self) -> None:
        self.por_um_app(self.app, "com.exemplo.outro")
        self.recusado("já há um app chamado APK Runtime que não é este.")
        self.assertTrue((self.app / "Contents/antigo").is_file())
        shutil.rmtree(self.app)
        # Um link para o nosso, em outro lugar, também não é o app.
        self.por_um_app(self.pasta / "longe.app", "apkruntime.instalador")
        self.app.symlink_to(self.pasta / "longe.app")
        self.recusado("já há um app chamado APK Runtime que não é este.")
        self.app.unlink()
        self.app.write_text("um arquivo", encoding="utf-8")
        self.recusado("já há um app chamado APK Runtime que não é este.")
        self.assertEqual(self.servidor.caminhos(), [], "nada foi baixado")

    def test_o_app_aberto(self) -> None:
        self.por_um_app(self.app, "apkruntime.instalador")
        aberto = subprocess.Popen(
            ["/bin/bash", "-c", 'exec -a "$0" sleep 100', self.app / "Contents/MacOS/janela"]
        )
        self.addCleanup(aberto.wait)
        self.addCleanup(aberto.kill)
        self.recusado("O APK Runtime está aberto. Feche a janela dele e rode de novo.")
        self.assertEqual(self.servidor.caminhos(), [], "nada foi baixado")

    def test_a_quarentena_nao_e_tirada(self) -> None:
        marca = f"xattr -w {QUARENTENA} '0083;00000000;Teste;'"
        self.ferramenta("curl", f'/usr/bin/curl "$@" && {marca} "$PASTA"/tmp/*/*.dmg')
        # Quem a tirasse passaria por aqui.
        self.ferramenta("xattr", 'echo "$*" >>"$PASTA/xattr"; exec /usr/bin/xattr "$@"')
        saida = self.recusado("marcou o que foi baixado como quarentena")
        self.assertNotIn("Instalando", saida, "o DMG marcado foi aberto")
        usos = (self.pasta / "xattr").read_text(encoding="utf-8").splitlines()
        self.assertEqual([uso for uso in usos if not uso.startswith(("-r /", "-w "))], [])

    def test_o_mac_que_nao_deixa_o_programa_rodar(self) -> None:
        tirar = 'chmod -x "$4/Contents/Resources/Runtime/apk-runtime"'
        self.ferramenta("codesign", f'case "$4" in "$PASTA/Aplicativos"*) {tirar} ;; esac')
        self.recusado("Este Mac não deixou o APK Runtime rodar.")

    def test_a_assinatura_que_nao_confere(self) -> None:
        self.ferramenta("codesign", "exit 1")
        self.recusado("A assinatura do APK Runtime não confere, e nada foi instalado.")

    def test_a_troca_que_o_mac_nao_deixa(self) -> None:
        """Como quando o macOS não dá ao Terminal a permissão de mudar um app."""
        self.por_um_app(self.app, "apkruntime.instalador")
        tirar_o_velho, por_o_novo = '*"/velho.app"', f'*"/{APP}"'
        self.ferramenta("mv", f'case "$3" in {tirar_o_velho}) exit 1 ;; esac; exec /bin/mv "$@"')
        self.recusado("ele ficou como estava.")
        do_lado = f'case "$2" in */.apk-runtime.*{por_o_novo}) exit 1 ;; esac'
        self.ferramenta("mv", f'{do_lado}; exec /bin/mv "$@"')
        self.recusado("e nada mudou lá.")
        self.assertTrue((self.app / "Contents/antigo").is_file())

    def test_o_uso_errado(self) -> None:
        for opcoes in (("--outra",), ("--sem-abrir", "mais"), ("",)):
            with self.subTest(opcoes):
                codigo, saida, erro = self.rodar(*opcoes)
                self.assertEqual((codigo, saida), (2, ""), erro)
                self.assertTrue(erro.startswith("uso: instalar.sh"), erro)


class Interrompido(ComInstalar):
    def interromper(self, quando: Callable[[], object], sinal: signal.Signals) -> str:
        antes = self.instalado()
        processo = self.comecar()
        self.esperar(quando, "o momento não chegou")
        # O Ctrl+C do Terminal vai para o grupo inteiro: o script e o que ele roda.
        os.killpg(processo.pid, sinal)
        _, erro = processo.communicate(timeout=PRAZO_S)
        self.assertEqual(processo.returncode, 128 + sinal, erro)
        self.assertEqual(self.instalado(), antes)
        self.assertFalse((self.pasta / "abertos").exists())
        self.nada_sobrou()
        return erro

    def ao_lado(self) -> list[Path]:
        return list(self.aplicativos.glob(".apk-runtime.*/*/Contents/Resources/Runtime/*"))

    def test_no_download(self) -> None:
        self.por_um_app(self.app, "apkruntime.instalador")
        self.servir(self.dmg)
        solta = threading.Event()
        self.addCleanup(solta.set)
        self.servidor.respostas[f"/{o_dmg().name}"].segura = solta
        baixando = lambda: list((self.pasta / "tmp").glob("*/*.dmg"))  # noqa: E731
        erro = self.interromper(baixando, signal.SIGINT)
        self.assertTrue(erro.endswith("Interrompido. Nada foi instalado.\n"), erro)

    def test_na_montagem(self) -> None:
        """Ele espera a montagem acabar, para poder desfazê-la."""
        montar = 'touch "$PASTA/comecou"; sleep 1; /usr/bin/hdiutil "$@" && touch "$PASTA/montou"'
        self.ferramenta(
            "hdiutil", f'[[ $1 != attach ]] || {{ {montar}; exit; }}; exec /usr/bin/hdiutil "$@"'
        )
        self.interromper((self.pasta / "comecou").exists, signal.SIGINT)
        self.assertTrue((self.pasta / "montou").exists(), "a montagem foi cortada no meio")

    def test_na_copia(self) -> None:
        self.por_um_app(self.app, "apkruntime.instalador")
        for sinal in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            with self.subTest(sinal):
                self.interromper(self.ao_lado, sinal)
        # E da vez seguinte ele instala.
        self.certo("--sem-abrir")
        self.assertFalse((self.app / "Contents/antigo").exists())


class OTexto(ComInstalar):
    def test_e_o_do_dmg_ao_lado(self) -> None:
        texto = INSTALAR.read_text(encoding="utf-8")
        self.assertEqual(re.findall(r"@[A-Z0-9_]+@", texto), [])
        dito = subprocess.run(
            ["shasum", "-a", "256", str(o_dmg())], capture_output=True, text=True, check=True
        )
        self.assertIn(f"sha256='{dito.stdout.split()[0]}'", texto)
        self.assertIn(f"tamanho_do_dmg='{len(self.dmg)}'", texto)
        # O bash 3.2 leva o primeiro byte de um acento para o nome da variável colada nele.
        self.assertEqual(re.findall(r"\$\w*[a-z_][^\x00-\x7f]", texto, re.A), [])
        # Fora do teste, só por HTTPS, também para onde o GitHub mandar.
        self.assertIn("protocolo=https\n", texto)
        self.assertIn('--proto "=$protocolo" --proto-redir "=$protocolo"', texto)

    def test_cortado_ele_nao_faz_nada(self) -> None:
        """Só a última linha começa o trabalho. O corte do teste vai até o começo dela: no meio, sem
        os argumentos do teste, ele rodaria na pasta do Mac."""
        texto = INSTALAR.read_text(encoding="utf-8")
        fim = texto.rindex("\nprincipal ")
        self.assertEqual(texto[fim:], '\nprincipal "$@"\n')
        antes = self.instalado()
        for corte in (*range(0, fim, fim // 60), fim):
            _, saida, _ = self.rodar(texto=texto[:corte] or "\n")
            self.assertEqual(saida, "", f"cortado em {corte}")
        self.assertEqual(self.servidor.caminhos(), [])
        self.assertEqual(self.instalado(), antes)
        self.nada_sobrou()

    def test_o_endereco_de_teste_e_so_deste_computador(self) -> None:
        for endereco in (
            "https://exemplo.com",
            "http://127.0.0.1",
            "http://127.0.0.1:80/x",
            "http://127.0.0.1.exemplo.com:80",
        ):
            with self.subTest(endereco):
                self.servidor.endereco, certo = endereco, self.servidor.endereco
                codigo, saida, _ = self.rodar()
                self.servidor.endereco = certo
                self.assertEqual((codigo, saida), (2, ""))


if __name__ == "__main__":
    unittest.main()
