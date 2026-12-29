// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "pagina.h"

#include <algorithm>
#include <cmath>
#include <utility>

#include "include/cef_parser.h"
#include "include/wrapper/cef_helpers.h"
#include "origens.h"
#include "protocolo.h"
#include "requisicoes.h"
#include "teclas.h"

namespace webview {
namespace {

// O errno do Android de host_pagina_entregar sem buffer livre.
constexpr int32_t kPrazoEsgotado = 110;

// O ritmo de uma página que ninguém vê, o mesmo do app com a janela coberta (ADR 0032).
constexpr int32_t kQuadrosPorSegundoSemVer = 4;

std::string EsquemaDe(const std::string& endereco) {
  std::string esquema = endereco.substr(0, endereco.find(':'));
  std::transform(esquema.begin(), esquema.end(), esquema.begin(), ::tolower);
  return esquema;
}

// O conteúdo que já está na página ou no próprio endereço, e que o app não serve.
bool DaPropriaPagina(const std::string& esquema) {
  return esquema == "about" || esquema == "blob" || esquema == "data" || esquema == "javascript" ||
         esquema == "chrome-error";
}

bool DeRede(const std::string& esquema) { return esquema == "http" || esquema == "https"; }

// Se a navegação é uma que a página começou, por GET ou POST: não a que o app pediu, nem voltar,
// avançar ou recarregar.
bool NavegacaoDaPagina(CefRefPtr<CefRequest> pedido) {
  const uint32_t transicao = pedido->GetTransitionType();
  const uint32_t pedida = transicao & TT_SOURCE_MASK;
  return pedido->GetResourceType() == RT_MAIN_FRAME && (transicao & TT_DIRECT_LOAD_FLAG) == 0 &&
         (transicao & TT_FORWARD_BACK_FLAG) == 0 && pedida != TT_EXPLICIT && pedida != TT_RELOAD;
}

CefRefPtr<CefListValue> EmLista(const std::vector<Regras>& regras, const char* chave) {
  CefRefPtr<CefListValue> lista = CefListValue::Create();
  for (size_t i = 0; i < regras.size(); i++) {
    CefRefPtr<CefListValue> origens = CefListValue::Create();
    for (size_t j = 0; j < regras[i].origens.size(); j++) {
      origens->SetString(j, regras[i].origens[j]);
    }
    CefRefPtr<CefDictionaryValue> item = CefDictionaryValue::Create();
    item->SetString(chave, regras[i].conteudo);
    item->SetList(protocolo::kOrigens, origens);
    lista->SetDictionary(i, item);
  }
  return lista;
}

// Onde a página atual está no histórico. O que o navegador responde por CanGoBack só muda quando a
// carga para, depois do aviso de que a página terminou.
class LugarNoHistorico : public CefNavigationEntryVisitor {
 public:
  bool Visit(CefRefPtr<CefNavigationEntry>, bool atual, int indice, int total) override {
    if (atual) lados_ = (indice > 0 ? 1 : 0) + (indice < total - 1 ? 2 : 0);
    return !atual;
  }

  int lados() const { return lados_; }

 private:
  int lados_ = 0;

