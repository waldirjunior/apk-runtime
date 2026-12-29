// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "motor.h"

#include <signal.h>
#include <sys/wait.h>

#include <chrono>
#include <condition_variable>
#include <cstdio>
#include <cstdlib>
#include <deque>
#include <functional>
#include <map>
#include <mutex>
#include <optional>
#include <set>

#include "cookies.h"
#include "include/cef_app.h"
#include "include/cef_cookie.h"
#include "include/cef_request_context.h"
#include "include/cef_task.h"
#include "include/wrapper/cef_helpers.h"
#include "include/wrapper/cef_library_loader.h"
#include "pagina.h"
#include "requisicoes.h"

namespace webview {
namespace {

using Pedido = std::function<void()>;

struct Motor {
  std::mutex trava;
  std::condition_variable novidade;
  std::deque<Evento> eventos;
  // Os pedidos feitos antes de o CEF iniciar.
  std::vector<Pedido> espera;
  bool pronto = false;
  // O CEF está desligando: nenhum pedido chega mais a ele.
  bool desligando = false;
  bool encerrado = false;
  int32_t proxima_pagina = 1;
  int64_t proxima_navegacao = 1;
  std::map<int64_t, CefRefPtr<CefCallback>> navegacoes;
  std::set<int32_t> processos_das_paginas;
  Configuracao configuracao;
  // Só na thread do CEF.
  std::map<int32_t, CefRefPtr<Pagina>> paginas;
  bool encerrando = false;
  bool coberta = false;
};

Motor& DoProcesso() {
  static Motor* motor = new Motor;
  return *motor;
}

class Tarefa : public CefTask {
 public:
  explicit Tarefa(Pedido pedido) : pedido_(std::move(pedido)) {}
  void Execute() override { pedido_(); }

 private:
  Pedido pedido_;
  IMPLEMENT_REFCOUNTING(Tarefa);
};

// O pedido é posto com a trava, para o CEF não desligar no meio: as threads do app continuam até o
// processo sair.
void NoCef(Pedido pedido) {
  Motor& motor = DoProcesso();
  std::lock_guard guarda(motor.trava);
  if (motor.desligando || motor.encerrado) return;
  if (!motor.pronto) {
    motor.espera.push_back(std::move(pedido));
    return;
  }
  CefPostTask(TID_UI, new Tarefa(std::move(pedido)));
}

void NaPagina(int32_t id, std::function<void(Pagina&)> pedido) {
  NoCef([id, pedido = std::move(pedido)] {
    Motor& motor = DoProcesso();
    const auto pagina = motor.paginas.find(id);
    if (pagina != motor.paginas.end()) pedido(*pagina->second);
  });
}

void NoNavegador(int32_t id, std::function<void(CefBrowser&)> pedido) {
  NaPagina(id, [pedido = std::move(pedido)](Pagina& pagina) {
    if (CefRefPtr<CefBrowser> navegador = pagina.navegador()) pedido(*navegador);
  });
}

// Os recursos do Chromium que não servem à página de um WebView, e que gastam processo, memória ou
// CPU, gravam fora da Instalação, falam com a rede ou abrem um pedido do macOS.
constexpr const char* kSemValor[] = {
    // A GPU e a rede no processo do app, como no WebView do Android: a página fica com um processo
    // dela.
    "in-process-gpu",
    "disable-site-isolation-trials",
    // As chaves do Chromium ficam na memória, e não no Keychain do usuário.
    "use-mock-keychain",
    "disable-background-networking",
    "disable-breakpad",
    "disable-client-side-phishing-detection",
    "disable-component-extensions-with-background-pages",
    "disable-component-update",
    "disable-default-apps",
    "disable-domain-reliability",
    "disable-extensions",
    "disable-field-trial-config",
    "disable-notifications",
    "disable-speech-api",
    "disable-spell-checking",
    "disable-stack-profiler",
    "disable-sync",
    "force-webrtc-ip-handling-policy",
    "metrics-recording-only",
    "no-default-browser-check",
    "no-first-run",
    "no-pings",
};
constexpr const char* kComValor[][2] = {
    {"renderer-process-limit", "1"},
    {"touch-events", "enabled"},
    {"force-color-profile", "srgb"},
    // Nenhum nome e nenhum endereço é alcançável, nem por um caminho que não passa pela
    // interceptação (WebSocket, WebRTC, WebTransport).
    {"host-resolver-rules", "MAP * ~NOTFOUND"},
    {"webrtc-ip-handling-policy", "disable_non_proxied_udp"},
    {"enable-features", "NetworkServiceInProcess2"},
    // Voltar no histórico carrega a página de novo, pelo app: o WebView do Android não guarda viva
    // a que saiu, a não ser que o app peça.
    {"disable-features",
     "BackForwardCache,CastMediaRouteProvider,DialMediaRouteProvider,EnableHangWatcher,"
     "GlobalMediaControls,"
     "MediaRouter,MultipleSpareRPHs,NativeNotifications,OptimizationHints,SegmentationPlatform,"
     "SpareRendererForSitePerProcess,SystemNotifications,Translate,WebRtcHideLocalIpsWithMdns"},
};

class Aplicacao : public CefApp, public CefBrowserProcessHandler {
 public:
  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override { return this; }

