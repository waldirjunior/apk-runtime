// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Uma página: o navegador do CEF dela, o que ele avisa e a camada dela na janela. Tudo roda na
// thread do CEF, que é a principal do processo, menos o que o CEF chama na de rede.

#ifndef GLUE_CEF_PAGINA_H_
#define GLUE_CEF_PAGINA_H_

#include <functional>
#include <mutex>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "include/cef_client.h"
#include "include/cef_devtools_message_observer.h"
#include "motor.h"

namespace webview {

class Pagina : public CefClient,
               public CefDialogHandler,
               public CefDisplayHandler,
               public CefDownloadHandler,
               public CefContextMenuHandler,
               public CefDevToolsMessageObserver,
               public CefJSDialogHandler,
               public CefKeyboardHandler,
               public CefLifeSpanHandler,
               public CefLoadHandler,
               public CefPermissionHandler,
               public CefRenderHandler,
               public CefRequestHandler,
               public CefResourceRequestHandler {
 public:
  explicit Pagina(int32_t id);
  ~Pagina() override;

  void Ajustar(const Ajustes& ajustes) { ajustes_ = ajustes; }
  void Dimensionar(int32_t largura, int32_t altura, uint32_t densidade_dpi,
                   int32_t quadros_por_segundo);
  void PorNoLugar(std::optional<host_lugar_da_pagina> lugar);
  void ConfigurarRegras(std::vector<Regras> objetos, std::vector<Regras> scripts);
  void Carregar(std::u16string endereco);
  void Avaliar(int32_t id, const std::u16string& script);
  void ResponderMensagem(const std::u16string& objeto, const std::u16string& remetente,
                         const std::u16string& texto);
  // O id do pedido vai para guardar antes de ele sair: há resposta que chega dentro da chamada.
  void MandarAoInspetor(const std::string& metodo, CefRefPtr<CefDictionaryValue> parametros,
                        int* guardar = nullptr);
  void LimparHistorico();
  // Conta ao app para que lados o histórico vai agora.
  void AvisarHistorico();
  // Conta o título do documento, uma vez cada um.
  void AvisarTitulo(const std::u16string& titulo);
  void DefinirAgente(std::string agente);
  void PreferirEscuro(bool escuro);
  void Mostrar(bool visivel);
  void Cobrir(bool coberta);
  void Focar(bool foco);
  void Tocar(const Toque& toque);
  void Rolar(float x, float y, float delta_x, float delta_y);
  void Teclar(const Tecla& tecla);
  void Escrever(const std::u16string& texto);
  void Fechar();

  // Nulo antes da primeira carga e depois do fim da página.
  CefRefPtr<CefBrowser> navegador() const { return navegador_; }

  CefRefPtr<CefContextMenuHandler> GetContextMenuHandler() override { return this; }
  CefRefPtr<CefDialogHandler> GetDialogHandler() override { return this; }
  CefRefPtr<CefDisplayHandler> GetDisplayHandler() override { return this; }
  CefRefPtr<CefDownloadHandler> GetDownloadHandler() override { return this; }
  CefRefPtr<CefJSDialogHandler> GetJSDialogHandler() override { return this; }
  CefRefPtr<CefKeyboardHandler> GetKeyboardHandler() override { return this; }
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefPermissionHandler> GetPermissionHandler() override { return this; }
  CefRefPtr<CefRenderHandler> GetRenderHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }
  bool OnProcessMessageReceived(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                                CefProcessId origem,
                                CefRefPtr<CefProcessMessage> mensagem) override;

  void OnAfterCreated(CefRefPtr<CefBrowser> navegador) override;
  void OnBeforeClose(CefRefPtr<CefBrowser> navegador) override;
  bool OnBeforePopup(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro, int janela,
                     const CefString& endereco, const CefString& nome,
                     CefLifeSpanHandler::WindowOpenDisposition disposicao, bool gesto,
                     const CefPopupFeatures& detalhes, CefWindowInfo& informacao,
                     CefRefPtr<CefClient>& cliente, CefBrowserSettings& ajustes,
                     CefRefPtr<CefDictionaryValue>& extra, bool* sem_acesso) override;

