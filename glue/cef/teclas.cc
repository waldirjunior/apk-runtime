// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "teclas.h"

#include <algorithm>
#include <iterator>

#include "include/cef_input_event_utils.h"
#include "include/internal/cef_types_keyboard_codes.h"

namespace webview {
namespace {

// AKEYCODE_* e AMETA_* do NDK.
constexpr int32_t kDigito0 = 7;
constexpr int32_t kLetraA = 29;
constexpr int32_t kF1 = 131;
constexpr int32_t kShift = 0x1;
constexpr int32_t kAlt = 0x2;
constexpr int32_t kCtrl = 0x1000;
constexpr int32_t kMeta = 0x10000;
constexpr int32_t kCapsLock = 0x100000;

struct Posicao {
  int32_t codigo;
  uint32_t dom;
  // O significado da tecla que não produz texto, ou o caractere sem modificadora da que produz.
  uint32_t significado;
  char16_t caractere;
};

constexpr uint32_t Unicode(char16_t c) { return CEF_DOM_KEY_UNICODE_FLAG | c; }

constexpr Posicao DeTexto(int32_t codigo, uint32_t dom, char16_t c) {
  return {codigo, dom, Unicode(c), c};
}

constexpr Posicao kTeclas[] = {
    {66, CEF_DOM_CODE_ENTER, CEF_DOM_KEY_ENTER, u'\r'},
    {160, CEF_DOM_CODE_NUMPAD_ENTER, CEF_DOM_KEY_ENTER, u'\r'},
    {61, CEF_DOM_CODE_TAB, CEF_DOM_KEY_TAB, u'\t'},
    {67, CEF_DOM_CODE_BACKSPACE, CEF_DOM_KEY_BACKSPACE, 0},
    {112, CEF_DOM_CODE_DEL, CEF_DOM_KEY_DEL, 0},
    {111, CEF_DOM_CODE_ESCAPE, CEF_DOM_KEY_ESCAPE, 0},
    {19, CEF_DOM_CODE_ARROW_UP, CEF_DOM_KEY_ARROW_UP, 0},
    {20, CEF_DOM_CODE_ARROW_DOWN, CEF_DOM_KEY_ARROW_DOWN, 0},
    {21, CEF_DOM_CODE_ARROW_LEFT, CEF_DOM_KEY_ARROW_LEFT, 0},
    {22, CEF_DOM_CODE_ARROW_RIGHT, CEF_DOM_KEY_ARROW_RIGHT, 0},
    {122, CEF_DOM_CODE_HOME, CEF_DOM_KEY_HOME, 0},
    {123, CEF_DOM_CODE_END, CEF_DOM_KEY_END, 0},
    {92, CEF_DOM_CODE_PAGE_UP, CEF_DOM_KEY_PAGE_UP, 0},
    {93, CEF_DOM_CODE_PAGE_DOWN, CEF_DOM_KEY_PAGE_DOWN, 0},
    {124, CEF_DOM_CODE_INSERT, CEF_DOM_KEY_INSERT, 0},
    {59, CEF_DOM_CODE_SHIFT_LEFT, CEF_DOM_KEY_SHIFT, 0},
    {113, CEF_DOM_CODE_CONTROL_LEFT, CEF_DOM_KEY_CONTROL, 0},
    {57, CEF_DOM_CODE_ALT_LEFT, CEF_DOM_KEY_ALT, 0},
    DeTexto(62, CEF_DOM_CODE_SPACE, u' '),
    DeTexto(55, CEF_DOM_CODE_COMMA, u','),
    DeTexto(56, CEF_DOM_CODE_PERIOD, u'.'),
    DeTexto(69, CEF_DOM_CODE_MINUS, u'-'),
    DeTexto(70, CEF_DOM_CODE_EQUAL, u'='),
    DeTexto(71, CEF_DOM_CODE_BRACKET_LEFT, u'['),
    DeTexto(72, CEF_DOM_CODE_BRACKET_RIGHT, u']'),
    DeTexto(73, CEF_DOM_CODE_BACKSLASH, u'\\'),
    DeTexto(74, CEF_DOM_CODE_SEMICOLON, u';'),
    DeTexto(75, CEF_DOM_CODE_QUOTE, u'\''),
    DeTexto(76, CEF_DOM_CODE_SLASH, u'/'),
    DeTexto(68, CEF_DOM_CODE_BACKQUOTE, u'`'),
    // As que o Android tem e o teclado americano não: a posição da tecla que as produz com Shift.
    DeTexto(81, CEF_DOM_CODE_EQUAL, u'+'),
    DeTexto(17, CEF_DOM_CODE_DIGIT8, u'*'),
    DeTexto(18, CEF_DOM_CODE_DIGIT3, u'#'),
    DeTexto(77, CEF_DOM_CODE_DIGIT2, u'@'),
};

bool Achar(int32_t codigo, Posicao* posicao) {
  if (codigo >= kLetraA && codigo < kLetraA + 26) {
    const int32_t letra = codigo - kLetraA;
    *posicao = DeTexto(codigo, CEF_DOM_CODE_US_A + static_cast<uint32_t>(letra),
                       static_cast<char16_t>(u'a' + letra));
    return true;
  }
  if (codigo >= kDigito0 && codigo < kDigito0 + 10) {
    const int32_t digito = codigo - kDigito0;
    // No USB, o 0 vem depois do 9.
    *posicao = DeTexto(codigo, CEF_DOM_CODE_DIGIT1 + static_cast<uint32_t>((digito + 9) % 10),
                       static_cast<char16_t>(u'0' + digito));
    return true;
  }
  if (codigo >= kF1 && codigo < kF1 + 12) {
    const auto numero = static_cast<uint32_t>(codigo - kF1);
    *posicao = {codigo, CEF_DOM_CODE_F1 + numero, CEF_DOM_KEY_F1 + numero, 0};
    return true;
  }
  const auto* achada = std::find_if(std::begin(kTeclas), std::end(kTeclas),
                                    [codigo](const Posicao& p) { return p.codigo == codigo; });
  if (achada == std::end(kTeclas)) return false;
  *posicao = *achada;
  return true;
}

uint32_t Modificadoras(const Tecla& tecla) {
  uint32_t bits = 0;
  if (tecla.modificadoras & kShift) bits |= CEF_EVENTFLAG_SHIFT_DOWN;
  if (tecla.modificadoras & kAlt) bits |= CEF_EVENTFLAG_ALT_DOWN;
  if (tecla.modificadoras & kCtrl) bits |= CEF_EVENTFLAG_CONTROL_DOWN;
  if (tecla.modificadoras & kMeta) bits |= CEF_EVENTFLAG_COMMAND_DOWN;
  if (tecla.modificadoras & kCapsLock) bits |= CEF_EVENTFLAG_CAPS_LOCK_ON;
  if (tecla.repeticao > 0) bits |= CEF_EVENTFLAG_IS_REPEAT;
  return bits;
}

}  // namespace

std::vector<CefKeyboardInputEvent> EventosDaTecla(const Tecla& tecla) {
  Posicao posicao;
  if (!Achar(tecla.codigo, &posicao)) return {};
  const bool atalho = (tecla.modificadoras & (kCtrl | kMeta)) != 0;
  const bool de_texto = posicao.caractere >= u' ';
  // O caractere que o Android dá já conta o Shift; num atalho ele não dá nenhum.
  const char16_t caractere = de_texto && tecla.caractere != 0 ? tecla.caractere : posicao.caractere;
  CefKeyboardInputEvent evento;
  evento.modifiers = Modificadoras(tecla);
  evento.dom_code = posicao.dom;
  evento.dom_key = de_texto ? Unicode(caractere) : posicao.significado;
  evento.windows_key_code = CefWindowsKeyCodeFromDomCodeAndKey(evento.dom_code, evento.dom_key);
  evento.unmodified_text[0] = posicao.caractere;
  if (tecla.acao != 0) {
    evento.type = CEF_KEY_EVENT_KEYUP;
    return {evento};
  }
  evento.type = CEF_KEY_EVENT_RAWKEYDOWN;
  evento.text[0] = atalho ? 0 : caractere;
  std::vector<CefKeyboardInputEvent> eventos = {evento};
  if (evento.text[0] != 0) {
    evento.type = CEF_KEY_EVENT_CHAR;
    // O CHAR leva o caractere no lugar do código da tecla.
    evento.windows_key_code = caractere;
    eventos.push_back(evento);
  }
  return eventos;
}

}  // namespace webview