  void OnBeforeCommandLineProcessing(const CefString& processo,
                                     CefRefPtr<CefCommandLine> linha) override {
    if (!processo.empty()) return;
    for (const char* nome : kSemValor) linha->AppendSwitch(nome);
    if (DoProcesso().configuracao.de_teste) linha->AppendSwitch("test-type");
    for (const auto& [nome, valor] : kComValor) linha->AppendSwitchWithValue(nome, valor);
  }

 private:
  IMPLEMENT_REFCOUNTING(Aplicacao);
};

// As preferências do perfil do Chromium valem para todas as páginas, também as abertas. As de fonte
// do navegador do CEF (CefBrowserSettings) não valem: as do perfil passam por cima delas.
void Preferir(const char* nome, CefRefPtr<CefValue> preferencia) {
  CefString erro;
  if (!CefRequestContext::GetGlobalContext()->SetPreference(nome, preferencia, erro)) {
    LOG(ERROR) << "preferência " << nome << ": " << erro.ToString();
  }
}

void Preferir(const char* nome, int valor) {
  CefRefPtr<CefValue> preferencia = CefValue::Create();
  preferencia->SetInt(valor);
  Preferir(nome, preferencia);
}

// O Chromium guarda no perfil o endereço de cada página visitada, que o WebView do Android não
// guarda.
void NaoGuardarHistorico() {
  CefRefPtr<CefValue> preferencia = CefValue::Create();
  preferencia->SetBool(true);
  Preferir("history.saving_disabled", preferencia);
}

void PreferirMenorLetra(int32_t pontos) { Preferir("webkit.webprefs.minimum_font_size", pontos); }

void PreferirCookiesDeTerceiros(bool aceitar) {
  Preferir("profile.cookie_controls_mode", aceitar ? 0 : 1);
}

// A última página do motor, vazia e de um ponto, que ninguém vê. Um quadro é uma cópia que a GPU
// termina depois, e quem pergunta se ela terminou é a página. A que fecha com uma cópia a caminho a
// deixa sem dono até o CefShutdown, que a termina quando a thread que a receberia já não existe, e
// o processo cai. As cópias terminam na ordem em que foram pedidas: quando o quadro desta chega, as
// das outras páginas terminaram, e ela, parada, não pede outra.
class UltimaPagina : public CefClient,
                     public CefLifeSpanHandler,
                     public CefRenderHandler,
                     public CefRequestHandler {
 public:
  static void Abrir() {
    CefWindowInfo janela;
    janela.SetAsWindowless(nullptr);
    janela.shared_texture_enabled = 1;
    CefBrowserSettings ajustes;
    // O processo espera por este quadro para sair: num ritmo lento, ele demoraria um período.
    ajustes.windowless_frame_rate = 60;
    CHECK(CefBrowserHost::CreateBrowser(janela, new UltimaPagina, "about:blank", ajustes, nullptr,
                                        nullptr))
        << "o CEF não criou a última página";
  }

  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
  CefRefPtr<CefRenderHandler> GetRenderHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }

  void GetViewRect(CefRefPtr<CefBrowser>, CefRect& retangulo) override {
    retangulo = CefRect(0, 0, 1, 1);
  }
  void OnPaint(CefRefPtr<CefBrowser>, PaintElementType, const RectList&, const void*, int,
               int) override {
    LOG(FATAL) << "o CEF desenhou na memória da CPU, e não na textura compartilhada";
  }
  void OnAcceleratedPaint(CefRefPtr<CefBrowser> navegador, PaintElementType, const RectList&,
                          const CefAcceleratedPaintInfo&) override {
    Fechar(navegador);
  }
  // Sem o processo dela, o quadro não vem.
  void OnRenderProcessTerminated(CefRefPtr<CefBrowser> navegador, TerminationStatus, int,
                                 const CefString&) override {
    Fechar(navegador);
  }
  void OnBeforeClose(CefRefPtr<CefBrowser>) override {
    CefPostTask(TID_UI, new Tarefa(CefQuitMessageLoop));
  }

