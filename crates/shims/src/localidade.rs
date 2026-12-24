// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Portions adapted from the Android Open Source Project (bionic), under BSD-2-Clause;
// see third_party/bionic/LICENSE.

//! Locales: o Android só tem o `C` e o `C.UTF-8` (também `en_US.UTF-8` e `POSIX`), e o texto é UTF-8
//! nos dois. O que muda entre eles é só o tamanho máximo de um caractere. Segue
//! `libc/bionic/locale.cpp` do bionic (ver `THIRD_PARTY.md`).

use std::cell::Cell;
use std::ffi::{CStr, c_char};
use std::sync::atomic::{AtomicBool, Ordering};

use host::sistema::memoria;

use crate::errno::{self, EINVAL, ENOENT, ENOMEM};
use crate::exportacao::{Exportacao, tabela};
use crate::unicode;

/// O locale do processo começa em `C.UTF-8`.
static GLOBAL_EM_UTF8: AtomicBool = AtomicBool::new(true);

/// `LC_GLOBAL_LOCALE`.
const GLOBAL: usize = usize::MAX;
const MAIOR_CATEGORIA: i32 = 12;
const TODAS_AS_CATEGORIAS: i32 = 0x1FBF;

/// O `locale_t` do Android: só quem o cria o lê.
#[repr(C)]
struct Locale {
    maior_caractere: usize,
}

thread_local! {
    static DA_THREAD: Cell<usize> = const { Cell::new(GLOBAL) };
}

extern "C" fn mb_cur_max() -> usize {
    match DA_THREAD.get() {
        GLOBAL if GLOBAL_EM_UTF8.load(Ordering::Relaxed) => 4,
        GLOBAL => 1,
        // SAFETY: só uselocale grava, e quem o chama mantém o locale vivo enquanto ele valer.
        locale => unsafe { (*(locale as *const Locale)).maior_caractere },
    }
}

/// O tamanho máximo de um caractere no locale do nome, se o Android o conhece.
fn conhecido(nome: &CStr) -> Option<usize> {
    match nome.to_bytes() {
        b"" | b"C.UTF-8" | b"en_US.UTF-8" => Some(4),
        b"C" | b"POSIX" => Some(1),
        _ => None,
    }
}

unsafe extern "C" fn newlocale(mascara: i32, nome: *const c_char, _base: usize) -> *mut Locale {
    if mascara & !TODAS_AS_CATEGORIAS != 0 || nome.is_null() {
        errno::definir(EINVAL);
        return std::ptr::null_mut();
    }
    // SAFETY: quem chama passa uma string C.
    let Some(maior_caractere) = conhecido(unsafe { CStr::from_ptr(nome) }) else {
        errno::definir(ENOENT);
        return std::ptr::null_mut();
    };
    // SAFETY: o bloco é liberado por freelocale.
    let locale = unsafe { memoria::alocar(size_of::<Locale>()) }.cast::<Locale>();
    if locale.is_null() {
        errno::definir(ENOMEM);
    } else {
        // SAFETY: o bloco tem o tamanho da estrutura.
        unsafe { locale.write(Locale { maior_caractere }) };
    }
    locale
}

unsafe extern "C" fn freelocale(locale: *mut Locale) {
    // SAFETY: veio de newlocale e deixa de ser usado.
    unsafe { memoria::liberar(locale.cast()) };
}

extern "C" fn uselocale(novo: usize) -> usize {
    if novo == 0 {
        DA_THREAD.get()
    } else {
        DA_THREAD.replace(novo)
    }
}

unsafe extern "C" fn setlocale(categoria: i32, nome: *const c_char) -> *const c_char {
    if !(0..=MAIOR_CATEGORIA).contains(&categoria) {
        errno::definir(EINVAL);
        return std::ptr::null();
    }
    if !nome.is_null() {
        // SAFETY: quem chama passa nulo ou uma string C.
        let Some(maior) = conhecido(unsafe { CStr::from_ptr(nome) }) else {
            errno::definir(ENOENT);
            return std::ptr::null();
        };
        GLOBAL_EM_UTF8.store(maior == 4, Ordering::Relaxed);
    }
    if GLOBAL_EM_UTF8.load(Ordering::Relaxed) {
        c"C.UTF-8".as_ptr()
    } else {
        c"C".as_ptr()
    }
}

/// `struct lconv`: dez textos e catorze `char`.
#[repr(C)]
struct Convencoes {
    ponto_decimal: *const c_char,
    outros_textos: [*const c_char; 9],
    numeros: [u8; 14],
}

// SAFETY: os ponteiros são de textos constantes.
unsafe impl Sync for Convencoes {}

