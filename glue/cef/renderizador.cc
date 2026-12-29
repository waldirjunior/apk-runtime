// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "renderizador.h"

#include <unistd.h>

#include <utility>

#include "include/cef_dom.h"
#include "include/wrapper/cef_helpers.h"
#include "origens.h"
#include "protocolo.h"

namespace webview {
namespace {

// O objeto que a página vê, com a forma do que o WebView do Android põe: postMessage, onmessage e
// os ouvintes de "message". Recebe a função nativa que envia o texto e devolve a que entrega uma
// resposta.
constexpr char kObjetoDeMensagem[] = R"js((function (nome, enviar) {
  const ouvintes = new Set();
  const Evento = MessageEvent;
  let aoReceber = null;
  const objeto = {
    postMessage(texto) {
      if (typeof texto !== 'string') {
        throw new TypeError(nome + '.postMessage aceita só texto');
      }
      enviar(texto);
    },
    addEventListener(tipo, ouvinte) {
      if (tipo === 'message' && ouvinte) ouvintes.add(ouvinte);
    },
    removeEventListener(tipo, ouvinte) {
      if (tipo === 'message') ouvintes.delete(ouvinte);
    },
    get onmessage() {
      return aoReceber;
    },
    set onmessage(ouvinte) {
      aoReceber = typeof ouvinte === 'function' ? ouvinte : null;
    },
  };
  Object.defineProperty(globalThis, nome, {
    value: objeto, configurable: true, enumerable: false, writable: true,
  });
  return function (texto) {
    const evento = new Evento('message', {data: texto});
    const todos = aoReceber ? [aoReceber, ...ouvintes] : [...ouvintes];
    for (const ouvinte of todos) {
      try {
        if (typeof ouvinte === 'function') ouvinte.call(objeto, evento);
        else ouvinte.handleEvent(evento);
      } catch (erro) {
        reportError(erro);
      }
    }
  };
}))js";

// A conversão do resultado de um script para JSON, guardada antes de a página poder trocar a
// função. O que não vira JSON (undefined, função, objeto circular) é null, como no WebView do
// Android.
constexpr char kParaJson[] = R"js((function () {
  const texto = JSON.stringify;
  return function (valor) {
    try {
      return texto(valor) ?? 'null';
    } catch (erro) {
      return 'null';
    }
  };
})())js";

class Envio : public CefV8Handler {
 public:
  Envio(CefRefPtr<CefFrame> quadro, int documento, std::string nome, std::string origem)
      : quadro_(std::move(quadro)),
        documento_(documento),
        nome_(std::move(nome)),
        origem_(std::move(origem)) {}

  bool Execute(const CefString& /*nome*/, CefRefPtr<CefV8Value> /*objeto*/,
               const CefV8ValueList& argumentos, CefRefPtr<CefV8Value>& /*retorno*/,
               CefString& /*excecao*/) override {
    if (!quadro_->IsValid()) return true;
    CefRefPtr<CefProcessMessage> mensagem = CefProcessMessage::Create(protocolo::kMensagem);
    CefRefPtr<CefListValue> lista = mensagem->GetArgumentList();
    lista->SetInt(0, documento_);
    lista->SetString(1, nome_);
    lista->SetString(2, origem_);
    lista->SetString(3, argumentos[0]->GetStringValue());
    quadro_->SendProcessMessage(PID_BROWSER, mensagem);
    return true;
  }

 private:
  CefRefPtr<CefFrame> quadro_;
  const int documento_;
  const std::string nome_;
  const std::string origem_;

  IMPLEMENT_REFCOUNTING(Envio);
};

std::vector<std::string> LerOrigens(CefRefPtr<CefDictionaryValue> item) {
  std::vector<std::string> origens;
  CefRefPtr<CefListValue> lista = item->GetList(protocolo::kOrigens);
  for (size_t i = 0; i < lista->GetSize(); i++) origens.push_back(lista->GetString(i));
  return origens;
}

// Roda o script no contexto já aberto. Falso se ele não compila ou lança exceção, que vai ao app: o
// texto dela pode ter o que está na página, e não fica no log do motor.
bool Rodar(CefRefPtr<CefFrame> quadro, CefRefPtr<CefV8Context> contexto, const CefString& script,
           CefRefPtr<CefV8Value>* resultado) {
  CefRefPtr<CefV8Exception> excecao;
  if (contexto->Eval(script, CefString(), 1, *resultado, excecao)) return true;
  if (excecao && quadro->IsValid()) {
    CefRefPtr<CefProcessMessage> mensagem = CefProcessMessage::Create(protocolo::kErroDeScript);
    mensagem->GetArgumentList()->SetString(0, excecao->GetMessage());
    mensagem->GetArgumentList()->SetInt(1, excecao->GetLineNumber());
    quadro->SendProcessMessage(PID_BROWSER, mensagem);
  }
  return false;
}

}  // namespace

