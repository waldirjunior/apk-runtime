// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A interface de libhello2.so: uma exceção própria, uma classe e funções, usadas por libhello.so.
#ifndef HELLO2_H_
#define HELLO2_H_

#include <stdexcept>
#include <string>

namespace hello2 {

class Falha : public std::runtime_error {
 public:
  Falha(const std::string& motivo, int codigo) : std::runtime_error(motivo), codigo(codigo) {}
  ~Falha() override;
  const int codigo;
};

// Lança Falha com o código dado.
[[noreturn]] void lancar(int codigo);

// Chama a função dada e devolve o que ela lançou, como texto.
std::string capturar(void (*funcao)());

}  // namespace hello2

extern "C" int hello2_somar(int a, int b);

#endif  // HELLO2_H_