/// O `char` do Android para arm64 não tem sinal: `CHAR_MAX`, o "não informado", é 255.
static CONVENCOES: Convencoes = Convencoes {
    ponto_decimal: c".".as_ptr(),
    outros_textos: [c"".as_ptr(); 9],
    numeros: [u8::MAX; 14],
};

extern "C" fn localeconv() -> *const Convencoes {
    &CONVENCOES
}

fn na_tabela(faixas: &[(u32, u32)], letra: char) -> bool {
    let ponto = u32::from(letra);
    let indice = faixas.partition_point(|(_, ultimo)| *ultimo < ponto);
    faixas
        .get(indice)
        .is_some_and(|(primeiro, _)| *primeiro <= ponto)
}

pub fn eh_digito_decimal(letra: char) -> bool {
    na_tabela(unicode::DIGITOS, letra)
}

pub fn eh_pontuacao(letra: char) -> bool {
    na_tabela(unicode::PONTUACAO, letra)
}

pub fn eh_imprimivel(letra: char) -> bool {
    !na_tabela(unicode::SEM_IMPRESSAO, letra)
}

/// Os separadores de espaço do Unicode (`Zs`): o espaço em branco que não muda de linha.
pub fn eh_espaco_horizontal(letra: char) -> bool {
    letra.is_whitespace() && !matches!(letra, '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// Dígito decimal ou as letras de A a F de largura inteira.
pub fn eh_digito_hexadecimal(letra: char) -> bool {
    eh_digito_decimal(letra) || matches!(letra, '\u{FF21}'..='\u{FF26}' | '\u{FF41}'..='\u{FF46}')
}

pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "__ctype_get_mb_cur_max" => mb_cur_max,
        "freelocale" => freelocale,
        "localeconv" => localeconv,
        "newlocale" => newlocale,
        "setlocale" => setlocale,
        "uselocale" => uselocale,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nomes_que_o_android_conhece() {
        for (nome, maior) in [
            (c"C", Some(1)),
            (c"POSIX", Some(1)),
            (c"", Some(4)),
            (c"C.UTF-8", Some(4)),
            (c"en_US.UTF-8", Some(4)),
            (c"pt_BR.UTF-8", None),
        ] {
            assert_eq!(conhecido(nome), maior, "{nome:?}");
        }
    }

    #[test]
    fn locale_da_thread() {
        // SAFETY: nomes constantes; o locale vive até o freelocale, depois de sair de uso.
        unsafe {
            let c = newlocale(TODAS_AS_CATEGORIAS, c"C".as_ptr(), 0);
            assert!(!c.is_null());
            assert_eq!(uselocale(0), GLOBAL);
            assert_eq!(uselocale(c as usize), GLOBAL);
            assert_eq!(mb_cur_max(), 1);
            assert_eq!(uselocale(GLOBAL), c as usize);
            freelocale(c);
            errno::definir(0);
            assert!(newlocale(TODAS_AS_CATEGORIAS, c"fr_FR".as_ptr(), 0).is_null());
            assert_eq!(errno::atual(), ENOENT);
            assert!(newlocale(1 << 6, c"C".as_ptr(), 0).is_null());
            assert_eq!(errno::atual(), EINVAL);
            assert!(newlocale(1, std::ptr::null(), 0).is_null());
        }
    }

    #[test]
    fn locale_do_processo() {
        let texto = |ponteiro: *const c_char| {
            // SAFETY: setlocale devolve um texto constante.
            unsafe { CStr::from_ptr(ponteiro) }
        };
        // SAFETY: nomes constantes.
        unsafe {
            assert_eq!(texto(setlocale(6, std::ptr::null())), c"C.UTF-8");
            assert_eq!(texto(setlocale(6, c"C".as_ptr())), c"C");
            assert_eq!(texto(setlocale(0, c"en_US.UTF-8".as_ptr())), c"C.UTF-8");
            errno::definir(0);
            assert!(setlocale(6, c"pt_BR".as_ptr()).is_null());
            assert_eq!(errno::atual(), ENOENT);
            assert!(setlocale(13, std::ptr::null()).is_null());
            assert_eq!(errno::atual(), EINVAL);
        }
    }

    #[test]
    fn convencoes_no_layout_do_android() {
        assert_eq!(size_of::<Convencoes>(), 96);
        assert_eq!(std::mem::offset_of!(Convencoes, numeros), 80);
        // SAFETY: a estrutura é constante.
        let convencoes = unsafe { &*localeconv() };
        assert!(convencoes.numeros.iter().all(|n| *n == 255));
        // SAFETY: textos constantes.
        unsafe {
            assert_eq!(CStr::from_ptr(convencoes.ponto_decimal), c".");
            assert_eq!(CStr::from_ptr(convencoes.outros_textos[8]), c"");
        }
    }
}
