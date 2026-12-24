// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Tradução das constantes do sistema entre os valores do Android e os do hospedeiro (ADR 0008),
// exportada pela libhost (crates/host). Valor do Android é o que o Java do Runtime usa; valor do
// hospedeiro é o que a libc do sistema recebe e devolve.

#ifndef HOST_CONSTANTES_H_
#define HOST_CONSTANTES_H_

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Os números são os de `Categoria` em crates/host/src/constantes.rs.
enum host_categoria {
  HOST_ERRNO = 1,
  HOST_ABERTURA = 2,
  HOST_OPCAO_AT = 3,
  HOST_COMANDO_FCNTL = 4,
  HOST_FAMILIA = 5,
  HOST_TIPO_DE_SOCKET = 6,
  HOST_MENSAGEM = 7,
  HOST_EVENTO_DE_POLL = 8,
  HOST_SINAL = 9,
  HOST_ERRO_DE_ENDERECO = 10,
  HOST_OPCAO_DE_GETADDRINFO = 11,
  HOST_OPCAO_DE_GETNAMEINFO = 12,
  HOST_NOME_DE_SYSCONF = 13,
};

// Converte um valor do Android no do hospedeiro e devolve 0. Sem equivalente, devolve o erro do
// hospedeiro que a função deve dar no lugar: errno, ou EAI_* nas categorias de getaddrinfo e
// getnameinfo.
int32_t host_constante_para_hospedeiro(uint32_t categoria, int32_t android, int32_t* hospedeiro);

// Converte um valor do hospedeiro no do Android. Em máscara, bit sem equivalente é descartado;
// em valor sem equivalente nem reserva, devolve false.
bool host_constante_para_android(uint32_t categoria, int32_t hospedeiro, int32_t* android);

// O errno do Android para um errno do hospedeiro; sem equivalente, EIO.
int32_t host_errno_para_android(int32_t hospedeiro);

// Converte nível e opção de getsockopt e setsockopt e devolve 0; sem equivalente, devolve o errno
// do hospedeiro (ENOPROTOOPT).
int32_t host_opcao_de_socket_para_hospedeiro(int32_t nivel, int32_t opcao,
                                             int32_t* nivel_do_hospedeiro,
                                             int32_t* opcao_do_hospedeiro);

// Para opção que o hospedeiro não tem mas cujo comportamento é fixo num valor (IP_MULTICAST_ALL
// desligada no macOS), devolve true e o valor: setsockopt com ele não muda nada, e getsockopt o
// devolve. Nível, opção e valor são os do Android.
bool host_valor_fixo_de_opcao(int32_t nivel, int32_t opcao, int32_t* valor);

// Converte o valor que getsockopt devolveu quando ele é uma constante (o errno de SO_ERROR, o
// tipo de SO_TYPE); nível e opção são os do Android.
int32_t host_valor_de_opcao_para_android(int32_t nivel, int32_t opcao, int32_t valor);

// O valor do Android de uma constante pelo nome; false se a tabela não a tem.
bool host_constante_android(const char* nome, int32_t* valor);

// Os textos de strerror, strsignal e gai_strerror para um número do Android, cortados no tamanho
// do buffer e terminados em NUL.
void host_strerror(int32_t android, char* destino, size_t tamanho);
void host_strsignal(int32_t android, char* destino, size_t tamanho);
void host_gai_strerror(int32_t android, char* destino, size_t tamanho);

#ifdef __cplusplus
}
#endif

#endif  // HOST_CONSTANTES_H_
