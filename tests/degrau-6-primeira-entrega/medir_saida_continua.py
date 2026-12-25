# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Medida da saída contínua do terminal (medir-saida-continua.sh): o Orca Mobile oficial, pareado
com o servidor de teste, recebe 40 linhas de cor a cada 20 ms por 10 segundos, e a página tem de se
redesenhar mais de 30 vezes por segundo. O resto do terminal é conferido por pareamento.py."""

from __future__ import annotations

import time
import unittest

import pareamento
from orca_mobile import RECENTE

QUADROS_POR_SEGUNDO = 30
CONTAR_QUADROS = """\
window.quadros = 0;
(function contar() { window.quadros++; window.pedido = requestAnimationFrame(contar); })(); 0"""
PARAR_DE_CONTAR = "cancelAnimationFrame(window.pedido); window.quadros"


class SaidaContinua(pareamento.ComServidor):
    def test_a_pagina_se_redesenha_mais_de_30_vezes_por_segundo(self) -> None:
        app, _ = self.abrir_e_parear(RECENTE)
        self.comecar_a_saida_continua(app)
        app.script(CONTAR_QUADROS)
        inicio = time.monotonic()
        time.sleep(pareamento.SEGUNDOS_DE_SAIDA)
        quadros = int(app.script(PARAR_DE_CONTAR)) / (time.monotonic() - inicio)
        linhas = self.esperar_arquivo("linhas")
        print(f"medida: {quadros:.1f} quadros por segundo, com {linhas} linhas", flush=True)
        self.assertGreater(quadros, QUADROS_POR_SEGUNDO)
        app.fechar()


if __name__ == "__main__":
    unittest.main()
