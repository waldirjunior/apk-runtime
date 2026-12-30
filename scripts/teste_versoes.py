# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Teste da meta DI.8 do Degrau I: o Runtime que se atualiza (ADR 0049), do comando que assina uma
versão ao hello-kotlin aberto com ela, com a rede do sistema e um servidor deste computador no lugar
do GitHub.

A chave é gerada na hora, num chaveiro temporário, e nunca sai dele: o teste só vê a pública. As
versões são o pacote de verdade sem o motor das páginas, que o hello-kotlin não usa e que levaria
metade do tempo. A lógica, caso a caso e sem rede, está nos testes de crates/instalador
(origem/runtime_testes.rs e runtimes/lista_testes.rs)."""

from __future__ import annotations

import errno
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from functools import partial
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from chaveiro_de_teste import criar_chaveiro, criar_chaveiro_ate
from dono_do_dmg import marcas_em
from teste_dmg import montar
from teste_instalador import PACOTE
from teste_janela import APK, RAIZ
from teste_lancador import trocar_lancador
from teste_origem import Servidor
from teste_runtime import sem_preparo

DO_BUILD = RAIZ / "saida" / "pacote"
PUBLICAR = RAIZ / "saida" / "cargo" / "target" / "release" / "publicar"
REPOSITORIO = "https://github.com/waldirjunior/apk-runtime".replace("https://github.com", "/repos")
VERSOES = f"{REPOSITORIO}/releases?per_page=100&page=1"
PRAZO_S = 120


def publicar(
    chaveiro: Path, *argumentos: str | Path, arvore: Path = RAIZ, programa: Path = PUBLICAR
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(programa), "--chaveiro", str(chaveiro), "--sem-perguntar", *map(str, argumentos)],
        cwd=arvore,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        check=False,
        timeout=PRAZO_S,
    )


class ComVersoes(unittest.TestCase):
    """Uma versão 0.1.0 e uma 0.2.0, assinada, feitas uma vez para todos os testes da classe."""

    pasta_da_classe: tempfile.TemporaryDirectory[str]
    pasta: Path
    servidor: Servidor

    @classmethod
    def setUpClass(cls) -> None:
        for caminho in (DO_BUILD / "commit", PUBLICAR, APK):
            if not caminho.exists():
                raise AssertionError(f"{caminho} ausente: rode scripts/testar")
        cls.pasta_da_classe = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.pasta_da_classe.cleanup)
        cls.comum = Path(cls.pasta_da_classe.name).resolve()
        cls.chaveiro_da_chave = cls.comum / "versoes.keychain-db"
        criar_chaveiro_ate(cls.addClassCleanup, cls.chaveiro_da_chave)
        cls.chave = cls.certo_ao_publicar("chave-nova").strip()
        cls.arvore = cls.comum / "arvore"
        cls.arvore.mkdir()
        cls.git("init", "--quiet")
        cls.git("commit", "--quiet", "--allow-empty", "--message", "Uma versão")
        cls.commit = cls.git("rev-parse", "HEAD").strip()
        cls.velha = cls.montar_pacote("0.1.0")
        cls.nova = cls.montar_pacote("0.2.0")
        cls.publicadas = cls.comum / "publicadas"
        cls.publicadas.mkdir()
        cls.certo_ao_publicar("versao", cls.nova, cls.publicadas, "--primeira")
        [cls.lista] = cls.publicadas.glob("*.lista")
        cls.partes = sorted(cls.publicadas.glob("*.parte"))
        # Só o número mudou, e ele é da parte com o nosso código.
        [cls.nossa] = [p for p in cls.partes if p.name.endswith("-apk-runtime.parte")]

    @classmethod
    def git(cls, *argumentos: str) -> str:
        quem = ("-c", "user.name=Teste", "-c", "user.email=teste@localhost")
        comando = ["git", *quem, "-c", "core.hooksPath=/dev/null", *argumentos]
        return subprocess.run(
            comando, cwd=cls.arvore, capture_output=True, text=True, check=True
        ).stdout

    @classmethod
    def certo_ao_publicar(cls, *argumentos: str | Path) -> str:
        arvore = getattr(cls, "arvore", RAIZ)
        r = publicar(cls.chaveiro_da_chave, *argumentos, arvore=arvore)
        if r.returncode:
            raise AssertionError(r.stderr)
        return r.stdout

    @classmethod
    def montar_pacote(cls, numero: str) -> Path:
        pacote = cls.comum / f"pacote-{numero}"
        subprocess.run(["cp", "-cR", str(DO_BUILD), str(pacote)], check=True)
        shutil.rmtree(pacote / "system/bin/cef")
        sem_preparo(pacote)
        trocar_lancador(pacote)
        for nome, conteudo in (
            ("versao", numero),
            ("commit", cls.commit),
            ("chaves-das-versoes", f"# a do teste\n{cls.chave}"),
        ):
            (pacote / nome).write_text(f"{conteudo}\n", encoding="utf-8")
        # Como scripts/empacotar, depois do último arquivo.
        cls.certo_ao_publicar("registrar", pacote)
        return pacote

    def com_as_chaves(self, chaves: str) -> Path:
        """Uma cópia da versão 0.1.0 com este arquivo de chaves."""
        pacote = self.pasta / "de-outras-chaves"
        subprocess.run(["cp", "-cR", str(self.velha), str(pacote)], check=True)
        (pacote / "chaves-das-versoes").write_text(chaves, encoding="utf-8")
        return pacote

    def publicar(self, trocados: dict[Path, bytes] | None = None) -> None:
        """Põe a versão 0.2.0 no servidor do teste."""
        responder = self.servidor.responder
        anexos = []
        for arquivo in (self.lista, *self.partes):
            dados = (trocados or {}).get(arquivo)
            caminho, guardado = f"/baixar/{arquivo.name}", f"/guardado/{arquivo.name}"
            endereco = self.servidor.endereco
            responder(caminho, b"", estado=302, cabecalhos={"Location": endereco + guardado})
            responder(guardado, arquivo.read_bytes() if dados is None else dados)
            anexos.append(
                {
                    "name": arquivo.name,
                    "state": "uploaded",
                    "browser_download_url": endereco + caminho,
                }
            )
        no_ar = {"v0.1.0": [], "v0.2.0": anexos}
        versoes = [{"tag_name": t, "prerelease": False, "assets": a} for t, a in no_ar.items()]
        responder(VERSOES, versoes)

    def pedidos_da_procura(self) -> list[str]:
        da_lista = (f"/{onde}/{self.lista.name}" for onde in ("baixar", "guardado"))
        return [VERSOES, *da_lista]

    def baixadas(self) -> list[str]:
        pedidos = self.servidor.caminhos()
        return [
            Path(p).name for p in pedidos if p.startswith("/guardado/") and p.endswith(".parte")
        ]


class Publicar(ComVersoes):
    def recusado(self, motivo: str, *argumentos: str | Path) -> None:
        saida = self.comum / "recusadas"
        saida.mkdir(exist_ok=True)
        r = publicar(
            self.chaveiro_da_chave, "versao", self.nova, saida, *argumentos, arvore=self.arvore
        )
        self.assertNotEqual(r.returncode, 0)
        self.assertIn(motivo, r.stderr)
        self.assertEqual(list(saida.iterdir()), [], "a recusa deixou um arquivo")

    def test_a_chave_nasce_uma_vez_e_so_a_publica_aparece(self) -> None:
        self.assertRegex(self.chave, r"\A0[23][0-9a-f]{64}\Z")
        self.assertEqual(self.certo_ao_publicar("chave").strip(), self.chave)
        outra = publicar(self.chaveiro_da_chave, "chave-nova")
        self.assertIn("já tem a chave das versões", outra.stderr)
        self.assertEqual((outra.returncode, outra.stdout), (1, ""))
        self.assertEqual(self.certo_ao_publicar("chave").strip(), self.chave)

    def test_o_que_se_publica_nao_leva_a_conta_de_quem_publica(self) -> None:
        # As partes são os arquivos do pacote comprimidos, sem dono nem data, e são vistos abertos.
        do_pacote = [p for p in self.nova.rglob("*") if p.is_file()]
        for arquivo in (self.lista, *self.partes, *do_pacote):
            self.assertEqual(marcas_em(arquivo), [], arquivo.name)

    def test_outro_programa_nao_le_a_chave_sem_a_pessoa_deixar(self) -> None:
        """É também o que acontece depois de recompilar: aí o macOS pergunta a quem publica."""
        outro = self.comum / "outro"
        shutil.copy2(PUBLICAR, outro)
        assinar = ("codesign", "--force", "--sign", "-", "--identifier", "outro", str(outro))
        subprocess.run(assinar, capture_output=True, check=True)
        r = publicar(self.chaveiro_da_chave, "chave", programa=outro)
        self.assertEqual((r.returncode, r.stdout), (1, ""))
        self.assertIn("o chaveiro não entrega a chave das versões", r.stderr)

    def test_o_numero_tem_de_passar_do_da_ultima_lista_assinada(self) -> None:
        self.recusado("falta --anterior LISTA")
        self.recusado("não passa do da última versão, 0.2.0", "--anterior", self.lista)
        mudada = self.comum / "mudada.lista"
        mudada.write_bytes(self.lista.read_bytes().replace(b"0.2.0", b"0.0.1"))
        self.recusado("ou mudou depois", "--anterior", mudada)
        self.mudar("versao", b"0.3.0\n")
        self.certo_ao_publicar("registrar", self.nova)
        seguinte = self.comum / "seguinte"
        seguinte.mkdir()
        dito = self.certo_ao_publicar("versao", self.nova, seguinte, "--anterior", self.lista)
        self.assertIn("versão 0.3.0", dito)
        self.assertEqual(len(list(seguinte.iterdir())), 1 + len(self.partes))

    def test_a_lista_confere_so_com_as_chaves_do_pacote_e_como_foi_assinada(self) -> None:
        def conferir(lista: Path) -> tuple[int, str, str]:
            comando = [str(PUBLICAR), "conferir", str(self.nova), str(lista)]
            r = subprocess.run(comando, capture_output=True, text=True, check=False)
            return r.returncode, r.stdout, r.stderr

        self.assertEqual(conferir(self.lista), (0, "", ""))
        assinatura, texto = self.lista.read_bytes().split(b"\n", 1)
        trocada = self.comum / "trocada.lista"
        for conteudo, motivo in (
            (assinatura + b"\n" + texto.replace(b"true", b"false", 1), "ou mudou depois"),
            (b"00ff\n" + texto, "não é uma lista assinada"),
        ):
            trocada.write_bytes(conteudo)
            codigo, _, erro = conferir(trocada)
            self.assertEqual(codigo, 1)
            self.assertIn(motivo, erro)
        self.mudar("chaves-das-versoes", b"# nenhuma\n")
        self.assertIn("não foi assinada por uma chave", conferir(self.lista)[2])

    def mudar(self, nome: str, conteudo: bytes | None) -> None:
        """Até o fim do teste; nulo tira o arquivo. O registro também volta ao que era."""
        for arquivo in (self.nova / nome, self.nova.with_name(f"{self.nova.name}.sha256")):
            antes = arquivo.read_bytes() if arquivo.exists() else None
            volta = arquivo.unlink if antes is None else partial(arquivo.write_bytes, antes)
            self.addCleanup(volta)
        if conteudo is None:
            (self.nova / nome).unlink()
        else:
            (self.nova / nome).write_bytes(conteudo)

    def test_so_o_pacote_que_empacotar_gerou_e_inteiro(self) -> None:
        jar = "system/framework/framework.jar"
        outro = (self.nova / jar).read_bytes() + b"x"
        for nome, conteudo, motivo in (
            (jar, outro, f"{jar} mudou depois de scripts/empacotar"),
            ("system/a-mais", b"", "system/a-mais entrou depois"),
            ("system/build.prop", None, "system/build.prop saiu depois"),
            (jar, None, f"está incompleto: falta {jar}"),
            ("system/lib64/libjanela.dylib", None, "falta system/lib64/libjanela.dylib"),
        ):
            with self.subTest(motivo):
                self.mudar(nome, conteudo)
                self.recusado(motivo, "--primeira")
                self.doCleanups()
        programa = "system/bin/lancador"
        modo = (self.nova / programa).stat().st_mode
        self.addCleanup((self.nova / programa).chmod, modo)
        (self.nova / programa).chmod(modo & ~0o111)
        self.recusado(f"{programa} mudou depois de scripts/empacotar", "--primeira")
        self.doCleanups()
        registro = self.nova.with_name(f"{self.nova.name}.sha256")
        self.mudar("versao", b"0.2.0\n")
        registro.unlink()
        self.recusado("rode scripts/empacotar", "--primeira")

    def test_so_da_arvore_limpa_e_do_commit_dela(self) -> None:
        solto = self.arvore / "solto"
        solto.write_text("", encoding="utf-8")
        self.recusado("a árvore tem mudanças sem commit", "--primeira")
        solto.unlink()
        commit = self.nova / "commit"
        for outro in ("0" * 40, f"{self.commit}-modificado"):
            commit.write_text(f"{outro}\n", encoding="utf-8")
            self.recusado("o pacote não é o do commit", "--primeira")
        commit.write_text(f"{self.commit}\n", encoding="utf-8")

    def test_a_chave_que_o_runtime_nao_aceita_nao_assina(self) -> None:
        self.mudar("chaves-das-versoes", b"# nenhuma\n")
        self.certo_ao_publicar("registrar", self.nova)
        self.recusado("não está no chaves-das-versoes", "--primeira")

    def test_a_chave_que_saiu_ainda_confere_a_lista_que_assinou(self) -> None:
        """A versão que troca a chave é assinada por outra, e a última lista ainda é da que saiu."""
        reserva = self.comum / "reserva.keychain-db"
        criar_chaveiro(self, reserva)
        de_antes = self.comum / "chaves-de-antes"
        shutil.copy2(self.nova / "chaves-das-versoes", de_antes)
        nova = publicar(reserva, "chave-nova").stdout
        self.mudar("chaves-das-versoes", nova.encode())
        self.certo_ao_publicar("registrar", self.nova)
        anterior = ("--anterior", self.lista)
        for opcoes, motivo in (
            (anterior, "não foi assinada por uma chave"),
            ((*anterior, "--chaves-de-antes", de_antes), "não passa do da última versão"),
        ):
            r = publicar(reserva, "versao", self.nova, self.comum, *opcoes, arvore=self.arvore)
            self.assertEqual(r.returncode, 1)
            self.assertIn(motivo, r.stderr)


class Atualizar(ComVersoes):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.pasta = Path(pasta.name).resolve()
        for nome in ("tmp", "casa"):
            (self.pasta / nome).mkdir()
        self.runtimes = self.pasta / "APK Runtime/Runtime"
        self.chaveiro = self.pasta / "teste.keychain-db"
        self.servidor = Servidor()
        self.addCleanup(self.servidor.fechar)

    def preparar(self) -> None:
        self.certo("runtime", "instalar")
        self.publicar()

    def abrir(self, *argumentos: str | Path) -> subprocess.Popen[str]:
        casa = str(self.pasta / "casa")
        lugares = {
            "--raiz": self.pasta / "Instalacoes",
            "--lancadores": self.pasta / "Lancadores",
            "--chaveiro": self.chaveiro,
            "--runtimes": self.runtimes,
            "--github": self.servidor.endereco,
        }
        return subprocess.Popen(
            [
                str(self.velha / "apk-runtime"),
                *(str(parte) for par in lugares.items() for parte in par),
                *map(str, argumentos),
            ],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            start_new_session=True,
            env={
                **os.environ,
                "HOME": casa,
                "CFFIXED_USER_HOME": casa,
                "TMPDIR": str(self.pasta / "tmp"),
            },
        )

    def comando(self, *argumentos: str | Path) -> tuple[int, str, str]:
        with self.abrir(*argumentos) as processo:
            saida, erro = processo.communicate(timeout=PRAZO_S)
        return processo.returncode, saida, erro

    def certo(self, *argumentos: str | Path) -> str:
        codigo, saida, erro = self.comando(*argumentos)
        self.assertEqual(codigo, 0, erro)
        return saida

    def em_vigor(self) -> str:
        return (self.runtimes / "atual/versao").read_text(encoding="utf-8").strip()

    def recusa(self) -> str:
        """O motivo de a atualização não acontecer, com o Runtime e o disco como estavam."""
        codigo, saida, erro = self.comando("runtime", "atualizar")
        self.assertEqual((codigo, saida), (1, ""), erro)
        self.como_estava()
        return erro

    def como_estava(self) -> None:
        self.assertEqual(self.em_vigor(), "0.1.0")
        self.assertEqual(len(self.certo("runtime", "listar").splitlines()), 1)
        self.assertEqual(list(self.runtimes.glob(".temporaria-*")), [])
        self.assertEqual(list((self.pasta / "tmp").iterdir()), [])

    def test_procura_baixa_e_o_app_abre_com_a_versao_nova(self) -> None:
        self.preparar()
        criar_chaveiro(self, self.chaveiro)
        self.certo("instalar", APK)
        self.assertIn("saiu a versão 0.2.0", self.certo("runtime", "procurar"))
        self.assertEqual(
            self.servidor.caminhos(),
            self.pedidos_da_procura(),
            "procurar só baixa a lista",
        )

        # O app aberto antes segue na versão dele, também depois da troca.
        with self.abrir("executar", PACOTE, "--sem-janela") as app:
            self.addCleanup(app.kill)
            self.esperar(lambda: self.hello().is_file(), "o app não abriu")
            do_app = (self.runtimes / "atual").resolve()
            self.assertIn("para a versão 0.2.0", self.certo("runtime", "atualizar"))
            self.assertEqual(self.baixadas(), [self.nossa.name])
            self.assertEqual(self.em_vigor(), "0.2.0")
            self.assertIsNone(app.poll(), "o app aberto terminou")
            self.assertTrue((do_app / "system/framework/framework.jar").is_file())
            os.killpg(app.pid, signal.SIGTERM)
            app.communicate(timeout=PRAZO_S)

        self.hello().unlink()
        with self.abrir("executar", PACOTE, "--sem-janela") as app:
            self.addCleanup(app.kill)
            self.esperar(lambda: self.hello().is_file(), "o app não abriu com a versão nova")
            os.killpg(app.pid, signal.SIGTERM)
            app.communicate(timeout=PRAZO_S)
        self.assertIn("nenhuma versão mais nova", self.certo("runtime", "atualizar"))
        self.assertEqual(list((self.pasta / "tmp").iterdir()), [])

    def test_a_parte_mexida_no_disco_e_baixada(self) -> None:
        self.preparar()
        jar = self.runtimes / "atual/system/framework/framework.jar"
        certo = jar.read_bytes()
        jar.write_bytes(certo[:-1] + b"x")
        self.certo("runtime", "atualizar")
        android = self.nossa.name.replace("-apk-runtime.", "-android.")
        self.assertEqual(sorted(self.baixadas()), [android, self.nossa.name])
        self.assertEqual(jar.read_bytes(), certo)

    def hello(self) -> Path:
        return self.pasta / "Instalacoes" / PACOTE / "dados/shared_prefs/hello.xml"

    def esperar(self, condicao: object, motivo: str) -> None:
        limite = time.monotonic() + PRAZO_S
        while not condicao():  # type: ignore[operator]
            self.assertLess(time.monotonic(), limite, motivo)
            time.sleep(0.05)

    def test_nada_no_pedido_diz_quem_e_a_pessoa_nem_a_versao_dela(self) -> None:
        self.preparar()
        self.certo("runtime", "atualizar")
        self.assertEqual(len(self.servidor.pedidos), 5)
        nomes = {
            *("Host", "User-Agent", "Accept", "Accept-Language", "Accept-Encoding", "Connection"),
            "X-GitHub-Api-Version",
        }
        for caminho, cabecalhos in self.servidor.pedidos:
            self.assertLessEqual(set(cabecalhos), nomes, caminho)
            self.assertEqual(cabecalhos["User-Agent"], "APK-Runtime")
            self.assertNotIn("0.1.0", caminho)

    def test_o_que_nao_confere_nao_entra(self) -> None:
        self.preparar()
        lista, arquivos = self.lista.read_bytes(), self.nossa.read_bytes()
        self.publicar({self.lista: lista.replace(b'"0.2.0"', b'"0.9.0"')})
        self.assertIn("ou mudou depois", self.recusa())
        trocado = bytearray(arquivos)
        trocado[len(trocado) // 2] ^= 1
        self.publicar({self.nossa: bytes(trocado)})
        self.assertIn("o download veio errado", self.recusa())

        outro = self.pasta / "outro.keychain-db"
        criar_chaveiro(self, outro)
        chave = publicar(outro, "chave-nova").stdout.strip()
        shutil.rmtree(self.runtimes)
        self.velha = self.com_as_chaves(chave)
        self.preparar()
        self.assertIn("não foi assinada por uma chave", self.recusa())

    def test_a_rede_que_cai_e_a_parada_no_meio(self) -> None:
        self.preparar()
        guardado = self.servidor.respostas[f"/guardado/{self.nossa.name}"]
        guardado.cai_em = len(guardado.corpo) // 2
        self.assertIn("a conexão com o GitHub caiu no meio", self.recusa())
        guardado.cai_em = None
        with self.abrir("runtime", "atualizar") as processo:
            self.addCleanup(processo.kill)
            self.esperar(lambda: list(self.runtimes.glob(".temporaria-*/*")), "não instalou nada")
            processo.kill()
            processo.communicate(timeout=PRAZO_S)
        self.assertEqual(self.em_vigor(), "0.1.0")
        self.assertNotEqual(list(self.runtimes.glob(".temporaria-*")), [])
        self.assertIn("para a versão 0.2.0", self.certo("runtime", "atualizar"))
        self.assertEqual(list(self.runtimes.glob(".temporaria-*")), [])

    def test_disco_cheio(self) -> None:
        imagem = self.pasta / "disco.sparseimage"
        criar = ("hdiutil", "create", "-quiet", "-type", "SPARSE", "-fs", "APFS", "-size", "420m")
        subprocess.run([*criar, "-volname", "Teste do APK Runtime", str(imagem)], check=True)
        montar(self, imagem, self.runtimes)
        self.preparar()
        # As partes iguais são clones e cabem; a que muda não cabe em 20 MB.
        ocupa = self.runtimes / "ocupa"
        mega = bytes(1_000_000)
        with ocupa.open("wb", buffering=0) as enchendo:
            try:
                while shutil.disk_usage(self.runtimes).free > 20 * len(mega):
                    enchendo.write(mega)
            except OSError as e:
                # O APFS às vezes conta como livre o que a instalação apagou e ele não devolveu.
                # Cheio de verdade, sobram 5 MB para os arquivos pequenos.
                self.assertEqual(e.errno, errno.ENOSPC)
                enchendo.truncate(enchendo.tell() - 5 * len(mega))
        self.assertRegex(self.recusa(), r"falta espaço no disco: a versão nova ocupa mais \d+ MB")
        ocupa.unlink()
        self.assertIn("para a versão 0.2.0", self.certo("runtime", "atualizar"))


if __name__ == "__main__":
    unittest.main()
