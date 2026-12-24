// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A biblioteca de conformidade dos shims de bionic (Degrau 2): código compilado com o NDK, como o
// do app, que chama cada função importada pelo Orca Mobile e compara com o que o Android 16
// devolve. Quem carrega é crates/shims/tests/conformidade.rs.

#ifndef CASOS_H_
#define CASOS_H_

#include <stddef.h>

// Cada caso devolve NULL, ou o ponto e a condição que não valeu.
struct caso {
  const char* nome;
  const char* (*executar)(void);
};

#define TEXTO_(x) #x
#define TEXTO(x) TEXTO_(x)
#define CONFERIR(...)                                                               \
  do {                                                                              \
    if (!(__VA_ARGS__)) return __FILE_NAME__ ":" TEXTO(__LINE__) ": " #__VA_ARGS__; \
  } while (0)
#define CASO(nome) static const char* nome(void)

// A lista de cada família termina com um caso sem nome.
extern const struct caso kTextos[];
extern const struct caso kNumeros[];
extern const struct caso kFormatacao[];
extern const struct caso kLargos[];
extern const struct caso kArquivos[];
extern const struct caso kFluxos[];
extern const struct caso kMemoria[];
extern const struct caso kProcesso[];
extern const struct caso kThreads[];
extern const struct caso kSincronia[];
extern const struct caso kMatematica[];
extern const struct caso kAndroid[];

// A pasta em que os casos criam arquivos.
#define PASTA "/data/local/tmp/"

#endif  // CASOS_H_