  void GetViewRect(CefRefPtr<CefBrowser> navegador, CefRect& retangulo) override;
  bool GetScreenInfo(CefRefPtr<CefBrowser> navegador, CefScreenInfo& tela) override;
  void OnPopupShow(CefRefPtr<CefBrowser> navegador, bool aberta) override;
  void OnPopupSize(CefRefPtr<CefBrowser> navegador, const CefRect& retangulo) override;
  void OnPaint(CefRefPtr<CefBrowser> navegador, PaintElementType elemento, const RectList& mudou,
               const void* pixels, int largura, int altura) override;
  void OnAcceleratedPaint(CefRefPtr<CefBrowser> navegador, PaintElementType elemento,
                          const RectList& mudou, const CefAcceleratedPaintInfo& quadro) override;
  void OnScrollOffsetChanged(CefRefPtr<CefBrowser> navegador, double x, double y) override;
  void OnDevToolsMethodResult(CefRefPtr<CefBrowser> navegador, int pedido, bool deu_certo,
                              const void* resultado, size_t tamanho) override;

  bool OnKeyEvent(CefRefPtr<CefBrowser> navegador, const CefKeyEvent& tecla,
                  CefEventHandle do_sistema) override;

  void OnLoadingStateChange(CefRefPtr<CefBrowser> navegador, bool carregando, bool volta,
                            bool avanca) override;
  void OnLoadStart(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                   TransitionType transicao) override;
  void OnLoadEnd(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro, int status) override;
  void OnLoadError(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro, ErrorCode codigo,
                   const CefString& descricao, const CefString& endereco) override;
  void OnAddressChange(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                       const CefString& endereco) override;
  void OnTitleChange(CefRefPtr<CefBrowser> navegador, const CefString& titulo) override;
  void OnLoadingProgressChange(CefRefPtr<CefBrowser> navegador, double progresso) override;
  bool OnConsoleMessage(CefRefPtr<CefBrowser> navegador, cef_log_severity_t gravidade,
                        const CefString& mensagem, const CefString& fonte, int linha) override;

  bool OnBeforeBrowse(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                      CefRefPtr<CefRequest> pedido, bool gesto, bool redirecionada) override;
  CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(
      CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro, CefRefPtr<CefRequest> pedido,
      bool navegacao, bool download, const CefString& iniciador, bool& sem_padrao) override;
  void OnRenderProcessTerminated(CefRefPtr<CefBrowser> navegador, TerminationStatus fim, int codigo,
                                 const CefString& descricao) override;
  ReturnValue OnBeforeResourceLoad(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                                   CefRefPtr<CefRequest> pedido,
                                   CefRefPtr<CefCallback> continuar) override;
  CefRefPtr<CefResourceHandler> GetResourceHandler(CefRefPtr<CefBrowser> navegador,
                                                   CefRefPtr<CefFrame> quadro,
                                                   CefRefPtr<CefRequest> pedido) override;
  void OnResourceLoadComplete(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                              CefRefPtr<CefRequest> pedido, CefRefPtr<CefResponse> resposta,
                              URLRequestStatus fim, int64_t tamanho) override;
  void OnProtocolExecution(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                           CefRefPtr<CefRequest> pedido, bool& pelo_sistema) override;