Renderizador::Configuracao Renderizador::Ler(CefRefPtr<CefDictionaryValue> dicionario) {
  Configuracao configuracao;
  configuracao.versao = dicionario->GetInt(protocolo::kVersao);
  CefRefPtr<CefListValue> objetos = dicionario->GetList(protocolo::kObjetos);
  for (size_t i = 0; i < objetos->GetSize(); i++) {
    CefRefPtr<CefDictionaryValue> item = objetos->GetDictionary(i);
    configuracao.objetos.push_back({item->GetString(protocolo::kNome), LerOrigens(item)});
  }
  CefRefPtr<CefListValue> scripts = dicionario->GetList(protocolo::kScripts);
  for (size_t i = 0; i < scripts->GetSize(); i++) {
    CefRefPtr<CefDictionaryValue> item = scripts->GetDictionary(i);
    configuracao.scripts.push_back({item->GetString(protocolo::kScript), LerOrigens(item)});
  }
  return configuracao;
}

void Renderizador::OnBrowserCreated(CefRefPtr<CefBrowser> navegador,
                                    CefRefPtr<CefDictionaryValue> configuracao) {
  CEF_REQUIRE_RENDERER_THREAD();
  // A que vem aqui é sempre a da criação do navegador; a mudança que o app fez depois vale sobre
  // ela.
  Configuracao& atual = configuracoes_[navegador->GetIdentifier()];
  const int visoes = atual.visoes + 1;
  if (configuracao && (visoes == 1 || configuracao->GetInt(protocolo::kVersao) > atual.versao)) {
    atual = Ler(configuracao);
  }
  atual.visoes = visoes;
}

void Renderizador::OnBrowserDestroyed(CefRefPtr<CefBrowser> navegador) {
  const auto atual = configuracoes_.find(navegador->GetIdentifier());
  if (atual != configuracoes_.end() && --atual->second.visoes == 0) configuracoes_.erase(atual);
}

void Renderizador::OnLoadStart(CefRefPtr<CefBrowser> /*navegador*/, CefRefPtr<CefFrame> quadro,
                               TransitionType /*transicao*/) {
  // Um documento sem script nenhum só ganha contexto se alguém pedir, e o script de início do app
  // roda nele também.
  quadro->GetV8Context();
}

void Renderizador::OnContextCreated(CefRefPtr<CefBrowser> navegador, CefRefPtr<CefFrame> quadro,
                                    CefRefPtr<CefV8Context> contexto) {
  CEF_REQUIRE_RENDERER_THREAD();
  const auto encontrada = configuracoes_.find(navegador->GetIdentifier());
  if (encontrada == configuracoes_.end()) return;
  if (!std::exchange(disse_o_processo_, true)) {
    CefRefPtr<CefProcessMessage> mensagem = CefProcessMessage::Create(protocolo::kProcesso);
    mensagem->GetArgumentList()->SetInt(0, getpid());
    quadro->SendProcessMessage(PID_BROWSER, mensagem);
  }
  // Cópia: um script de início pode levar a outra configuração.
  const Configuracao configuracao = encontrada->second;
  const int id = proximo_documento_++;
  Documento documento;
  documento.contexto = contexto;
  if (!Rodar(quadro, contexto, kParaJson, &documento.para_json)) return;
  const std::string origem = contexto->GetGlobal()->GetValue("origin")->GetStringValue();
  for (const Objeto& objeto : configuracao.objetos) {
    if (Aceita(objeto.origens, origem)) PorObjeto(id, &documento, quadro, origem, objeto.nome);
  }
  documentos_[id] = std::move(documento);
  for (const ScriptDeInicio& inicio : configuracao.scripts) {
    CefRefPtr<CefV8Value> resultado;
    if (Aceita(inicio.origens, origem)) Rodar(quadro, contexto, inicio.script, &resultado);
  }
}

