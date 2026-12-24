// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// As origens das páginas e as regras de origem de WebViewCompat (addWebMessageListener e
// addDocumentStartJavaScript). Usado nos dois lados: no processo da página, para pôr o objeto e
// rodar o script, e no do app, que confere de novo a origem de cada mensagem.

#ifndef GLUE_CEF_ORIGENS_H_
#define GLUE_CEF_ORIGENS_H_

#include <string>
#include <string_view>
#include <vector>

namespace webview {

// O que uma origem opaca diz ser, como a propriedade origin da página.
inline constexpr std::string_view kOrigemOpaca = "null";

struct Origem {
  std::string esquema;
  std::string hospedeiro;
  // -1 no esquema sem porta padrão e sem porta escrita.
  int porta = -1;
};

// Lê "esquema://hospedeiro[:porta]", seguido ou não de caminho. Falso se não é uma origem de rede.
bool LerOrigem(std::string_view texto, Origem* origem);

// A origem de um endereço como a página a diz (sem a porta padrão), ou "null" se não é de rede.
std::string OrigemDoEndereco(std::string_view endereco);

// Se a regra é uma das formas que o AndroidX aceita: "*", "esquema://hospedeiro[:porta]", com
// "*." na frente do hospedeiro para os subdomínios, ou "esquema://" para um esquema próprio.
bool RegraValida(std::string_view regra);

// Se alguma regra aceita a origem. A origem opaca só passa pela regra "*".
bool Aceita(const std::vector<std::string>& regras, std::string_view origem);

}  // namespace webview

#endif  // GLUE_CEF_ORIGENS_H_
