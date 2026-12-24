// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os canais de entrada e os mapas de caracteres de teclado do Runtime (Degrau B, B.6), exportados
// pela libhost (crates/host): o par de sockets que o InputChannel liga entre o sistema e a janela
// do app, com erros em errno do Android, e o mapa de um arquivo .kcm, que o KeyCharacterMap
// consulta.

#ifndef HOST_ENTRADA_H_
#define HOST_ENTRADA_H_

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct host_canal host_canal;

int32_t host_canal_par(const char* nome, host_canal** sistema, host_canal** janela);
host_canal* host_canal_duplicar(const host_canal* canal, int32_t* erro);
int32_t host_canal_descritor(const host_canal* canal);
// O número do par no processo, igual nos dois lados e nas cópias deles; nunca 0.
uint64_t host_canal_identificador(const host_canal* canal);
void host_canal_destruir(host_canal* canal);

typedef struct host_mapa_de_teclas host_mapa_de_teclas;

host_mapa_de_teclas* host_mapa_de_teclas_ler(const char* nome, const uint8_t* texto, size_t tamanho,
                                             char** erro);
void host_mapa_de_teclas_liberar_erro(char* erro);
void host_mapa_de_teclas_destruir(host_mapa_de_teclas* mapa);
int32_t host_mapa_de_teclas_tipo(const host_mapa_de_teclas* mapa);
typedef struct {
  int32_t codigo;
  int32_t modificadoras;
  bool desce;
} host_tecla_do_texto;

// Chama receber com cada tecla, apertada e solta, que digita o texto em UTF-16, com as
// modificadoras em volta; falso, sem chamar, se o teclado não tem tecla para um dos caracteres.
bool host_mapa_de_teclas_do_texto(const host_mapa_de_teclas* mapa, const uint16_t* texto,
                                  size_t tamanho,
                                  void (*receber)(void* contexto, host_tecla_do_texto tecla),
                                  void* contexto);
// O caractere impresso na tecla e o número ou símbolo dela num teclado de telefone, ou 0.
uint16_t host_mapa_de_teclas_rotulo(const host_mapa_de_teclas* mapa, int32_t codigo);
uint16_t host_mapa_de_teclas_numero(const host_mapa_de_teclas* mapa, int32_t codigo);
uint16_t host_mapa_de_teclas_caractere(const host_mapa_de_teclas* mapa, int32_t codigo,
                                       int32_t meta);

#ifdef __cplusplus
}
#endif

#endif  // HOST_ENTRADA_H_
