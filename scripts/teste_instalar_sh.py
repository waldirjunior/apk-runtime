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
import unicodedata
import unittest
from collections.abc import Callable
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from teste_dmg import DMGS, marcados, montar, o_dmg
from teste_janela import RAIZ
from teste_origem import Servidor

INSTALAR = DMGS / "instalar.sh"
APP = "APK Runtime.app"
QUARENTENA = "com.apple.quarantine"
PRAZO_S = 180
# Chamado com o caminho do app, anota-o e deixa um processo com o nome do programa dele, sem os
# links do caminho, como o do macOS.
ABRIR = """printf '%s\\n' "$1" >>"$PASTA/abertos"
(exec -a "$(cd "$1" && /bin/pwd -P)/Contents/MacOS/janela" sleep 20) >/dev/null 2>&1 &
"""


def comecar(
    texto: str,
    pasta: Path,
    endereco: str,
    *opcoes: str,
    ambiente: dict[str, str | None] | None = None,
) -> subprocess.Popen[str]:
    """O script, com as pastas do Mac dentro da dada: Aplicativos, casa, tmp e ferramentas. No
    `ambiente`, nulo tira a variável."""
    # Quem é posto em segundo plano por um shell herda estes dois desligados, e os passaria adiante.
    signal.signal(signal.SIGINT, signal.default_int_handler)
    signal.signal(signal.SIGQUIT, signal.SIG_DFL)
    casa = str(pasta / "casa")
    variaveis = {
        **os.environ,
        "HOME": casa,
        "CFFIXED_USER_HOME": casa,
        "TMPDIR": str(pasta / "tmp"),
        **(ambiente or {}),
    }
    processo = subprocess.Popen(
        ["/bin/bash", "-s", "--", "--de-teste", str(pasta), endereco, *opcoes],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        errors="replace",
        start_new_session=True,
        env={nome: valor for nome, valor in variaveis.items() if valor is not None},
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
    ambiente: dict[str, str | None]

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
        self.addCleanup(self.desmontar)
        for nome in ("Aplicativos", "ferramentas", "casa", "tmp"):
            (self.pasta / nome).mkdir(parents=True)
        self.aplicativos = self.pasta / "Aplicativos"
        self.pessoal = self.pasta / "casa/Applications"
        self.app = self.aplicativos / APP
        self.ambiente = {}
        self.ferramenta("open", ABRIR)
        self.idioma("pt-BR")
        self.servidor = Servidor()
        self.addCleanup(self.servidor.fechar)
        self.servir(self.dmg)

    def servir(self, dados: bytes, **resto: object) -> None:
        self.servidor.responder(f"/{o_dmg().name}", dados, **resto)

    def ferramenta(self, nome: str, corpo: str) -> None:
        ferramenta(self.pasta, nome, corpo)

    def sem_ferramenta(self, nome: str) -> None:
        (self.pasta / "ferramentas" / nome).unlink()

    def idioma(self, qual: str) -> None:
        self.ferramenta("defaults", f'printf \'(\\n    "{qual}",\\n    "en-US"\\n)\\n\'')

    def comecar(self, *opcoes: str, texto: str | None = None) -> subprocess.Popen[str]:
        texto = texto or INSTALAR.read_text(encoding="utf-8")
        endereco = self.servidor.endereco
        processo = comecar(texto, self.pasta, endereco, *opcoes, ambiente=self.ambiente)
        self.addCleanup(self.terminar, processo)
        return processo

    def terminar(self, processo: subprocess.Popen[str]) -> None:
        with contextlib.suppress(ProcessLookupError, PermissionError):
            os.killpg(processo.pid, signal.SIGKILL)
        processo.communicate()

    def matar(self, processo: subprocess.Popen[str]) -> None:
        """Ele e o que ele roda, até o último: enquanto um deles existe, a trava pode ser dele."""
        os.killpg(processo.pid, signal.SIGKILL)
        processo.wait()
        self.esperar(lambda: not self.no_grupo(processo.pid), "o grupo morto não saiu")

    def no_grupo(self, grupo: int) -> bool:
        dito = subprocess.run(["ps", "-axo", "pgid="], capture_output=True, text=True, check=True)
        return str(grupo) in dito.stdout.split()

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
        self.assertEqual(list((self.pasta / "tmp").glob("**/instalar-apk-runtime*")), [])
        for pasta in (self.aplicativos, self.pessoal):
            self.assertEqual(list(pasta.glob(".apk-runtime*")), [])
        self.assertEqual(self.montados(), [], "o DMG ficou montado")

    def montados(self) -> list[Path]:
        volumes = self.pasta.rglob("instalar-apk-runtime.*/volume")
        return [volume for volume in volumes if volume.is_mount()]

    def desmontar(self) -> None:
        """O que o script deixou, quando o teste falha."""
        for volume in self.montados():
            subprocess.run(["hdiutil", "detach", "-quiet", "-force", str(volume)], check=True)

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

    def test_quem_nao_pode_trocar_o_do_mac_sabe_que_ficou_com_dois(self) -> None:
        self.por_um_app(self.app, "apkruntime.instalador")
        self.aplicativos.chmod(0o555)
        self.addCleanup(self.aplicativos.chmod, 0o755)
        saida = self.certo("--sem-abrir")
        self.assertIn(
            f"Há outro APK Runtime em {self.aplicativos}, que a sua conta não pode trocar: use o "
            f"de {self.pessoal}.",
            saida,
        )
        self.assertTrue((self.app / "Contents/antigo").is_file())

    def test_a_pasta_atras_de_um_link(self) -> None:
        """Como a pasta pessoal em outro disco. O acento é o de um nome de disco."""
        self.aplicativos.chmod(0o555)
        self.addCleanup(self.aplicativos.chmod, 0o755)
        longe = self.pasta / "Outro disco é"
        longe.mkdir()
        self.pessoal.symlink_to(longe)
        [real] = self.pasta.glob("Outro*")
        self.assertIn(f"está em {real / APP}.", self.certo())
        # O app que o open de mentira deixou aberto tem o nome sem o link.
        self.recusado("O APK Runtime está aberto. Feche a janela dele e rode de novo.")

    def test_a_pasta_temporaria_escrita_de_outro_jeito(self) -> None:
        """Com outra caixa e outra forma do acento, e com o que o shasum mudaria na saída dele."""
        nome = "tmp/Área \\n a\nb"
        (self.pasta / unicodedata.normalize("NFD", nome)).mkdir()
        self.ambiente["TMPDIR"] = str(self.pasta / unicodedata.normalize("NFC", nome.swapcase()))
        self.certo("--sem-abrir")

    def test_o_que_a_pessoa_configurou_nao_vira_acusacao(self) -> None:
        """Os módulos de outro Perl, um ~/.curlrc, opções do grep e do bash e uma umask que fecha
        tudo para os outros."""
        modulo = self.pasta / "perl/Digest/SHA.pm"
        modulo.parent.mkdir(parents=True)
        modulo.write_text("die 'de outro Perl';", encoding="utf-8")
        for variavel in ("PERL5LIB", "PERLLIB"):
            self.ambiente[variavel] = str(self.pasta / "perl")
        self.ambiente["PERL5OPT"] = "-MDigest::SHA"
        self.ambiente["GREP_OPTIONS"] = "-v"
        self.ambiente["SHELLOPTS"] = "errexit:noglob:nounset:pipefail"
        curlrc = self.pasta / "casa/.curlrc"
        curlrc.write_text('include\nuser-agent = "do curlrc"\n', encoding="utf-8")
        self.addCleanup(os.umask, os.umask(0o077))
        self.certo("--sem-abrir")
        [(_, cabecalhos)] = self.servidor.pedidos
        self.assertEqual(cabecalhos["User-Agent"], "do curlrc", "o proxy de lá não valeria")
        fechados = [
            p for p in (self.app, *self.app.rglob("*")) if p.stat().st_mode & 0o044 != 0o044
        ]
        self.assertEqual(fechados, [], "as outras contas do Mac não o abrem")

    def test_o_disco_que_so_sai_na_ultima_tentativa(self) -> None:
        contar = 'vez=$(($(cat "$PASTA/vez" 2>/dev/null) + 1)); echo $vez >"$PASTA/vez"'
        falhar = f"[[ $1 != detach ]] || {{ {contar}; ((vez >= 6)) || exit 16; }}"
        self.ferramenta("hdiutil", f'{falhar}; exec /usr/bin/hdiutil "$@"')
        self.certo("--sem-abrir")
        self.assertEqual((self.pasta / "vez").read_text(encoding="utf-8"), "6\n")

    def test_o_app_de_antes_com_uma_pasta_sem_escrita_sai(self) -> None:
        self.por_um_app(self.app, "apkruntime.instalador")
        (self.app / "Contents/MacOS/dentro").write_text("", encoding="utf-8")
        (self.app / "Contents/MacOS").chmod(0o555)
        self.certo("--sem-abrir")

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
        self.aplicativos.chmod(0o444)
        self.recusado(f"Não dá para ler a pasta {self.aplicativos}.")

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

    def test_a_segunda_falha_da_troca_nao_perde_o_app_de_antes(self) -> None:
        """O velho saiu, o novo não entra, e o velho não volta."""
        trava = 'case "$3" in */velho.app) chmod 555 "$PASTA/Aplicativos" ;; esac; exit $saiu'
        for corpo in (
            f'/bin/mv "$@"; saiu=$?; {trava}',
            'case "$2" in */.apk-runtime.*) exit 1 ;; esac; exec /bin/mv "$@"',
        ):
            with self.subTest(corpo):
                self.por_um_app(self.app, "apkruntime.instalador")
                self.ferramenta("mv", corpo)
                codigo, _, erro = self.rodar("--sem-abrir")
                self.aplicativos.chmod(0o755)
                [velho] = self.aplicativos.glob(".apk-runtime.*/*")
                self.assertTrue((velho / "Contents/antigo").is_file())
                self.assertEqual(
                    (codigo, erro),
                    (
                        1,
                        f"O Mac não deixou pôr o app novo em {self.aplicativos} nem devolver o de "
                        f"antes, que está em {velho}. Rode de novo para ele voltar, ou mova-o "
                        "você.\n",
                    ),
                )
                # Da vez seguinte ele volta, também se o resto não der certo.
                self.sem_ferramenta("mv")
                self.servidor.respostas.clear()
                codigo, saida, erro = self.rodar()
                self.assertIn(f"que estava em {self.aplicativos} voltou para lá.", saida)
                self.assertIn("O download não terminou", erro)
                self.assertTrue((self.app / "Contents/antigo").is_file())
                self.nada_sobrou()
                shutil.rmtree(self.app)
                self.servir(self.dmg)

    def test_a_pasta_temporaria_que_nao_existe(self) -> None:
        self.ambiente["TMPDIR"] = str(self.pasta / "nao/ha")
        self.recusado(f"O Mac não criou uma pasta temporária em {self.pasta / 'nao/ha'}.")

    def test_sem_saber_qual_e_a_pasta_pessoal(self) -> None:
        """Vazia, ela seria a pasta Aplicativos do Mac. A do teste aceita o app, para que um script
        que siga em frente não chegue à outra."""
        for casa in ("", None, "relativa"):
            with self.subTest(casa):
                self.ambiente["HOME"] = casa
                self.recusado("A variável HOME não diz qual é a sua pasta pessoal.")
        self.assertEqual(self.servidor.caminhos(), [], "nada foi baixado")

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
        for sinal in (signal.SIGINT, signal.SIGQUIT):
            with self.subTest(sinal):
                self.interromper((self.pasta / "comecou").exists, sinal)
                self.assertTrue((self.pasta / "montou").exists(), "a montagem foi cortada no meio")
                for marca in ("comecou", "montou"):
                    (self.pasta / marca).unlink()

    def test_na_copia(self) -> None:
        self.por_um_app(self.app, "apkruntime.instalador")
        for sinal in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT):
            with self.subTest(sinal):
                self.interromper(self.ao_lado, sinal)
        # E da vez seguinte ele instala.
        self.certo("--sem-abrir")
        self.assertFalse((self.app / "Contents/antigo").exists())

    def test_na_troca_ela_acaba(self) -> None:
        self.ferramenta("mv", '/bin/mv "$@"; touch "$PASTA/moveu"; sleep 1')
        for sinal in (signal.SIGINT, signal.SIGQUIT):
            with self.subTest(sinal):
                shutil.rmtree(self.app, ignore_errors=True)
                self.por_um_app(self.app, "apkruntime.instalador")
                processo = self.comecar("--sem-abrir")
                self.esperar((self.pasta / "moveu").exists, "a troca não começou")
                os.killpg(processo.pid, sinal)
                _, erro = processo.communicate(timeout=PRAZO_S)
                self.assertEqual((processo.returncode, erro), (0, ""))
                self.assertFalse((self.app / "Contents/antigo").exists())
                self.nada_sobrou()
                (self.pasta / "moveu").unlink()


