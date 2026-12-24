// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "cookies.h"

#include "include/cef_cookie.h"
#include "motor.h"
#include "requisicoes.h"

namespace webview {
namespace {

// O CEF não avisa quando não há nenhum cookie: o fim é a visita ser solta.
class Visita : public CefCookieVisitor {
 public:
  explicit Visita(int64_t pedido) : pedido_(pedido) {}
  ~Visita() override {
    Publicar({.tipo = Tipo::kCookies, .id = pedido_, .textos = {CefString(lidos_).ToString16()}});
  }

  bool Visit(const CefCookie& cookie, int, int, bool&) override {
    if (!lidos_.empty()) lidos_ += "; ";
    lidos_ += CefString(&cookie.name).ToString() + "=" + CefString(&cookie.value).ToString();
    return true;
  }

 private:
  const int64_t pedido_;
  std::string lidos_;

  IMPLEMENT_REFCOUNTING(Visita);
};

class Apagados : public CefDeleteCookiesCallback {
 public:
  explicit Apagados(int64_t pedido) : pedido_(pedido) {}

  void OnComplete(int quantos) override {
    Publicar({.tipo = Tipo::kCookies, .id = pedido_, .numero = quantos});
  }

 private:
  const int64_t pedido_;

  IMPLEMENT_REFCOUNTING(Apagados);
};

class Gravados : public CefCompletionCallback {
 public:
  explicit Gravados(int64_t pedido) : pedido_(pedido) {}

  void OnComplete() override { Publicar({.tipo = Tipo::kCookies, .id = pedido_}); }

 private:
  const int64_t pedido_;

  IMPLEMENT_REFCOUNTING(Gravados);
};

}  // namespace

void VisitarCookies(int64_t pedido, const std::u16string& endereco) {
  CefCookieManager::GetGlobalManager(nullptr)->VisitUrlCookies(endereco, true, new Visita(pedido));
}

void TirarCookies(int64_t pedido) {
  CefCookieManager::GetGlobalManager(nullptr)->DeleteCookies(CefString(), CefString(),
                                                             new Apagados(pedido));
}

void GravarCookies(int64_t pedido) {
  CefCookieManager::GetGlobalManager(nullptr)->FlushStore(new Gravados(pedido));
}

}  // namespace webview
