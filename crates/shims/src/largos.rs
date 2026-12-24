// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Portions adapted from the Android Open Source Project (bionic), under BSD-2-Clause;
// see third_party/bionic/LICENSE.

//! Caracteres largos e a conversão entre eles e UTF-8. O `wchar_t` do Android é um ponto de código
//! de 32 bits, e o texto de `char` é sempre UTF-8, seja qual for o locale, como no bionic.
//!
//! As regras de estado e de erro são as de `libc/bionic/mbrtoc32.cpp`, `c32rtomb.cpp` e `wchar.cpp`
//! do bionic (ver `THIRD_PARTY.md`).

use crate::errno::{self, EILSEQ, EINVAL};
use crate::exportacao::{Exportacao, tabela};
use crate::localidade;

/// O `mbstate_t` do Android (8 bytes): os bytes já lidos de um caractere incompleto.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Estado {
    bytes: [u8; 4],
    reservado: [u8; 4],
}

impl Estado {
    fn lidos(&self) -> usize {
        self.bytes.iter().take_while(|b| **b != 0).count()
    }

    fn zerar(&mut self) {
        self.bytes = [0; 4];
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decodificado {
    /// O caractere e quantos bytes desta leitura ele usou.
    Caractere(u32, usize),
    /// Todos os bytes foram para o estado, e falta mais.
    Incompleto,
    Invalido,
}

/// Lê um caractere de até `limite` bytes, continuando o que o estado já tem.
///
/// # Safety
/// `texto` é legível por `limite` bytes, ou até o byte que encerra o caractere.
pub unsafe fn decodificar(texto: *const u8, limite: usize, estado: &mut Estado) -> Decodificado {
    if limite == 0 {
        return Decodificado::Incompleto;
    }
    let ja_lidos = estado.lidos();
    let primeiro = if ja_lidos > 0 {
        estado.bytes[0]
    } else {
        // SAFETY: há pelo menos um byte.
        unsafe { *texto }
    };
    let (tamanho, mascara, menor) = match primeiro {
        0..=0x7F => return Decodificado::Caractere(u32::from(primeiro), 1),
        0xC0..=0xDF => (2, 0x1F, 0x80),
        0xE0..=0xEF => (3, 0x0F, 0x800),
        0xF0..=0xF7 => (4, 0x07, 0x1_0000),
        _ => {
            estado.zerar();
            return Decodificado::Invalido;
        }
    };
    let faltam = tamanho - ja_lidos;
    for i in 0..faltam.min(limite) {
        // SAFETY: antes do limite, e o byte que não continua o caractere encerra o laço.
        let byte = unsafe { *texto.add(i) };
        if ja_lidos + i > 0 && byte & 0xC0 != 0x80 {
            estado.zerar();
            return Decodificado::Invalido;
        }
        estado.bytes[ja_lidos + i] = byte;
    }
    if limite < faltam {
        return Decodificado::Incompleto;
    }
    let caractere = estado.bytes[1..tamanho]
        .iter()
        .fold(u32::from(primeiro & mascara), |soma, byte| {
            soma << 6 | u32::from(byte & 0x3F)
        });
    estado.zerar();
    if caractere < menor || char::from_u32(caractere).is_none() {
        return Decodificado::Invalido;
    }
    Decodificado::Caractere(caractere, faltam)
}

/// Os bytes UTF-8 de um ponto de código. Como no bionic, os substitutos e o que passa do Unicode
/// também têm codificação, até 21 bits.
pub fn codificar(caractere: u32, bytes: &mut [u8; 4]) -> Option<usize> {
    let (tamanho, primeiro) = match caractere {
        0..=0x7F => (1, 0),
        0x80..=0x7FF => (2, 0xC0),
        0x800..=0xFFFF => (3, 0xE0),
        0x1_0000..=0x1F_FFFF => (4, 0xF0),
        _ => return None,
    };
    let mut resto = caractere;
    for byte in bytes[1..tamanho].iter_mut().rev() {
        *byte = 0x80 | (resto & 0x3F) as u8;
        resto >>= 6;
    }
    bytes[0] = primeiro | resto as u8;
    Some(tamanho)
}

/// O caractere de um byte sozinho: só o ASCII é um.
pub fn de_um_byte(byte: u8) -> Option<u32> {
    byte.is_ascii().then_some(u32::from(byte))
}

const INCOMPLETO: usize = usize::MAX - 1;
const INVALIDO: usize = usize::MAX;

fn invalido() -> usize {
    errno::definir(EILSEQ);
    INVALIDO
}

/// O estado de quem chama ou o interno da função, por thread.
macro_rules! com_estado {
    ($ponteiro:expr, |$estado:ident| $corpo:expr) => {{
        thread_local! {
            static INTERNO: std::cell::Cell<Estado> = const {
                std::cell::Cell::new(Estado { bytes: [0; 4], reservado: [0; 4] })
            };
        }
        let ponteiro: *mut Estado = $ponteiro;
        if ponteiro.is_null() {
            let mut interno = INTERNO.get();
            let $estado = &mut interno;
            let resultado = $corpo;
            INTERNO.set(interno);
            resultado
        } else {
            // SAFETY: quem chama passa um mbstate_t dele, gravável durante a chamada.
            let $estado = unsafe { &mut *ponteiro };
            $corpo
        }
    }};
}

/// # Safety
/// Como `mbrtowc(3)`, com o estado resolvido.
unsafe fn converter_um(
    destino: *mut u32,
    texto: *const u8,
    limite: usize,
    estado: &mut Estado,
) -> usize {
    if estado.bytes[3] != 0 {
        estado.zerar();
        errno::definir(EINVAL);
        return INVALIDO;
    }
    if texto.is_null() {
        // Equivale a converter o texto vazio: um estado no meio de um caractere é erro.
        let havia = estado.lidos() > 0;
        estado.zerar();
        return if havia { invalido() } else { 0 };
    }
    // SAFETY: pelo contrato da função.
    match unsafe { decodificar(texto, limite, estado) } {
        Decodificado::Caractere(caractere, bytes) => {
            if !destino.is_null() {
                // SAFETY: destino não nulo é gravável, pelo contrato da função.
                unsafe { *destino = caractere };
            }
            if caractere == 0 { 0 } else { bytes }
        }
        Decodificado::Incompleto => INCOMPLETO,
        Decodificado::Invalido => invalido(),
    }
}

unsafe extern "C" fn mbrtowc(
    destino: *mut u32,
    texto: *const u8,
    limite: usize,
    estado: *mut Estado,
) -> usize {
    // SAFETY: como mbrtowc(3).
    com_estado!(estado, |estado| unsafe {
        converter_um(destino, texto, limite, estado)
    })
}

unsafe extern "C" fn mbrlen(texto: *const u8, limite: usize, estado: *mut Estado) -> usize {
    // SAFETY: como mbrlen(3).
    com_estado!(estado, |estado| unsafe {
        converter_um(std::ptr::null_mut(), texto, limite, estado)
    })
}

unsafe extern "C" fn mbtowc(destino: *mut u32, texto: *const u8, limite: usize) -> i32 {
    if texto.is_null() {
        // UTF-8 não tem estado de deslocamento.
        return 0;
    }
    let mut estado = Estado::default();
    // SAFETY: como mbtowc(3).
    match unsafe { converter_um(destino, texto, limite, &mut estado) } {
        INCOMPLETO => invalido() as i32,
        bytes => bytes as i32,
    }
}

unsafe extern "C" fn mbsnrtowcs(
    destino: *mut u32,
    origem: *mut *const u8,
    bytes: usize,
    capacidade: usize,
    estado: *mut Estado,
) -> usize {
    com_estado!(estado, |estado| {
        // SAFETY: como mbsnrtowcs(3): a origem aponta para um texto de `bytes` bytes ou que acaba
        // em NUL antes, e o destino, se houver, tem `capacidade` caracteres.
        unsafe {
            let texto = *origem;
            let mede = destino.is_null();
            if bytes > 0 && estado.lidos() > 0 && (*texto).is_ascii() {
                estado.zerar();
                return invalido();
            }
            let (mut lidos, mut escritos) = (0, 0);
            while lidos < bytes && (mede || escritos < capacidade) {
                match decodificar(texto.add(lidos), bytes - lidos, estado) {
                    Decodificado::Caractere(caractere, usados) => {
                        if !mede {
                            *destino.add(escritos) = caractere;
                        }
                        if caractere == 0 {
                            if !mede {
                                *origem = std::ptr::null();
                            }
                            return escritos;
                        }
                        lidos += usados;
                        escritos += 1;
                    }
                    outro => {
                        if !mede {
                            let ate = if outro == Decodificado::Incompleto {
                                bytes
                            } else {
                                lidos
                            };
                            *origem = texto.add(ate);
                        }
                        estado.zerar();
                        return invalido();
                    }
                }
            }
            if !mede {
                *origem = texto.add(lidos);
            }
            escritos
        }
    })
}

unsafe extern "C" fn mbsrtowcs(
    destino: *mut u32,
    origem: *mut *const u8,
    capacidade: usize,
    estado: *mut Estado,
) -> usize {
    // SAFETY: como mbsrtowcs(3): o texto termina em NUL.
    com_estado!(estado, |estado| unsafe {
        mbsnrtowcs(destino, origem, usize::MAX, capacidade, estado)
    })
}

/// # Safety
/// Como `wcrtomb(3)`, com o estado resolvido.
unsafe fn escrever_um(destino: *mut u8, caractere: u32, estado: &mut Estado) -> usize {
    if destino.is_null() {
        estado.zerar();
        return 1;
    }
    if caractere != 0 && estado.lidos() > 0 {
        estado.zerar();
        return invalido();
    }
    estado.zerar();
    let mut bytes = [0; 4];
    match codificar(caractere, &mut bytes) {
        Some(quantos) => {
            // SAFETY: o destino tem MB_CUR_MAX bytes, pelo contrato de wcrtomb.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), destino, quantos) };
            quantos
        }
        None => invalido(),
    }
}

unsafe extern "C" fn wcrtomb(destino: *mut u8, caractere: u32, estado: *mut Estado) -> usize {
    // SAFETY: como wcrtomb(3).
    com_estado!(estado, |estado| unsafe {
        escrever_um(destino, caractere, estado)
    })
}

unsafe extern "C" fn wcsnrtombs(
    destino: *mut u8,
    origem: *mut *const u32,
    caracteres: usize,
    capacidade: usize,
    estado: *mut Estado,
) -> usize {
    com_estado!(estado, |estado| {
        if estado.lidos() > 0 {
            estado.zerar();
            return invalido();
        }
        // SAFETY: como wcsnrtombs(3): a origem aponta para um texto de `caracteres` caracteres ou
        // que acaba em NUL antes, e o destino, se houver, tem `capacidade` bytes.
        unsafe {
            let texto = *origem;
            let mede = destino.is_null();
            let (mut lidos, mut escritos) = (0, 0);
            while lidos < caracteres && (mede || escritos < capacidade) {
                let caractere = *texto.add(lidos);
                let mut bytes = [0; 4];
                let Some(quantos) = codificar(caractere, &mut bytes) else {
                    if !mede {
                        *origem = texto.add(lidos);
                    }
                    return invalido();
                };
                if !mede {
                    if escritos + quantos > capacidade {
                        break;
                    }
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), destino.add(escritos), quantos);
                }
                if caractere == 0 {
                    if !mede {
                        *origem = std::ptr::null();
                    }
                    return escritos;
                }
                lidos += 1;
                escritos += quantos;
            }
            if !mede {
                *origem = texto.add(lidos);
            }
            escritos
        }
    })
}

