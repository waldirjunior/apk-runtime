# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes de scripts/juntar_fontes.py com repositórios de mentira, sem rede."""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import subprocess
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import juntar_fontes as j

CEF = "cef/cef_binary_1.2.3+g8900448+chromium-158.0.8127.108_macosarm64_minimal.tar.bz2"
OJLUNI = "ojluni/src/main/java/java/lang/Object.java"
PATCH = "--- /dev/null\n+++ b/ojluni/src/main/native/Novo.c\n@@ -0,0 +1 @@\n+int a;\n"


class Fontes(unittest.TestCase):
    def setUp(self) -> None:
        pasta = tempfile.TemporaryDirectory()
        self.addCleanup(pasta.cleanup)
        self.raiz = Path(pasta.name).resolve() / "projeto"
        libcore = self.repositorio(
            "fontes/aosp/libcore",
            {OJLUNI: "class Object {}", "ojluni/src/test/T.java": "t", "luni/src/main/L.java": "l"},
        )
        art = self.repositorio(
            "fontes/aosp/art", {"openjdkjvm/OpenjdkJvm.cc": "o", "runtime/r.cc": "r", "NOTICE": "n"}
        )
        projetos = [{"caminho": "libcore", "commit": libcore}, {"caminho": "art", "commit": art}]
        registro = {"aosp": {"projetos": projetos}, "binarios": [{"caminho": CEF}]}
        self.commit = self.repositorio(
            ".",
            {
                ".gitignore": "/fontes/\n/saida/\n",
                "fontes.json": json.dumps(registro),
                "scripts/compilar": "#!/bin/sh\n",
                "patches/libcore/0001-novo.patch": PATCH,
            },
        )
        self.escrever("saida/pacote/commit", f"{self.commit}\n")
        self.sob_a_gpl = {f"libcore/{OJLUNI}", "art/openjdkjvm/OpenjdkJvm.cc"}
        remendo = mock.patch.object(j, "sob_a_gpl", lambda _: self.sob_a_gpl)
        remendo.start()
        self.addCleanup(remendo.stop)

    def escrever(self, caminho: str, conteudo: str) -> Path:
        arquivo = self.raiz / caminho
        arquivo.parent.mkdir(parents=True, exist_ok=True)
        arquivo.write_text(conteudo, encoding="utf-8")
        return arquivo

    def repositorio(self, pasta: str, arquivos: dict[str, str]) -> str:
        for nome, conteudo in arquivos.items():
            self.escrever(f"{pasta}/{nome}", conteudo)
        git = ["git", "-C", str(self.raiz / pasta), "-c", "user.name=t", "-c", "user.email=t@t"]
        git += ["-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false"]
        for comando in (["init", "-q"], ["add", "-A"], ["commit", "-q", "-m", "x"]):
            subprocess.run([*git, *comando], check=True, capture_output=True)
        return j.git(self.raiz / pasta, "rev-parse", "HEAD").decode().strip()

    def juntar(self, com_cef: bool = False) -> list[Path]:
        with contextlib.redirect_stdout(io.StringIO()):
            return j.juntar(self.raiz, com_cef)

    def test_o_que_vai_no_fonte(self) -> None:
        [arquivo] = self.juntar()
        with tarfile.open(arquivo) as tar:
            membros = tar.getmembers()
        prefixo = f"apk-runtime-fontes-{self.commit[:12]}/"
        nomes = {m.name.removeprefix(prefixo) for m in membros}
        esperados = {
            "LEIA-ME.txt",
            "apk-runtime/.gitignore",
            "apk-runtime/fontes.json",
            "apk-runtime/scripts/compilar",
            "apk-runtime/patches/libcore/0001-novo.patch",
            f"aosp/libcore/{OJLUNI}",
            "aosp/libcore/luni/src/main/L.java",
            "aosp/art/openjdkjvm/OpenjdkJvm.cc",
            "aosp/art/NOTICE",
        }
        self.assertEqual(nomes, esperados)
        self.assertEqual({(m.uid, m.uname, m.gname) for m in membros}, {(0, "", "")})
        soma = hashlib.sha256(arquivo.read_bytes()).hexdigest()
        self.assertEqual((arquivo.parent / "SHA256SUMS").read_text(), f"{soma}  {arquivo.name}\n")

    def test_o_mesmo_commit_da_o_mesmo_arquivo(self) -> None:
        primeiro = self.juntar()[0].read_bytes()
        self.assertEqual(self.juntar()[0].read_bytes(), primeiro)

    def test_mudanca_sem_commit_nao_entra(self) -> None:
        self.escrever("scripts/compilar", "outro")
        [arquivo] = self.juntar()
        with tarfile.open(arquivo) as tar:
            [nome] = [n for n in tar.getnames() if n.endswith("scripts/compilar")]
            lido = tar.extractfile(nome)
            self.assertEqual(lido and lido.read(), b"#!/bin/sh\n")

    def test_arquivo_sob_a_gpl_que_falta(self) -> None:
        self.sob_a_gpl = {*self.sob_a_gpl, "libcore/ojluni/src/main/native/Outro.c"}
        with self.assertRaisesRegex(j.ErroDeFontes, "fora do fonte publicado: .*Outro.c"):
            self.juntar()

    def test_arquivo_que_um_patch_cria_esta_no_patch(self) -> None:
        self.sob_a_gpl = {*self.sob_a_gpl, "libcore/ojluni/src/main/native/Novo.c"}
        self.assertEqual(len(self.juntar()), 1)

    def test_build_sem_registro(self) -> None:
        self.sob_a_gpl = set()
        with self.assertRaisesRegex(j.ErroDeFontes, "nenhum arquivo sob a GPLv2"):
            self.juntar()

    def test_pacote_de_arvore_modificada_ou_ausente(self) -> None:
        self.escrever("saida/pacote/commit", f"{self.commit}-modificado\n")
        with self.assertRaisesRegex(j.ErroDeFontes, "mudanças sem commit"):
            self.juntar()
        (self.raiz / "saida/pacote/commit").unlink()
        with self.assertRaisesRegex(j.ErroDeFontes, "saida/pacote ausente"):
            self.juntar()

    def test_sem_o_fonte_do_cef_nao_junta(self) -> None:
        with self.assertRaisesRegex(j.ErroDeFontes, "991 MB"):
            self.juntar(com_cef=True)

    def test_fonte_do_chromium_adulterado(self) -> None:
        for nome in (j.CHROMIUM.arquivo, j.nome_do_fonte_do_cef()):
            self.escrever(f"{j.BAIXADOS}/{nome}", "x")
        with self.assertRaisesRegex(j.ErroDeFontes, "SHA-256 diferente"):
            self.juntar(com_cef=True)

    def test_outra_versao_do_cef_pede_outro_fonte(self) -> None:
        registro = json.loads((self.raiz / "fontes.json").read_text())
        for de, para in (("g8900448", "g1234567"), ("8127.108", "8127.109")):
            registro["binarios"] = [{"caminho": CEF.replace(de, para)}]
            self.escrever("fontes.json", json.dumps(registro))
            with self.assertRaisesRegex(j.ErroDeFontes, "atualize o commit"):
                self.juntar()


if __name__ == "__main__":
    unittest.main()
