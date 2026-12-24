# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes unitários de scripts/preparar-arvore, com o remoto dos projetos em outra pasta."""

from __future__ import annotations

import hashlib
import json
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from repositorio_de_teste import ComRepositorio
from sincronizar_pasta import sincronizar


class PrepararArvore(ComRepositorio):
    BINARIO = b"conteudo do binario"
    CACHES = (
        "saida/gradle/caches/9.4.1/transforms/ab/transformed/x.jar",
        "saida/gradle/caches/9.4.1/generated-gradle-jars/api.jar",
        "saida/gradle/caches/9.9.4/transforms/cd/transformed/y.jar",
        "saida/npm/_cacache/content-v2/z",
        "saida/ferramentas/gradle-9.4.1/bin/gradle",
    )

    def preparar_principal(self) -> None:
        # O remoto do projeto é outra pasta: o que nenhuma árvore tem é baixado dela.
        self.remotos = self.base / "remotos"
        self.commits = {n: self.projeto(self.remotos / n) for n in ("art", "libcore", "leitura")}
        for nome, destino in (("art", "aosp/art"), ("leitura", "repositorios/leitura")):
            self.clonar(nome, self.principal / "fontes" / destino)
        self.escrever(self.principal, "fontes/maven/b.jar", self.BINARIO.decode())
        self.escrever(self.principal, "saida/gradle/caches/modules-2/x.pom", "pom")
        self.escrever(self.principal, "saida/cargo/registry/cache/y.crate", "crate")
        for nome in self.CACHES:
            self.escrever(self.principal, nome, "de outra árvore")
        self.escrever(self.principal, "saida/gradle/caches/9.9.4/fileHashes/h.bin", "caminhos")
        self.escrever(self.principal, "saida/gradle/caches/jars-9/a/x.jar", str(self.principal))
        self.escrever(self.principal, "saida/glue/CMakeCache.txt", str(self.principal))
        self.registrar(self.principal, ["art"])
        lib = self.principal / "scripts/lib/arvore-aosp.sh"
        inicio, fim = lib.read_text(encoding="utf-8").split("PROJETOS_DA_ARVORE=(")
        lib.write_text(
            f"{inicio}PROJETOS_DA_ARVORE=(\n  art\n){fim.split(')', 1)[1]}", encoding="utf-8"
        )
        self.escrever(
            self.principal,
            "patches/art/0001-b.patch",
            "--- a/a.txt\n+++ b/a.txt\n@@ -1 +1 @@\n-art\n+com patch\n",
        )

    def projeto(self, pasta: Path) -> str:
        self.escrever(pasta, "a.txt", f"{pasta.name}\n")
        self.escrever(pasta, "b.txt", "nenhum patch muda\n")
        self.git(pasta, "init", "--quiet", "--initial-branch=ramo")
        self.git(pasta, "config", "uploadpack.allowAnySHA1InWant", "true")
        return self.commit(pasta, "projeto")

    def clonar(self, nome: str, destino: Path) -> None:
        destino.parent.mkdir(parents=True, exist_ok=True)
        self.git(self.base, "clone", "--quiet", str(self.remotos / nome), str(destino))

    def registrar(self, arvore: Path, projetos: list[str]) -> None:
        registro = {
            "aosp": {
                "pasta": "aosp",
                "ramo": "ramo",
                "remoto": f"file://{self.remotos}/",
                "projetos": [{"caminho": n, "commit": self.commits[n]} for n in projetos],
            },
            "repositorios": [
                {
                    "caminho": "repositorios/leitura",
                    "origem": f"file://{self.remotos}/leitura",
                    "commit": self.commits["leitura"],
                }
            ],
            "binarios": [
                {
                    "caminho": "maven/b.jar",
                    "origem": "https://exemplo.invalid/b.jar",
                    "sha256": hashlib.sha256(self.BINARIO).hexdigest(),
                }
            ],
        }
        self.escrever(arvore, "fontes.json", json.dumps(registro))

    def preparar(self) -> str:
        saida = self.rodar("scripts/preparar-arvore")
        self.assertEqual(saida.returncode, 0, saida.stdout)
        return saida.stdout

    def test_clona_das_outras_arvores_com_as_datas_e_aplica_os_patches(self) -> None:
        original = self.principal / "fontes/aosp/art/a.txt"
        os.utime(original, (1_600_000_000, 1_600_000_000))
        saida = self.preparar()
        self.assertEqual(saida.count("(clonado de "), 10, saida)
        copia = self.frente / "fontes/aosp/art/a.txt"
        self.assertEqual((copia.read_text(), copia.stat().st_mtime), ("art\n", 1_600_000_000))
        self.assertEqual((self.frente / "saida/art/aosp/art/a.txt").read_text(), "com patch\n")
        self.assertTrue((self.frente / "saida/cargo/registry/cache/y.crate").is_file())
        self.assertEqual([n for n in self.CACHES if not (self.frente / n).is_file()], [])
        for com_caminho in ("glue", "gradle/caches/9.9.4/fileHashes", "gradle/caches/jars-9"):
            self.assertFalse((self.frente / "saida" / com_caminho).exists(), com_caminho)
        self.assertEqual(list((self.frente / "saida").glob("preparar-arvore.*")), [])

    def test_rodar_de_novo_nao_mexe_no_que_ja_confere(self) -> None:
        self.preparar()
        for nome in ("saida/art/build/objeto.o", "saida/cargo/registry/cache/z.crate"):
            self.escrever(self.frente, nome, "desta árvore")
        saida = self.preparar()
        self.assertEqual((saida.count("(já presente)"), saida.count("clonado de")), (10, 0), saida)
        self.assertIn("sem mudança", saida)
        self.assertTrue((self.frente / "saida/art/build/objeto.o").is_file())
        self.assertTrue((self.frente / "saida/cargo/registry/cache/z.crate").is_file())

    def test_patch_que_muda_ou_sai_so_refaz_os_arquivos_dele_e_mantem_o_build(self) -> None:
        self.preparar()
        arvore = self.frente / "saida/art/aosp/art"
        objeto = self.frente / "saida/art/build/objeto.o"
        self.escrever(self.frente, "saida/art/build/objeto.o", "do build")
        patch = self.frente / "patches/art/0001-b.patch"
        original = patch.read_text(encoding="utf-8")
        intacto = (arvore / "b.txt").stat().st_mtime_ns
        for conteudo, esperado in (
            (original.replace("com patch", "outro patch"), "outro patch\n"),
            (None, "art\n"),
            (original, "com patch\n"),
        ):
            antes = time.time_ns()
            if conteudo is None:
                patch.unlink()
            else:
                patch.write_text(conteudo, encoding="utf-8")
            self.assertIn("art: 1 item(ns) mudaram", self.preparar())
            self.assertEqual((arvore / "a.txt").read_text(), esperado)
            # Mais novo que qualquer objeto já compilado, mesmo quando volta ao original.
            self.assertGreaterEqual((arvore / "a.txt").stat().st_mtime_ns, antes)
            self.assertEqual((arvore / "b.txt").stat().st_mtime_ns, intacto)
            self.assertTrue(objeto.is_file())

    def test_preparo_interrompido_refaz_o_projeto(self) -> None:
        self.preparar()
        carimbo = self.frente / "saida/art/aosp/.carimbo"
        completo = carimbo.read_text(encoding="utf-8")
        self.escrever(self.frente, "saida/art/aosp/art/a.txt", "pela metade")
        self.escrever(self.frente, "saida/art/aosp/art/sobra.txt", "x")
        carimbo.write_text("", encoding="utf-8")
        self.assertIn("art: 2 item(ns) mudaram", self.preparar())
        self.assertEqual((self.frente / "saida/art/aosp/art/a.txt").read_text(), "com patch\n")
        self.assertFalse((self.frente / "saida/art/aosp/art/sobra.txt").exists())
        self.assertEqual(carimbo.read_text(encoding="utf-8"), completo)

    def test_so_entra_o_que_esta_arvore_registra_e_sem_arquivo_alterado(self) -> None:
        # O principal com um projeto a mais, ainda sem commit no fontes.json, e o art alterado.
        self.clonar("libcore", self.principal / "fontes/aosp/libcore")
        self.registrar(self.principal, ["art", "libcore"])
        self.escrever(self.principal, "fontes/aosp/art/a.txt", "alterado\n")
        saida = self.preparar()
        self.assertIn("falta fontes/aosp/art", saida)
        self.assertIn("ok    art (baixado", saida)
        self.assertEqual((self.frente / "fontes/aosp/art/a.txt").read_text(), "art\n")
        self.assertFalse((self.frente / "fontes/aosp/libcore").exists())

    def test_o_que_o_branch_passa_a_registrar_vem_da_arvore_que_tem(self) -> None:
        self.preparar()
        self.clonar("libcore", self.principal / "fontes/aosp/libcore")
        self.registrar(self.frente, ["art", "libcore"])
        saida = self.preparar()
        self.assertIn(f"ok    fontes/aosp/libcore (clonado de {self.principal})", saida)

    def test_a_cache_vem_da_arvore_que_tem_mais(self) -> None:
        cheia = self.base / "cheia"
        self.git(self.principal, "worktree", "add", "--quiet", "-b", "cheia", str(cheia))
        for nome in ("x.pom", "react-native.aar"):
            self.escrever(cheia, f"saida/gradle/caches/modules-2/{nome}", "")
        saida = self.preparar()
        self.assertIn(f"ok    saida/gradle/caches/modules-2 (clonado de {cheia})", saida)
        self.assertIn(f"ok    saida/npm/_cacache (clonado de {self.principal})", saida)

    def test_num_clone_baixa_tudo_menos_o_opcional_e_ativa_o_gancho(self) -> None:
        clone = self.base / "clone"
        self.git(self.base, "clone", "--quiet", str(self.principal), str(clone))
        registro = json.loads((clone / "fontes.json").read_text(encoding="utf-8"))
        opcional = {**registro["binarios"][0], "caminho": "aplicativos/x.apk", "opcional": True}
        registro["binarios"].append(opcional)
        self.escrever(clone, "fontes.json", json.dumps(registro))
        # O endereço do binário não existe: o teste o deixa no lugar, e o opcional não é buscado.
        self.escrever(clone, "fontes/maven/b.jar", self.BINARIO.decode())
        self.frente = clone
        saida = self.preparar()
        self.assertNotIn("clonar das outras árvores", saida)
        self.assertIn("ok    art (baixado", saida)
        self.assertIn("ok    aplicativos/x.apk (opcional, não baixado", saida)
        self.assertEqual((clone / "saida/art/aosp/art/a.txt").read_text(), "com patch\n")
        self.assertEqual(self.git(clone, "config", "--default", "", "core.hooksPath"), "")


