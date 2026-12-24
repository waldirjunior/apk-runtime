// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os nativos de apkruntime.webview.Motor, o lado do app do motor das páginas (motor.h), na
// biblioteca que o provider de android.webkit carrega no primeiro WebView. Nenhuma thread do CEF
// entra no ART: os eventos saem por nativeEsperarEvento, na thread que o provider dedica a eles.

#include <host/libc.h>
#include <jni.h>

#include <algorithm>
#include <climits>
#include <string>
#include <utility>
#include <vector>

#include "motor.h"
#include "origens.h"

namespace {

using webview::Regras;

jclass g_texto = nullptr;

std::u16string Utf16(JNIEnv* env, jstring texto) {
  const jsize tamanho = env->GetStringLength(texto);
  std::u16string saida(static_cast<size_t>(tamanho), u'\0');
  env->GetStringRegion(texto, 0, tamanho, reinterpret_cast<jchar*>(saida.data()));
  return saida;
}

std::string Utf8(JNIEnv* env, jstring texto) {
  const char* bytes = env->GetStringUTFChars(texto, nullptr);
  std::string saida(bytes);
  env->ReleaseStringUTFChars(texto, bytes);
  return saida;
}

// Os elementos de um String[], convertidos por converter.
template <typename Conversao>
auto Textos(JNIEnv* env, jobjectArray vetor, Conversao converter) {
  std::vector<decltype(converter(env, jstring()))> saida;
  const jsize tamanho = env->GetArrayLength(vetor);
  for (jsize i = 0; i < tamanho; i++) {
    auto* texto = static_cast<jstring>(env->GetObjectArrayElement(vetor, i));
    saida.push_back(converter(env, texto));
    env->DeleteLocalRef(texto);
  }
  return saida;
}

std::vector<Regras> LerRegras(JNIEnv* env, jobjectArray conteudos, jobjectArray origens) {
  std::vector<Regras> regras;
  for (std::u16string& conteudo : Textos(env, conteudos, Utf16)) {
    auto* desta = static_cast<jobjectArray>(
        env->GetObjectArrayElement(origens, static_cast<jsize>(regras.size())));
    regras.push_back({std::move(conteudo), Textos(env, desta, Utf16)});
    env->DeleteLocalRef(desta);
  }
  return regras;
}

// O CEF fala com o sistema por fora da libc de fachada, e recebe os caminhos do hospedeiro.
int CaminhoDoHospedeiro(const std::string& do_android, bool escrita, std::string* saida) {
  char caminho[PATH_MAX];
  const int erro = host_libc_caminho(do_android.c_str(), escrita, caminho, sizeof(caminho));
  if (erro == 0) *saida = caminho;
  return erro;
}

jint Iniciar(JNIEnv* env, jclass, jstring pasta_do_cef, jstring pasta_de_dados, jstring agente,
             jstring idiomas) {
  webview::Configuracao configuracao = {.agente = Utf8(env, agente), .idiomas = Utf8(env, idiomas)};
  configuracao.biblioteca_do_cef = Utf8(env, pasta_do_cef) + webview::kBibliotecaDoCef;
  if (int erro = CaminhoDoHospedeiro(Utf8(env, pasta_do_cef), false, &configuracao.pasta_do_cef)) {
    return erro;
  }
  if (int erro =
          CaminhoDoHospedeiro(Utf8(env, pasta_de_dados), true, &configuracao.pasta_de_dados)) {
    return erro;
  }
  return webview::Iniciar(configuracao);
}

jobjectArray EsperarEvento(JNIEnv* env, jclass, jlongArray numeros) {
  webview::Evento evento{};
  if (!webview::EsperarEvento(&evento)) return nullptr;
  const jlong valores[] = {static_cast<jlong>(evento.tipo), evento.pagina, evento.id, evento.numero,
                           evento.marca ? 1 : 0};
  env->SetLongArrayRegion(numeros, 0, std::size(valores), valores);
  jobjectArray textos =
      env->NewObjectArray(static_cast<jsize>(evento.textos.size()), g_texto, nullptr);
  for (size_t i = 0; textos != nullptr && i < evento.textos.size(); i++) {
    const std::u16string& texto = evento.textos[i];
    jstring em_java = env->NewString(reinterpret_cast<const jchar*>(texto.data()),
                                     static_cast<jsize>(texto.size()));
    if (em_java == nullptr) return nullptr;
    env->SetObjectArrayElement(textos, static_cast<jsize>(i), em_java);
    env->DeleteLocalRef(em_java);
  }
  return textos;
}

jint NovaPagina(JNIEnv*, jclass) { return webview::NovaPagina(); }

void Fechar(JNIEnv*, jclass, jint pagina) { webview::Fechar(pagina); }

void Ajustar(JNIEnv*, jclass, jint pagina, jboolean javascript, jboolean armazenamento) {
  webview::Ajustar(
      pagina, {.javascript = javascript == JNI_TRUE, .armazenamento = armazenamento == JNI_TRUE});
}

void Dimensionar(JNIEnv*, jclass, jint pagina, jint largura, jint altura, jint densidade_dpi,
                 jint quadros_por_segundo) {
  webview::Dimensionar(pagina, largura, altura, static_cast<uint32_t>(densidade_dpi),
                       quadros_por_segundo);
}

void PorNoLugar(JNIEnv* env, jclass, jint pagina, jlongArray lugar) {
  if (lugar == nullptr) {
    webview::PorNoLugar(pagina, nullptr);
    return;
  }
  jlong n[10];
  env->GetLongArrayRegion(lugar, 0, std::size(n), n);
  const auto retangulo = [&n](int i) {
    return host_retangulo{static_cast<int32_t>(n[i]), static_cast<int32_t>(n[i + 1]),
                          static_cast<int32_t>(n[i + 2]), static_cast<int32_t>(n[i + 3])};
  };
  const host_lugar_da_pagina novo = {static_cast<uint64_t>(n[0]), retangulo(1), retangulo(5),
                                     static_cast<uint32_t>(n[9])};
  webview::PorNoLugar(pagina, &novo);
}

void ConfigurarRegras(JNIEnv* env, jclass, jint pagina, jobjectArray objetos,
                      jobjectArray origens_dos_objetos, jobjectArray scripts,
                      jobjectArray origens_dos_scripts) {
  webview::ConfigurarRegras(pagina, LerRegras(env, objetos, origens_dos_objetos),
                            LerRegras(env, scripts, origens_dos_scripts));
}

jboolean RegraValida(JNIEnv* env, jclass, jstring regra) {
  return webview::RegraValida(Utf8(env, regra)) ? JNI_TRUE : JNI_FALSE;
}

void Carregar(JNIEnv* env, jclass, jint pagina, jstring endereco) {
  webview::Carregar(pagina, Utf16(env, endereco));
}

void Avaliar(JNIEnv* env, jclass, jint pagina, jint id, jstring script) {
  webview::Avaliar(pagina, id, Utf16(env, script));
}

void ResponderMensagem(JNIEnv* env, jclass, jint pagina, jstring objeto, jstring remetente,
                       jstring texto) {
  webview::ResponderMensagem(pagina, Utf16(env, objeto), Utf16(env, remetente), Utf16(env, texto));
}

// Na ordem de Motor.Comando.
void Comandar(JNIEnv*, jclass, jint pagina, jint comando) {
  constexpr void (*kComandos[])(int32_t) = {webview::Voltar,          webview::Avancar,
                                            webview::Recarregar,      webview::Parar,
                                            webview::LimparHistorico, webview::LimparCache};
  kComandos[comando](pagina);
}

void DefinirAgente(JNIEnv* env, jclass, jint pagina, jstring agente) {
  webview::DefinirAgente(pagina, Utf8(env, agente));
}

void PreferirEscuro(JNIEnv*, jclass, jint pagina, jboolean escuro) {
  webview::PreferirEscuro(pagina, escuro == JNI_TRUE);
}

void Mostrar(JNIEnv*, jclass, jint pagina, jboolean visivel) {
  webview::Mostrar(pagina, visivel == JNI_TRUE);
}

void Focar(JNIEnv*, jclass, jint pagina, jboolean foco) {
  webview::Focar(pagina, foco == JNI_TRUE);
}

void LerCookies(JNIEnv* env, jclass, jlong pedido, jstring endereco) {
  webview::LerCookies(pedido, Utf16(env, endereco));
}

void ApagarCookies(JNIEnv*, jclass, jlong pedido) { webview::ApagarCookies(pedido); }

void EsvaziarCookies(JNIEnv*, jclass, jlong pedido) { webview::EsvaziarCookies(pedido); }

void AceitarCookiesDeTerceiros(JNIEnv*, jclass, jboolean aceitar) {
  webview::AceitarCookiesDeTerceiros(aceitar == JNI_TRUE);
}

void DefinirMenorLetra(JNIEnv*, jclass, jint pontos) { webview::DefinirMenorLetra(pontos); }

void Tocar(JNIEnv*, jclass, jint pagina, jint acao, jfloat x, jfloat y) {
  webview::Tocar(pagina, {acao, x, y});
}

void Rolar(JNIEnv*, jclass, jint pagina, jfloat x, jfloat y, jfloat delta_x, jfloat delta_y) {
  webview::Rolar(pagina, x, y, delta_x, delta_y);
}

void Teclar(JNIEnv*, jclass, jint pagina, jint acao, jint codigo, jint modificadoras,
            jint repeticao, jint caractere) {
  webview::Teclar(pagina,
                  {acao, codigo, modificadoras, repeticao, static_cast<char16_t>(caractere)});
}

void Escrever(JNIEnv* env, jclass, jint pagina, jstring texto) {
  webview::Escrever(pagina, Utf16(env, texto));
}

void Responder(JNIEnv* env, jclass, jlong requisicao, jint status, jstring motivo, jstring tipo,
               jstring codificacao, jobjectArray cabecalhos) {
  webview::Resposta resposta = {.status = status,
                                .motivo = Utf8(env, motivo),
                                .tipo = Utf8(env, tipo),
                                .codificacao = Utf8(env, codificacao)};
  std::vector<std::string> pares = Textos(env, cabecalhos, Utf8);
  for (size_t i = 0; i + 1 < pares.size(); i += 2) {
    resposta.cabecalhos.emplace_back(std::move(pares[i]), std::move(pares[i + 1]));
  }
  webview::Responder(requisicao, std::move(resposta));
}

jboolean EntregarCorpo(JNIEnv* env, jclass, jlong requisicao, jbyteArray dados, jint tamanho) {
  std::vector<uint8_t> parte(static_cast<size_t>(tamanho));
  env->GetByteArrayRegion(dados, 0, tamanho, reinterpret_cast<jbyte*>(parte.data()));
  return webview::EntregarCorpo(requisicao, parte.data(), parte.size()) ? JNI_TRUE : JNI_FALSE;
}

void FimDoCorpo(JNIEnv*, jclass, jlong requisicao, jboolean com_erro) {
  webview::FimDoCorpo(requisicao, com_erro == JNI_TRUE);
}

void NaoInterceptar(JNIEnv*, jclass, jlong requisicao, jint erro) {
  webview::NaoInterceptar(requisicao, erro);
}

void DecidirNavegacao(JNIEnv*, jclass, jlong navegacao, jboolean cancelar) {
  webview::DecidirNavegacao(navegacao, cancelar == JNI_TRUE);
}

template <typename Funcao>
JNINativeMethod Nativo(const char* nome, const char* assinatura, Funcao* funcao) {
  return {nome, assinatura, reinterpret_cast<void*>(funcao)};
}

#define TEXTO "Ljava/lang/String;"

bool Registrar(JNIEnv* env) {
  const JNINativeMethod nativos[] = {
      Nativo("nativeIniciar", "(" TEXTO TEXTO TEXTO TEXTO ")I", Iniciar),
      Nativo("nativeEsperarEvento", "([J)[" TEXTO, EsperarEvento),
      Nativo("nativeNovaPagina", "()I", NovaPagina),
      Nativo("nativeFechar", "(I)V", Fechar),
      Nativo("nativeAjustar", "(IZZ)V", Ajustar),
      Nativo("nativeDimensionar", "(IIIII)V", Dimensionar),
      Nativo("nativePorNoLugar", "(I[J)V", PorNoLugar),
      Nativo("nativeConfigurarRegras", "(I[" TEXTO "[[" TEXTO "[" TEXTO "[[" TEXTO ")V",
             ConfigurarRegras),
      Nativo("nativeRegraValida", "(" TEXTO ")Z", RegraValida),
      Nativo("nativeCarregar", "(I" TEXTO ")V", Carregar),
      Nativo("nativeAvaliar", "(II" TEXTO ")V", Avaliar),
      Nativo("nativeResponderMensagem", "(I" TEXTO TEXTO TEXTO ")V", ResponderMensagem),
      Nativo("nativeComandar", "(II)V", Comandar),
      Nativo("nativeDefinirAgente", "(I" TEXTO ")V", DefinirAgente),
      Nativo("nativePreferirEscuro", "(IZ)V", PreferirEscuro),
      Nativo("nativeMostrar", "(IZ)V", Mostrar),
      Nativo("nativeFocar", "(IZ)V", Focar),
      Nativo("nativeLerCookies", "(J" TEXTO ")V", LerCookies),
      Nativo("nativeApagarCookies", "(J)V", ApagarCookies),
      Nativo("nativeEsvaziarCookies", "(J)V", EsvaziarCookies),
      Nativo("nativeAceitarCookiesDeTerceiros", "(Z)V", AceitarCookiesDeTerceiros),
      Nativo("nativeDefinirMenorLetra", "(I)V", DefinirMenorLetra),
      Nativo("nativeTocar", "(IIFF)V", Tocar),
      Nativo("nativeRolar", "(IFFFF)V", Rolar),
      Nativo("nativeTeclar", "(IIIIII)V", Teclar),
      Nativo("nativeEscrever", "(I" TEXTO ")V", Escrever),
      Nativo("nativeResponder", "(JI" TEXTO TEXTO TEXTO "[" TEXTO ")V", Responder),
      Nativo("nativeEntregarCorpo", "(J[BI)Z", EntregarCorpo),
      Nativo("nativeFimDoCorpo", "(JZ)V", FimDoCorpo),
      Nativo("nativeNaoInterceptar", "(JI)V", NaoInterceptar),
      Nativo("nativeDecidirNavegacao", "(JZ)V", DecidirNavegacao),
  };
  jclass motor = env->FindClass("apkruntime/webview/Motor");
  jclass texto = env->FindClass("java/lang/String");
  if (motor == nullptr || texto == nullptr) return false;
  g_texto = static_cast<jclass>(env->NewGlobalRef(texto));
  return env->RegisterNatives(motor, nativos, std::size(nativos)) == JNI_OK;
}

#undef TEXTO

}  // namespace

extern "C" JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM* vm, void*) {
  JNIEnv* env = nullptr;
  if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
  return Registrar(env) ? JNI_VERSION_1_6 : JNI_ERR;
}
