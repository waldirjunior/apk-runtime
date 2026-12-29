// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "processos.h"

#include <libproc.h>
#include <signal.h>
#include <sys/sysctl.h>
#include <sys/wait.h>
#include <unistd.h>

#include <cstring>

namespace webview {
namespace {

// O argumento com que o Chromium cria o processo de uma página. O do serviço de armazenamento, que
// precisa continuar vivo, é --type=utility.
constexpr char kDePagina[] = "--type=renderer";

}  // namespace

bool DePagina(const std::string& argumentos) {
  // Quantos são, o caminho do executável, zeros até alinhar, os argumentos e o ambiente.
  int quantos = 0;
  if (argumentos.size() < sizeof(quantos)) return false;
  std::memcpy(&quantos, argumentos.data(), sizeof(quantos));
  size_t inicio = argumentos.find('\0', sizeof(quantos));
  inicio = argumentos.find_first_not_of('\0', inicio);
  for (int i = 0; i < quantos && inicio < argumentos.size(); i++) {
    const size_t fim = argumentos.find('\0', inicio);
    if (argumentos.compare(inicio, fim - inicio, kDePagina) == 0) return true;
    if (fim == std::string::npos) return false;
    inicio = fim + 1;
  }
  return false;
}

std::vector<pid_t> SoOsDePagina(const std::vector<pid_t>& filhos,
                                const std::function<std::string(pid_t)>& ler) {
  std::vector<pid_t> de_pagina;
  for (const pid_t filho : filhos) {
    if (filho > 0 && DePagina(ler(filho))) de_pagina.push_back(filho);
  }
  return de_pagina;
}

std::vector<pid_t> Filhos() {
  const auto pai = static_cast<uint32_t>(getpid());
  // Sem destino, o tamanho é o de todos os processos do sistema: sobra lugar.
  const int cabem = proc_listpids(PROC_PPID_ONLY, pai, nullptr, 0);
  if (cabem <= 0) return {};
  std::vector<pid_t> filhos(static_cast<size_t>(cabem) / sizeof(pid_t));
  const int lidos = proc_listpids(PROC_PPID_ONLY, pai, filhos.data(), cabem);
  filhos.resize(lidos > 0 ? static_cast<size_t>(lidos) / sizeof(pid_t) : 0);
  return filhos;
}

std::string Argumentos(pid_t processo) {
  int maximo = 0;
  size_t tamanho = sizeof(maximo);
  int do_sistema[] = {CTL_KERN, KERN_ARGMAX};
  if (sysctl(do_sistema, 2, &maximo, &tamanho, nullptr, 0) != 0) return "";
  std::string argumentos(static_cast<size_t>(maximo), '\0');
  tamanho = argumentos.size();
  int do_processo[] = {CTL_KERN, KERN_PROCARGS2, processo};
  if (sysctl(do_processo, 3, argumentos.data(), &tamanho, nullptr, 0) != 0) return "";
  argumentos.resize(tamanho);
  return argumentos;
}

void EncerrarProcessosDasPaginas() {
  for (const pid_t processo : SoOsDePagina(Filhos(), Argumentos)) {
    // Ainda filho e vivo: o número de um que acabou pode já ser de outro.
    if (waitpid(processo, nullptr, WNOHANG) == 0) kill(processo, SIGKILL);
  }
}

}  // namespace webview
