// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// As teclas do Android (KeyEvent) como as do CEF: a posição e o significado que a página lê em
// KeyboardEvent.code e key, e o código do Windows que o Chromium usa em todo sistema.

#ifndef GLUE_CEF_TECLAS_H_
#define GLUE_CEF_TECLAS_H_

#include <cstdint>
#include <vector>

#include "include/internal/cef_types_wrappers.h"
#include "motor.h"

namespace webview {

// Os eventos do CEF de uma tecla do Android: apertada, a tecla e, se ela produz texto, o caractere;
// solta, a soltura. Vazio na tecla que o CEF não tem.
std::vector<CefKeyboardInputEvent> EventosDaTecla(const Tecla& tecla);

}  // namespace webview

#endif  // GLUE_CEF_TECLAS_H_
