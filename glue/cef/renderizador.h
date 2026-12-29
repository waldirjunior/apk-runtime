// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O lado da página, no processo auxiliar: põe em cada documento, antes de qualquer script dele, os
// objetos de mensagem e os scripts de início que o app pediu para aquela origem.

#ifndef GLUE_CEF_RENDERIZADOR_H_
#define GLUE_CEF_RENDERIZADOR_H_

#include <map>
#include <string>
#include <vector>

#include "include/cef_app.h"
#include "include/cef_render_process_handler.h"

namespace webview {

class Renderizador : public CefApp, public CefRenderProcessHandler, public CefLoadHandler {
 public:
  CefRefPtr<CefRenderProcessHandler> GetRenderProcessHandler() override { return this; }
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }

  void OnBrowserCreated(CefRefPtr<CefBrowser> navegador,
                        CefRefPtr<CefDictionaryValue> configuracao) override;
  void OnBrowserDestroyed(CefRefPtr<CefBrowser> navegador) override;
  void OnContextCreated(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                        CefRefPtr<CefV8Context> contexto) override;
  void OnContextReleased(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                         CefRefPtr<CefV8Context> contexto) override;
  void OnLoadStart(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                   TransitionType transicao) override;
  void OnFocusedNodeChanged(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                            CefRefPtr<CefDOMNode> elemento) override;
  bool OnProcessMessageReceived(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                                CefProcessId origem,
                                CefRefPtr<CefProcessMessage> mensagem) override;

 private:
  struct Objeto {
    std::string nome;
    std::vector<std::string> origens;
  };
  struct ScriptDeInicio {
    std::string script;
    std::vector<std::string> origens;
  };
  struct Configuracao {
    int versao = 0;
    // As visões vivas do navegador neste processo: numa troca de origem, a nova nasce antes de a
    // antiga acabar.
    int visoes = 0;
    std::vector<Objeto> objetos;
    std::vector<ScriptDeInicio> scripts;
  };
  // Um documento vivo: o contexto do script dele e a função que entrega um texto a cada objeto.
  struct Documento {
    CefRefPtr<CefV8Context> contexto;
    CefRefPtr<CefV8Value> para_json;
    std::map<std::string, CefRefPtr<CefV8Value>> entregas;
  };

  static Configuracao Ler(CefRefPtr<CefDictionaryValue> dicionario);
  void PorObjeto(int id, Documento* documento, CefRefPtr<CefFrame> quadro,
                 const std::string& origem, const std::string& nome);
  static std::string Avaliar(CefRefPtr<CefFrame> quadro, const CefString& script,
                             const std::map<int, Documento>& documentos);
  static void Entregar(const Documento& documento, const std::string& nome, const CefString& texto);

  std::map<int, Configuracao> configuracoes_;
  std::map<int, Documento> documentos_;
  int proximo_documento_ = 1;
  bool disse_o_processo_ = false;

  IMPLEMENT_REFCOUNTING(Renderizador);
};

}  // namespace webview

#endif  // GLUE_CEF_RENDERIZADOR_H_
