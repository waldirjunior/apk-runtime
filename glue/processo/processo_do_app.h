// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A entrada da biblioteca do processo do app (libprocesso-do-app). Quem a carrega já pôs no
// processo o ambiente do Android: as bibliotecas que ela traz usam a fachada de sistema ao
// carregar.

#ifndef GLUE_PROCESSO_PROCESSO_DO_APP_H_
#define GLUE_PROCESSO_PROCESSO_DO_APP_H_

#ifdef __cplusplus
extern "C" {
#endif

// O processo do app com os argumentos de linha de comando do processo-do-app. Chamada na thread
// principal. Só volta, com o código de saída, se o app não chega a começar.
int apkruntime_processo_do_app(int argc, char** argv);

#ifdef __cplusplus
}
#endif

#endif  // GLUE_PROCESSO_PROCESSO_DO_APP_H_
