// SPDX-License-Identifier: Apache-2.0
// Adapted from the Android Open Source Project (frameworks/base)
// and modified by the APK Runtime project; see NOTICE.

// Nativos de android.os.Parcel sobre o Parcel da camada de hospedeiro (crates/host, ADR 0010), com
// o comportamento visto pelo Java igual ao de frameworks/base/core/jni/android_os_Parcel.cpp:
// mesmos erros, mesmas exceções e o mesmo formato dos dados.

#include <host/binder.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/JNIPlatformHelp.h>
#include <string.h>

#include <string>

#include "cola.h"

namespace apkruntime {
namespace {

constexpr int32_t kOk = 0;
constexpr int32_t kSemMemoria = -12;
constexpr int32_t kValorInvalido = -22;
constexpr int32_t kDadosInsuficientes = -61;
constexpr int32_t kTipoInvalido = static_cast<int32_t>(0x80000001);
constexpr int32_t kDescritoresProibidos = static_cast<int32_t>(0x80000007);
constexpr int32_t kNuloInesperado = static_cast<int32_t>(0x80000008);

host_parcel* P(jlong ptr) { return reinterpret_cast<host_parcel*>(ptr); }

void Lancar(JNIEnv* env, int32_t estado) {
  if (estado != kOk) LancarExcecaoDeEstado(env, estado);
}

void Parcel_markSensitive(jlong ptr) {
  if (ptr != 0) host_parcel_marcar_sensivel(P(ptr));
}

void Parcel_markForBinder(JNIEnv*, jclass, jlong, jobject) {
  // Só marca o Parcel para binder por RPC; dentro do processo nenhum binder é de RPC.
}

jboolean Parcel_isForRpc(jlong) { return JNI_FALSE; }

jint Parcel_dataSize(jlong ptr) {
  return ptr != 0 ? static_cast<jint>(host_parcel_tamanho(P(ptr))) : 0;
}

jint Parcel_dataAvail(jlong ptr) {
  return ptr != 0 ? static_cast<jint>(host_parcel_disponivel(P(ptr))) : 0;
}

jint Parcel_dataPosition(jlong ptr) {
  return ptr != 0 ? static_cast<jint>(host_parcel_posicao(P(ptr))) : 0;
}

jint Parcel_dataCapacity(jlong ptr) {
  return ptr != 0 ? static_cast<jint>(host_parcel_capacidade(P(ptr))) : 0;
}

void Parcel_setDataSize(JNIEnv* env, jclass, jlong ptr, jint tamanho) {
  if (ptr == 0) return;
  if (tamanho < 0) {
    LancarExcecaoDeEstado(env, kValorInvalido);
    return;
  }
  Lancar(env, host_parcel_definir_tamanho(P(ptr), static_cast<size_t>(tamanho)));
}

void Parcel_setDataPosition(jlong ptr, jint posicao) {
  if (ptr != 0 && posicao >= 0) host_parcel_definir_posicao(P(ptr), static_cast<size_t>(posicao));
}

void Parcel_setDataCapacity(JNIEnv* env, jclass, jlong ptr, jint capacidade) {
  if (ptr == 0) return;
  if (capacidade < 0) {
    LancarExcecaoDeEstado(env, kValorInvalido);
    return;
  }
  Lancar(env, host_parcel_definir_capacidade(P(ptr), static_cast<size_t>(capacidade)));
}

jboolean Parcel_pushAllowFds(jlong ptr, jboolean permitir) {
  if (ptr == 0) return JNI_FALSE;
  return host_parcel_empilhar_permissao_de_descritores(P(ptr), permitir) ? JNI_TRUE : JNI_FALSE;
}

void Parcel_restoreAllowFds(jlong ptr, jboolean anterior) {
  if (ptr != 0) host_parcel_restaurar_permissao_de_descritores(P(ptr), anterior);
}

void Parcel_writeByteArray(JNIEnv* env, jclass, jlong ptr, jbyteArray dados, jint deslocamento,
                           jint comprimento) {
  if (ptr == 0) return;
  int32_t estado = host_parcel_escrever_i32(P(ptr), comprimento);
  if (estado != kOk) {
    LancarExcecaoDeEstado(env, estado);
    return;
  }
  uint8_t* destino =
      host_parcel_escrever_no_lugar(P(ptr), static_cast<size_t>(comprimento), &estado);
  if (destino == nullptr) {
    LancarExcecaoDeEstado(env, kSemMemoria);
    return;
  }
  env->GetByteArrayRegion(dados, deslocamento, comprimento, reinterpret_cast<jbyte*>(destino));
}

void Parcel_writeBlob(JNIEnv* env, jclass, jlong ptr, jbyteArray dados, jint deslocamento,
                      jint comprimento) {
  if (ptr == 0) return;
  if (dados == nullptr) {
    Lancar(env, host_parcel_escrever_i32(P(ptr), -1));
    return;
  }
  int32_t estado = host_parcel_escrever_i32(P(ptr), comprimento);
  if (estado != kOk) {
    LancarExcecaoDeEstado(env, estado);
    return;
  }
  uint8_t* destino = host_parcel_escrever_blob(P(ptr), static_cast<size_t>(comprimento), &estado);
  if (destino == nullptr) {
    LancarExcecaoDeEstado(env, estado);
    return;
  }
  env->GetByteArrayRegion(dados, deslocamento, comprimento, reinterpret_cast<jbyte*>(destino));
}

jint Parcel_writeInt(jlong ptr, jint valor) {
  return ptr != 0 ? host_parcel_escrever_i32(P(ptr), valor) : kOk;
}

jint Parcel_writeLong(jlong ptr, jlong valor) {
  return ptr != 0 ? host_parcel_escrever_i64(P(ptr), valor) : kOk;
}

jint Parcel_writeFloat(jlong ptr, jfloat valor) {
  return ptr != 0 ? host_parcel_escrever_f32(P(ptr), valor) : kOk;
}

jint Parcel_writeDouble(jlong ptr, jdouble valor) {
  return ptr != 0 ? host_parcel_escrever_f64(P(ptr), valor) : kOk;
}

void Parcel_signalExceptionForError(JNIEnv* env, jclass, jint estado) {
  LancarExcecaoDeEstado(env, estado);
}

void Parcel_writeString8(JNIEnv* env, jclass, jlong ptr, jstring texto) {
  if (ptr == 0) return;
  if (texto == nullptr) {
    Lancar(env, host_parcel_escrever_string8(P(ptr), nullptr, 0));
    return;
  }
  // Como o libandroid_runtime: o UTF-8 modificado da JNI, com o comprimento em bytes.
  const jsize unidades = env->GetStringLength(texto);
  const jsize bytes = env->GetStringUTFLength(texto);
  std::string utf8(static_cast<size_t>(bytes), '\0');
  env->GetStringUTFRegion(texto, 0, unidades, utf8.data());
  Lancar(env, host_parcel_escrever_string8(P(ptr), utf8.data(), utf8.size()));
}

void Parcel_writeString16(JNIEnv* env, jclass, jlong ptr, jstring texto) {
  if (ptr == 0) return;
  if (texto == nullptr) {
    Lancar(env, host_parcel_escrever_string16(P(ptr), nullptr, 0));
    return;
  }
  const jchar* caracteres = env->GetStringCritical(texto, nullptr);
  if (caracteres == nullptr) {
    LancarExcecaoDeEstado(env, kSemMemoria);
    return;
  }
  const int32_t estado =
      host_parcel_escrever_string16(P(ptr), reinterpret_cast<const uint16_t*>(caracteres),
                                    static_cast<size_t>(env->GetStringLength(texto)));
  env->ReleaseStringCritical(texto, caracteres);
  Lancar(env, estado);
}

void Parcel_writeStrongBinder(JNIEnv* env, jclass, jlong ptr, jobject binder) {
  if (ptr == 0) return;
  if (binder == nullptr) {
    Lancar(env, host_parcel_escrever_binder(P(ptr), 0, true));
    return;
  }
  const uint64_t referencia = ReferenciaDeBinder(env, binder);
  const int32_t estado = host_parcel_escrever_binder(P(ptr), referencia, false);
  if (estado != kOk) {
    // O Parcel não ficou com a referência.
    LiberarReferenciaDeBinder(referencia);
    LancarExcecaoDeEstado(env, estado);
  }
}

void Parcel_writeFileDescriptor(JNIEnv* env, jclass, jlong ptr, jobject objeto) {
  if (ptr == 0) return;
  const int descritor = jniGetFDFromFileDescriptor(env, objeto);
  Lancar(env, host_parcel_escrever_descritor(P(ptr), descritor));
}

jbyteArray Parcel_createByteArray(JNIEnv* env, jclass, jlong ptr) {
  if (ptr == 0) return nullptr;
  const int32_t comprimento = host_parcel_ler_i32(P(ptr));
  // Como o libandroid_runtime: nulo se o comprimento for negativo ou maior que o que resta.
  if (comprimento < 0 || static_cast<size_t>(comprimento) > host_parcel_disponivel(P(ptr))) {
    return nullptr;
  }
  jbyteArray vetor = env->NewByteArray(comprimento);
  if (vetor == nullptr) return nullptr;
  const uint8_t* dados = host_parcel_ler_no_lugar(P(ptr), static_cast<size_t>(comprimento));
  if (dados != nullptr) {
    env->SetByteArrayRegion(vetor, 0, comprimento, reinterpret_cast<const jbyte*>(dados));
  }
  return vetor;
}

jboolean Parcel_readByteArray(JNIEnv* env, jclass, jlong ptr, jbyteArray destino,
                              jint comprimento_do_destino) {
  if (ptr == 0) return JNI_FALSE;
  const int32_t comprimento = host_parcel_ler_i32(P(ptr));
  if (comprimento != comprimento_do_destino) return JNI_FALSE;
  const uint8_t* dados = host_parcel_ler_no_lugar(P(ptr), static_cast<size_t>(comprimento));
  if (dados == nullptr) return JNI_FALSE;
  env->SetByteArrayRegion(destino, 0, comprimento, reinterpret_cast<const jbyte*>(dados));
  return JNI_TRUE;
}

jbyteArray Parcel_readBlob(JNIEnv* env, jclass, jlong ptr) {
  if (ptr == 0) return nullptr;
  const int32_t comprimento = host_parcel_ler_i32(P(ptr));
  if (comprimento < 0) return nullptr;
  int32_t estado = kOk;
  const uint8_t* dados = host_parcel_ler_blob(P(ptr), static_cast<size_t>(comprimento), &estado);
  if (dados == nullptr) {
    LancarExcecaoDeEstado(env, estado);
    return nullptr;
  }
  jbyteArray vetor = env->NewByteArray(comprimento);
  if (vetor != nullptr) {
    env->SetByteArrayRegion(vetor, 0, comprimento, reinterpret_cast<const jbyte*>(dados));
  }
  return vetor;
}

jint Parcel_readInt(jlong ptr) { return ptr != 0 ? host_parcel_ler_i32(P(ptr)) : 0; }

jlong Parcel_readLong(jlong ptr) { return ptr != 0 ? host_parcel_ler_i64(P(ptr)) : 0; }

jfloat Parcel_readFloat(jlong ptr) { return ptr != 0 ? host_parcel_ler_f32(P(ptr)) : 0; }

jdouble Parcel_readDouble(jlong ptr) { return ptr != 0 ? host_parcel_ler_f64(P(ptr)) : 0; }

jstring Parcel_readString8(JNIEnv* env, jclass, jlong ptr) {
  if (ptr == 0) return nullptr;
  size_t comprimento = 0;
  const char* texto = host_parcel_ler_string8(P(ptr), &comprimento);
  if (texto == nullptr) return nullptr;
  // O Parcel guarda o NUL depois do texto, que o NewStringUTF usa como fim.
  return env->NewStringUTF(texto);
}

jstring Parcel_readString16(JNIEnv* env, jclass, jlong ptr) {
  if (ptr == 0) return nullptr;
  size_t comprimento = 0;
  const uint16_t* texto = host_parcel_ler_string16(P(ptr), &comprimento);
  if (texto == nullptr) return nullptr;
  return env->NewString(reinterpret_cast<const jchar*>(texto), static_cast<jsize>(comprimento));
}

jobject Parcel_readStrongBinder(JNIEnv* env, jclass, jlong ptr) {
  if (ptr == 0) return nullptr;
  int32_t tipo = 0;
  uint64_t valor = 0;
  if (host_parcel_ler_objeto(P(ptr), &tipo, &valor) != kOk || tipo != HOST_OBJETO_BINDER) {
    return nullptr;
  }
  return ObjetoDeBinder(env, valor);
}

jobject Parcel_readFileDescriptor(JNIEnv* env, jclass, jlong ptr) {
  if (ptr == 0) return nullptr;
  int32_t tipo = 0;
  uint64_t valor = 0;
  if (host_parcel_ler_objeto(P(ptr), &tipo, &valor) != kOk || tipo != HOST_OBJETO_DESCRITOR) {
    return nullptr;
  }
  const int32_t copia = host_descritor_duplicar(static_cast<int32_t>(valor));
  if (copia < 0) {
    jniThrowIOException(env, -copia);
    return nullptr;
  }
  jobject objeto = jniCreateFileDescriptor(env, copia);
  if (objeto == nullptr) host_descritor_fechar(copia);
  return objeto;
}

jlong Parcel_create(JNIEnv*, jclass) { return reinterpret_cast<jlong>(host_parcel_criar()); }

void Parcel_freeBuffer(JNIEnv*, jclass, jlong ptr) {
  if (ptr != 0) host_parcel_liberar_dados(P(ptr));
}

void Parcel_destroy(JNIEnv*, jclass, jlong ptr) {
  if (ptr != 0) host_parcel_destruir(P(ptr));
}

bool Serializavel(JNIEnv* env, jlong ptr, const uint8_t** dados, size_t* tamanho) {
  if (host_parcel_serializar(P(ptr), dados, tamanho) != kOk) {
    jniThrowException(env, "java/lang/RuntimeException",
                      "Tried to marshall a Parcel that contained Binder objects.");
    return false;
  }
  return true;
}

jbyteArray Parcel_marshall(JNIEnv* env, jclass, jlong ptr) {
  if (ptr == 0) return nullptr;
  const uint8_t* dados = nullptr;
  size_t tamanho = 0;
  if (!Serializavel(env, ptr, &dados, &tamanho)) return nullptr;
  jbyteArray vetor = env->NewByteArray(static_cast<jsize>(tamanho));
  if (vetor != nullptr) {
    env->SetByteArrayRegion(vetor, 0, static_cast<jsize>(tamanho),
                            reinterpret_cast<const jbyte*>(dados));
  }
  return vetor;
}

bool TrechoValido(JNIEnv* env, jint deslocamento, jint comprimento, jlong capacidade) {
  if (deslocamento < 0 || comprimento < 0 ||
      static_cast<jlong>(deslocamento) + comprimento > capacidade) {
    jniThrowException(env, "java/lang/IndexOutOfBoundsException", nullptr);
    return false;
  }
  return true;
}

jint Parcel_marshallArray(JNIEnv* env, jclass, jlong ptr, jbyteArray destino, jint deslocamento,
                          jint comprimento) {
  if (ptr == 0) return 0;
  const uint8_t* dados = nullptr;
  size_t tamanho = 0;
  if (!Serializavel(env, ptr, &dados, &tamanho)) return 0;
  if (!TrechoValido(env, deslocamento, comprimento, env->GetArrayLength(destino))) return 0;
  const jint copiados = static_cast<jint>(std::min(tamanho, static_cast<size_t>(comprimento)));
  env->SetByteArrayRegion(destino, deslocamento, copiados, reinterpret_cast<const jbyte*>(dados));
  return copiados;
}

jint Parcel_marshallBuffer(JNIEnv* env, jclass, jlong ptr, jobject buffer, jint deslocamento,
                           jint comprimento) {
  if (ptr == 0) return 0;
  const uint8_t* dados = nullptr;
  size_t tamanho = 0;
  if (!Serializavel(env, ptr, &dados, &tamanho)) return 0;
  auto* destino = static_cast<uint8_t*>(env->GetDirectBufferAddress(buffer));
  if (destino == nullptr) {
    jniThrowException(env, "java/lang/IllegalArgumentException", "ByteBuffer is not direct");
    return 0;
  }
  if (!TrechoValido(env, deslocamento, comprimento, env->GetDirectBufferCapacity(buffer))) return 0;
  const size_t copiados = std::min(tamanho, static_cast<size_t>(comprimento));
  memcpy(destino + deslocamento, dados, copiados);
  return static_cast<jint>(copiados);
}

void Parcel_unmarshall(JNIEnv* env, jclass, jlong ptr, jbyteArray dados, jint deslocamento,
                       jint comprimento) {
  if (ptr == 0 || dados == nullptr) return;
  if (!TrechoValido(env, deslocamento, comprimento, env->GetArrayLength(dados))) return;
  std::string copia(static_cast<size_t>(comprimento), '\0');
  env->GetByteArrayRegion(dados, deslocamento, comprimento, reinterpret_cast<jbyte*>(copia.data()));
  Lancar(env, host_parcel_desserializar(P(ptr), reinterpret_cast<const uint8_t*>(copia.data()),
                                        copia.size()));
}

void Parcel_unmarshallBuffer(JNIEnv* env, jclass, jlong ptr, jobject buffer, jint deslocamento,
                             jint comprimento) {
  if (ptr == 0) return;
  auto* origem = static_cast<const uint8_t*>(env->GetDirectBufferAddress(buffer));
  if (origem == nullptr) {
    jniThrowException(env, "java/lang/IllegalArgumentException", "ByteBuffer is not direct");
    return;
  }
  if (!TrechoValido(env, deslocamento, comprimento, env->GetDirectBufferCapacity(buffer))) return;
  Lancar(env, host_parcel_desserializar(P(ptr), origem + deslocamento,
                                        static_cast<size_t>(comprimento)));
}

jint Parcel_compareData(JNIEnv*, jclass, jlong ptr, jlong outro) {
  if (ptr == 0 || outro == 0) return -1;
  return host_parcel_comparar(P(ptr), P(outro));
}

jboolean Parcel_compareDataInRange(JNIEnv* env, jclass, jlong ptr, jint deslocamento, jlong outro,
                                   jint deslocamento_do_outro, jint comprimento) {
  if (ptr == 0 || outro == 0) return JNI_FALSE;
  if (deslocamento < 0 || deslocamento_do_outro < 0 || comprimento < 0) {
    LancarExcecaoDeEstado(env, kValorInvalido);
    return JNI_FALSE;
  }
  bool igual = false;
  const int32_t estado = host_parcel_comparar_trecho(
      P(ptr), static_cast<size_t>(deslocamento), P(outro),
      static_cast<size_t>(deslocamento_do_outro), static_cast<size_t>(comprimento), &igual);
  if (estado != kOk) {
    LancarExcecaoDeEstado(env, estado);
    return JNI_FALSE;
  }
  return igual ? JNI_TRUE : JNI_FALSE;
}

void Parcel_appendFrom(JNIEnv* env, jclass, jlong ptr, jlong origem, jint deslocamento,
                       jint comprimento) {
  if (ptr == 0 || origem == 0) return;
  if (deslocamento < 0 || comprimento < 0) {
    LancarExcecaoDeEstado(env, kValorInvalido);
    return;
  }
  Lancar(env, host_parcel_anexar_de(P(ptr), P(origem), static_cast<size_t>(deslocamento),
                                    static_cast<size_t>(comprimento)));
}

jboolean Parcel_hasFileDescriptors(jlong ptr) {
  return ptr != 0 && host_parcel_tem_objetos(P(ptr), true) ? JNI_TRUE : JNI_FALSE;
}

jboolean TemNoTrecho(JNIEnv* env, jlong ptr, bool descritores, jint deslocamento,
                     jint comprimento) {
  if (ptr == 0) return JNI_FALSE;
  if (deslocamento < 0 || comprimento < 0) {
    LancarExcecaoDeEstado(env, kValorInvalido);
    return JNI_FALSE;
  }
  bool tem = false;
  const int32_t estado =
      host_parcel_tem_objetos_no_trecho(P(ptr), descritores, static_cast<size_t>(deslocamento),
                                        static_cast<size_t>(comprimento), &tem);
  if (estado != kOk) {
    LancarExcecaoDeEstado(env, estado);
    return JNI_FALSE;
  }
  return tem ? JNI_TRUE : JNI_FALSE;
}

jboolean Parcel_hasFileDescriptorsInRange(JNIEnv* env, jclass, jlong ptr, jint deslocamento,
                                          jint comprimento) {
  return TemNoTrecho(env, ptr, true, deslocamento, comprimento);
}

jboolean Parcel_hasBinders(JNIEnv*, jclass, jlong ptr) {
  return ptr != 0 && host_parcel_tem_objetos(P(ptr), false) ? JNI_TRUE : JNI_FALSE;
}

jboolean Parcel_hasBindersInRange(JNIEnv* env, jclass, jlong ptr, jint deslocamento,
                                  jint comprimento) {
  return TemNoTrecho(env, ptr, false, deslocamento, comprimento);
}

void Parcel_writeInterfaceToken(JNIEnv* env, jclass, jlong ptr, jstring nome) {
  if (ptr == 0) return;
  const jchar* caracteres = env->GetStringCritical(nome, nullptr);
  if (caracteres == nullptr) return;
  const int32_t estado = host_parcel_escrever_token_de_interface(
      P(ptr), PoliticaDeStrictMode(), FonteDeTrabalhoAPropagar(),
      reinterpret_cast<const uint16_t*>(caracteres),
      static_cast<size_t>(env->GetStringLength(nome)));
  env->ReleaseStringCritical(nome, caracteres);
  Lancar(env, estado);
}

void Parcel_enforceInterface(JNIEnv* env, jclass, jlong ptr, jstring nome) {
  if (ptr == 0) return;
  const jchar* caracteres = env->GetStringCritical(nome, nullptr);
  if (caracteres == nullptr) return;
  int32_t politica = 0;
  int32_t fonte = 0;
  const bool confere = host_parcel_impor_interface(
      P(ptr), reinterpret_cast<const uint16_t*>(caracteres),
      static_cast<size_t>(env->GetStringLength(nome)), &politica, &fonte);
  env->ReleaseStringCritical(nome, caracteres);
  if (!confere) {
    jniThrowException(env, "java/lang/SecurityException",
                      "Binder invocation to an incorrect interface");
    return;
  }
  DefinirPoliticaDeStrictMode(politica);
  DefinirFonteDeTrabalhoRecebida(fonte);
}

jlong Parcel_getGlobalAllocSize(JNIEnv*, jclass) {
  uint64_t contagem = 0;
  uint64_t bytes = 0;
  host_parcel_alocacoes_globais(&contagem, &bytes);
  return static_cast<jlong>(bytes);
}

jlong Parcel_getGlobalAllocCount(JNIEnv*, jclass) {
  uint64_t contagem = 0;
  uint64_t bytes = 0;
  host_parcel_alocacoes_globais(&contagem, &bytes);
  return static_cast<jlong>(contagem);
}

jlong Parcel_getOpenAshmemSize(jlong) {
  // O blob vai sempre no próprio Parcel: nunca há memória compartilhada aberta.
  return 0;
}

jint Parcel_readCallingWorkSourceUid(jlong ptr) {
  return ptr != 0 ? host_parcel_ler_fonte_de_trabalho_chamadora(P(ptr)) : -1;
}

jboolean Parcel_replaceCallingWorkSourceUid(jlong ptr, jint uid) {
  return ptr != 0 && host_parcel_substituir_fonte_de_trabalho_chamadora(P(ptr), uid) ? JNI_TRUE
                                                                                     : JNI_FALSE;
}

#define METODO(nome, assinatura, funcao) {nome, assinatura, reinterpret_cast<void*>(funcao)}

// Como em android_os_Parcel.cpp; os @CriticalNative não recebem JNIEnv nem jclass.
const JNINativeMethod kMetodos[] = {
    METODO("nativeMarkSensitive", "(J)V", Parcel_markSensitive),
    METODO("nativeMarkForBinder", "(JLandroid/os/IBinder;)V", Parcel_markForBinder),
    METODO("nativeIsForRpc", "(J)Z", Parcel_isForRpc),
    METODO("nativeDataSize", "(J)I", Parcel_dataSize),
    METODO("nativeDataAvail", "(J)I", Parcel_dataAvail),
    METODO("nativeDataPosition", "(J)I", Parcel_dataPosition),
    METODO("nativeDataCapacity", "(J)I", Parcel_dataCapacity),
    METODO("nativeSetDataSize", "(JI)V", Parcel_setDataSize),
    METODO("nativeSetDataPosition", "(JI)V", Parcel_setDataPosition),
    METODO("nativeSetDataCapacity", "(JI)V", Parcel_setDataCapacity),
    METODO("nativePushAllowFds", "(JZ)Z", Parcel_pushAllowFds),
    METODO("nativeRestoreAllowFds", "(JZ)V", Parcel_restoreAllowFds),
    METODO("nativeWriteByteArray", "(J[BII)V", Parcel_writeByteArray),
    METODO("nativeWriteBlob", "(J[BII)V", Parcel_writeBlob),
    METODO("nativeWriteInt", "(JI)I", Parcel_writeInt),
    METODO("nativeWriteLong", "(JJ)I", Parcel_writeLong),
    METODO("nativeWriteFloat", "(JF)I", Parcel_writeFloat),
    METODO("nativeWriteDouble", "(JD)I", Parcel_writeDouble),
    METODO("nativeSignalExceptionForError", "(I)V", Parcel_signalExceptionForError),
    METODO("nativeWriteString8", "(JLjava/lang/String;)V", Parcel_writeString8),
    METODO("nativeWriteString16", "(JLjava/lang/String;)V", Parcel_writeString16),
    METODO("nativeWriteStrongBinder", "(JLandroid/os/IBinder;)V", Parcel_writeStrongBinder),
    METODO("nativeWriteFileDescriptor", "(JLjava/io/FileDescriptor;)V", Parcel_writeFileDescriptor),
    METODO("nativeCreateByteArray", "(J)[B", Parcel_createByteArray),
    METODO("nativeReadByteArray", "(J[BI)Z", Parcel_readByteArray),
    METODO("nativeReadBlob", "(J)[B", Parcel_readBlob),
    METODO("nativeReadInt", "(J)I", Parcel_readInt),
    METODO("nativeReadLong", "(J)J", Parcel_readLong),
    METODO("nativeReadFloat", "(J)F", Parcel_readFloat),
    METODO("nativeReadDouble", "(J)D", Parcel_readDouble),
    METODO("nativeReadString8", "(J)Ljava/lang/String;", Parcel_readString8),
    METODO("nativeReadString16", "(J)Ljava/lang/String;", Parcel_readString16),
    METODO("nativeReadStrongBinder", "(J)Landroid/os/IBinder;", Parcel_readStrongBinder),
    METODO("nativeReadFileDescriptor", "(J)Ljava/io/FileDescriptor;", Parcel_readFileDescriptor),
    METODO("nativeCreate", "()J", Parcel_create),
    METODO("nativeFreeBuffer", "(J)V", Parcel_freeBuffer),
    METODO("nativeDestroy", "(J)V", Parcel_destroy),
    METODO("nativeMarshall", "(J)[B", Parcel_marshall),
    METODO("nativeMarshallArray", "(J[BII)I", Parcel_marshallArray),
    METODO("nativeMarshallBuffer", "(JLjava/nio/ByteBuffer;II)I", Parcel_marshallBuffer),
    METODO("nativeUnmarshall", "(J[BII)V", Parcel_unmarshall),
    METODO("nativeUnmarshallBuffer", "(JLjava/nio/ByteBuffer;II)V", Parcel_unmarshallBuffer),
    METODO("nativeCompareData", "(JJ)I", Parcel_compareData),
    METODO("nativeCompareDataInRange", "(JIJII)Z", Parcel_compareDataInRange),
    METODO("nativeAppendFrom", "(JJII)V", Parcel_appendFrom),
    METODO("nativeHasFileDescriptors", "(J)Z", Parcel_hasFileDescriptors),
    METODO("nativeHasFileDescriptorsInRange", "(JII)Z", Parcel_hasFileDescriptorsInRange),
    METODO("nativeHasBinders", "(J)Z", Parcel_hasBinders),
    METODO("nativeHasBindersInRange", "(JII)Z", Parcel_hasBindersInRange),
    METODO("nativeWriteInterfaceToken", "(JLjava/lang/String;)V", Parcel_writeInterfaceToken),
    METODO("nativeEnforceInterface", "(JLjava/lang/String;)V", Parcel_enforceInterface),
    METODO("getGlobalAllocSize", "()J", Parcel_getGlobalAllocSize),
    METODO("getGlobalAllocCount", "()J", Parcel_getGlobalAllocCount),
    METODO("nativeGetOpenAshmemSize", "(J)J", Parcel_getOpenAshmemSize),
    METODO("nativeReadCallingWorkSourceUid", "(J)I", Parcel_readCallingWorkSourceUid),
    METODO("nativeReplaceCallingWorkSourceUid", "(JI)Z", Parcel_replaceCallingWorkSourceUid),
};

}  // namespace

void LancarExcecaoDeEstado(JNIEnv* env, int32_t estado) {
  // Os códigos que o Parcel do Runtime produz, com as exceções de signalExceptionForError em
  // android_util_Binder.cpp; errno negativo vem da cópia de descritor.
  switch (estado) {
    case kSemMemoria:
      jniThrowException(env, "java/lang/OutOfMemoryError", nullptr);
      break;
    case kValorInvalido:
    case kTipoInvalido:
      jniThrowException(env, "java/lang/IllegalArgumentException", nullptr);
      break;
    case kDadosInsuficientes:
      jniThrowException(env, "android/os/ParcelFormatException", "Not enough data");
      break;
    case kDescritoresProibidos:
      jniThrowException(env, "java/lang/RuntimeException",
                        "Not allowed to write file descriptors here");
      break;
    case kNuloInesperado:
      jniThrowNullPointerException(env, nullptr);
      break;
    default:
      if (estado < 0) {
        jniThrowExceptionFmt(env, "java/lang/RuntimeException", "Unknown errno %d", -estado);
      } else {
        jniThrowExceptionFmt(env, "java/lang/RuntimeException", "Unknown binder error code. 0x%x",
                             estado);
      }
      break;
  }
}

int RegistrarParcel(JNIEnv* env) {
  return jniRegisterNativeMethods(env, "android/os/Parcel", kMetodos, NELEM(kMetodos));
}

}  // namespace apkruntime
