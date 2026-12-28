# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Prova que a verificação fica vermelha quando o JIT quebra.

Estraga um ponto do gerador de código de cada vez, liga uma libart com ele numa cópia do pacote e
roda os módulos do JIT (scripts/teste_jit.py e scripts/teste_jit_programas.py) por
scripts/rodar_testes.py, como scripts/testar. Todo defeito tem de deixar a rodada vermelha, e a
libart ligada do mesmo jeito sem defeito nenhum, verde. Rode de novo quando os patches do compilador
mudarem. Requer o build do ART pronto e saida/pacote, e a trava de trabalho pesado:

    source scripts/lib/ambiente.sh
    limitado python3 tests/degrau-j-java-mais-rapido/jit/defeitos.py [PARTE_DO_NOME]
"""

from __future__ import annotations

import os
import re
import shlex
import subprocess
import sys
import tempfile
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "nterp"))

from mutacoes import CONSTRUCAO, RAIZ, comandos

GERADOR = RAIZ / "saida/art/aosp/art/compiler/optimizing/code_generator_arm64.cc"
MODULOS = ("teste_jit", "teste_jit_programas")
FALHOU = re.compile(r"^(?:FAIL|ERROR): (test_\w+)", re.M)


@dataclass(frozen=True)
class Defeito:
    nome: str
    de: str = ""
    para: str = ""


DEFEITOS = (
    Defeito("nenhum, só a libart ligada de novo"),
    Defeito(
        "referência: o campo lido fica pela metade",
        "  } else {\n    GetAssembler()->MaybeUnpoisonHeapReference(WRegisterFrom(out));\n",
        "  } else {\n",
    ),
    Defeito(
        "referência: o retorno de uma chamada fica como veio",
        "    GetAssembler()->NormalizeHeapReference(w0);\n",
    ),
    Defeito(
        "cartão: calculado pela metade baixa do endereço do dono",
        "  __ Lsr(temp.X(), object.X(), gc::accounting::CardTable::kCardShift);\n  // Write",
        "  __ Lsr(temp, object, gc::accounting::CardTable::kCardShift);\n  // Write",
    ),
    Defeito(
        "cartão: o do valor, e não o do dono",
        "  MarkGCCard(object);\n",
        "  static_cast<void>(object);\n  MarkGCCard(value);\n",
    ),
    Defeito("cartão: nenhum ao escrever em Object[]", "    codegen_->MarkGCCard(array);\n"),
)


def montar(defeito: Defeito, linhas: list[str], pacote: Path, pasta: Path) -> None:
    """Troca a libart do pacote pela do build com o gerador estragado."""
    texto = GERADOR.read_text(encoding="utf-8")
    if defeito.de and texto.count(defeito.de) != 1:
        raise RuntimeError(f"o gerador mudou, e o defeito não tem onde entrar: {defeito.nome}")
    fonte = pasta / GERADOR.name
    fonte.write_text(texto.replace(defeito.de, defeito.para, 1) if defeito.de else texto)
    objeto = pasta / f"{GERADOR.name}.o"
    compilacao = next(x for x in linhas if x.endswith(f"-c {GERADOR}"))
    compilacao = re.sub(r" -M[DFT]\S*( \S+\.(?:o|d))?", "", compilacao)
    compilacao = re.sub(r" -o \S+", f" -o {shlex.quote(str(objeto))}", compilacao)
    compilacao = compilacao.replace(
        f"-c {GERADOR}", f"-I{GERADOR.parent} -c {shlex.quote(str(fonte))}"
    )
    subprocess.run(compilacao, shell=True, cwd=CONSTRUCAO, check=True)

    compilador = pasta / "libart-compiler.a"
    subprocess.run(["cp", "-c", str(CONSTRUCAO / compilador.name), str(compilador)], check=True)
    membros = subprocess.run(
        ["ar", "t", str(compilador)], check=True, capture_output=True, text=True
    )
    if membros.stdout.splitlines().count(objeto.name) != 1:
        raise RuntimeError(f"{compilador.name} não tem um {objeto.name} só")
    subprocess.run(["ar", "r", str(compilador), str(objeto)], check=True, capture_output=True)

    libart = pacote / "system" / "lib64" / "libart.dylib"
    libart.unlink()
    ligacao = next(x for x in linhas if " -o libart.dylib " in x)
    ligacao = ligacao.replace(" -o libart.dylib ", f" -o {shlex.quote(str(libart))} ")
    trocada = re.sub(rf"(?<![\w/.-]){compilador.name}", shlex.quote(str(compilador)), ligacao)
    if trocada == ligacao:
        raise RuntimeError(f"a ligação não cita {compilador.name}")
    subprocess.run(trocada, shell=True, cwd=CONSTRUCAO, check=True)
    subprocess.run(
        ["codesign", "--force", "--sign", "-", str(libart)], check=True, capture_output=True
    )


def provar(defeito: Defeito, linhas: list[str]) -> bool:
    """Roda os módulos com o defeito, mostra o que acusou e diz se a cor é a esperada."""
    with tempfile.TemporaryDirectory(dir=RAIZ / "saida") as temporaria:
        pasta = Path(temporaria)
        pacote = pasta / "pacote"
        subprocess.run(["cp", "-Rc", str(RAIZ / "saida" / "pacote"), str(pacote)], check=True)
        montar(defeito, linhas, pacote, pasta)
        rodada = subprocess.run(
            [sys.executable, str(RAIZ / "scripts" / "rodar_testes.py"), *MODULOS],
            env={**os.environ, "APK_RUNTIME_PACOTE_DO_JIT": str(pacote)},
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            check=False,
        )
    print(f"{defeito.nome}: {'VERMELHA' if rodada.returncode else 'verde'}")
    for linha in rodada.stdout.splitlines():
        if linha.startswith(("ok ", "FALHA")):
            print(f"    {linha}")
    for teste, vezes in sorted(Counter(FALHOU.findall(rodada.stdout)).items()):
        print(f"    acusou: {teste}, {vezes} casos")
    sys.stdout.flush()
    return (rodada.returncode != 0) == bool(defeito.de)


def main(argumentos: list[str]) -> int:
    parte = argumentos[0] if argumentos else ""
    escolhidos = [defeito for defeito in DEFEITOS if parte in defeito.nome]
    linhas = comandos()
    errados = [d.nome for d in escolhidos if not provar(d, linhas)]
    print(f"{len(escolhidos)} casos, {len(errados)} com a cor errada")
    return 1 if errados or not escolhidos else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
