#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""O gancho pre-push de quem mantém o projeto: recusa o envio pela conta errada ou com dado pessoal.

  conferir_envio.py REMOTO ENDEREÇO <refs    o que o git passa ao gancho, com as refs na entrada
  conferir_envio.py --texto ARQUIVO          o texto de um pull request, antes do envio

Só confere num clone com `apkruntime.conta` na configuração local do git. O que ele espera fica
nela, e não no repositório, que é público:

  apkruntime.remoto     o endereço exato do único remoto aceito
  apkruntime.conta      a conta do GitHub com que a chave do SSH tem de responder
  apkruntime.proibidos  um arquivo fora do repositório, com uma expressão regular por linha: os
                        nomes, endereços e caminhos que não podem aparecer nos commits

Os commits conferidos são os que o remoto ainda não tem. O autor e quem fez o commit têm de ser o
`user.name` e o `user.email` da configuração local."""

from __future__ import annotations

import re
import shlex
import subprocess
import sys
from pathlib import Path

NADA = re.compile(r"0+")
COAUTOR = re.compile(r"^co-authored-by:", re.I | re.M)
SAUDACAO = re.compile(r"^Hi ([\w-]+)! You've successfully authenticated", re.M)
ENDERECO_SSH = re.compile(r"([\w.-]+@[\w.-]+):[\w./-]+")


def git(*argumentos: str) -> str:
    return subprocess.run(
        ["git", *argumentos], check=True, capture_output=True, text=True, errors="replace"
    ).stdout


def ajuste(nome: str) -> str:
    """O valor na configuração deste clone. A global é de todos os projetos, e não vale aqui."""
    return subprocess.run(
        ["git", "config", "--local", "--get", nome], capture_output=True, text=True, check=False
    ).stdout.strip()


def exigido(nome: str) -> str:
    valor = ajuste(nome)
    if not valor:
        raise SystemExit(f"ERRO: envio recusado: falta {nome} na configuração local do git")
    return valor


def conta_da_chave(endereco: str) -> str:
    """A conta que o GitHub reconhece pela chave que o git usaria neste endereço."""
    achado = ENDERECO_SSH.fullmatch(endereco)
    if not achado:
        return "nenhuma: o endereço não é de SSH"
    comando = [*shlex.split(ajuste("core.sshCommand") or "ssh"), "-T", achado.group(1)]
    resposta = subprocess.run(
        comando, stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False
    )
    saudacao = SAUDACAO.search(resposta.stdout + resposta.stderr)
    return saudacao.group(1) if saudacao else "nenhuma: a chave não foi aceita"


def problemas_das_refs(refs: list[list[str]], proibidos: list[re.Pattern[str]]) -> list[str]:
    problemas = []
    for _, enviado, destino, _ in refs:
        if not NADA.fullmatch(enviado) and any(p.search(destino) for p in proibidos):
            problemas.append("dado pessoal no nome do branch: envie com outro nome")
        if destino == "refs/heads/main":
            problemas.append("main só recebe por pull request")
        elif not destino.startswith("refs/heads/"):
            problemas.append(f"{destino}: só branches são enviados")
    return problemas


def problemas_do_commit(commit: str, quem: str, proibidos: list[re.Pattern[str]]) -> list[str]:
    curto = commit[:7]
    autor, executor, mensagem = git(
        "log", "-1", "--format=%an <%ae>%x00%cn <%ce>%x00%B", commit
    ).split("\0", 2)
    problemas = []
    if autor != quem or executor != quem:
        problemas.append(f"{curto}: o autor ou quem fez o commit não é o deste clone")
    if COAUTOR.search(mensagem):
        problemas.append(f"{curto}: a mensagem tem uma linha Co-Authored-By")
    # Só o que entra: tirar um dado que já estava lá é permitido.
    mudanca = git("show", "--format=", "--unified=0", "--no-renames", "--text", commit)
    entra = [linha for linha in mudanca.splitlines() if linha.startswith("+")]
    for onde, texto in (("mensagem", mensagem), ("conteúdo", "\n".join(entra))):
        if any(p.search(texto) for p in proibidos):
            problemas.append(f"{curto}: dado pessoal na parte: {onde}")
    return problemas


def padroes_proibidos() -> list[re.Pattern[str]]:
    linhas = Path(exigido("apkruntime.proibidos")).read_text(encoding="utf-8").splitlines()
    padroes = [re.compile(linha, re.I) for linha in linhas if linha.strip()]
    if not padroes:
        raise SystemExit("ERRO: envio recusado: o arquivo de apkruntime.proibidos está vazio")
    return padroes


def conferir(remoto: str, endereco: str, refs: list[list[str]]) -> list[str]:
    if endereco != exigido("apkruntime.remoto"):
        return ["o endereço não é o do repositório do projeto"]
    quem = f"{exigido('user.name')} <{exigido('user.email')}>"
    proibidos = padroes_proibidos()
    problemas = problemas_das_refs(refs, proibidos)
    for _, enviado, _, _ in refs:
        if NADA.fullmatch(enviado):
            continue
        for commit in git("rev-list", enviado, "--not", f"--remotes={remoto}").split():
            problemas += problemas_do_commit(commit, quem, proibidos)
    if not problemas:
        conta = conta_da_chave(endereco)
        if conta != exigido("apkruntime.conta"):
            problemas.append(f"a chave responde por outra conta: {conta}")
    return problemas


def main(argumentos: list[str]) -> int:
    if len(argumentos) != 2:
        raise SystemExit(__doc__)
    if argumentos[0] == "--texto":
        # O texto de um pull request não passa pelo git.
        texto = Path(argumentos[1]).read_text(encoding="utf-8")
        if any(p.search(texto) for p in padroes_proibidos()) or COAUTOR.search(texto):
            print("envio recusado: dado pessoal ou coautor no texto", file=sys.stderr)
            return 1
        return 0
    if not ajuste("apkruntime.conta"):
        return 0
    problemas = conferir(*argumentos, [linha.split() for linha in sys.stdin if linha.strip()])
    for problema in problemas:
        print(f"envio recusado: {problema}", file=sys.stderr)
    return 1 if problemas else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
