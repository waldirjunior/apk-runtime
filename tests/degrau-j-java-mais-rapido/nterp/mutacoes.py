# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Prova que os testes do nterp percebem uma referência esquecida ou um cartão errado.

Estraga um ponto da montagem de cada vez, liga uma libart com ele numa cópia do pacote e roda
CadaInstrucao e EscritasComColeta. Todo defeito tem de ser percebido por um dos dois. Rode de novo
quando os patches da montagem do ART mudarem. Requer o build do ART pronto e saida/pacote; usa até
2 núcleos.

    tests/degrau-j-java-mais-rapido/nterp/mutacoes.py cartoes      os pontos que marcam cartão
    tests/degrau-j-java-mais-rapido/nterp/mutacoes.py referencias  cada ponto que completa uma
                                                                   referência
"""

from __future__ import annotations

import os
import re
import shlex
import signal
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts"))

from subconjunto_art import MODOS
from teste_nterp import OPCOES_DAS_ESCRITAS, PROGRAMAS, RAIZ, VOLTAS
from teste_vm_art import TESTE, compilar, raiz_de_teste

CONSTRUCAO = RAIZ / "saida" / "art" / "build"
NTERP = CONSTRUCAO / "gerado" / "mterp" / "mterp_arm64ng.S"
ENTRADAS = CONSTRUCAO / "gerado/montagem_macho/art/runtime/arch/arm64" / "quick_entrypoints_arm64.S"
RODADAS = 3
PRAZO_S = 60
CARTAO_DO_ARRAY = "lsr x0, x0, #CARD_TABLE_CARD_SHIFT\n    strb w3, [x3, x0]\n"


BARREIRA = "macro WRITE_BARRIER_IF_OBJECT"
# As macros, e a soma da base que os stubs fazem no resultado de um método que devolve objeto.
COMPLETA = re.compile(r"^ +(?:(?:DECODE|NORMALIZE|UNPOISON)_HEAP_REF \w+|orr x0, x0, x9)$", re.M)
LUGAR = re.compile(r"^(?:\.macro|ENTRY|OAT_ENTRY|[ ]*NAME_START|LOCAL_ENTRY) (\w+)|^(L\w+):", re.M)


@dataclass
class Mutacao:
    nome: str
    fonte: Path
    inicio: int
    de: str
    para: str
    # Uma referência incompleta falha sempre; um cartão errado, só se a coleta vier na hora certa.
    rodadas: int = 1

    def aplicar(self) -> str:
        texto = self.fonte.read_text()
        return texto[: self.inicio] + self.para + texto[self.inicio + len(self.de) :]


def trocar(nome: str, fonte: Path, marco: str, de: str, para: str = "") -> Mutacao:
    """Troca a primeira ocorrência de `de` depois de `marco`."""
    texto = fonte.read_text()
    return Mutacao(nome, fonte, texto.index(de, texto.index(marco)), de, para, RODADAS)


def sem_barreira(instrucao: str) -> Mutacao:
    dono = "w2" if instrucao.startswith("op_iput") else "w0"
    barreira = f"WRITE_BARRIER_IF_OBJECT 1, w26, {dono}, L{instrucao}_skip_write_barrier"
    nome = f"sem marcar o cartão em {instrucao}"
    return trocar(nome, NTERP, "", barreira, barreira.replace(" 1,", " 0,"))


def cartoes() -> list[Mutacao]:
    metade = "add     ip2, ip2, xHEAP, lsr #CARD_TABLE_CARD_SHIFT"
    dono, valor = (f"lsr     wip2, \\{quem}" for quem in ("holder", "value"))
    exato, verificado = "Laput_obj_store:", "Laput_obj_check_assignability:"
    return [
        trocar("cartão pela metade baixa do endereço", NTERP, BARREIRA, metade),
        trocar("cartão do valor, e não do dono", NTERP, BARREIRA, dono, valor),
        *(
            sem_barreira(f"{instrucao}{caminho}")
            for instrucao in ("op_iput_object", "op_sput_object")
            for caminho in ("", "_slow_path")
        ),
        trocar("sem marcar o cartão em aput_obj, tipo exato", ENTRADAS, exato, CARTAO_DO_ARRAY),
        trocar("sem marcar o cartão em aput_obj, subtipo", ENTRADAS, verificado, CARTAO_DO_ARRAY),
    ]


def referencias() -> list[Mutacao]:
    mutacoes = []
    for fonte in (NTERP, ENTRADAS):
        texto = fonte.read_text()
        for trecho in COMPLETA.finditer(texto):
            lugar = [m[1] or m[2] for m in LUGAR.finditer(texto, 0, trecho.start())][-1]
            linha = texto.count("\n", 0, trecho.start()) + 1
            nome = f"{lugar}, linha {linha}: sem {trecho[0].strip()}"
            mutacoes.append(Mutacao(nome, fonte, trecho.start(), trecho[0], ""))
    return mutacoes


GRUPOS = {"cartoes": cartoes, "referencias": referencias}


def comandos() -> list[str]:
    saida = subprocess.run(
        ["ninja", "-C", str(CONSTRUCAO), "-t", "commands", "libart.dylib"],
        check=True,
        capture_output=True,
        text=True,
    )
    return saida.stdout.splitlines()


def codigo(objeto: Path) -> bytes:
    """As instruções do objeto, sem os números de linha da depuração."""
    comando = ["otool", "-X", "-t", str(objeto)]
    return subprocess.run(comando, check=True, capture_output=True).stdout


def montar(mutacao: Mutacao, linhas: list[str], pacote: Path, pasta: Path) -> bool:
    """Falso se o trecho está num ramo desligado, e tirá-lo não muda o objeto."""
    fonte = pasta / mutacao.fonte.name
    fonte.write_text(mutacao.aplicar())
    objeto = pasta / "mutado.o"
    compilacao = next(x for x in linhas if x.endswith(f"-c {mutacao.fonte}"))
    original = re.search(r" -o (\S+)", compilacao)
    assert original
    compilacao = compilacao.replace(original[0], f" -o {shlex.quote(str(objeto))}")
    compilacao = re.sub(r" -M[DFT]\S*( \S+\.(?:o|d))?", "", compilacao)
    compilacao = compilacao.replace(
        f"-c {mutacao.fonte}", f"-I{mutacao.fonte.parent} -c {shlex.quote(str(fonte))}"
    )
    libart = pacote / "system" / "lib64" / "libart.dylib"
    ligacao = next(x for x in linhas if " -o libart.dylib " in x)
    ligacao = ligacao.replace(" -o libart.dylib ", f" -o {shlex.quote(str(libart))} ")
    relativo = original[1].removeprefix(f"{CONSTRUCAO}/")
    if relativo not in ligacao:
        raise RuntimeError(f"a ligação não cita {relativo}")
    ligacao = ligacao.replace(relativo, shlex.quote(str(objeto)))
    subprocess.run(compilacao, shell=True, cwd=CONSTRUCAO, check=True)
    if codigo(objeto) == codigo(CONSTRUCAO / original[1]):
        return False
    libart.unlink()
    subprocess.run(ligacao, shell=True, cwd=CONSTRUCAO, check=True)
    subprocess.run(
        ["codesign", "--force", "--sign", "-", str(libart)], check=True, capture_output=True
    )
    return True


def rodar(pacote: Path, pasta: Path, *argumentos: str) -> str | None:
    """O que o programa acusou, ou nada se ele passou."""
    comando = [str(pacote / "executar"), *raiz_de_teste(pasta), *argumentos]
    with subprocess.Popen(
        comando, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, start_new_session=True
    ) as processo:
        try:
            saida, erro = processo.communicate(timeout=PRAZO_S)
        except subprocess.TimeoutExpired:
            os.killpg(processo.pid, signal.SIGKILL)
            return f"não terminou em {PRAZO_S} s"
    if processo.returncode == 0:
        return None
    if "missing card mark verification failed" in erro:
        return "cartão que falta, pela verificação do ART"
    if estragados := saida.count("estragado: "):
        return f"{estragados} valores estragados"
    if excecao := re.search(r"Exception in thread .*? ([\w.$]+(?:Exception|Error))", erro):
        return excecao[1]
    return f"código {processo.returncode}"


def provar(mutacao: Mutacao, linhas: list[str], programas: Path) -> tuple[bool, str] | None:
    classpath = ("-cp", f"{TESTE}/nterp.jar")
    roteiros = {
        "CadaInstrucao": ("-Xmx64m", *MODOS["nterp"], *classpath, "j.CadaInstrucao"),
        "CadaInstrucao com gcstress": (
            *(*MODOS["nterp-gcstress"], *classpath),
            "j.CadaInstrucao",
        ),
        "EscritasComColeta": (
            *(*OPCOES_DAS_ESCRITAS, *MODOS["nterp"], *classpath),
            *("j.EscritasComColeta", str(VOLTAS)),
        ),
    }
    percebido = False
    texto = mutacao.nome
    with tempfile.TemporaryDirectory(dir=RAIZ / "saida") as temporaria:
        pasta = Path(temporaria)
        pacote = pasta / "pacote"
        subprocess.run(["cp", "-Rc", str(RAIZ / "saida" / "pacote"), str(pacote)], check=True)
        if not montar(mutacao, linhas, pacote, pasta):
            return None
        for programa, opcoes in roteiros.items():
            # Uma referência incompleta derruba o primeiro programa que passa por ela.
            if percebido and mutacao.rodadas == 1:
                break
            acusou = [rodar(pacote, programas, *opcoes) for _ in range(mutacao.rodadas)]
            percebido |= all(acusou)
            texto += f"\n    {programa}: " + "; ".join(sorted({a or "passou" for a in acusou}))
    return percebido, texto if percebido else f"{texto}\n    NÃO PERCEBIDO"


def main(argumentos: list[str]) -> int:
    if len(argumentos) != 1 or argumentos[0] not in GRUPOS:
        print(__doc__, file=sys.stderr)
        return 2
    linhas = comandos()
    defeitos = escaparam = 0
    with (
        tempfile.TemporaryDirectory(dir=RAIZ / "saida") as temporaria,
        ThreadPoolExecutor(2) as executor,
    ):
        programas = Path(temporaria)
        compilar(PROGRAMAS, programas / "nterp.jar", programas)
        provas = executor.map(
            lambda mutacao: provar(mutacao, linhas, programas), GRUPOS[argumentos[0]]()
        )
        for percebido, texto in filter(None, provas):
            defeitos += 1
            escaparam += not percebido
            print(texto, flush=True)
    print(f"{defeitos} defeitos, {escaparam} não percebidos")
    return 1 if escaparam else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