 private:
  // O navegador ainda está no meio do aviso.
  static void Fechar(CefRefPtr<CefBrowser> navegador) {
    CefPostTask(TID_UI, new Tarefa([navegador] { navegador->GetHost()->CloseBrowser(true); }));
  }

  IMPLEMENT_REFCOUNTING(UltimaPagina);
};

// Devolve o motivo da falha, ou vazio. O texto não passa por CefString, que é da biblioteca do CEF.
std::u16string IniciarCef(const Configuracao& configuracao) {
  const std::string framework =
      configuracao.pasta_do_cef + "/Chromium Embedded Framework.framework";
  if (!cef_load_library(configuracao.biblioteca_do_cef.c_str())) {
    return u"o framework do CEF não carregou";
  }
  // Num app sob o sandbox do Runtime (ADR 0029), o pacote com o identificador do Lançador, o único
  // com que o perfil deixa o Chromium achar os auxiliares: quem abre o app o prepara
  // (crates/host/src/lancamento.rs).
  const char* do_sandbox = std::getenv("APKRUNTIME_PACOTE_DO_SANDBOX");
  CefSettings ajustes;
  ajustes.no_sandbox = do_sandbox != nullptr;
  ajustes.windowless_rendering_enabled = 1;
  ajustes.command_line_args_disabled = 1;
  // Os sinais do processo são do ART.
  ajustes.disable_signal_handlers = 1;
  ajustes.log_severity = LOGSEVERITY_ERROR;
  CefString(&ajustes.log_file) = configuracao.pasta_de_dados + "/cef.log";
  CefString(&ajustes.browser_subprocess_path) = configuracao.pasta_do_cef + "/auxiliar-do-cef";
  CefString(&ajustes.framework_dir_path) = framework;
  CefString(&ajustes.main_bundle_path) =
      do_sandbox == nullptr ? configuracao.pasta_do_cef : do_sandbox;
  CefString(&ajustes.root_cache_path) = configuracao.pasta_de_dados;
  CefString(&ajustes.user_agent) = configuracao.agente;
  CefString(&ajustes.accept_language_list) = configuracao.idiomas;
  static char nome[] = "apk-runtime";
  static char* argumentos[] = {nome, nullptr};
  if (!CefInitialize(CefMainArgs(1, argumentos), ajustes, new Aplicacao, nullptr)) {
    const std::string codigo = std::to_string(CefGetExitCode());
    return u"o CEF não iniciou: código " + std::u16string(codigo.begin(), codigo.end());
  }
  return u"";
}

void Encerrado() {
  Motor& motor = DoProcesso();
  std::lock_guard guarda(motor.trava);
  motor.encerrado = true;
  motor.novidade.notify_all();
}

// O laço da thread principal com o motor: o do Chromium, que chama o mesmo laço da aplicação do
// AppKit e acorda só quando há trabalho.
void Laco(void* /*dados*/) {
  Motor& motor = DoProcesso();
  const std::u16string falha = IniciarCef(motor.configuracao);
  if (!falha.empty()) {
    Publicar({Tipo::kFalha, 0, 0, 0, false, {falha}});
    Encerrado();
    return;
  }
  NaoGuardarHistorico();
  PreferirCookiesDeTerceiros(false);
  PreferirMenorLetra(kMenorLetra);
  std::vector<Pedido> espera;
  {
    std::lock_guard guarda(motor.trava);
    motor.pronto = true;
    espera.swap(motor.espera);
    // Na mesma trava, para os pedidos novos ficarem depois destes.
    for (Pedido& pedido : espera) CefPostTask(TID_UI, new Tarefa(std::move(pedido)));
  }
  CefRunMessageLoop();
  motor.paginas.clear();
  {
    std::lock_guard guarda(motor.trava);
    motor.desligando = true;
    motor.navegacoes.clear();
  }
  CefShutdown();
  Encerrado();
}

// Quanto o serviço de armazenamento tem para gravar depois de o processo da página acabar.
constexpr std::chrono::milliseconds kGravacao{100};

// O app está saindo (ADR 0046). Os cookies vão primeiro ao disco. O localStorage está no serviço de
// armazenamento, outro processo, que o grava quando o da página acaba: fechar as páginas leva a
// isso, mas espera a GPU e a thread principal. No fim do prazo, encerrar o processo da página leva
// ao mesmo sem esperar por ninguém, e o serviço precisa deste processo vivo até gravar.
void AoSair(int32_t prazo_ms) {
  NoCef([] { CefCookieManager::GetGlobalManager(nullptr)->FlushStore(nullptr); });
  Encerrar();
  Motor& motor = DoProcesso();
  std::unique_lock guarda(motor.trava);
  const auto encerrado = [&] { return motor.encerrado; };
  if (motor.novidade.wait_for(guarda, std::chrono::milliseconds(prazo_ms) - kGravacao, encerrado)) {
    return;
  }
  fprintf(stderr, "WebView: o motor das páginas não desligou em %d ms\n", prazo_ms);
  for (const int32_t processo : motor.processos_das_paginas) {
    // O número veio da página: só vale o de um filho deste processo que ainda vive.
    if (waitpid(processo, nullptr, WNOHANG) == 0) kill(processo, SIGKILL);
  }
  motor.novidade.wait_for(guarda, kGravacao, encerrado);
}

// Na janela toda coberta, as páginas desenham devagar, como o app.
void AoCobrir(bool coberta) {
  NoCef([coberta] {
    Motor& motor = DoProcesso();
    motor.coberta = coberta;
    for (const auto& [id, pagina] : motor.paginas) pagina->Cobrir(coberta);
  });
}

}  // namespace