void Renderizador::PorObjeto(int id, Documento* documento, CefRefPtr<CefFrame> quadro,
                             const std::string& origem, const std::string& nome) {
  CefRefPtr<CefV8Value> por;
  if (!Rodar(quadro, documento->contexto, kObjetoDeMensagem, &por)) return;
  CefRefPtr<CefV8Value> enviar =
      CefV8Value::CreateFunction("enviar", new Envio(quadro, id, nome, origem));
  CefRefPtr<CefV8Value> entrega =
      por->ExecuteFunction(nullptr, {CefV8Value::CreateString(nome), enviar});
  if (entrega && entrega->IsFunction()) documento->entregas[nome] = entrega;
}

void Renderizador::OnContextReleased(CefRefPtr<CefBrowser> /*navegador*/,
                                     CefRefPtr<CefFrame> /*quadro*/,
                                     CefRefPtr<CefV8Context> contexto) {
  std::erase_if(documentos_,
                [&](const auto& par) { return par.second.contexto->IsSame(contexto); });
}

void Renderizador::OnFocusedNodeChanged(CefRefPtr<CefBrowser> navegador,
                                        CefRefPtr<CefFrame> /*quadro*/,
                                        CefRefPtr<CefDOMNode> elemento) {
  CefRefPtr<CefProcessMessage> mensagem = CefProcessMessage::Create(protocolo::kEditor);
  mensagem->GetArgumentList()->SetBool(0, elemento && elemento->IsEditable());
  navegador->GetMainFrame()->SendProcessMessage(PID_BROWSER, mensagem);
}

bool Renderizador::OnProcessMessageReceived(CefRefPtr<CefBrowser> navegador,
                                            CefRefPtr<CefFrame> quadro, CefProcessId /*origem*/,
                                            CefRefPtr<CefProcessMessage> mensagem) {
  CEF_REQUIRE_RENDERER_THREAD();
  const std::string nome = mensagem->GetName();
  CefRefPtr<CefListValue> argumentos = mensagem->GetArgumentList();
  if (nome == protocolo::kConfigurar) {
    Configuracao& atual = configuracoes_[navegador->GetIdentifier()];
    const int visoes = atual.visoes;
    atual = Ler(argumentos->GetDictionary(0));
    atual.visoes = visoes;
    CefRefPtr<CefProcessMessage> recebida = CefProcessMessage::Create(protocolo::kConfigurado);
    recebida->GetArgumentList()->SetInt(0, atual.versao);
    quadro->SendProcessMessage(PID_BROWSER, recebida);
    return true;
  }
  if (nome == protocolo::kAvaliar) {
    const std::string resultado = Avaliar(quadro, argumentos->GetString(1), documentos_);
    CefRefPtr<CefProcessMessage> resposta = CefProcessMessage::Create(protocolo::kResultado);
    resposta->GetArgumentList()->SetInt(0, argumentos->GetInt(0));
    resposta->GetArgumentList()->SetString(1, resultado);
    quadro->SendProcessMessage(PID_BROWSER, resposta);
    return true;
  }
  if (nome == protocolo::kResponder) {
    // A resposta a um documento que a página já trocou se perde, como no Android.
    const auto documento = documentos_.find(argumentos->GetInt(0));
    if (documento != documentos_.end()) {
      Entregar(documento->second, argumentos->GetString(1), argumentos->GetString(2));
    }
    return true;
  }
  return false;
}

std::string Renderizador::Avaliar(CefRefPtr<CefFrame> quadro, const CefString& script,
                                  const std::map<int, Documento>& documentos) {
  CefRefPtr<CefV8Context> contexto = quadro->GetV8Context();
  if (!contexto || !contexto->Enter()) return "null";
  std::string json = "null";
  CefRefPtr<CefV8Value> resultado;
  if (Rodar(quadro, contexto, script, &resultado)) {
    for (const auto& [id, documento] : documentos) {
      if (!documento.contexto->IsSame(contexto)) continue;
      CefRefPtr<CefV8Value> texto = documento.para_json->ExecuteFunction(nullptr, {resultado});
      if (texto && texto->IsString()) json = texto->GetStringValue();
    }
  }
  contexto->Exit();
  return json;
}

void Renderizador::Entregar(const Documento& documento, const std::string& nome,
                            const CefString& texto) {
  const auto entrega = documento.entregas.find(nome);
  if (entrega == documento.entregas.end() || !documento.contexto->Enter()) return;
  entrega->second->ExecuteFunction(nullptr, {CefV8Value::CreateString(texto)});
  documento.contexto->Exit();
}

}  // namespace webview
