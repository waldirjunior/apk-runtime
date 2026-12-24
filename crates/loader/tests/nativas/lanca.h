// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#ifndef LANCA_H_
#define LANCA_H_

#include <cstdint>
#include <stdexcept>

// O destrutor fora da classe deixa o tipo e a tabela virtual só na liblanca.so.
class Falha : public std::runtime_error {
 public:
  explicit Falha(int64_t codigo) : std::runtime_error("falha"), codigo(codigo) {}
  ~Falha() override;
  const int64_t codigo;
};

void lancar(int64_t codigo);

#endif  // LANCA_H_
