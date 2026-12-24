// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O Parcel do Runtime, a identidade do processo e os descritores de arquivo (ADR 0010), exportados
// pela libhost (crates/host) para os nativos de android.os em glue/jni. Os códigos de estado são os
// do libbinder do Android (utils/Errors.h), e os errno, os do Android.

#ifndef HOST_BINDER_H_
#define HOST_BINDER_H_

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct host_parcel host_parcel;

// Retenção e liberação das referências a objeto binder gravadas num Parcel; definidas uma vez,
// antes do primeiro Parcel.
void host_parcel_definir_operacoes_de_binder(void (*reter)(uint64_t), void (*liberar)(uint64_t));

host_parcel* host_parcel_criar(void);
void host_parcel_destruir(host_parcel* p);

size_t host_parcel_tamanho(host_parcel* p);
size_t host_parcel_posicao(host_parcel* p);
size_t host_parcel_capacidade(host_parcel* p);
size_t host_parcel_disponivel(host_parcel* p);
size_t host_parcel_quantidade_de_objetos(host_parcel* p);
int32_t host_parcel_definir_posicao(host_parcel* p, size_t posicao);
int32_t host_parcel_definir_tamanho(host_parcel* p, size_t tamanho);
int32_t host_parcel_definir_capacidade(host_parcel* p, size_t capacidade);

int32_t host_parcel_escrever_i32(host_parcel* p, int32_t valor);
int32_t host_parcel_escrever_i64(host_parcel* p, int64_t valor);
int32_t host_parcel_escrever_f32(host_parcel* p, float valor);
int32_t host_parcel_escrever_f64(host_parcel* p, double valor);
// Na falta de dados, devolvem zero.
int32_t host_parcel_ler_i32(host_parcel* p);
int64_t host_parcel_ler_i64(host_parcel* p);
float host_parcel_ler_f32(host_parcel* p);
double host_parcel_ler_f64(host_parcel* p);

// Reserva bytes na posição atual (writeInplace); o endereço vale até a próxima mudança no Parcel.
uint8_t* host_parcel_escrever_no_lugar(host_parcel* p, size_t comprimento, int32_t* erro);
const uint8_t* host_parcel_ler_no_lugar(host_parcel* p, size_t comprimento);

// Texto nulo grava o nulo; a leitura devolve o endereço no Parcel, ou nulo.
int32_t host_parcel_escrever_string16(host_parcel* p, const uint16_t* texto, size_t comprimento);
const uint16_t* host_parcel_ler_string16(host_parcel* p, size_t* comprimento);
int32_t host_parcel_escrever_string8(host_parcel* p, const char* texto, size_t comprimento);
const char* host_parcel_ler_string8(host_parcel* p, size_t* comprimento);

// Objetos: a referência do binder, já retida por quem chama, ou o binder nulo; o descritor é
// duplicado. A leitura dá o tipo (HOST_OBJETO_*) e a referência ou o descritor, que continua de
// posse do Parcel.
enum host_objeto {
  HOST_OBJETO_BINDER_NULO = 0,
  HOST_OBJETO_BINDER = 1,
  HOST_OBJETO_DESCRITOR = 2,
};
int32_t host_parcel_escrever_binder(host_parcel* p, uint64_t referencia, bool nulo);
int32_t host_parcel_escrever_descritor(host_parcel* p, int32_t descritor);
int32_t host_parcel_ler_objeto(host_parcel* p, int32_t* tipo, uint64_t* valor);

int32_t host_parcel_escrever_token_de_interface(host_parcel* p, int32_t politica,
                                                int32_t fonte_de_trabalho,
                                                const uint16_t* interface, size_t comprimento);
bool host_parcel_impor_interface(host_parcel* p, const uint16_t* interface, size_t comprimento,
                                 int32_t* politica, int32_t* fonte_de_trabalho);
int32_t host_parcel_ler_fonte_de_trabalho_chamadora(host_parcel* p);
bool host_parcel_substituir_fonte_de_trabalho_chamadora(host_parcel* p, int32_t uid);

uint8_t* host_parcel_escrever_blob(host_parcel* p, size_t comprimento, int32_t* erro);
const uint8_t* host_parcel_ler_blob(host_parcel* p, size_t comprimento, int32_t* erro);

void host_parcel_liberar_dados(host_parcel* p);
int32_t host_parcel_serializar(host_parcel* p, const uint8_t** dados, size_t* tamanho);
int32_t host_parcel_desserializar(host_parcel* p, const uint8_t* dados, size_t tamanho);
int32_t host_parcel_anexar_de(host_parcel* p, host_parcel* origem, size_t deslocamento,
                              size_t comprimento);
int32_t host_parcel_comparar(host_parcel* p, host_parcel* outro);
int32_t host_parcel_comparar_trecho(host_parcel* p, size_t deslocamento, host_parcel* outro,
                                    size_t deslocamento_do_outro, size_t comprimento, bool* igual);
bool host_parcel_tem_objetos(host_parcel* p, bool descritores);
int32_t host_parcel_tem_objetos_no_trecho(host_parcel* p, bool descritores, size_t deslocamento,
                                          size_t comprimento, bool* resultado);
bool host_parcel_empilhar_permissao_de_descritores(host_parcel* p, bool permitir);
void host_parcel_restaurar_permissao_de_descritores(host_parcel* p, bool anterior);
void host_parcel_marcar_sensivel(host_parcel* p);
void host_parcel_alocacoes_globais(uint64_t* contagem, uint64_t* bytes);

int32_t host_processo_pid(void);
int32_t host_processo_uid(void);
void host_processo_definir_nome_da_thread(const char* nome);
// Sinal com o número do Android; devolve 0 ou o errno do Android.
int32_t host_processo_enviar_sinal(int32_t pid, int32_t sinal);
// A prioridade do Android (nice de -20 a 19) na thread que chama, pela classe de serviço do
// sistema. 0 ou o errno do Android.
int32_t host_processo_definir_prioridade_da_thread(int32_t nice);
// Devolve ao sistema a memória que o alocador guarda sem uso.
void host_processo_devolver_memoria(void);

// Cópia do descritor, ou o errno do Android negativo.
int32_t host_descritor_duplicar(int32_t descritor);
void host_descritor_fechar(int32_t descritor);

#ifdef __cplusplus
}
#endif

#endif  // HOST_BINDER_H_