class SincronizarPasta(unittest.TestCase):
    def test_so_o_que_e_diferente_muda_com_a_data_de_agora(self) -> None:
        with tempfile.TemporaryDirectory() as temporaria:
            nova, atual = Path(temporaria, "nova"), Path(temporaria, "atual")
            for pasta, itens in (
                (
                    nova,
                    {"igual": "1", "p/muda": "novo", "p/entra": "x", "q": "arquivo", "r/s": "1"},
                ),
                (
                    atual,
                    {"igual": "1", "p/muda": "velho", "sai/a": "x", "q/a": "pasta", "r/s": "1"},
                ),
            ):
                for nome, conteudo in itens.items():
                    (pasta / nome).parent.mkdir(parents=True, exist_ok=True)
                    (pasta / nome).write_text(conteudo, encoding="utf-8")
                (pasta / ".git").mkdir()
            (nova / "link").symlink_to("igual")
            (atual / "link").symlink_to("outro")
            (atual / ".git/config").write_text("fica", encoding="utf-8")
            for caminho in (*nova.rglob("*"), *atual.rglob("*"), atual):
                os.utime(caminho, (1000, 1000), follow_symlinks=False)
            self.assertEqual(sincronizar(nova, atual), 5)
            obtido = {
                p.relative_to(atual).as_posix(): p.read_text(encoding="utf-8")
                for p in atual.rglob("*")
                if p.is_file()
            }
            esperado = {"igual": "1", "p/muda": "novo", "p/entra": "x", "q": "arquivo", "r/s": "1"}
            self.assertEqual(obtido, {**esperado, "link": "1", ".git/config": "fica"})
            novos = {
                p.relative_to(atual).as_posix()
                for p in atual.rglob("*")
                if p.lstat().st_mtime > 1000
            }
            self.assertEqual(novos, {"p", "p/muda", "p/entra", "q", "link"})
            self.assertGreater(atual.stat().st_mtime, 1000)


if __name__ == "__main__":
    unittest.main()