/// O fim de arquivo largo, `WEOF`.
pub const FIM: u32 = u32::MAX;

extern "C" fn btowc(byte: i32) -> u32 {
    u8::try_from(byte).ok().and_then(de_um_byte).unwrap_or(FIM)
}

extern "C" fn wctob(caractere: u32) -> i32 {
    if caractere < 0x80 {
        caractere as i32
    } else {
        -1
    }
}

unsafe extern "C" fn wcslen(texto: *const u32) -> usize {
    // SAFETY: como wcslen(3).
    unsafe { crate::unidade::ate_o_nul(texto) }.len()
}

unsafe extern "C" fn wmemchr(texto: *const u32, caractere: u32, quantos: usize) -> *const u32 {
    // SAFETY: como wmemchr(3): lê até achar, dentro de `quantos` caracteres.
    unsafe {
        (0..quantos)
            .map(|i| texto.add(i))
            .find(|p| **p == caractere)
            .unwrap_or(std::ptr::null())
    }
}

/// O `wchar_t` do Android para arm64 não tem sinal.
unsafe extern "C" fn wmemcmp(a: *const u32, b: *const u32, quantos: usize) -> i32 {
    // SAFETY: como wmemcmp(3): lê até a primeira diferença, dentro de `quantos` caracteres.
    unsafe {
        (0..quantos)
            .map(|i| (*a.add(i)).cmp(&*b.add(i)) as i32)
            .find(|ordem| *ordem != 0)
            .unwrap_or(0)
    }
}

