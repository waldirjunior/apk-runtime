// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A composição do Runtime (ADR 0013, ADR 0015), exportada pela libhost (crates/host): as camadas
// de SurfaceControl, uma por janela do app, e as transações que as alteram. Juntar move as
// operações de outra transação; aplicar confere todas e aplica todas, ou recusa a transação inteira
// com a mensagem do que o Runtime não atende. O buffer da camada não passa por transação: vai do
// BLASTBufferQueue do Runtime à superfície da janela (host/hospedeiro.h).

#ifndef HOST_COMPOSICAO_H_
#define HOST_COMPOSICAO_H_

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct host_transacao host_transacao;
typedef struct host_camada host_camada;

host_transacao* host_transacao_criar(void);
void host_transacao_destruir(host_transacao* t);
void host_transacao_juntar(host_transacao* destino, host_transacao* origem);
void host_transacao_limpar(host_transacao* t);
// Nulo se aceita; senão a mensagem da recusa, liberada com host_composicao_liberar_mensagem.
char* host_transacao_aplicar(host_transacao* t);
void host_transacao_definir_flags(host_transacao* t, const host_camada* camada, uint32_t flags,
                                  uint32_t mascara);
// Outra camada em que ficar presa, ou nenhuma: só uma camada presa a outra aceita, e só se soltar.
void host_transacao_definir_pai(host_transacao* t, const host_camada* camada, bool algum);
// O recorte da camada, que o Runtime não atende: a transação é recusada ao ser aplicada.
void host_transacao_recortar(host_transacao* t, const host_camada* camada);
// A razão HDR/SDR do buffer atual e a desejada; a janela do Runtime é SDR e só aceita 1 e 1.
void host_transacao_definir_brilho_estendido(host_transacao* t, const host_camada* camada,
                                             float atual, float desejado);
// chamar(contexto, instante_ns) quando a transação for aplicada (aplicada é concluída: sem
// SurfaceFlinger, o que ela muda vale na hora); liberar(contexto) depois, ou sem a chamada se a
// transação for descartada, limpa ou recusada. O contexto pode ir a qualquer thread.
void host_transacao_ao_concluir(host_transacao* t,
                                void (*chamar)(void* contexto, int64_t instante_ns),
                                void (*liberar)(void* contexto), void* contexto);
void host_composicao_liberar_mensagem(char* mensagem);

// Uma camada de buffer de janela ou, com pai, uma presa a outra, que não vai para a tela; nulo com
// a recusa (liberada com host_composicao_liberar_mensagem).
host_camada* host_camada_criar(const char* nome, uint32_t largura, uint32_t altura,
                               uint32_t flags_de_criacao, bool com_pai, char** recusa);
// Outra referência à mesma camada; cada referência é liberada uma vez.
host_camada* host_camada_copiar(const host_camada* camada);
void host_camada_liberar(host_camada* camada);
// O mesmo para todas as referências à camada.
uint64_t host_camada_identificador(const host_camada* camada);
void host_camada_definir_dica_de_transformacao(const host_camada* camada, int32_t dica);
int32_t host_camada_dica_de_transformacao(const host_camada* camada);
uint32_t host_camada_flags(const host_camada* camada);

#ifdef __cplusplus
}
#endif

#endif  // HOST_COMPOSICAO_H_
