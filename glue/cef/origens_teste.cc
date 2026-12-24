// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include <cstdio>
#include <string>
#include <vector>

#include "origens.h"

namespace {

int falhas = 0;

void Conferir(bool condicao, const char* expressao, int linha) {
  if (condicao) return;
  std::fprintf(stderr, "origens_teste.cc:%d: falhou: %s\n", linha, expressao);
  falhas++;
}

#define CONFERIR(condicao) Conferir((condicao), #condicao, __LINE__)

using webview::Aceita;
using webview::OrigemDoEndereco;
using webview::RegraValida;

void OrigensDosEnderecos() {
  CONFERIR(OrigemDoEndereco("https://a.invalid/x?y#z") == "https://a.invalid");
  CONFERIR(OrigemDoEndereco("HTTPS://A.Invalid:443") == "https://a.invalid");
  CONFERIR(OrigemDoEndereco("http://a.invalid:8080/") == "http://a.invalid:8080");
  CONFERIR(OrigemDoEndereco("https://usuario:senha@a.invalid/") == "https://a.invalid");
  CONFERIR(OrigemDoEndereco("https://[::1]:9/") == "https://[::1]:9");
  for (const char* opaca : {"about:blank", "data:text/html,oi", "about:srcdoc", "", "https://",
                            "file:///etc/passwd", "blob:https://a.invalid/1", "https://a:porta/"}) {
    CONFERIR(OrigemDoEndereco(opaca) == "null");
  }
}

void RegrasPermitidas() {
  const std::vector<std::string> exata = {"https://a.invalid"};
  CONFERIR(Aceita(exata, "https://a.invalid"));
  CONFERIR(Aceita({"https://a.invalid:443"}, "https://a.invalid"));
  CONFERIR(Aceita({"https://A.INVALID"}, "https://a.invalid"));
  CONFERIR(Aceita({"https://b.invalid", "https://a.invalid"}, "https://a.invalid"));
}

void RegrasRecusadas() {
  const std::vector<std::string> exata = {"https://a.invalid"};
  for (const char* outra :
       {"http://a.invalid", "https://b.invalid", "https://a.invalid:8443", "https://x.a.invalid",
        "https://a.invalid.b", "https://xa.invalid", "null", ""}) {
    CONFERIR(!Aceita(exata, outra));
  }
  CONFERIR(!Aceita({}, "https://a.invalid"));
}

void Curingas() {
  for (const char* qualquer : {"https://a.invalid", "http://b:1", "null", ""}) {
    CONFERIR(Aceita({"*"}, qualquer));
  }
  const std::vector<std::string> subdominios = {"https://*.a.invalid"};
  CONFERIR(Aceita(subdominios, "https://x.a.invalid"));
  CONFERIR(Aceita(subdominios, "https://y.x.a.invalid"));
  CONFERIR(!Aceita(subdominios, "https://a.invalid"));
  CONFERIR(!Aceita(subdominios, "https://xa.invalid"));
  CONFERIR(!Aceita(subdominios, "http://x.a.invalid"));
}

void FormaDasRegras() {
  for (const char* valida : {"*", "https://a.invalid", "http://a.invalid:80", "https://*.a.invalid",
                             "https://[::1]", "meuapp://"}) {
    CONFERIR(RegraValida(valida));
  }
  for (const char* invalida :
       {"", "a.invalid", "https://", "https://a.invalid/", "https://a.invalid/x", "https://*",
        "https://a.*.invalid", "https://u@a.invalid", "https://a.invalid:x", "meuapp://host",
        "://a", "1x://", "https:a.invalid"}) {
    CONFERIR(!RegraValida(invalida));
  }
}

}  // namespace

int main() {
  OrigensDosEnderecos();
  RegrasPermitidas();
  RegrasRecusadas();
  Curingas();
  FormaDasRegras();
  return falhas == 0 ? 0 : 1;
}