/// A ordem do bionic é a dos pontos de código, em qualquer locale.
unsafe extern "C" fn wcscoll(a: *const u32, b: *const u32) -> i32 {
    // SAFETY: como wcscoll(3).
    unsafe { crate::unidade::ate_o_nul(a).cmp(crate::unidade::ate_o_nul(b)) as i32 }
}

unsafe extern "C" fn wcsxfrm(destino: *mut u32, origem: *const u32, capacidade: usize) -> usize {
    // SAFETY: como wcsxfrm(3); a cópia do bionic é a de wcslcpy.
    unsafe {
        crate::textos::copiar_cortando(destino, crate::unidade::ate_o_nul(origem), capacidade)
    }
}

fn letra(caractere: u32) -> Option<char> {
    char::from_u32(caractere)
}

macro_rules! classes {
    ($($nome:ident: |$c:ident| $ascii:expr, |$l:ident| $resto:expr;)+) => {$(
        extern "C" fn $nome(caractere: u32) -> i32 {
            i32::from(match u8::try_from(caractere) {
                Ok($c) if $c.is_ascii() => $ascii,
                _ => letra(caractere).is_some_and(|$l| $resto),
            })
        }
    )+};
}

classes! {
    iswalpha: |c| c.is_ascii_alphabetic(), |l| l.is_alphabetic();
    iswblank: |c| c == b' ' || c == b'\t', |l| localidade::eh_espaco_horizontal(l);
    iswcntrl: |c| c.is_ascii_control(), |l| l.is_control();
    iswdigit: |c| c.is_ascii_digit(), |l| localidade::eh_digito_decimal(l);
    iswlower: |c| c.is_ascii_lowercase(), |l| l.is_lowercase();
    iswprint: |c| (b' '..0x7F).contains(&c), |l| localidade::eh_imprimivel(l);
    iswpunct: |c| c.is_ascii_punctuation(), |l| localidade::eh_pontuacao(l);
    iswspace: |c| c == b' ' || (b'\t'..=b'\r').contains(&c), |l| l.is_whitespace();
    iswupper: |c| c.is_ascii_uppercase(), |l| l.is_uppercase();
    iswxdigit: |c| c.is_ascii_hexdigit(), |l| localidade::eh_digito_hexadecimal(l);
}

