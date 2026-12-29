// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O teste de quem o motor encerra no fim do prazo. Nada aqui sinaliza processo nenhum: só se
// confere a decisão, e o que o macOS diz deste processo e de um filho dele. O CTest o roda com
// --type=renderer, para este processo ter os argumentos de um de página.

#include <sys/wait.h>
#include <unistd.h>

#include <climits>
#include <cstdio>
#include <cstring>
#include <string>
#include <vector>

#include "processos.h"

namespace {

int falhas = 0;

void Conferir(bool condicao, const char* expressao, int linha) {
  if (condicao) return;
  std::fprintf(stderr, "processos_teste.cc:%d: falhou: %s\n", linha, expressao);
  falhas++;
}

#define CONFERIR(condicao) Conferir((condicao), #condicao, __LINE__)

using webview::DePagina;
using webview::SoOsDePagina;
using Numeros = std::vector<pid_t>;
using Textos = std::vector<std::string>;

std::string NoFormatoDoMac(const Textos& argumentos, const Textos& ambiente) {
  const int quantos = static_cast<int>(argumentos.size());
  std::string dados(sizeof(quantos), '\0');
  std::memcpy(dados.data(), &quantos, sizeof(quantos));
  dados += "/pasta/auxiliar-do-cef" + std::string(5, '\0');
  for (const Textos* textos : {&argumentos, &ambiente}) {
    for (const std::string& texto : *textos) dados += texto + '\0';
  }
  return dados;
}

std::string DeUmaPagina() {
  return NoFormatoDoMac({"auxiliar-do-cef", "--type=renderer", "--lang=en"}, {});
}

void NumeroMenorQueUmNuncaPassa() {
  // Para kill e waitpid: o próprio grupo, todos os processos e o grupo de outro.
  const Numeros perigosos = {0, -1, -getpgrp(), -4242, INT_MIN};
  int lidos = 0;
  const auto ler = [&](pid_t) {
    lidos++;
    return DeUmaPagina();
  };
  CONFERIR(SoOsDePagina(perigosos, ler).empty());
  CONFERIR(lidos == 0);
  Numeros misturados = perigosos;
  misturados.insert(misturados.begin() + 2, 4242);
  CONFERIR(SoOsDePagina(misturados, ler) == Numeros{4242});
}

void SoOsDePaginaPassam() {
  const std::string armazenamento =
      NoFormatoDoMac({"auxiliar-do-cef", "--type=utility",
                      "--utility-sub-type=storage.mojom.StorageService", "--x=--type=renderer"},
                     {"--type=renderer"});
  const auto ler = [&](pid_t processo) {
    if (processo == 11) return DeUmaPagina();
    if (processo == 12) return armazenamento;
    return processo == 13 ? NoFormatoDoMac({"acompanhante", "/runtime"}, {}) : std::string();
  };
  CONFERIR(SoOsDePagina({11, 12, 13, 14}, ler) == Numeros{11});
}

void ArgumentosPelaMetade() {
  const std::string inteiros = DeUmaPagina();
  CONFERIR(DePagina(inteiros));
  for (size_t tamanho = 0; tamanho < inteiros.find("--type=renderer"); tamanho++) {
    CONFERIR(!DePagina(inteiros.substr(0, tamanho)));
  }
  CONFERIR(!DePagina(std::string(64, '\0')));
  CONFERIR(!DePagina(std::string(64, '\xff')));
}

void OQueOMacDiz() {
  CONFERIR(DePagina(webview::Argumentos(getpid())));
  CONFERIR(webview::Filhos().empty());
  int cano[2];
  CONFERIR(pipe(cano) == 0);
  const pid_t filho = fork();
  if (filho == 0) {
    // Vive até o outro lado do cano fechar.
    char nada = 0;
    close(cano[1]);
    _exit(static_cast<int>(read(cano[0], &nada, 1)));
  }
  close(cano[0]);
  CONFERIR(filho > 0);
  CONFERIR(webview::Filhos() == Numeros{filho});
  CONFERIR(SoOsDePagina(webview::Filhos(), webview::Argumentos) == Numeros{filho});
  close(cano[1]);
  if (filho > 0) CONFERIR(waitpid(filho, nullptr, 0) == filho);
  CONFERIR(webview::Filhos().empty());
}

}  // namespace

int main() {
  NumeroMenorQueUmNuncaPassa();
  SoOsDePaginaPassam();
  ArgumentosPelaMetade();
  OQueOMacDiz();
  if (falhas == 0) std::puts("ok");
  return falhas == 0 ? 0 : 1;
}
