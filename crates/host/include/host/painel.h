// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A janela do APK Runtime (crates/janela, ADR 0049), na libjanela do pacote.

#ifndef HOST_PAINEL_H_
#define HOST_PAINEL_H_

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Abre a janela e fica nela até a pessoa a fechar. do_programa é a pasta do Runtime que vem com o
// programa, ou nulo: a janela o instala se não houver um em vigor, se faltar um pedaço do que há ou
// se ele for mais velho. Chamada na thread principal. Volta com zero, ou com -1 e o motivo em erro
// se a janela não abriu.
//
// A assinatura desta função fica estável: o APK Runtime.app que está na máquina do usuário a chama
// no Runtime em vigor, que pode ser mais novo que ele.
int32_t janela_do_programa(const char* do_programa, char* erro, size_t tamanho);

// O mesmo para os testes: a janela não aparece, obedece à entrada padrão
// (crates/host/src/painel/macos/teste.rs) e mexe nos lugares que as opções dizem, que são as do
// comando apk-runtime.
int32_t janela_do_programa_no_teste(const char* do_programa, int32_t quantas,
                                    const char* const* opcoes, char* erro, size_t tamanho);

#ifdef __cplusplus
}
#endif

#endif  // HOST_PAINEL_H_