  void OnBeforeContextMenu(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                           CefRefPtr<CefContextMenuParams> onde,
                           CefRefPtr<CefMenuModel> menu) override;
  bool OnJSDialog(CefRefPtr<CefBrowser> navegador, const CefString& origem, JSDialogType tipo,
                  const CefString& texto, const CefString& sugestao,
                  CefRefPtr<CefJSDialogCallback> continuar, bool& calar) override;
  bool OnBeforeUnloadDialog(CefRefPtr<CefBrowser> navegador, const CefString& texto, bool recarga,
                            CefRefPtr<CefJSDialogCallback> continuar) override;
  bool OnFileDialog(CefRefPtr<CefBrowser> navegador, FileDialogMode modo, const CefString& titulo,
                    const CefString& caminho, const std::vector<CefString>& filtros,
                    const std::vector<CefString>& extensoes,
                    const std::vector<CefString>& descricoes,
                    CefRefPtr<CefFileDialogCallback> continuar) override;
  bool OnBeforeDownload(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefDownloadItem> item,
                        const CefString& nome,
                        CefRefPtr<CefBeforeDownloadCallback> continuar) override;
  void OnDownloadUpdated(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefDownloadItem> item,
                         CefRefPtr<CefDownloadItemCallback> continuar) override;
  bool OnRequestMediaAccessPermission(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                                      const CefString& origem, uint32_t pedidas,
                                      CefRefPtr<CefMediaAccessCallback> continuar) override;
  bool OnShowPermissionPrompt(CefRefPtr<CefBrowser> navegador, uint64_t pedido,
                              const CefString& origem, uint32_t pedidas,
                              CefRefPtr<CefPermissionPromptCallback> continuar) override;

 private:
  // A página, ou a lista que um <select> dela abre por cima.
  struct Camada {
    Camada() : pagina(host_pagina_criar()) {}
    ~Camada() { host_pagina_destruir(pagina); }
    host_pagina* const pagina;
  };

  void Avisar(Tipo tipo, std::vector<std::u16string> textos = {}, int64_t numero = 0,
              bool marca = false, int64_t id = 0) const;
  void CriarNavegador(const std::u16string& endereco);
  CefRefPtr<CefDictionaryValue> ConfiguracaoDaPagina() const;
  float escala() const { return static_cast<float>(densidade_dpi_) / 160.0f; }
  // Os quadros por segundo da página agora: os da tela, ou poucos, se ninguém a vê.
  void Ritmar();
  void ArrumarLista();
  bool TirarGesto(const std::string& endereco);

  const int32_t id_;
  CefRefPtr<CefBrowser> navegador_;
  bool acabou_ = false;
  Ajustes ajustes_;
  std::string agente_;
  bool escuro_ = false;
  int32_t largura_ = 1;
  int32_t altura_ = 1;
  uint32_t densidade_dpi_ = 160;
  int32_t quadros_por_segundo_ = 60;
  bool visivel_ = true;
  bool coberta_ = false;
  bool foco_ = false;
  bool recarga_ = false;

  std::vector<Regras> objetos_;
  std::vector<Regras> scripts_;
  int versao_ = 0;
  int versao_na_pagina_ = 0;
  // A carga que espera a página receber as regras novas.
  std::optional<std::u16string> carga_;

  Camada camada_;
  std::optional<Camada> lista_;
  CefRect area_da_lista_;
  std::optional<host_lugar_da_pagina> lugar_;

  CefRefPtr<CefRegistration> inspetor_;
  // A rolagem que falta avisar, e o pedido do tamanho do que rola, que vai no mesmo aviso.
  std::optional<std::pair<int64_t, int64_t>> rolagem_;
  // O documento principal terminou, e o progresso dele já foi a 100.
  bool terminou_ = false;
  std::optional<std::u16string> titulo_avisado_;
  int ultimo_pedido_ = 0;
  int medicao_ = 0;
  int limpeza_ = 0;

  // Os endereços que a página está navegando por um gesto do usuário; lido na thread de rede.
  std::mutex trava_dos_gestos_;
  std::set<std::string> gestos_;

  IMPLEMENT_REFCOUNTING(Pagina);
};

// Guarda o que a navegação espera e devolve o id dela.
int64_t GuardarNavegacao(CefRefPtr<CefCallback> continuar);
// O processo de uma página, que o motor encerra se não desligar a tempo.
void GuardarProcessoDaPagina(int32_t processo);

}  // namespace webview

#endif  // GLUE_CEF_PAGINA_H_
