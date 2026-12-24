# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes da análise estática dos argumentos de funções do Android (meta D2.7), sobre código de
arm64 compilado com o NDK."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from pontos_de_chamada import tabela
from teste_superficie_do_orca import compilar

FONTE = """
extern long syscall(long numero, ...);
extern long sysconf(int nome);
extern unsigned long getauxval(unsigned long tipo);
extern int prctl(int opcao, ...);
extern int madvise(void *endereco, unsigned long tamanho, int conselho);
extern int __system_property_get(const char *nome, char *valor);
extern int qual(void);

long direto(void) { return syscall(178); }
long dois_caminhos(int x) { return sysconf(x ? 39 : 97); }
unsigned long negativo(void) { return getauxval(-5); }
int grande(void) { return prctl(0x53564d41, 0); }
int mascara(void) { return prctl(0x0ff0, 0); }
int texto(char *valor) { return __system_property_get("ro.arch", valor); }

__attribute__((noinline)) static int repassa(int conselho) {
  return madvise((void *)0, 0, conselho) + 1;
}
int quem_chama(int x) { return x ? repassa(4) : repassa(9) - 1; }
int de_chamada(void) { return madvise((void *)0, 0, qual()); }
int (*ponteiro)(void *, unsigned long, int) = madvise;
"""


class Valores(unittest.TestCase):
    def test_constantes_de_cada_ponto(self) -> None:
        funcoes = {
            "syscall": (0,),
            "sysconf": (0,),
            "getauxval": (0,),
            "prctl": (0,),
            "__system_property_get": (0,),
            "madvise": (2,),
        }
        empacotada = "-Wl,--pack-dyn-relocs=android"
        for opcoes in ((), (empacotada,)):
            with self.subTest(opcoes=opcoes), tempfile.TemporaryDirectory() as pasta:
                biblioteca = Path(pasta) / "libum.so"
                compilar(FONTE, biblioteca, "-O2", "-fomit-frame-pointer", *opcoes)
                achados = {f: set(v) for f, v in tabela(Path(pasta), funcoes).items()}
                self.conferir(achados)

    def conferir(self, achados: dict[str, set[str]]) -> None:
        self.assertEqual(achados["syscall"], {"178"})
        self.assertEqual(achados["sysconf"], {"39 | 97"})
        self.assertEqual(achados["getauxval"], {"-5"})
        self.assertEqual(achados["prctl"], {str(0x53564D41), str(0x0FF0)})
        self.assertEqual(achados["__system_property_get"], {'"ro.arch"'})
        self.assertEqual(
            achados["madvise"], {"4 | 9", "(resultado de chamada)", "endereço usado como dado"}
        )


if __name__ == "__main__":
    unittest.main()
