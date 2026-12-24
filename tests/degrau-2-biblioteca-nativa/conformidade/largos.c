// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Caracteres largos, UTF-8 e localidade: <wchar.h>, <wctype.h> e <locale.h>.

#include <errno.h>
#include <locale.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
#include <wctype.h>

#include "casos.h"

size_t __ctype_get_mb_cur_max(void);

CASO(localidade) {
  CONFERIR(strcmp(setlocale(LC_ALL, NULL), "C.UTF-8") == 0 && __ctype_get_mb_cur_max() == 4);
  CONFERIR(setlocale(LC_ALL, "xx_YY") == NULL && errno == ENOENT);
  const struct lconv* formato = localeconv();
  CONFERIR(strcmp(formato->decimal_point, ".") == 0 && formato->thousands_sep[0] == '\0');
  locale_t c = newlocale(LC_ALL_MASK, "C", NULL);
  CONFERIR(c != NULL && uselocale(NULL) == LC_GLOBAL_LOCALE);
  CONFERIR(uselocale(c) == LC_GLOBAL_LOCALE && __ctype_get_mb_cur_max() == 1);
  CONFERIR(uselocale(LC_GLOBAL_LOCALE) == c && __ctype_get_mb_cur_max() == 4);
  freelocale(c);
  return NULL;
}

CASO(um_caractere) {
  wchar_t w = 0;
  mbstate_t estado = {0};
  CONFERIR(mbtowc(&w, "€", 3) == 3 && w == 0x20ac && mbtowc(&w, "€", 2) == -1);
  CONFERIR(mbrtowc(&w, "\xe2", 1, &estado) == (size_t)-2);
  CONFERIR(mbrtowc(&w, "\x82\xac", 2, &estado) == 2 && w == 0x20ac);
  CONFERIR(mbrlen("ã", 2, &estado) == 2);
  errno = 0;
  CONFERIR(mbrtowc(&w, "\xff", 1, &estado) == (size_t)-1 && errno == EILSEQ);
  char bytes[4];
  CONFERIR(wcrtomb(bytes, 0x1d11e, NULL) == 4 && memcmp(bytes, "\xf0\x9d\x84\x9e", 4) == 0);
  CONFERIR(btowc('A') == L'A' && btowc(0xe3) == WEOF && wctob(L'z') == 'z' && wctob(0xe3) == EOF);
  return NULL;
}

CASO(textos_inteiros) {
  wchar_t largo[8];
  char bytes[16];
  mbstate_t estado = {0};
  const char* origem = "a€b";
  CONFERIR(mbsrtowcs(largo, &origem, 8, &estado) == 3 && origem == NULL && largo[1] == 0x20ac);
  origem = "a€b";
  CONFERIR(mbsnrtowcs(largo, &origem, 4, 8, &estado) == 2 && strcmp(origem, "b") == 0);
  const wchar_t* de_volta = L"a€b";
  CONFERIR(wcsnrtombs(bytes, &de_volta, 2, sizeof(bytes), &estado) == 4);
  CONFERIR(memcmp(bytes, "a€", 4) == 0 && *de_volta == L'b');
  return NULL;
}

CASO(classes) {
  locale_t c = newlocale(LC_ALL_MASK, "C.UTF-8", NULL);
  CONFERIR(iswalpha_l(L'é', c) && !iswalpha_l(L'7', c) && iswdigit_l(L'7', c));
  CONFERIR(iswupper_l(L'Ç', c) && iswlower_l(L'ç', c) && iswpunct_l(L'!', c));
  CONFERIR(iswspace_l(L' ', c) && iswblank_l(L'\t', c) && !iswblank_l(L'\n', c));
  CONFERIR(iswcntrl_l(L'\x7f', c) && iswprint_l(L'€', c) && iswxdigit_l(L'f', c));
  CONFERIR(!iswxdigit_l(L'g', c) && !iswalpha_l(WEOF, c));
  CONFERIR(towupper_l(L'ã', c) == L'Ã' && towlower_l(L'Ω', c) == L'ω');
  CONFERIR(wcscoll_l(L"a", L"b", c) < 0);
  wchar_t destino[4];
  CONFERIR(wcsxfrm_l(destino, L"ab", 4, c) == 2 && destino[1] == L'b');
  freelocale(c);
  return NULL;
}

CASO(blocos_e_numeros) {
  CONFERIR(wcslen(L"três") == 4 && wmemcmp(L"abc", L"abd", 3) < 0);
  const wchar_t* texto = L"abc";
  CONFERIR(wmemchr(texto, L'c', 3) == texto + 2 && wmemchr(texto, L'z', 3) == NULL);
  wchar_t* fim;
  CONFERIR(wcstol(L"-12x", &fim, 10) == -12 && *fim == L'x');
  CONFERIR(wcstoul(L"0x10", NULL, 16) == 16 && wcstoll(L"-8", NULL, 10) == -8);
  CONFERIR(wcstoull(L"18446744073709551615", NULL, 10) == ~0ULL);
  CONFERIR(wcstod(L"2.5", NULL) == 2.5 && wcstof(L"0.1", NULL) == 0.1f);
  CONFERIR(wcstold(L"0.1", NULL) == 0.1L);
  return NULL;
}

const struct caso kLargos[] = {
    {"largos: localidade", localidade},
    {"largos: um caractere", um_caractere},
    {"largos: textos inteiros", textos_inteiros},
    {"largos: classes", classes},
    {"largos: blocos e números", blocos_e_numeros},
    {NULL, NULL},
};
