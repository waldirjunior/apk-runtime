// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O executável do processo do app no pacote do Runtime. O `executar` do pacote o chama com o
// ambiente do Android já pronto; com --abrir, que é como o `apk-runtime executar` abre um app
// instalado, ele faz o mesmo que o Lançador. Só liga a libhost, que carrega a biblioteca do
// processo do app: as do Android usam a fachada de sistema ao carregar, e com --abrir ela ainda não
// está configurada.
//
//   processo-do-app --abrir RUNTIME INSTALACAO [opções do Lançador]
//   processo-do-app --janela|--janela-de-teste|--sem-janela [opções da VM] Classe [argumentos]

#include <host/lancamento.h>
#include <limits.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char** argv) {
  char erro[PATH_MAX + 512];
  const int abrir = argc >= 4 && strcmp(argv[1], "--abrir") == 0;
  const int codigo =
      abrir ? host_lancamento_abrir_com_opcoes(argv[2], argv[3], argc - 4,
                                               (const char* const*)argv + 4, erro, sizeof(erro))
            : host_processo_do_app(argc, argv, erro, sizeof(erro));
  if (codigo >= 0) return codigo;
  fprintf(stderr, "processo-do-app: %s\n", erro);
  return 1;
}