  IMPLEMENT_REFCOUNTING(LugarNoHistorico);
};

host_retangulo EmPixels(const CefRect& r, float escala) {
  const auto pixels = [escala](int pontos) {
    return static_cast<int32_t>(std::lround(static_cast<float>(pontos) * escala));
  };
  return {pixels(r.x), pixels(r.y), pixels(r.x + r.width), pixels(r.y + r.height)};
}

}  // namespace

Pagina::Pagina(int32_t id) : id_(id) {}

Pagina::~Pagina() = default;

void Pagina::Avisar(Tipo tipo, std::vector<std::u16string> textos, int64_t numero, bool marca,
                    int64_t id) const {
  Publicar({tipo, id_, id, numero, marca, std::move(textos)});
}

// ---------------------------------------------------------------- pedidos do app

void Pagina::Dimensionar(int32_t largura, int32_t altura, uint32_t densidade_dpi,
                         int32_t quadros_por_segundo) {
  largura_ = std::max(largura, 1);
  altura_ = std::max(altura, 1);
  quadros_por_segundo_ = quadros_por_segundo;
  const bool outra_densidade = densidade_dpi_ != densidade_dpi;
  densidade_dpi_ = densidade_dpi;
  if (!navegador_) return;
  if (outra_densidade) navegador_->GetHost()->NotifyScreenInfoChanged();
  Ritmar();
  navegador_->GetHost()->WasResized();
}

void Pagina::Ritmar() {
  if (!navegador_) return;
  const bool a_vista = lugar_ && !coberta_;
  navegador_->GetHost()->SetWindowlessFrameRate(a_vista ? quadros_por_segundo_
                                                        : kQuadrosPorSegundoSemVer);
}

void Pagina::Cobrir(bool coberta) {
  coberta_ = coberta;
  Ritmar();
}

void Pagina::PorNoLugar(std::optional<host_lugar_da_pagina> lugar) {
  const bool mudou_de_ritmo = lugar_.has_value() != lugar.has_value();
  lugar_ = lugar;
  if (mudou_de_ritmo) Ritmar();
  host_pagina_arrumar(host_pagina_identificador(camada_.pagina), lugar_ ? &*lugar_ : nullptr);
  ArrumarLista();
}

void Pagina::ArrumarLista() {
  if (!lista_) return;
  const uint64_t id = host_pagina_identificador(lista_->pagina);
  if (!lugar_) {
    host_pagina_arrumar(id, nullptr);
    return;
  }
  host_lugar_da_pagina lugar = *lugar_;
  lugar.fundo = 0;
  const host_retangulo area = EmPixels(area_da_lista_, escala());
  lugar.area = {lugar_->area.esquerda + area.esquerda, lugar_->area.topo + area.topo,
                lugar_->area.esquerda + area.direita, lugar_->area.topo + area.fundo};
  host_pagina_arrumar(id, &lugar);
}

CefRefPtr<CefDictionaryValue> Pagina::ConfiguracaoDaPagina() const {
  CefRefPtr<CefDictionaryValue> dicionario = CefDictionaryValue::Create();
  dicionario->SetInt(protocolo::kVersao, versao_);
  dicionario->SetList(protocolo::kObjetos, EmLista(objetos_, protocolo::kNome));
  dicionario->SetList(protocolo::kScripts, EmLista(scripts_, protocolo::kScript));
  return dicionario;
}

void Pagina::ConfigurarRegras(std::vector<Regras> objetos, std::vector<Regras> scripts) {
  objetos_ = std::move(objetos);
  scripts_ = std::move(scripts);
  versao_++;
  if (!navegador_) return;
  CefRefPtr<CefProcessMessage> mensagem = CefProcessMessage::Create(protocolo::kConfigurar);
  mensagem->GetArgumentList()->SetDictionary(0, ConfiguracaoDaPagina());
  navegador_->GetMainFrame()->SendProcessMessage(PID_RENDERER, mensagem);
}

void Pagina::CriarNavegador(const std::u16string& endereco) {
  CefWindowInfo janela;
  janela.SetAsWindowless(nullptr);
  janela.shared_texture_enabled = 1;
  CefBrowserSettings ajustes;
  ajustes.windowless_frame_rate = quadros_por_segundo_;
  // Transparente: o fundo do WebView é uma cor que o app escolhe, e a camada da página a tem.
  ajustes.background_color = 0;
  ajustes.javascript = ajustes_.javascript ? STATE_ENABLED : STATE_DISABLED;
  ajustes.local_storage = ajustes_.armazenamento ? STATE_ENABLED : STATE_DISABLED;
  ajustes.webgl = STATE_DISABLED;
  versao_na_pagina_ = versao_;
  navegador_ = CefBrowserHost::CreateBrowserSync(janela, this, endereco, ajustes,
                                                 ConfiguracaoDaPagina(), nullptr);
  CHECK(navegador_) << "o CEF não criou o navegador da página";
  inspetor_ = navegador_->GetHost()->AddDevToolsMessageObserver(this);
  Ritmar();
  if (!visivel_) navegador_->GetHost()->WasHidden(true);
  if (foco_) navegador_->GetHost()->SetFocus(true);
  if (!agente_.empty()) DefinirAgente(agente_);
  PreferirEscuro(escuro_);
}

void Pagina::Carregar(std::u16string endereco) {
  if (acabou_) return;
  if (!navegador_) {
    CriarNavegador(endereco);
    return;
  }
  if (versao_na_pagina_ != versao_) {
    carga_ = std::move(endereco);
    return;
  }
  navegador_->GetMainFrame()->LoadURL(endereco);
}

void Pagina::Avaliar(int32_t id, const std::u16string& script) {
  if (acabou_ || !ajustes_.javascript) {
    Avisar(Tipo::kResultado, {u"null"}, 0, false, id);
    return;
  }
  // O WebView do Android tem um documento vazio desde a criação.
  if (!navegador_) CriarNavegador(u"about:blank");
  CefRefPtr<CefProcessMessage> mensagem = CefProcessMessage::Create(protocolo::kAvaliar);
  mensagem->GetArgumentList()->SetInt(0, id);
  mensagem->GetArgumentList()->SetString(1, script);
  navegador_->GetMainFrame()->SendProcessMessage(PID_RENDERER, mensagem);
}

void Pagina::ResponderMensagem(const std::u16string& objeto, const std::u16string& remetente,
                               const std::u16string& texto) {
  if (!navegador_) return;
  // O remetente é "documento quadro", como OnProcessMessageReceived o escreveu.
  const std::string escrito = CefString(remetente).ToString();
  const size_t espaco = escrito.find(' ');
  CefRefPtr<CefFrame> quadro = navegador_->GetFrameByIdentifier(escrito.substr(espaco + 1));
  if (!quadro) return;
  CefRefPtr<CefProcessMessage> mensagem = CefProcessMessage::Create(protocolo::kResponder);
  mensagem->GetArgumentList()->SetInt(0, std::atoi(escrito.substr(0, espaco).c_str()));
  mensagem->GetArgumentList()->SetString(1, objeto);
  mensagem->GetArgumentList()->SetString(2, texto);
  quadro->SendProcessMessage(PID_RENDERER, mensagem);
}

void Pagina::MandarAoInspetor(const std::string& metodo, CefRefPtr<CefDictionaryValue> parametros,
                              int* guardar) {
  if (!navegador_) return;
  const int pedido = ++ultimo_pedido_;
  if (guardar != nullptr) *guardar = pedido;
  // O protocolo do inspetor dentro do processo, sem porta aberta.
  navegador_->GetHost()->ExecuteDevToolsMethod(pedido, metodo, parametros);
}

void Pagina::LimparHistorico() {
  MandarAoInspetor("Page.resetNavigationHistory", nullptr, &limpeza_);
}

void Pagina::DefinirAgente(std::string agente) {
  agente_ = std::move(agente);
  if (!navegador_) return;
  CefRefPtr<CefDictionaryValue> parametros = CefDictionaryValue::Create();
  parametros->SetString("userAgent", agente_);
  MandarAoInspetor("Emulation.setUserAgentOverride", parametros);
}

void Pagina::PreferirEscuro(bool escuro) {
  escuro_ = escuro;
  if (!navegador_) return;
  // Sem isto a página seguiria a aparência do macOS, e não a do app.
  CefRefPtr<CefDictionaryValue> esquema = CefDictionaryValue::Create();
  esquema->SetString("name", "prefers-color-scheme");
  esquema->SetString("value", escuro ? "dark" : "light");
  CefRefPtr<CefListValue> preferencias = CefListValue::Create();
  preferencias->SetDictionary(0, esquema);
  CefRefPtr<CefDictionaryValue> parametros = CefDictionaryValue::Create();
  parametros->SetList("features", preferencias);
  MandarAoInspetor("Emulation.setEmulatedMedia", parametros);
}

void Pagina::Mostrar(bool visivel) {
  visivel_ = visivel;
  if (navegador_) navegador_->GetHost()->WasHidden(!visivel);
}

void Pagina::Focar(bool foco) {
  foco_ = foco;
  if (navegador_) navegador_->GetHost()->SetFocus(foco);
}

void Pagina::Tocar(const Toque& toque) {
  if (!navegador_) return;
  CefTouchEvent evento;
  evento.x = toque.x / escala();
  evento.y = toque.y / escala();
  evento.pointer_type = CEF_POINTER_TYPE_TOUCH;
  switch (toque.acao) {
    case 0:
      evento.type = CEF_TET_PRESSED;
      break;
    case 1:
      evento.type = CEF_TET_RELEASED;
      break;
    case 2:
      evento.type = CEF_TET_MOVED;
      break;
    default:
      evento.type = CEF_TET_CANCELLED;
      break;
  }
  evento.pressure = evento.type == CEF_TET_RELEASED ? 0.0f : 1.0f;
  navegador_->GetHost()->SendTouchEvent(evento);
}

void Pagina::Rolar(float x, float y, float delta_x, float delta_y) {
  if (!navegador_) return;
  CefWheelInputEvent evento;
  evento.x = evento.screen_x = x / escala();
  evento.y = evento.screen_y = y / escala();
  evento.delta_x = delta_x / escala();
  evento.delta_y = delta_y / escala();
  evento.delta_units = CEF_GESTURE_SCROLL_PRECISE_PIXEL;
  navegador_->GetHost()->SendWheelEvent(evento);
}

void Pagina::Teclar(const Tecla& tecla) {
  if (!navegador_) return;
  for (const CefKeyboardInputEvent& evento : EventosDaTecla(tecla)) {
    navegador_->GetHost()->SendKeyboardEvent(evento);
  }
}

void Pagina::Escrever(const std::u16string& texto) {
  if (navegador_) navegador_->GetHost()->ImeCommitText(texto, CefRange::InvalidRange(), 0);
}

void Pagina::Fechar() {
  acabou_ = true;
  PorNoLugar(std::nullopt);
  if (navegador_) {
    navegador_->GetHost()->CloseBrowser(true);
  } else {
    Avisar(Tipo::kFechada);
  }
}

// ---------------------------------------------------------------- mensagens da página

bool Pagina::OnProcessMessageReceived(CefRefPtr<CefBrowser> /*navegador*/,
                                      CefRefPtr<CefFrame> quadro, CefProcessId /*origem*/,
                                      CefRefPtr<CefProcessMessage> mensagem) {
  CEF_REQUIRE_UI_THREAD();
  const std::string nome = mensagem->GetName();
  CefRefPtr<CefListValue> argumentos = mensagem->GetArgumentList();
  if (nome == protocolo::kProcesso) {
    GuardarProcessoDaPagina(argumentos->GetInt(0));
    return true;
  }
  if (nome == protocolo::kConfigurado) {
    versao_na_pagina_ = argumentos->GetInt(0);
    if (carga_ && versao_na_pagina_ == versao_) {
      Carregar(*std::exchange(carga_, std::nullopt));
    }
    return true;
  }
  if (nome == protocolo::kResultado) {
    Avisar(Tipo::kResultado, {argumentos->GetString(1).ToString16()}, 0, false,
           argumentos->GetInt(0));
    return true;
  }
  if (nome == protocolo::kErroDeScript) {
    Avisar(Tipo::kConsole, {argumentos->GetString(0).ToString16(), u""}, LOGSEVERITY_ERROR, false,
           argumentos->GetInt(1));
    return true;
  }
  if (nome == protocolo::kEditor) {
    Avisar(Tipo::kEditor, {}, 0, argumentos->GetBool(0));
    return true;
  }
  if (nome == protocolo::kMensagem) {
    const std::u16string objeto = argumentos->GetString(1).ToString16();
    std::string dita = argumentos->GetString(2);
    // A origem de um documento de rede é a do endereço dele, ou opaca, se ele está isolado; o
    // processo da página não pode dizer outra. A de um documento sem endereço (srcdoc) é a que ele
    // herdou.
    const std::string endereco = quadro->GetURL();
    if (DeRede(EsquemaDe(endereco)) && dita != kOrigemOpaca) dita = OrigemDoEndereco(endereco);
    const auto regra = std::find_if(objetos_.begin(), objetos_.end(),
                                    [&](const Regras& r) { return r.conteudo == objeto; });
    if (regra == objetos_.end()) return true;
    std::vector<std::string> origens;
    for (const std::u16string& origem : regra->origens) {
      origens.push_back(CefString(origem).ToString());
    }
    if (!Aceita(origens, dita)) return true;
    const std::string remetente =
        std::to_string(argumentos->GetInt(0)) + " " + quadro->GetIdentifier().ToString();
    Avisar(Tipo::kMensagem,
           {objeto, CefString(dita).ToString16(), argumentos->GetString(3).ToString16(),
            CefString(remetente).ToString16()},
           0, quadro->IsMain());
    return true;
  }
  return false;
}

// ---------------------------------------------------------------- vida do navegador

void Pagina::OnAfterCreated(CefRefPtr<CefBrowser> navegador) { navegador_ = navegador; }

void Pagina::OnBeforeClose(CefRefPtr<CefBrowser> /*navegador*/) {
  inspetor_ = nullptr;
  navegador_ = nullptr;
  Avisar(Tipo::kFechada);
}

bool Pagina::OnBeforePopup(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int,
                           const CefString& endereco, const CefString&,
                           CefLifeSpanHandler::WindowOpenDisposition, bool gesto,
                           const CefPopupFeatures&, CefWindowInfo&, CefRefPtr<CefClient>&,
                           CefBrowserSettings&, CefRefPtr<CefDictionaryValue>&, bool*) {
  Avisar(Tipo::kJanela, {endereco.ToString16()}, 0, gesto);
  return true;
}

void Pagina::OnRenderProcessTerminated(CefRefPtr<CefBrowser> /*navegador*/, TerminationStatus fim,
                                       int /*codigo*/, const CefString& /*descricao*/) {
  acabou_ = true;
  Avisar(Tipo::kProcessoAcabou, {}, 0, fim != TS_PROCESS_WAS_KILLED);
}

// ---------------------------------------------------------------- desenho

void Pagina::GetViewRect(CefRefPtr<CefBrowser> /*navegador*/, CefRect& retangulo) {
  const auto pontos = [this](int32_t pixels) {
    return std::max(1, static_cast<int>(std::ceil(static_cast<float>(pixels) / escala())));
  };
  retangulo = CefRect(0, 0, pontos(largura_), pontos(altura_));
}

bool Pagina::GetScreenInfo(CefRefPtr<CefBrowser> navegador, CefScreenInfo& tela) {
  CefRect retangulo;
  GetViewRect(navegador, retangulo);
  tela.device_scale_factor = escala();
  tela.depth = 24;
  tela.depth_per_component = 8;
  tela.rect = tela.available_rect = retangulo;
  return true;
}

void Pagina::OnPopupShow(CefRefPtr<CefBrowser> /*navegador*/, bool aberta) {
  if (aberta) {
    lista_.emplace();
  } else {
    lista_.reset();
  }
}

void Pagina::OnPopupSize(CefRefPtr<CefBrowser> /*navegador*/, const CefRect& retangulo) {
  area_da_lista_ = retangulo;
  ArrumarLista();
}

void Pagina::OnPaint(CefRefPtr<CefBrowser>, PaintElementType, const RectList&, const void*, int,
                     int) {
  LOG(FATAL) << "o CEF desenhou na memória da CPU, e não na textura compartilhada";
}

void Pagina::OnAcceleratedPaint(CefRefPtr<CefBrowser> navegador, PaintElementType elemento,
                                const RectList& mudou, const CefAcceleratedPaintInfo& quadro) {
  if (elemento == PET_POPUP && !lista_) return;
  host_retangulo tudo = {INT32_MAX, INT32_MAX, INT32_MIN, INT32_MIN};
  for (const CefRect& r : mudou) {
    tudo = {std::min(tudo.esquerda, r.x), std::min(tudo.topo, r.y),
            std::max(tudo.direita, r.x + r.width), std::max(tudo.fundo, r.y + r.height)};
  }
  const int32_t erro = host_pagina_entregar(elemento == PET_POPUP ? lista_->pagina : camada_.pagina,
                                            quadro.shared_texture_io_surface, tudo, densidade_dpi_);
  if (erro == kPrazoEsgotado) {
    navegador->GetHost()->Invalidate(elemento);
  } else if (erro != 0) {
    LOG(ERROR) << "quadro da página não entregue: errno " << erro;
  }
}

void Pagina::OnScrollOffsetChanged(CefRefPtr<CefBrowser> /*navegador*/, double x, double y) {
  // Já em pixels da tela, ao contrário das outras medidas do CEF.
  rolagem_ = {std::llround(x), std::llround(y)};
  // Uma medição de cada vez: a que volta avisa a última posição.
  if (medicao_ == 0) {
    MandarAoInspetor("Page.getLayoutMetrics", nullptr, &medicao_);
  }
}

void Pagina::OnDevToolsMethodResult(CefRefPtr<CefBrowser> /*navegador*/, int pedido, bool deu_certo,
                                    const void* resultado, size_t tamanho) {
  if (pedido == limpeza_) {
    // O Chromium não avisa, porque não houve carga.
    AvisarHistorico();
    return;
  }
  if (pedido != medicao_ || !rolagem_) return;
  medicao_ = 0;
  const auto [x, y] = *std::exchange(rolagem_, std::nullopt);
  CefRefPtr<CefValue> lido =
      deu_certo ? CefParseJSON(resultado, tamanho, JSON_PARSER_RFC) : nullptr;
  if (!lido) return;
  CefRefPtr<CefDictionaryValue> conteudo = lido->GetDictionary()->GetDictionary("cssContentSize");
  const auto pixels = [&](const char* lado) {
    // O número sem parte fracionária vem como inteiro, que o GetDouble não lê.
    const double pontos =
        conteudo->GetType(lado) == VTYPE_INT ? conteudo->GetInt(lado) : conteudo->GetDouble(lado);
    const std::string numero = std::to_string(std::lround(pontos * escala()));
    return std::u16string(numero.begin(), numero.end());
  };
  Avisar(Tipo::kRolagem, {pixels("width"), pixels("height")}, x, false, y);
}

// Os atalhos de edição, com o Ctrl do Android e dos teclados de PC ou com o Comando do macOS, para
// a tecla que a página não usou. No macOS o Chromium os espera do menu do sistema.
bool Pagina::OnKeyEvent(CefRefPtr<CefBrowser> navegador, const CefKeyEvent& tecla, CefEventHandle) {
  constexpr uint32_t kModificadoras =
      EVENTFLAG_CONTROL_DOWN | EVENTFLAG_ALT_DOWN | EVENTFLAG_COMMAND_DOWN | EVENTFLAG_SHIFT_DOWN;
  if (tecla.type != KEYEVENT_RAWKEYDOWN) return false;
  const uint32_t modificadoras = tecla.modifiers & kModificadoras;
  const bool com_shift = (modificadoras & EVENTFLAG_SHIFT_DOWN) != 0;
  const uint32_t atalho = modificadoras & ~EVENTFLAG_SHIFT_DOWN;
  if (atalho != EVENTFLAG_CONTROL_DOWN && atalho != EVENTFLAG_COMMAND_DOWN) return false;
  CefRefPtr<CefFrame> quadro = navegador->GetFocusedFrame();
  if (!quadro) return false;
  switch (tecla.windows_key_code) {
    case 'A':
      quadro->SelectAll();
      return true;
    case 'C':
      quadro->Copy();
      return true;
    case 'V':
      quadro->Paste();
      return true;
    case 'X':
      quadro->Cut();
      return true;
    case 'Y':
      quadro->Redo();
      return true;
    case 'Z':
      if (com_shift) {
        quadro->Redo();
      } else {
        quadro->Undo();
      }
      return true;
    default:
      return false;
  }
}

// ---------------------------------------------------------------- carga

void Pagina::AvisarHistorico() {
  CefRefPtr<LugarNoHistorico> lugar = new LugarNoHistorico;
  navegador_->GetHost()->GetNavigationEntries(lugar, false);
  Avisar(Tipo::kCarregando, {}, lugar->lados(), navegador_->IsLoading());
}

void Pagina::OnLoadingStateChange(CefRefPtr<CefBrowser> /*navegador*/, bool carregando,
                                  bool /*volta*/, bool /*avanca*/) {
  if (carregando) terminou_ = false;
  // Na criação, o aviso vem antes de o navegador ser da página.
  if (navegador_) AvisarHistorico();
}

void Pagina::OnLoadStart(CefRefPtr<CefBrowser> /*navegador*/, CefRefPtr<CefFrame> quadro,
                         TransitionType transicao) {
  if (!quadro->IsMain()) return;
  recarga_ = (transicao & TT_SOURCE_MASK) == TT_RELOAD;
  titulo_avisado_.reset();
  Avisar(Tipo::kInicio, {quadro->GetURL().ToString16()});
}

void Pagina::OnLoadEnd(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro, int status) {
  // A página de erro de uma carga sobe noutro processo, e pode acabar depois de outra carga já ter
  // tomado o lugar dela.
  if (!quadro->IsMain() || quadro->GetIdentifier() != navegador->GetMainFrame()->GetIdentifier()) {
    return;
  }
  AvisarHistorico();
  // Ao voltar e avançar, o Chromium só avisa o título depois do fim da carga, mas já o tem na
  // entrada do histórico.
  CefRefPtr<CefNavigationEntry> entrada = navegador->GetHost()->GetVisibleNavigationEntry();
  if (entrada && !entrada->GetTitle().empty()) AvisarTitulo(entrada->GetTitle().ToString16());
  // No Android, quem ouve que a página terminou já vê o progresso completo.
  Avisar(Tipo::kProgresso, {}, 100);
  terminou_ = true;
  Avisar(Tipo::kFim, {quadro->GetURL().ToString16()}, status);
}

void Pagina::OnLoadError(CefRefPtr<CefBrowser> /*navegador*/, CefRefPtr<CefFrame> quadro,
                         ErrorCode codigo, const CefString& descricao, const CefString& endereco) {
  // A carga que o app ou a página trocou por outra não é erro.
  if (codigo == ERR_ABORTED) return;
  Avisar(Tipo::kErro, {endereco.ToString16(), descricao.ToString16()}, codigo, quadro->IsMain());
}

void Pagina::OnAddressChange(CefRefPtr<CefBrowser> /*navegador*/, CefRefPtr<CefFrame> quadro,
                             const CefString& endereco) {
  if (!quadro->IsMain()) return;
  AvisarHistorico();
  Avisar(Tipo::kEndereco, {endereco.ToString16()}, 0, recarga_);
}

void Pagina::OnTitleChange(CefRefPtr<CefBrowser> /*navegador*/, const CefString& titulo) {
  AvisarTitulo(titulo.ToString16());
}

void Pagina::AvisarTitulo(const std::u16string& titulo) {
  if (titulo_avisado_ == titulo) return;
  titulo_avisado_ = titulo;
  Avisar(Tipo::kTitulo, {titulo});
}

void Pagina::OnLoadingProgressChange(CefRefPtr<CefBrowser> /*navegador*/, double progresso) {
  if (!terminou_) Avisar(Tipo::kProgresso, {}, std::lround(progresso * 100));
}

bool Pagina::OnConsoleMessage(CefRefPtr<CefBrowser> /*navegador*/, cef_log_severity_t gravidade,
                              const CefString& mensagem, const CefString& fonte, int linha) {
  Avisar(Tipo::kConsole, {mensagem.ToString16(), fonte.ToString16()}, gravidade, false, linha);
  return true;
}

// ---------------------------------------------------------------- navegação e recursos

bool Pagina::OnBeforeBrowse(CefRefPtr<CefBrowser> /*navegador*/, CefRefPtr<CefFrame> quadro,
                            CefRefPtr<CefRequest> pedido, bool gesto, bool /*redirecionada*/) {
  const std::string endereco = pedido->GetURL();
  const std::string esquema = EsquemaDe(endereco);
  if (!DeRede(esquema) && esquema != "file" && !DaPropriaPagina(esquema)) {
    std::vector<std::u16string> textos = CabecalhosDoPedido(pedido);
    textos.insert(textos.begin(),
                  {pedido->GetURL().ToString16(), pedido->GetMethod().ToString16()});
    Avisar(Tipo::kNavegacao, std::move(textos), gesto ? 1 : 0, quadro->IsMain());
    return true;
  }
  // A navegação que o app recusou não chega a virar requisição, e o gesto dela não vale para a
  // próxima.
  std::lock_guard guarda(trava_dos_gestos_);
  if (gesto) {
    gestos_.insert(endereco);
  } else {
    gestos_.erase(endereco);
  }
  return false;
}

bool Pagina::TirarGesto(const std::string& endereco) {
  std::lock_guard guarda(trava_dos_gestos_);
  return gestos_.erase(endereco) != 0;
}

CefRefPtr<CefResourceRequestHandler> Pagina::GetResourceRequestHandler(CefRefPtr<CefBrowser>,
                                                                       CefRefPtr<CefFrame>,
                                                                       CefRefPtr<CefRequest>, bool,
                                                                       bool, const CefString&,
                                                                       bool& sem_padrao) {
  sem_padrao = true;
  return this;
}

CefResourceRequestHandler::ReturnValue Pagina::OnBeforeResourceLoad(
    CefRefPtr<CefBrowser> /*navegador*/, CefRefPtr<CefFrame> /*quadro*/,
    CefRefPtr<CefRequest> pedido, CefRefPtr<CefCallback> continuar) {
  // O app só decide a navegação que a página começou, e não o envio de um formulário por POST.
  if (!NavegacaoDaPagina(pedido) || pedido->GetMethod() == "POST") return RV_CONTINUE;
  const std::string endereco = pedido->GetURL();
  bool gesto = false;
  {
    // Fica para a requisição, que diz o mesmo.
    std::lock_guard guarda(trava_dos_gestos_);
    gesto = gestos_.contains(endereco);
  }
  std::vector<std::u16string> textos = CabecalhosDoPedido(pedido);
  textos.insert(textos.begin(), {pedido->GetURL().ToString16(), pedido->GetMethod().ToString16()});
  Avisar(Tipo::kNavegacao, std::move(textos), gesto ? 1 : 0, true, GuardarNavegacao(continuar));
  return RV_CONTINUE_ASYNC;
}

CefRefPtr<CefResourceHandler> Pagina::GetResourceHandler(CefRefPtr<CefBrowser> /*navegador*/,
                                                         CefRefPtr<CefFrame> /*quadro*/,
                                                         CefRefPtr<CefRequest> pedido) {
  const std::string endereco = pedido->GetURL();
  if (DaPropriaPagina(EsquemaDe(endereco))) return nullptr;
  const bool principal = pedido->GetResourceType() == RT_MAIN_FRAME;
  return new Requisicao(id_, principal, TirarGesto(endereco), NavegacaoDaPagina(pedido));
}

void Pagina::OnResourceLoadComplete(CefRefPtr<CefBrowser> /*navegador*/,
                                    CefRefPtr<CefFrame> /*quadro*/, CefRefPtr<CefRequest> pedido,
                                    CefRefPtr<CefResponse> resposta, URLRequestStatus fim,
                                    int64_t /*tamanho*/) {
  // A do documento principal vem por OnLoadError.
  if (fim != UR_FAILED || pedido->GetResourceType() == RT_MAIN_FRAME) return;
  const cef_errorcode_t codigo = resposta ? resposta->GetError() : ERR_FAILED;
  if (codigo == ERR_ABORTED) return;
  Avisar(Tipo::kErro, {pedido->GetURL().ToString16(), u""}, codigo, false);
}

void Pagina::OnProtocolExecution(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest>,
                                 bool& pelo_sistema) {
  pelo_sistema = false;
}

// ---------------------------------------------------------------- o que não abre nada do macOS

void Pagina::OnBeforeContextMenu(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                                 CefRefPtr<CefContextMenuParams>, CefRefPtr<CefMenuModel> menu) {
  menu->Clear();
}

bool Pagina::OnJSDialog(CefRefPtr<CefBrowser>, const CefString&, JSDialogType, const CefString&,
                        const CefString&, CefRefPtr<CefJSDialogCallback>, bool& calar) {
  LOG(ERROR) << "WebChromeClient.onJsAlert, onJsConfirm e onJsPrompt não são atendidos: a página "
                "recebe a recusa";
  calar = true;
  return false;
}

bool Pagina::OnBeforeUnloadDialog(CefRefPtr<CefBrowser>, const CefString&, bool,
                                  CefRefPtr<CefJSDialogCallback> continuar) {
  // A carga nova é do app, e a página não a segura.
  continuar->Continue(true, CefString());
  return true;
}

bool Pagina::OnFileDialog(CefRefPtr<CefBrowser>, FileDialogMode, const CefString&, const CefString&,
                          const std::vector<CefString>&, const std::vector<CefString>&,
                          const std::vector<CefString>&,
                          CefRefPtr<CefFileDialogCallback> continuar) {
  LOG(ERROR) << "WebChromeClient.onShowFileChooser não é atendido: a página recebe a recusa";
  continuar->Cancel();
  return true;
}

bool Pagina::OnBeforeDownload(CefRefPtr<CefBrowser>, CefRefPtr<CefDownloadItem> item,
                              const CefString&, CefRefPtr<CefBeforeDownloadCallback>) {
  Avisar(Tipo::kDownload,
         {item->GetURL().ToString16(), item->GetContentDisposition().ToString16(),
          item->GetMimeType().ToString16()},
         item->GetTotalBytes());
  // Sem continuar, o download não grava nada; OnDownloadUpdated o cancela.
  return true;
}

void Pagina::OnDownloadUpdated(CefRefPtr<CefBrowser>, CefRefPtr<CefDownloadItem> item,
                               CefRefPtr<CefDownloadItemCallback> continuar) {
  if (item->IsInProgress()) continuar->Cancel();
}

bool Pagina::OnRequestMediaAccessPermission(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                                            const CefString&, uint32_t,
                                            CefRefPtr<CefMediaAccessCallback> continuar) {
  continuar->Cancel();
  return true;
}

bool Pagina::OnShowPermissionPrompt(CefRefPtr<CefBrowser>, uint64_t, const CefString&, uint32_t,
                                    CefRefPtr<CefPermissionPromptCallback> continuar) {
  continuar->Continue(CEF_PERMISSION_RESULT_DENY);
  return true;
}

}  // namespace webview
