// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de apkruntime.servicos.Hospedeiro (Degrau 1, ADR 0014), resolvidos pelo nome no
// carregador de classes do Runtime: a tela, a janela nativa e os quadros entregues a ela, sobre o
// hospedeiro da camada de hospedeiro (crates/host). Sem hospedeiro no processo (o dalvikvm), a tela
// é nula e os demais não são chamados.

#include <host/composicao.h>
#include <host/hospedeiro.h>
#include <host/quadros.h>
#include <log/log.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedLocalRef.h>
#include <nativehelper/ScopedPrimitiveArray.h>
#include <nativehelper/ScopedUtfChars.h>

#include <iterator>
#include <string>
#include <vector>

#include "cola.h"

namespace apkruntime {
namespace {

// O ouvinte da janela (apkruntime.servicos.Hospedeiro.Ouvinte), definido e chamado na thread de
// interface.
struct {
  jobject ouvinte = nullptr;
  jmethodID telaMudou;
  jmethodID texto;
  jmethodID fechar;
} gJanela;

}  // namespace

jobjectArray AvisarOuvinteDaJanela(JNIEnv* env, const host_evento& evento) {
  LOG_ALWAYS_FATAL_IF(gJanela.ouvinte == nullptr, "evento da janela sem ouvinte: tipo %d",
                      evento.tipo);
  switch (evento.tipo) {
    case HOST_EVENTO_TAMANHO:
      env->CallVoidMethod(gJanela.ouvinte, gJanela.telaMudou);
      return nullptr;
    case HOST_EVENTO_TEXTO: {
      ScopedLocalRef<jstring> texto(
          env, env->NewString(evento.texto, static_cast<jsize>(evento.tamanho_do_texto)));
      if (texto.get() == nullptr) return nullptr;
      return static_cast<jobjectArray>(
          env->CallObjectMethod(gJanela.ouvinte, gJanela.texto, texto.get()));
    }
    case HOST_EVENTO_FECHAR:
      env->CallVoidMethod(gJanela.ouvinte, gJanela.fechar);
      return nullptr;
    default:
      LOG_ALWAYS_FATAL("evento da janela de tipo desconhecido: %d", evento.tipo);
  }
}

}  // namespace apkruntime