void Publicar(Evento evento) {
  Motor& motor = DoProcesso();
  if (evento.tipo == Tipo::kFechada) {
    // O navegador ainda está no meio do aviso de que fechou.
    CefPostTask(TID_UI, new Tarefa([id = evento.pagina] {
                  Motor& do_processo = DoProcesso();
                  do_processo.paginas.erase(id);
                  if (do_processo.encerrando && do_processo.paginas.empty()) UltimaPagina::Abrir();
                }));
  }
  std::lock_guard guarda(motor.trava);
  motor.eventos.push_back(std::move(evento));
  motor.novidade.notify_all();
}

void GuardarProcessoDaPagina(int32_t processo) {
  Motor& motor = DoProcesso();
  std::lock_guard guarda(motor.trava);
  motor.processos_das_paginas.insert(processo);
}

int64_t GuardarNavegacao(CefRefPtr<CefCallback> continuar) {
  Motor& motor = DoProcesso();
  std::lock_guard guarda(motor.trava);
  const int64_t id = motor.proxima_navegacao++;
  motor.navegacoes[id] = continuar;
  return id;
}

void DecidirNavegacao(int64_t navegacao, bool cancelar) {
  Motor& motor = DoProcesso();
  CefRefPtr<CefCallback> continuar;
  {
    std::lock_guard guarda(motor.trava);
    const auto guardada = motor.navegacoes.find(navegacao);
    if (guardada == motor.navegacoes.end()) return;
    continuar = guardada->second;
    motor.navegacoes.erase(guardada);
  }
  if (cancelar) {
    continuar->Cancel();
  } else {
    continuar->Continue();
  }
}

int32_t Iniciar(const Configuracao& configuracao) {
  DoProcesso().configuracao = configuracao;
  const int32_t erro = host_principal_trocar_laco(Laco, nullptr);
  if (erro != 0) return erro;
  host_janela_ao_cobrir(AoCobrir);
  host_processo_ao_sair(AoSair);
  return 0;
}

bool EsperarEvento(Evento* evento) {
  Motor& motor = DoProcesso();
  std::unique_lock guarda(motor.trava);
  motor.novidade.wait(guarda, [&] { return !motor.eventos.empty() || motor.encerrado; });
  if (motor.eventos.empty()) return false;
  *evento = std::move(motor.eventos.front());
  motor.eventos.pop_front();
  return true;
}

void Encerrar() {
  NoCef([] {
    Motor& motor = DoProcesso();
    motor.encerrando = true;
    if (motor.paginas.empty()) {
      UltimaPagina::Abrir();
      return;
    }
    for (const auto& [id, pagina] : std::map(motor.paginas)) pagina->Fechar();
  });
}

int32_t NovaPagina() {
  Motor& motor = DoProcesso();
  int32_t id = 0;
  {
    std::lock_guard guarda(motor.trava);
    id = motor.proxima_pagina++;
  }
  NoCef([id] {
    Motor& do_processo = DoProcesso();
    CefRefPtr<Pagina> pagina = new Pagina(id);
    pagina->Cobrir(do_processo.coberta);
    do_processo.paginas[id] = pagina;
  });
  return id;
}

void Fechar(int32_t pagina) {
  NaPagina(pagina, [](Pagina& p) { p.Fechar(); });
}

void Ajustar(int32_t pagina, const Ajustes& ajustes) {
  NaPagina(pagina, [ajustes](Pagina& p) { p.Ajustar(ajustes); });
}

