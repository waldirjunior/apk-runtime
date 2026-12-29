// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os processos das páginas, para o motor que não desliga a tempo (ADR 0046). Quem diz quais são é o
// macOS: os filhos deste processo e os argumentos com que cada um nasceu. Nada vem da página, que
// pode ter sido tomada pelo que carregou: um número dito por ela faria este processo sinalizar
// outro, ou todos os do usuário.

#ifndef GLUE_CEF_PROCESSOS_H_
#define GLUE_CEF_PROCESSOS_H_

#include <sys/types.h>

#include <functional>
#include <string>
#include <vector>

namespace webview {

// Encerra na hora os processos das páginas. Um que tenha trocado os próprios argumentos na memória
// só deixa de ser achado, e perde o que gravou por último: ele não muda os de outro processo, nem
// os do serviço de armazenamento.
void EncerrarProcessosDasPaginas();

// As partes, à vista do teste.

// Os que são de página, pelos argumentos que ler dá de cada um. Número menor que 1 nunca passa:
// para kill e waitpid, ele é um grupo inteiro, ou todos os processos.
std::vector<pid_t> SoOsDePagina(const std::vector<pid_t>& filhos,
                                const std::function<std::string(pid_t)>& ler);
// Se os argumentos, no formato de KERN_PROCARGS2, são os de um processo de página do Chromium.
bool DePagina(const std::string& argumentos);
std::vector<pid_t> Filhos();
// Os argumentos do processo no formato de KERN_PROCARGS2, ou vazio se ele acabou.
std::string Argumentos(pid_t processo);

}  // namespace webview

#endif  // GLUE_CEF_PROCESSOS_H_
