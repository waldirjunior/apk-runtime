// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Cola de JNI do framework no Runtime (Degrau B, B.2; ADR 0010): os nativos de android.os que o
// libandroid_runtime de hospedeiro do AOSP só tem no Linux ou não tem, sobre a camada de hospedeiro
// (crates/host), e o registro de todos os nativos do framework que o libandroid_runtime do Runtime
// atende.

#ifndef GLUE_JNI_COLA_H_
#define GLUE_JNI_COLA_H_

#include <host/entrada.h>
#include <host/hospedeiro.h>
#include <jni.h>
#include <stdint.h>

namespace apkruntime {

// Lança a exceção do Java que o libbinder do Android lança para um código de estado (status_t).
void LancarExcecaoDeEstado(JNIEnv* env, int32_t estado);

// O JNIEnv da thread que chama, que já está ligada à VM.
JNIEnv* AmbienteDaThread();

// Referências a objetos binder (objetos Java que implementam IBinder) guardadas num Parcel: a
// referência nasce com um uso, que passa ao Parcel, ou volta com LiberarReferenciaDeBinder.
uint64_t ReferenciaDeBinder(JNIEnv* env, jobject binder);
void LiberarReferenciaDeBinder(uint64_t referencia);
jobject ObjetoDeBinder(JNIEnv* env, uint64_t referencia);

// Estado de chamada da thread que o token de interface de um Parcel carrega: a política de
// StrictMode e a fonte de trabalho, que só vai no token quando a thread a propaga.
int32_t PoliticaDeStrictMode();
void DefinirPoliticaDeStrictMode(int32_t politica);
int32_t FonteDeTrabalhoAPropagar();
void DefinirFonteDeTrabalhoRecebida(int32_t uid);

// O canal de um android.view.InputChannel, ou nulo se ele foi solto.
const host_canal* CanalNativo(JNIEnv* env, jobject canal_java);

// Entrega ao ouvinte de apkruntime.servicos.Hospedeiro o evento da janela que não é do receptor de
// entrada (o tamanho, o texto), na thread de interface. Devolve os
// KeyEvent em que o receptor deve entregar um texto que nenhum editor recebeu, ou nulo.
jobjectArray AvisarOuvinteDaJanela(JNIEnv* env, const host_evento& evento);

// Quantos pixels o app redesenhou nos quadros entregues às janelas desde o início do processo.
uint64_t PixelsRedesenhados();

int RegistrarAmbienteGrafico(JNIEnv* env);
// Observa, na thread dona de uma android.os.MessageQueue, eventos de um descritor com um tratador
// nativo, como o Looper::addFd do libutils: o tratador roda na thread da fila e devolve os eventos
// que quer continuar observando (0 deixa de observar). Eventos 0 deixam de observar o descritor.
// Falso se a fila não aceitou.
using TratadorDeDescritor = int32_t (*)(void* contexto, int32_t descritor, int32_t eventos);
bool ObservarNaFila(JNIEnv* env, jobject fila, int32_t descritor, int32_t eventos,
                    TratadorDeDescritor tratador, void* contexto);

// Entrega aos shims de bionic (crates/shims) as funções do Runtime que as bibliotecas ELF do app
// usam. Falso se já estavam entregues.
bool LigarShims();

int RegistrarBinder(JNIEnv* env);
int RegistrarCanalDeEntrada(JNIEnv* env);
int RegistrarComposicao(JNIEnv* env);
int RegistrarMapaDeTeclas(JNIEnv* env);
int RegistrarReceptorDeEntrada(JNIEnv* env);
int RegistrarReceptorDeQuadros(JNIEnv* env);
int RegistrarDepuracao(JNIEnv* env);
int RegistrarParcel(JNIEnv* env);
int RegistrarFilaDeMensagens(JNIEnv* env);
int RegistrarActivityThread(JNIEnv* env);
int RegistrarProcesso(JNIEnv* env);
int RegistrarRastreamento(JNIEnv* env);
int RegistrarServicos(JNIEnv* env);
int RegistrarSistemaDeArquivos(JNIEnv* env);
int RegistrarSuperficie(JNIEnv* env);

}  // namespace apkruntime

#endif  // GLUE_JNI_COLA_H_