void Dimensionar(int32_t pagina, int32_t largura, int32_t altura, uint32_t densidade_dpi,
                 int32_t quadros_por_segundo) {
  NaPagina(pagina,
           [=](Pagina& p) { p.Dimensionar(largura, altura, densidade_dpi, quadros_por_segundo); });
}

void PorNoLugar(int32_t pagina, const host_lugar_da_pagina* lugar) {
  std::optional<host_lugar_da_pagina> copia;
  if (lugar != nullptr) copia = *lugar;
  NaPagina(pagina, [copia](Pagina& p) { p.PorNoLugar(copia); });
}

void ConfigurarRegras(int32_t pagina, std::vector<Regras> objetos, std::vector<Regras> scripts) {
  NaPagina(pagina, [objetos = std::move(objetos), scripts = std::move(scripts)](Pagina& p) {
    p.ConfigurarRegras(objetos, scripts);
  });
}

void Carregar(int32_t pagina, std::u16string endereco) {
  NaPagina(pagina, [endereco = std::move(endereco)](Pagina& p) { p.Carregar(endereco); });
}

void Avaliar(int32_t pagina, int32_t id, std::u16string script) {
  NaPagina(pagina, [id, script = std::move(script)](Pagina& p) { p.Avaliar(id, script); });
}

void ResponderMensagem(int32_t pagina, std::u16string objeto, std::u16string remetente,
                       std::u16string texto) {
  NaPagina(pagina,
           [objeto = std::move(objeto), remetente = std::move(remetente), texto = std::move(texto)](
               Pagina& p) { p.ResponderMensagem(objeto, remetente, texto); });
}

void Voltar(int32_t pagina) {
  NoNavegador(pagina, [](CefBrowser& n) { n.GoBack(); });
}

void Avancar(int32_t pagina) {
  NoNavegador(pagina, [](CefBrowser& n) { n.GoForward(); });
}

void Recarregar(int32_t pagina) {
  NoNavegador(pagina, [](CefBrowser& n) { n.Reload(); });
}

void Parar(int32_t pagina) {
  NoNavegador(pagina, [](CefBrowser& n) { n.StopLoad(); });
}

void LimparHistorico(int32_t pagina) {
  NaPagina(pagina, [](Pagina& p) { p.LimparHistorico(); });
}

void LimparCache(int32_t pagina) {
  NaPagina(pagina, [](Pagina& p) { p.MandarAoInspetor("Network.clearBrowserCache", nullptr); });
}

void DefinirAgente(int32_t pagina, std::string agente) {
  NaPagina(pagina, [agente = std::move(agente)](Pagina& p) { p.DefinirAgente(agente); });
}

void PreferirEscuro(int32_t pagina, bool escuro) {
  NaPagina(pagina, [escuro](Pagina& p) { p.PreferirEscuro(escuro); });
}

void Mostrar(int32_t pagina, bool visivel) {
  NaPagina(pagina, [visivel](Pagina& p) { p.Mostrar(visivel); });
}

void Focar(int32_t pagina, bool foco) {
  NaPagina(pagina, [foco](Pagina& p) { p.Focar(foco); });
}

void LerCookies(int64_t pedido, std::u16string endereco) {
  NoCef([pedido, endereco = std::move(endereco)] { VisitarCookies(pedido, endereco); });
}

void ApagarCookies(int64_t pedido) {
  NoCef([pedido] { TirarCookies(pedido); });
}

void EsvaziarCookies(int64_t pedido) {
  NoCef([pedido] { GravarCookies(pedido); });
}

void AceitarCookiesDeTerceiros(bool aceitar) {
  NoCef([aceitar] { PreferirCookiesDeTerceiros(aceitar); });
}

void DefinirMenorLetra(int32_t pontos) {
  NoCef([pontos] { PreferirMenorLetra(pontos); });
}

void Tocar(int32_t pagina, const Toque& toque) {
  NaPagina(pagina, [toque](Pagina& p) { p.Tocar(toque); });
}

void Rolar(int32_t pagina, float x, float y, float delta_x, float delta_y) {
  NaPagina(pagina, [=](Pagina& p) { p.Rolar(x, y, delta_x, delta_y); });
}

void Teclar(int32_t pagina, const Tecla& tecla) {
  NaPagina(pagina, [tecla](Pagina& p) { p.Teclar(tecla); });
}

void Escrever(int32_t pagina, std::u16string texto) {
  NaPagina(pagina, [texto = std::move(texto)](Pagina& p) { p.Escrever(texto); });
}

}  // namespace webview
