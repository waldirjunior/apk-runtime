// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A abertura do app pelo Lançador dele (crates/host/src/lancamento.rs, ADR 0027).

#ifndef HOST_LANCAMENTO_H_
#define HOST_LANCAMENTO_H_

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Abre o app da Instalação neste processo, com o Runtime da pasta dada: prende a trava dela na
// entrada padrão, lê do Keychain do usuário a chave do cofre do app, troca o ambiente pelo do
// Android, fecha o processo no sandbox do app e carrega o processo do app do Runtime. O modo é o da
// janela
// (--janela, --janela-de-teste ou --sem-janela), ou nulo, que é o da janela nativa. Chamada no
// começo do main, com uma thread só. Só volta se o app não chega a começar: -1 com o motivo em
// erro, ou o código de saída, com o motivo na saída de erro.
//
// É a única que o Lançador chama. Nada nela escolhe código, pasta ou chaveiro, porque o Keychain
// entrega a chave do app a quem roda com a identidade do Lançador. A assinatura desta função fica
// estável: o Lançador que está na máquina do usuário a chama no Runtime instalado, que pode ser
// mais novo que ele.
int32_t host_lancamento_abrir(const char* runtime, const char* instalacao, const char* modo,
                              char* erro, size_t tamanho);

// O mesmo com as opções dos testes: o modo, pastas a mais, outro programa no lugar do app e o
// chaveiro do cofre. Sem a do chaveiro, o app abre sem cofre.
int32_t host_lancamento_abrir_com_opcoes(const char* runtime, const char* instalacao,
                                         int32_t quantas, const char* const* opcoes, char* erro,
                                         size_t tamanho);

// Roda os programas da VM do executável processo-do-app, com o ambiente que o `executar` do pacote
// já preparou: carrega a biblioteca do processo do app ao lado dele e lhe passa os argumentos.
// Volta com o código de saída dela, ou -1 com o motivo em erro.
int32_t host_processo_do_app(int32_t quantos, char** argumentos, char* erro, size_t tamanho);

#ifdef __cplusplus
}
#endif

#endif  // HOST_LANCAMENTO_H_
