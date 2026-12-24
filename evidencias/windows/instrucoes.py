#!/usr/bin/env python3
"""O que as bibliotecas x86_64 do APK fazem que o Windows trata diferente.

Uso: instrucoes.py PASTA, com um .txt por biblioteca, saída de
`llvm-objdump -d --no-show-raw-insn --no-leading-addr -M intel`.
"""

import collections
import sys
from pathlib import Path

ESPECIAIS = {"syscall", "sysenter", "int", "cpuid", "xgetbv", "rdfsbase", "wrfsbase", "rdtsc"}


def main() -> None:
    contas: collections.Counter[str] = collections.Counter()
    for arquivo in sorted(Path(sys.argv[1]).glob("*.txt")):
        with arquivo.open(errors="replace") as linhas:
            for linha in linhas:
                if linha.startswith("<"):
                    contas["símbolos"] += 1
                    continue
                instrucao, _, operandos = linha.strip().partition("\t")
                if instrucao in ESPECIAIS:
                    contas[instrucao] += 1
                if "fs:" in operandos or "gs:" in operandos:
                    do_canario = instrucao == "mov" and operandos.endswith("fs:[0x28]")
                    contas["canário" if do_canario else "outro acesso a fs ou gs"] += 1
                if "[rsp - " in operandos and instrucao not in ("lea", "nop"):
                    contas["acesso abaixo de rsp"] += 1
                if instrucao == "sub" and operandos.startswith("rsp, 0x"):
                    contas["quadro de 4 KiB ou mais"] += int(operandos[5:], 16) >= 4096
    for nome, vezes in contas.most_common():
        print(f"{vezes:8} {nome}")


if __name__ == "__main__":
    main()