class UmDeCadaVez(ComInstalar):
    def test_o_segundo_espera_o_primeiro_acabar(self) -> None:
        self.por_um_app(self.app, "apkruntime.instalador")
        self.ferramenta("cp", 'touch "$PASTA/ja"; until [[ -e $PASTA/pode ]]; do sleep 0.1; done')
        primeiro = self.comecar("--sem-abrir")
        self.esperar((self.pasta / "ja").exists, "a cópia não começou")
        antes = self.instalado()
        # A de outra pasta temporária também: a trava é do Mac.
        for ambiente in ({}, {"TMPDIR": str(self.pasta / "casa")}):
            with self.subTest(ambiente):
                self.ambiente = ambiente
                codigo, saida, erro = self.rodar("--sem-abrir")
                self.assertEqual((codigo, saida), (1, ""))
                self.assertEqual(
                    erro,
                    "Outra instalação do APK Runtime está em andamento neste Mac. Espere ela "
                    "acabar e rode de novo.\n",
                )
                self.assertEqual(self.instalado(), antes)
                self.assertEqual(len(self.montados()), 1, "o segundo desmontou o do primeiro")
        # Morto, ele não prende a trava, e quem vem depois arruma.
        self.matar(primeiro)
        self.sem_ferramenta("cp")
        self.ambiente = {}
        self.certo("--sem-abrir")

    def test_o_que_a_execucao_morta_na_troca_deixou(self) -> None:
        self.por_um_app(self.app, "apkruntime.instalador")
        self.ferramenta("mv", '/bin/mv "$@"; touch "$PASTA/moveu"; sleep 60')
        processo = self.comecar("--sem-abrir")
        self.esperar((self.pasta / "moveu").exists, "a troca não começou")
        self.matar(processo)
        self.assertFalse(self.app.exists())
        self.assertEqual(len(self.montados()), 1)
        self.sem_ferramenta("mv")
        self.servidor.respostas.clear()
        codigo, saida, erro = self.rodar("--sem-abrir")
        self.assertEqual(codigo, 1)
        self.assertIn(f"que estava em {self.aplicativos} voltou para lá.", saida)
        self.assertIn("O download não terminou", erro)
        self.assertTrue((self.app / "Contents/antigo").is_file(), "o app de antes não voltou")
        self.nada_sobrou()

    def parado_no_download(self) -> tuple[str, str]:
        """O que ele disse até o download, que não há: a arrumação vem antes."""
        self.servidor.respostas.clear()
        codigo, saida, erro = self.rodar("--sem-abrir")
        self.assertEqual(codigo, 1)
        self.assertIn("O download não terminou", erro)
        return saida, erro

    def test_a_pasta_da_pessoa_com_um_nome_parecido_fica(self) -> None:
        """Basta uma coisa que o script não cria. O que é só dele sai."""
        tmp, dele = self.pasta / "tmp", ".apk-runtime"
        self.pessoal.mkdir()
        ficam = [
            tmp / "instalar-apk-runtime.backup/nota",
            tmp / "instalar-apk-runtime.comdmg/.nota",
            tmp / "instalar-apk-runtime.volume/volume/nota",
            self.pessoal / f"{dele}.config/nota",
            self.aplicativos / f"{dele}.comapp/nota",
        ]
        saem = [
            tmp / "instalar-apk-runtime.vazia1",
            tmp / "instalar-apk-runtime.metade/APK-Runtime-0.0.1.dmg",
            tmp / "instalar-apk-runtime.montou/volume",
            self.pessoal / f"{dele}.metade/{APP}/Contents",
        ]
        for item in ficam:
            item.parent.mkdir(parents=True)
            item.write_text("minha", encoding="utf-8")
        (ficam[1].parent / "APK-Runtime-0.0.1.dmg").write_text("", encoding="utf-8")
        self.por_um_app(ficam[4].parent / "velho.app", "apkruntime.instalador")
        for item in saem:
            item.mkdir(parents=True)
        self.parado_no_download()
        self.assertEqual([str(item) for item in ficam if not item.is_file()], [])
        self.assertTrue((ficam[4].parent / "velho.app/Contents/antigo").is_file())
        self.assertEqual([str(item) for item in saem if item.exists()], [])

    def test_o_velho_que_nao_se_reconhece_fica_e_e_dito(self) -> None:
        sobra = self.aplicativos / ".apk-runtime.abcdef"
        for no_lugar in (False, True):
            with self.subTest(no_lugar):
                self.por_um_app(sobra / "velho.app", "apkruntime.instalador")
                (sobra / "velho.app/Contents/Info.plist").write_text("cortado", encoding="utf-8")
                if no_lugar:
                    self.por_um_app(self.app, "apkruntime.instalador")
                _, erro = self.parado_no_download()
                self.assertIn(f"não dá para reconhecer. Ele fica em {sobra / 'velho.app'}.", erro)
                self.assertTrue((sobra / "velho.app/Contents/antigo").is_file())
                shutil.rmtree(sobra)

    def test_a_limpeza_morta_no_meio_e_acabada_depois(self) -> None:
        """O velho, já trocado, sem o Info.plist que o faria ser reconhecido."""
        self.por_um_app(self.app, "apkruntime.instalador")
        sem_o_nome = 'find "$2" -name Info.plist -delete; kill -9 $PPID; exit'
        self.ferramenta(
            "rm",
            f'[[ $2 != */.apk-runtime.?????? ]] || {{ {sem_o_nome}; }}; exec /bin/rm "$@"',
        )
        self.assertEqual(self.rodar("--sem-abrir")[0], -signal.SIGKILL)
        self.assertEqual(len(list(self.aplicativos.glob(".apk-runtime.*"))), 1)
        self.sem_ferramenta("rm")
        _, erro = self.parado_no_download()
        self.assertNotIn("reconhecer", erro)
        self.nada_sobrou()

    def test_sem_a_trava_ele_instala_mas_nao_arruma(self) -> None:
        """O que parece sobra pode ser de uma execução viva."""
        self.ferramenta("cp", 'touch "$PASTA/ja"; until [[ -e $PASTA/pode ]]; do sleep 0.1; done')
        self.comecar("--sem-abrir")
        self.esperar((self.pasta / "ja").exists, "a cópia não começou")
        self.sem_ferramenta("cp")
        antes = self.instalado()
        # Como o de um disco que não sabe travar.
        self.ferramenta("perl", "exit 45")
        codigo, _, erro = self.rodar("--sem-abrir")
        self.assertEqual((codigo, erro), (0, ""))
        self.assertTrue(self.app.is_dir())
        self.assertLessEqual(antes.keys(), self.instalado().keys(), "a cópia do primeiro saiu")
        self.assertEqual(len(self.montados()), 1, "o segundo desmontou o do primeiro")

    def test_o_hdiutil_nao_recebe_a_trava(self) -> None:
        """Num macOS em que ele deixe um ajudante vivo, a trava ficaria presa com o disco."""
        abertos = "/usr/sbin/lsof -w -a -p $$ -d 3-63 -Fn"
        self.ferramenta(
            "hdiutil",
            f'[[ $1 != attach ]] || {{ {abertos} >"$PASTA/abertos-nele"; exit 1; }}\n'
            'exec /usr/bin/hdiutil "$@"',
        )
        self.recusado("O Mac não montou o arquivo baixado, e nada foi instalado.")
        dito = (self.pasta / "abertos-nele").read_text(encoding="utf-8")
        self.assertNotIn(str(self.aplicativos) + "\n", dito)

    def test_a_montagem_que_sobrevive_ao_script_segura_a_trava(self) -> None:
        """Morto só o script, o disco ainda vai aparecer, e quem viesse antes não o arrumaria."""
        esperar = 'touch "$PASTA/ja"; until [[ -e $PASTA/pode ]]; do sleep 0.1; done'
        self.ferramenta(
            "hdiutil",
            f'[[ $1 != attach ]] || {{ {esperar}; }}; exec /usr/bin/hdiutil "$@"',
        )
        processo = self.comecar("--sem-abrir")
        self.esperar((self.pasta / "ja").exists, "a montagem não começou")
        processo.kill()
        processo.wait()
        codigo, _, erro = self.rodar("--sem-abrir")
        self.assertEqual(codigo, 1)
        self.assertIn("Outra instalação do APK Runtime está em andamento neste Mac.", erro)
        (self.pasta / "pode").touch()
        self.esperar(lambda: not self.no_grupo(processo.pid), "a montagem não acabou")
        self.assertEqual(len(self.montados()), 1)
        self.parado_no_download()
        self.nada_sobrou()

    def test_o_velho_que_nao_volta_nao_impede_a_instalacao(self) -> None:
        velho = self.aplicativos / ".apk-runtime.abcdef/velho.app"
        self.por_um_app(velho, "apkruntime.instalador")
        self.aplicativos.chmod(0o555)
        self.addCleanup(self.aplicativos.chmod, 0o755)
        codigo, saida, erro = self.rodar("--sem-abrir")
        self.assertEqual(
            (codigo, erro),
            (
                0,
                "Uma instalação anterior parou no meio, e o Mac não deixou devolver o seu APK "
                f"Runtime. Ele está em {velho}.\n",
            ),
        )
        self.assertIn(f"está em {self.pessoal / APP}.", saida)
        self.assertTrue((velho / "Contents/antigo").is_file())

    def test_so_arruma_o_que_e_dele(self) -> None:
        """Nem um link com o nosso prefixo, nem um nome parecido, nem o app de outro no lugar."""
        longe = self.pasta / "longe"
        (longe / "volume").mkdir(parents=True)
        self.por_um_app(self.aplicativos / ".apk-runtime.abcdef/velho.app", "apkruntime.instalador")
        self.por_um_app(self.app, "com.exemplo.outro")
        ficam = [
            self.aplicativos / ".apk-runtime.abcdef/velho.app/Contents/antigo",
            self.app / "Contents/antigo",
            longe / "volume",
        ]
        for pasta, prefixo in (
            (self.pasta / "tmp", "instalar-apk-runtime"),
            (self.aplicativos, ".apk-runtime"),
        ):
            ficam += [pasta / f"{prefixo}.linkes", pasta / f"{prefixo}-de-outro"]
            ficam[-2].symlink_to(longe)
            ficam[-1].mkdir()
        codigo, _, erro = self.rodar("--sem-abrir")
        self.assertEqual(codigo, 1)
        self.assertIn("já há um app chamado APK Runtime que não é este.", erro)
        self.assertEqual([str(p) for p in ficam if not os.path.lexists(p)], [])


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
        """Só com o bloco inteiro o trabalho começa. O corte do teste vai até o fim dele: inteiro e
        sem os argumentos do teste, ele rodaria na pasta do Mac."""
        texto = INSTALAR.read_text(encoding="utf-8")
        fim = texto.rindex("}")
        self.assertTrue(texto.endswith('\n  principal "$@"\n}\n'))
        antes = self.instalado()
        # Um nome de função cortado pode ser o de um programa, como o id.
        nomes = re.finditer(r"^ *([a-z_]+)(?:\(\) \{| \"\$@\")$", texto, re.M)
        comecos = [
            nome.start(1) + letras
            for nome in nomes
            for letras in range(1, len(nome[1]) + 1)
            if shutil.which(nome[1][:letras], path="/usr/bin:/bin:/usr/sbin:/sbin")
        ]
        self.assertGreater(len(comecos), 1)
        for corte in (*range(0, fim, fim // 60), *comecos, fim):
            _, saida, _ = self.rodar(texto=texto[:corte] or "\n")
            self.assertEqual(saida, "", f"cortado em {corte}")
        self.assertEqual(self.servidor.caminhos(), [])
        self.assertEqual(self.instalado(), antes)
        self.nada_sobrou()

    def test_a_linha_e_a_mesma_em_todo_lugar(self) -> None:
        """Só HTTPS, também para onde o GitHub mandar: ninguém confere o que ela traz."""
        endereco = (
            "https://github.com/waldirjunior/apk-runtime/releases/latest/download/instalar.sh"
        )
        certo = f"curl --proto '=https' -fsSL {endereco}"
        achados = []
        for documento in (*RAIZ.glob("*.md"), *(RAIZ / "docs").rglob("*.md")):
            texto = documento.read_text(encoding="utf-8")
            for comando in re.findall(r"curl [^\n]*?/instalar\.sh", texto):
                self.assertEqual(comando, certo, documento)
                achados.append(documento.relative_to(RAIZ).as_posix())
        for guia in ("instalar-e-abrir.md", "publicar-uma-versao.md"):
            for pasta in ("docs/guias", "docs/en/guides"):
                self.assertIn(f"{pasta}/{guia}", achados)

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
