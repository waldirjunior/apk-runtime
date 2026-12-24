// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A rede do processo (ADR 0042), exportada pela libhost (crates/host): a que o app vê pelo serviço
// connectivity, com a mesma resposta que a libc de fachada usa para deixar algo sair do computador.

#ifndef HOST_REDE_H_
#define HOST_REDE_H_

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum {
  HOST_TRANSPORTE_WIFI = 0,
  HOST_TRANSPORTE_CELULAR = 1,
  HOST_TRANSPORTE_CABO = 2,
} host_transporte;

typedef struct {
  // Cresce a cada mudança; nunca é 0.
  uint64_t versao;
  // O número da rede, um por conexão.
  uint32_t numero;
  // Sem rede, o resto não vale.
  bool ha_rede;
  bool tarifada;
  int32_t transporte;
  // O nome da interface do sistema hospedeiro, terminado em NUL.
  char interface[16];
  // Os endereços deste computador nela, como "192.0.2.7/24", separados por espaço e terminados em
  // NUL.
  char enderecos[1024];
} host_rede;

// Espera, sem gastar CPU, a rede ser outra que a da versão; com 0, a de agora.
void host_rede_esperar(uint64_t versao, host_rede* rede);
// A rede que o teste põe no lugar da que há, ou nenhuma, com nulo; a versão e o número não contam.
// As conexões da que caiu são encerradas. Só na rede dos testes; falso nas outras.
bool host_rede_sintetizar(const host_rede* rede);
// O app não tem a permissão INTERNET: o processo fica sem sockets de internet até o fim.
void host_rede_negar_internet(void);

#ifdef __cplusplus
}
#endif

#endif  // HOST_REDE_H_