/// A troca simples de caixa: a que muda o tamanho do texto (`ß`) deixa o caractere como está.
fn trocar_caixa<I: ExactSizeIterator<Item = char>>(caractere: u32, trocar: fn(char) -> I) -> u32 {
    letra(caractere)
        .map(trocar)
        .filter(|trocados| trocados.len() == 1)
        .and_then(|mut trocados| trocados.next())
        .map_or(caractere, u32::from)
}

extern "C" fn towlower(caractere: u32) -> u32 {
    trocar_caixa(caractere, char::to_lowercase)
}

extern "C" fn towupper(caractere: u32) -> u32 {
    trocar_caixa(caractere, char::to_uppercase)
}

/// As variantes `_l` têm um argumento a mais, o locale, que o bionic não usa.
pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "btowc" => btowc,
        "iswalpha_l" => iswalpha,
        "iswblank_l" => iswblank,
        "iswcntrl_l" => iswcntrl,
        "iswdigit_l" => iswdigit,
        "iswlower_l" => iswlower,
        "iswprint_l" => iswprint,
        "iswpunct_l" => iswpunct,
        "iswspace_l" => iswspace,
        "iswupper_l" => iswupper,
        "iswxdigit_l" => iswxdigit,
        "mbrlen" => mbrlen,
        "mbrtowc" => mbrtowc,
        "mbsnrtowcs" => mbsnrtowcs,
        "mbsrtowcs" => mbsrtowcs,
        "mbtowc" => mbtowc,
        "towlower_l" => towlower,
        "towupper_l" => towupper,
        "wcrtomb" => wcrtomb,
        "wcscoll_l" => wcscoll,
        "wcslen" => wcslen,
        "wcsnrtombs" => wcsnrtombs,
        "wcsxfrm_l" => wcsxfrm,
        "wctob" => wctob,
        "wmemchr" => wmemchr,
        "wmemcmp" => wmemcmp,
    }
}

#[cfg(test)]
mod testes;
