// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// libhello2.so: a segunda biblioteca do hello-jni, de que a primeira depende.
#include "hello2.h"

namespace hello2 {

// Definido aqui: o tipo e a tabela virtual da exceção moram nesta biblioteca.
Falha::~Falha() = default;

void lancar(int codigo) { throw Falha("lançada na libhello2", codigo); }

std::string capturar(void (*funcao)()) {
  try {
    funcao();
  } catch (const Falha& falha) {
    return "Falha " + std::to_string(falha.codigo) + ": " + falha.what();
  } catch (const std::exception& outra) {
    return std::string("std::exception: ") + outra.what();
  }
  return "nada";
}

}  // namespace hello2

int hello2_somar(int a, int b) { return a + b; }