extern "C" JNIEXPORT void JNICALL Java_apkruntime_servicos_Hospedeiro_nativeOuvir(JNIEnv* env,
                                                                                  jclass,
                                                                                  jobject ouvinte) {
  using apkruntime::gJanela;
  if (gJanela.ouvinte != nullptr) env->DeleteGlobalRef(gJanela.ouvinte);
  gJanela.ouvinte = env->NewGlobalRef(ouvinte);
  ScopedLocalRef<jclass> classe(env, env->GetObjectClass(ouvinte));
  gJanela.fechar = env->GetMethodID(classe.get(), "fechar", "()V");
  gJanela.telaMudou = env->GetMethodID(classe.get(), "telaMudou", "()V");
  gJanela.texto =
      env->GetMethodID(classe.get(), "texto", "(Ljava/lang/String;)[Landroid/view/KeyEvent;");
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeDefinirFundo(JNIEnv*, jclass, jint argb) {
  host_hospedeiro_definir_fundo(static_cast<uint32_t>(argb));
}

extern "C" JNIEXPORT jlongArray JNICALL Java_apkruntime_servicos_Hospedeiro_nativeTela(JNIEnv* env,
                                                                                       jclass) {
  host_tela tela;
  if (!host_hospedeiro_tela(&tela)) return nullptr;
  const jlong valores[] = {tela.largura_px, tela.altura_px, tela.densidade_dpi, tela.periodo_ns,
                           tela.escura};
  constexpr jsize kQuantos = std::size(valores);
  jlongArray resultado = env->NewLongArray(kQuantos);
  if (resultado != nullptr) env->SetLongArrayRegion(resultado, 0, kQuantos, valores);
  return resultado;
}

extern "C" JNIEXPORT void JNICALL Java_apkruntime_servicos_Hospedeiro_nativeAbrirJanela(
    JNIEnv* env, jclass, jstring titulo, jbyteArray icone) {
  ScopedUtfChars texto(env, titulo);
  if (texto.c_str() == nullptr) return;
  std::vector<uint8_t> png;
  if (icone != nullptr) {
    png.resize(static_cast<size_t>(env->GetArrayLength(icone)));
    env->GetByteArrayRegion(icone, 0, static_cast<jsize>(png.size()),
                            reinterpret_cast<jbyte*>(png.data()));
  }
  host_hospedeiro_abrir_janela(texto.c_str(), icone != nullptr ? png.data() : nullptr, png.size());
}

extern "C" JNIEXPORT jstring JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeDescreverJanela(JNIEnv* env, jclass) {
  std::string texto(256, '\0');
  size_t tamanho = host_hospedeiro_descrever_janela(texto.data(), texto.size());
  if (tamanho >= texto.size()) {
    texto.assign(tamanho + 1, '\0');
    tamanho = host_hospedeiro_descrever_janela(texto.data(), texto.size());
  }
  texto.resize(tamanho);
  return env->NewStringUTF(texto.c_str());
}

extern "C" JNIEXPORT jlong JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeQuadrosEntregues(JNIEnv*, jclass) {
  return static_cast<jlong>(host_hospedeiro_quadros_entregues());
}

extern "C" JNIEXPORT jlong JNICALL
Java_apkruntime_servicos_Hospedeiro_nativePixelsRepintados(JNIEnv*, jclass) {
  return static_cast<jlong>(host_quadros_pixels_repintados());
}

namespace {

// A imagem que `copiar` dá em RGBA, convertida para os inteiros ARGB do Bitmap.createBitmap; a
// largura e a altura vão em tamanho[0] e tamanho[1]. Nulo sem imagem.
jintArray EmArgb(JNIEnv* env, jintArray tamanho,
                 int32_t (*copiar)(uint8_t*, size_t, uint32_t*, uint32_t*)) {
  uint32_t largura = 0;
  uint32_t altura = 0;
  std::vector<uint8_t> rgba;
  int32_t copiado = copiar(nullptr, 0, &largura, &altura);
  while (copiado < 0) {
    rgba.resize(static_cast<size_t>(largura) * altura * 4);
    copiado = copiar(rgba.data(), rgba.size(), &largura, &altura);
  }
  if (copiado == 0) return nullptr;
  const size_t pixels = static_cast<size_t>(largura) * altura;
  std::vector<jint> argb(pixels);
  for (size_t i = 0; i < pixels; i++) {
    const uint8_t* p = &rgba[i * 4];
    argb[i] =
        static_cast<jint>(static_cast<uint32_t>(p[3]) << 24 | static_cast<uint32_t>(p[0]) << 16 |
                          static_cast<uint32_t>(p[1]) << 8 | p[2]);
  }
  const jint dimensoes[] = {static_cast<jint>(largura), static_cast<jint>(altura)};
  env->SetIntArrayRegion(tamanho, 0, 2, dimensoes);
  jintArray resultado = env->NewIntArray(static_cast<jsize>(pixels));
  if (resultado != nullptr)
    env->SetIntArrayRegion(resultado, 0, static_cast<jsize>(pixels), argb.data());
  return resultado;
}

}  // namespace

extern "C" JNIEXPORT jintArray JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeUltimoQuadro(JNIEnv* env, jclass, jintArray tamanho) {
  return EmArgb(env, tamanho, host_hospedeiro_copiar_ultimo_quadro);
}

extern "C" JNIEXPORT jintArray JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeFotografar(JNIEnv* env, jclass, jintArray tamanho) {
  return EmArgb(env, tamanho, host_hospedeiro_fotografar);
}

extern "C" JNIEXPORT void JNICALL Java_apkruntime_servicos_Hospedeiro_nativeSintetizarBotao(
    JNIEnv*, jclass, jint acao, jdouble x_pt, jdouble y_pt) {
  host_sintetizar_botao(acao, x_pt, y_pt);
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarFoco(JNIEnv*, jclass, jboolean foco) {
  host_sintetizar_foco(foco == JNI_TRUE);
}

extern "C" JNIEXPORT void JNICALL Java_apkruntime_servicos_Hospedeiro_nativeSintetizarRolagem(
    JNIEnv*, jclass, jdouble x_pt, jdouble y_pt, jdouble direita, jdouble baixo,
    jboolean trackpad) {
  host_sintetizar_rolagem(x_pt, y_pt, direita, baixo, trackpad == JNI_TRUE);
}

extern "C" JNIEXPORT void JNICALL Java_apkruntime_servicos_Hospedeiro_nativeSintetizarTamanho(
    JNIEnv*, jclass, jdouble largura_pt, jdouble altura_pt) {
  host_sintetizar_tamanho(largura_pt, altura_pt);
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarEscala(JNIEnv*, jclass, jdouble escala) {
  host_sintetizar_escala(escala);
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarEscalaDoMonitor(JNIEnv*, jclass,
                                                                    jdouble escala) {
  host_sintetizar_escala_do_monitor(escala);
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarCoberta(JNIEnv*, jclass, jboolean coberta) {
  host_sintetizar_coberta(coberta == JNI_TRUE);
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarEscura(JNIEnv*, jclass, jboolean escura) {
  host_sintetizar_escura(escura == JNI_TRUE);
}

extern "C" JNIEXPORT void JNICALL Java_apkruntime_servicos_Hospedeiro_nativeSintetizarTecla(
    JNIEnv* env, jclass, jboolean apertada, jint codigo_do_macos, jstring texto,
    jstring sem_modificadoras, jint modificadoras) {
  ScopedUtfChars com(env, texto);
  ScopedUtfChars sem(env, sem_modificadoras);
  host_sintetizar_tecla(apertada == JNI_TRUE, static_cast<uint16_t>(codigo_do_macos), com.c_str(),
                        sem.c_str(), static_cast<uint32_t>(modificadoras));
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarModificadoras(JNIEnv*, jclass, jint quais) {
  host_sintetizar_modificadoras(static_cast<uint32_t>(quais));
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarTexto(JNIEnv* env, jclass, jstring texto) {
  ScopedUtfChars utf8(env, texto);
  host_sintetizar_texto(utf8.c_str());
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarFechar(JNIEnv*, jclass, jboolean sair) {
  host_sintetizar_fechar(sair == JNI_TRUE);
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarFimDaSessao(JNIEnv*, jclass) {
  host_sintetizar_fim_da_sessao();
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarReabrir(JNIEnv*, jclass) {
  host_sintetizar_reabrir();
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarPrincipalParada(JNIEnv*, jclass) {
  host_sintetizar_principal_parada();
}

extern "C" JNIEXPORT void JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeSintetizarCopiado(JNIEnv* env, jclass, jstring texto) {
  ScopedUtfChars utf8(env, texto);
  host_sintetizar_copiado(utf8.c_str());
}

extern "C" JNIEXPORT jlong JNICALL Java_apkruntime_servicos_Hospedeiro_nativeAreaGeracao(JNIEnv*,
                                                                                         jclass) {
  return host_area_de_transferencia_geracao();
}

extern "C" JNIEXPORT jboolean JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeAreaTemTexto(JNIEnv*, jclass) {
  return host_area_de_transferencia_tem_texto() ? JNI_TRUE : JNI_FALSE;
}

extern "C" JNIEXPORT jbyteArray JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeAreaLer(JNIEnv* env, jclass) {
  size_t tamanho = 0;
  uint8_t* texto = host_area_de_transferencia_ler(&tamanho);
  if (texto == nullptr) return nullptr;
  jbyteArray bytes = env->NewByteArray(static_cast<jsize>(tamanho));
  if (bytes != nullptr) {
    env->SetByteArrayRegion(bytes, 0, static_cast<jsize>(tamanho),
                            reinterpret_cast<const jbyte*>(texto));
  }
  host_texto_liberar(texto, tamanho);
  return bytes;
}

extern "C" JNIEXPORT jlong JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeAreaEscrever(JNIEnv* env, jclass, jbyteArray texto) {
  if (texto == nullptr) return host_area_de_transferencia_escrever(nullptr, 0);
  ScopedByteArrayRO bytes(env, texto);
  return host_area_de_transferencia_escrever(reinterpret_cast<const uint8_t*>(bytes.get()),
                                             bytes.size());
}

extern "C" JNIEXPORT jint JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeAbrirEndereco(JNIEnv* env, jclass, jbyteArray endereco) {
  ScopedByteArrayRO bytes(env, endereco);
  return host_abrir_endereco(reinterpret_cast<const uint8_t*>(bytes.get()), bytes.size());
}

extern "C" JNIEXPORT jstring JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeUltimoEndereco(JNIEnv* env, jclass) {
  char endereco[1024];
  host_ultimo_endereco(endereco, sizeof(endereco));
  return env->NewStringUTF(endereco);
}

// O identificador da camada de um SurfaceControl vivo.
extern "C" JNIEXPORT jlong JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeIdDaCamada(JNIEnv* env, jclass, jobject controle) {
  ScopedLocalRef<jclass> classe(env, env->GetObjectClass(controle));
  jfieldID nativo = env->GetFieldID(classe.get(), "mNativeObject", "J");
  return static_cast<jlong>(host_camada_identificador(
      reinterpret_cast<const host_camada*>(env->GetLongField(controle, nativo))));
}

extern "C" JNIEXPORT jlong JNICALL
Java_apkruntime_servicos_Hospedeiro_nativeIdDoCanal(JNIEnv* env, jclass, jobject canal) {
  return static_cast<jlong>(host_canal_identificador(apkruntime::CanalNativo(env, canal)));
}

// As janelas do app: de cada camada filha, o identificador, o canto, o tamanho e quanto escurece o
// que está abaixo, em milésimos; de cada janela, o canal, a área, se é modal, se é avisada do toque
// de fora e se aceita o foco, e as áreas em que ela recebe toque, precedidas de quantas são.
extern "C" JNIEXPORT void JNICALL Java_apkruntime_servicos_Hospedeiro_nativeArrumar(
    JNIEnv* env, jclass, jlong base, jlongArray filhas_java, jlongArray janelas_java) {
  ScopedLongArrayRO numeros(env, filhas_java);
  std::vector<host_camada_filha> filhas;
  for (size_t i = 0; i < numeros.size(); i += 6) {
    filhas.push_back({
        .camada = static_cast<uint64_t>(numeros[i]),
        .x = static_cast<int32_t>(numeros[i + 1]),
        .y = static_cast<int32_t>(numeros[i + 2]),
        .largura = static_cast<uint32_t>(numeros[i + 3]),
        .altura = static_cast<uint32_t>(numeros[i + 4]),
        .escurecer = static_cast<float>(numeros[i + 5]) / 1000.0f,
    });
  }
  ScopedLongArrayRO valores(env, janelas_java);
  const auto retangulo = [&valores](size_t i) {
    return host_retangulo{static_cast<int32_t>(valores[i]), static_cast<int32_t>(valores[i + 1]),
                          static_cast<int32_t>(valores[i + 2]),
                          static_cast<int32_t>(valores[i + 3])};
  };
  std::vector<host_janela_do_app> janelas;
  // As áreas de toque de todas as janelas, que cada uma aponta depois de a lista estar pronta.
  std::vector<std::vector<host_retangulo>> tocaveis;
  for (size_t i = 0; i < valores.size();) {
    janelas.push_back({
        .canal = static_cast<uint64_t>(valores[i]),
        .area = retangulo(i + 1),
        .modal = valores[i + 5] != 0,
        .avisada_de_fora = valores[i + 6] != 0,
        .focavel = valores[i + 7] != 0,
    });
    const size_t quantas = static_cast<size_t>(valores[i + 8]);
    i += 9;
    std::vector<host_retangulo>& areas = tocaveis.emplace_back();
    for (size_t n = 0; n < quantas; n++, i += 4) areas.push_back(retangulo(i));
  }
  for (size_t i = 0; i < janelas.size(); i++) {
    janelas[i].tocaveis = tocaveis[i].data();
    janelas[i].quantos_tocaveis = tocaveis[i].size();
  }
  host_janelas_arrumar(static_cast<uint64_t>(base), filhas.data(), filhas.size(), janelas.data(),
                       janelas.size());
}
