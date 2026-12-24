// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os cookies das páginas, que ficam só na memória do motor. Tudo roda na thread do CEF, e o
// resultado sai num evento kCookies com o id do pedido.

#ifndef GLUE_CEF_COOKIES_H_
#define GLUE_CEF_COOKIES_H_

#include <cstdint>
#include <string>

namespace webview {

// textos = {os cookies que o endereço recebe, como no cabeçalho Cookie}
void VisitarCookies(int64_t pedido, const std::u16string& endereco);
// numero = quantos cookies saíram
void TirarCookies(int64_t pedido);

// Grava no disco os cookies que ainda estão só na memória; o fim vem em kCookies.
void GravarCookies(int64_t pedido);

}  // namespace webview

#endif  // GLUE_CEF_COOKIES_H_
