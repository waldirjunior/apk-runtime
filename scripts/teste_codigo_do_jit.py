# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Testes da conferência do código do JIT (scripts/codigo_do_jit.py), com trechos no formato do
desmontador do ART."""

from __future__ import annotations

import unittest

import codigo_do_jit


def _compilacao(metodo: str) -> list[str]:
    return ["begin_compilation", f'  name "{metodo}"', f'  method "{metodo}"', "begin_cfg"]


def _codigo(*linhas: str) -> list[codigo_do_jit.Instrucao]:
    texto = [
        f"      {posicao * 4:#010x}: 00000000\t{linha}" for posicao, linha in enumerate(linhas)
    ]
    ((_, codigo),) = codigo_do_jit.metodos([*_compilacao("void A.b()"), *texto])
    return codigo


COMPLETA = ("cbz w0, #+0x8 (addr 0x0000000c)", "orr x0, x0, x20")


class CodigoDoJit(unittest.TestCase):
    def test_le_metodos_e_instrucoes(self) -> None:
        linhas = [
            *_compilacao("int A.a()"),
            "      0x00000000: b9400820\tldr w0, [x1, #8]",
            '        method "None"',
            "      0x00000004: d65f03c0\tret",
            *_compilacao("void A.b()"),
            *_compilacao("void A.c()"),
            "      0x00000000: d65f03c0\tret",
        ]
        lidos = dict(codigo_do_jit.metodos(linhas))
        self.assertEqual(list(lidos), ["int A.a()", "void A.c()"])
        self.assertEqual([i.nome for i in lidos["int A.a()"]], ["ldr", "ret"])
        self.assertEqual(lidos["int A.a()"][0].operandos, ("w0", "[x1, #8]"))

    def test_argumento_e_retorno_de_outro_metodo(self) -> None:
        self.assertEqual(len(codigo_do_jit.violacoes(_codigo("ldr w0, [x1, #8]", "ret"))), 1)
        for origem, erros in (("[x22, #24]", 1), ("[tr, #568] ; pResolveString", 0)):
            with self.subTest(origem=origem):
                codigo = _codigo(
                    "ldr w0, [x21]", f"ldr lr, {origem}", "blr lr", "ldr w2, [x0, #12]", "ret"
                )
                self.assertEqual(len(codigo_do_jit.violacoes(codigo)), erros)

    def test_blocos_fora_de_ordem(self) -> None:
        linhas = [
            *_compilacao("void A.a()"),
            "      0x00000008: d65f03c0\tret",
            "      0x00000000: b9400820\tldr w0, [x21, #8]",
            "      0x00000004: b9400c02\tldr w2, [x0, #12]",
        ]
        ((_, codigo),) = codigo_do_jit.metodos(linhas)
        self.assertEqual(codigo_do_jit.violacoes(codigo), ["0x4: ldr w2, [x0, #12]"])

    def test_referencia_completada(self) -> None:
        codigo = _codigo("ldr w0, [x21, #8]", *COMPLETA, "ldr w2, [x0, #12]", "ret")
        self.assertEqual(codigo_do_jit.violacoes(codigo), [])

    def test_leitura_por_referencia_incompleta(self) -> None:
        codigo = _codigo("ldr w0, [x21, #8]", "ldr w2, [x0, #12]", "ret")
        self.assertEqual(codigo_do_jit.violacoes(codigo), ["0x4: ldr w2, [x0, #12]"])

    def test_basta_um_caminho_errado(self) -> None:
        codigo = _codigo(
            "ldr w0, [x21, #8]",
            "cbnz w3, #+0x8 (addr 0x0000000c)",
            "orr x0, x0, x20",
            "str w4, [x0, #12]",
            "ret",
        )
        self.assertEqual(codigo_do_jit.violacoes(codigo), ["0xc: str w4, [x0, #12]"])

    def test_nulo_e_endereco(self) -> None:
        codigo = _codigo("mov w0, #0x0", "ldr w2, [x0, #12]", "ret")
        self.assertEqual(codigo_do_jit.violacoes(codigo), [])

    def test_soma_e_copia_levam_a_metade(self) -> None:
        for conta in ("add x5, x0, #0xc (12)", "mov x5, x0", "csel x5, x21, x0, eq"):
            with self.subTest(conta=conta):
                codigo = _codigo("ldr w0, [x21, #8]", conta, "ldr w2, [x5]", "ret")
                self.assertEqual(len(codigo_do_jit.violacoes(codigo)), 1)

    def test_indice_de_32_bits_pode(self) -> None:
        codigo = _codigo(
            "ldr w3, [x22, #8]", "add x5, x21, #0xc (12)", "ldr w0, [x5, x3, lsl #2]", "ret"
        )
        self.assertEqual(codigo_do_jit.violacoes(codigo), [])

    def test_cartao(self) -> None:
        def cartao(conta: str) -> list[str]:
            return codigo_do_jit.violacoes(
                _codigo("ldr x16, [tr, #144]", conta, "strb w16, [x16, x17]", "ret")
            )

        self.assertEqual(cartao("lsr x17, x21, #10"), [])
        self.assertEqual(len(cartao("lsr w17, w21, #10")), 1)

    def test_quem_lanca_excecao_nao_volta(self) -> None:
        for nome, erros in (("pThrowArrayBounds", 0), ("1304", 0), ("pTestSuspend", 1)):
            with self.subTest(nome=nome):
                codigo = _codigo(
                    "ldr w1, [x21, #8]",
                    f"ldr lr, [tr, #1272] ; {nome}",
                    "blr lr",
                    "ldr w2, [x1, #12]",
                    "ret",
                )
                self.assertEqual(len(codigo_do_jit.violacoes(codigo)), erros)

    def test_objeto_entregue_ao_runtime(self) -> None:
        for nome, erros in (("pLockObject", 1), ("pResolveString", 0)):
            with self.subTest(nome=nome):
                codigo = _codigo("ldr w0, [x21]", f"ldr lr, [tr, #832] ; {nome}", "blr lr", "ret")
                self.assertEqual(len(codigo_do_jit.violacoes(codigo)), erros)

    def test_um_caminho_lento_nao_passa_ao_seguinte(self) -> None:
        linhas = [
            *_compilacao("void A.a()"),
            "      0x00000000: b9400820\tldr w3, [x21, #8]",
            "    0 0 disasm TypeCheckSlowPathARM64",
            "      0x00000004: b9400c02\tldr w2, [x3, #12]",
        ]
        ((_, codigo),) = codigo_do_jit.metodos(linhas)
        self.assertEqual(codigo_do_jit.violacoes(codigo), [])

    def test_metodo_que_sempre_lanca_nao_volta(self) -> None:
        for sempre, erros in (("true", 0), ("false", 1)):
            with self.subTest(sempre=sempre):
                linhas = [
                    *_compilacao("void A.a()"),
                    f"  0 0 v1 InvokeStaticOrDirect dex_pc:2 always_throws:{sempre} loop:none",
                    "      0x00000000: f9400c1e\tldr lr, [x22, #24]",
                    "      0x00000004: d63f03c0\tblr lr",
                    "  0 0 v2 InstanceFieldGet [l0] dex_pc:3 block:B2 loop:none",
                    "      0x00000008: b9400c02\tldr w2, [x0, #12]",
                ]
                ((_, codigo),) = codigo_do_jit.metodos(linhas)
                self.assertEqual(len(codigo_do_jit.violacoes(codigo)), erros)

    def test_codigo_depois_de_um_salto_sem_volta(self) -> None:
        codigo = _codigo("b #+0xc (addr 0x0000000c)", "ldr w0, [x21]", "ldr w0, [x0]", "ret")
        self.assertEqual(codigo_do_jit.violacoes(codigo), ["0x8: ldr w0, [x0]"])


if __name__ == "__main__":
    unittest.main()
