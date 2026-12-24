// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O executável dos processos auxiliares do CEF (o da página e o de armazenamento), que o motor
// inicia ao lado do framework do CEF. Entra na sandbox do Chromium antes de carregar o CEF, a não
// ser que já tenha nascido no sandbox do app (ADR 0029): os filhos o herdam, e o macOS não aplica
// um por cima do outro.

#include <dlfcn.h>
#include <libgen.h>
#include <mach-o/dyld.h>
#include <unistd.h>

#include <cstdio>
#include <string>

#include "include/cef_app.h"
#include "include/cef_sandbox_mac.h"
#include "include/wrapper/cef_library_loader.h"
#include "renderizador.h"

// Da libsystem_sandbox, sem cabeçalho público: diferente de zero num processo sob sandbox, sem
// operação para conferir.
extern "C" int sandbox_check(pid_t pid, const char* operacao, int tipo, ...);

namespace {

// A pasta deste executável, onde o framework do CEF também fica.
std::string PastaDoExecutavel() {
  std::string caminho(4096, '\0');
  uint32_t tamanho = static_cast<uint32_t>(caminho.size());
  if (_NSGetExecutablePath(caminho.data(), &tamanho) != 0) return "";
  return dirname(caminho.data());
}

int Falha(const std::string& motivo) {
  std::fprintf(stderr, "auxiliar-do-cef: %s\n", motivo.c_str());
  return 1;
}

// Entra na sandbox do Chromium. Devolve o motivo da falha, ou vazio.
std::string EntrarNaSandbox(const std::string& framework, int argc, char** argv) {
  const std::string sandbox = framework + "Libraries/libcef_sandbox.dylib";
  void* biblioteca = dlopen(sandbox.c_str(), RTLD_LAZY | RTLD_LOCAL | RTLD_FIRST);
  if (biblioteca == nullptr) return dlerror();
  const auto iniciar = reinterpret_cast<decltype(&cef_sandbox_initialize)>(
      dlsym(biblioteca, "cef_sandbox_initialize"));
  if (iniciar == nullptr) return dlerror();
  return iniciar(argc, argv) == nullptr ? "a sandbox não iniciou" : "";
}

}  // namespace

int main(int argc, char** argv) {
  const std::string framework = PastaDoExecutavel() + "/Chromium Embedded Framework.framework/";
  // Sem sandbox nenhuma, um processo auxiliar não roda: é ele que lê o conteúdo da página.
  if (sandbox_check(getpid(), nullptr, 0) == 0) {
    const std::string falha = EntrarNaSandbox(framework, argc, argv);
    if (!falha.empty()) return Falha(falha);
  }
  if (!cef_load_library((framework + "Chromium Embedded Framework").c_str())) {
    return Falha("o CEF não carregou");
  }
  return CefExecuteProcess(CefMainArgs(argc, argv), new webview::Renderizador, nullptr);
}
