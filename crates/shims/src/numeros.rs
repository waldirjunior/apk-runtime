// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Leitura de números em texto: as famílias `strtol`, `strtod`, `atoi` e as de `wchar_t`, com as
//! regras do bionic (prefixos `0x` e `0b`, limites com `ERANGE`, e o `long double` de 128 bits).

use crate::decimal::{self, DOUBLE, FLOAT, Formato, LONG_DOUBLE, Perda};
use crate::errno::{self, EINVAL, ERANGE};
use crate::exportacao::{Exportacao, tabela};
use crate::unidade::{Unidade, ate_o_nul, eh_espaco};

#[cfg_attr(target_arch = "aarch64", path = "numeros/arm64.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numeros/x86_64.rs")]
mod do_processador;
pub use do_processador::LongoEmRegistrador;

/// O que uma leitura achou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lido<T> {
    pub valor: T,
    /// Quantas unidades o número ocupa, com o espaço e o sinal antes dele; 0 se não há número.
    pub consumido: usize,
    pub erro: Option<i32>,
}

/// O texto depois do espaço e do sinal: a posição e se o sinal é de menos.
fn sinal<U: Unidade>(texto: &[U]) -> (usize, bool) {
    let inicio = texto.iter().take_while(|u| eh_espaco(**u)).count();
    match texto.get(inicio).and_then(|u| u.ascii()) {
        Some(b'-') => (inicio + 1, true),
        Some(b'+') => (inicio + 1, false),
        _ => (inicio, false),
    }
}

fn digito<U: Unidade>(texto: &[U], posicao: usize) -> Option<u32> {
    (texto.get(posicao)?.ascii()? as char).to_digit(36)
}

/// O módulo de um inteiro, se é negativo e se estourou os 64 bits.
fn inteiro<U: Unidade>(texto: &[U], base: i32) -> Lido<(u64, bool, bool)> {
    let nada = |erro| Lido {
        valor: (0, false, false),
        consumido: 0,
        erro,
    };
    if !(0..=36).contains(&base) || base == 1 {
        return nada(Some(EINVAL));
    }
    let (mut posicao, negativo) = sinal(texto);
    let mut base = base as u32;
    let prefixo = |letra: u8, da_letra: u32| {
        digito(texto, posicao) == Some(0)
            && texto
                .get(posicao + 1)
                .and_then(|u| u.ascii())
                .is_some_and(|c| c.to_ascii_lowercase() == letra)
            && digito(texto, posicao + 2).is_some_and(|d| d < da_letra)
    };
    if (base == 0 || base == 16) && prefixo(b'x', 16) {
        posicao += 2;
        base = 16;
    } else if (base == 0 || base == 2) && prefixo(b'b', 2) {
        posicao += 2;
        base = 2;
    } else if base == 0 {
        base = if digito(texto, posicao) == Some(0) {
            8
        } else {
            10
        };
    }
    let inicio = posicao;
    let mut modulo = 0u64;
    let mut estourou = false;
    while let Some(d) = digito(texto, posicao).filter(|d| *d < base) {
        match modulo
            .checked_mul(u64::from(base))
            .and_then(|m| m.checked_add(u64::from(d)))
        {
            Some(novo) => modulo = novo,
            None => estourou = true,
        }
        posicao += 1;
    }
    if posicao == inicio {
        return nada(None);
    }
    Lido {
        valor: (modulo, negativo, estourou),
        consumido: posicao,
        erro: None,
    }
}

pub fn com_sinal<U: Unidade>(texto: &[U], base: i32) -> Lido<i64> {
    let lido = inteiro(texto, base);
    let (modulo, negativo, estourou) = lido.valor;
    let valor = if estourou {
        None
    } else if negativo {
        0i64.checked_sub_unsigned(modulo)
    } else {
        i64::try_from(modulo).ok()
    };
    Lido {
        valor: valor.unwrap_or(if negativo { i64::MIN } else { i64::MAX }),
        consumido: lido.consumido,
        erro: if valor.is_none() {
            Some(ERANGE)
        } else {
            lido.erro
        },
    }
}

pub fn sem_sinal<U: Unidade>(texto: &[U], base: i32) -> Lido<u64> {
    let lido = inteiro(texto, base);
    let (modulo, negativo, estourou) = lido.valor;
    Lido {
        valor: if estourou {
            u64::MAX
        } else if negativo {
            modulo.wrapping_neg()
        } else {
            modulo
        },
        consumido: lido.consumido,
        erro: if estourou { Some(ERANGE) } else { lido.erro },
    }
}

fn comeca_com<U: Unidade>(texto: &[U], palavra: &[u8]) -> bool {
    texto.len() >= palavra.len()
        && texto
            .iter()
            .zip(palavra)
            .all(|(u, p)| u.ascii().is_some_and(|c| c.eq_ignore_ascii_case(p)))
}

/// O expoente depois da letra `letra` em `posicao`: o valor e a posição seguinte.
fn expoente<U: Unidade>(texto: &[U], posicao: usize, letra: u8) -> Option<(i64, usize)> {
    texto
        .get(posicao)?
        .ascii()
        .filter(|c| c.eq_ignore_ascii_case(&letra))?;
    let (inicio, negativo) = match texto.get(posicao + 1).and_then(|u| u.ascii()) {
        Some(b'-') => (posicao + 2, true),
        Some(b'+') => (posicao + 2, false),
        _ => (posicao + 1, false),
    };
    let mut fim = inicio;
    let mut valor = 0i64;
    while let Some(d) = digito(texto, fim).filter(|d| *d < 10) {
        // Um expoente deste tamanho já é infinito ou zero em qualquer formato.
        valor = (valor * 10 + i64::from(d)).min(100_000_000);
        fim += 1;
    }
    (fim > inicio).then_some((if negativo { -valor } else { valor }, fim))
}

/// Os bits do número no formato.
pub fn real<U: Unidade>(texto: &[U], formato: Formato) -> Lido<u128> {
    let (inicio, negativo) = sinal(texto);
    let achado = |bits, consumido, perda| Lido {
        valor: formato.com_sinal(bits, negativo),
        consumido,
        erro: (perda != Perda::Nenhuma).then_some(ERANGE),
    };
    let resto = &texto[inicio..];
    if comeca_com(resto, b"inf") {
        let tamanho = if comeca_com(resto, b"infinity") { 8 } else { 3 };
        return achado(formato.infinito(), inicio + tamanho, Perda::Nenhuma);
    }
    if comeca_com(resto, b"nan") {
        // O que vem entre parênteses é da implementação, e o bionic o ignora.
        let parenteses = resto[3..]
            .iter()
            .position(|u| u.ascii() == Some(b')'))
            .filter(|fim| {
                resto[3].ascii() == Some(b'(')
                    && resto[4..3 + fim].iter().all(|u| {
                        u.ascii()
                            .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_')
                    })
            })
            .map_or(0, |fim| fim + 1);
        return achado(formato.nan(), inicio + 3 + parenteses, Perda::Nenhuma);
    }
    if comeca_com(resto, b"0x")
        && let Some((bits, tamanho, perda)) = hexadecimal(&resto[2..], formato)
    {
        return achado(bits, inicio + 2 + tamanho, perda);
    }
    let mut digitos = Vec::new();
    let mut ponto = None;
    let mut fim = 0;
    for (i, unidade) in resto.iter().enumerate() {
        match unidade.ascii() {
            Some(c @ b'0'..=b'9') => digitos.push(c),
            Some(b'.') if ponto.is_none() => ponto = Some(digitos.len()),
            _ => break,
        }
        fim = i + 1;
    }
    if digitos.is_empty() {
        return Lido {
            valor: 0,
            consumido: 0,
            erro: None,
        };
    }
    let (expoente, fim) = expoente(resto, fim, b'e').unwrap_or((0, fim));
    let ponto = ponto.unwrap_or(digitos.len()) as i64 + expoente;
    let (bits, perda) = decimal::de_decimal(formato, &digitos, ponto);
    achado(bits, inicio + fim, sem_subnormal(formato, perda))
}

/// A gdtoa só acusa o subnormal na leitura do `long double`; no `double` e no `float`, só o que vira
/// zero.
fn sem_subnormal(formato: Formato, perda: Perda) -> Perda {
    if perda == Perda::Subnormal && formato != LONG_DOUBLE {
        Perda::Nenhuma
    } else {
        perda
    }
}

/// Um número em hexadecimal depois do `0x`: os bits, o tamanho e o que se perdeu.
fn hexadecimal<U: Unidade>(texto: &[U], formato: Formato) -> Option<(u128, usize, Perda)> {
    let mut significando = 0u128;
    let mut abaixo = 0i64;
    let mut sobra = false;
    let mut depois_do_ponto = false;
    let mut algum = false;
    let mut fim = 0;
    for i in 0..texto.len() {
        if texto[i].ascii() == Some(b'.') && !depois_do_ponto {
            depois_do_ponto = true;
        } else if let Some(d) = digito(texto, i).filter(|d| *d < 16) {
            algum = true;
            if significando >> 124 == 0 {
                significando = significando << 4 | u128::from(d);
                abaixo -= if depois_do_ponto { 4 } else { 0 };
            } else {
                sobra |= d != 0;
                abaixo += if depois_do_ponto { 0 } else { 4 };
            }
        } else {
            break;
        }
        fim = i + 1;
    }
    if !algum {
        return None;
    }
    let (expoente, fim) = expoente(texto, fim, b'p').unwrap_or((0, fim));
    let expoente = (expoente + abaixo).clamp(-1_000_000, 1_000_000) as i32;
    let (bits, perda) = formato.arredondar(significando, expoente, sobra);
    Some((bits, fim, sem_subnormal(formato, perda)))
}

/// Entrega uma leitura como as funções do C: o fim por ponteiro, se pedido, e o erro no errno.
///
/// # Safety
/// `texto` é o que foi lido, e `fim` é nulo ou gravável.
unsafe fn entregar<U, T>(lido: Lido<T>, texto: *const U, fim: *mut *const U) -> T {
    if !fim.is_null() {
        // SAFETY: a posição está dentro do texto lido, e `fim` é gravável pelo contrato.
        unsafe { *fim = texto.add(lido.consumido) };
    }
    if let Some(erro) = lido.erro {
        errno::definir(erro);
    }
    lido.valor
}

macro_rules! de_inteiro {
    ($($nome:ident: $unidade:ty => $ler:ident -> $retorno:ty;)+) => {$(
        unsafe extern "C" fn $nome(texto: *const $unidade, fim: *mut *const $unidade, base: i32) -> $retorno {
            // SAFETY: quem chama passa um texto terminado em NUL e um fim nulo ou gravável.
            unsafe { entregar($ler(ate_o_nul(texto), base), texto, fim) }
        }
    )+};
}

de_inteiro! {
    strtol: u8 => com_sinal -> i64;
    strtoul: u8 => sem_sinal -> u64;
    wcstol: u32 => com_sinal -> i64;
    wcstoul: u32 => sem_sinal -> u64;
}

macro_rules! de_real {
    ($($(#[$atributo:meta])* $nome:ident: $unidade:ty => $formato:ident as |$bits:ident| $valor:expr => $retorno:ty;)+) => {$(
        $(#[$atributo])*
        unsafe extern "C" fn $nome(texto: *const $unidade, fim: *mut *const $unidade) -> $retorno {
            // SAFETY: quem chama passa um texto terminado em NUL e um fim nulo ou gravável.
            let $bits = unsafe { entregar(real(ate_o_nul(texto), $formato), texto, fim) };
            $valor
        }
    )+};
}

de_real! {
    strtof: u8 => FLOAT as |b| f32::from_bits(b as u32) => f32;
    strtod: u8 => DOUBLE as |b| f64::from_bits(b as u64) => f64;
    #[expect(improper_ctypes_definitions, reason = "o vetor de 128 bits vai no registrador, como o long double do Android")]
    strtold: u8 => LONG_DOUBLE as |b| em_registrador(b) => LongoEmRegistrador;
    wcstof: u32 => FLOAT as |b| f32::from_bits(b as u32) => f32;
    wcstod: u32 => DOUBLE as |b| f64::from_bits(b as u64) => f64;
    #[expect(improper_ctypes_definitions, reason = "o vetor de 128 bits vai no registrador, como o long double do Android")]
    wcstold: u32 => LONG_DOUBLE as |b| em_registrador(b) => LongoEmRegistrador;
}

/// Os 128 bits no registrador em que o Android passa e devolve um `long double`.
pub fn em_registrador(bits: u128) -> LongoEmRegistrador {
    // SAFETY: os dois tipos têm 16 bytes, e todo padrão de bits é válido.
    unsafe { std::mem::transmute(bits) }
}

pub fn do_registrador(registrador: LongoEmRegistrador) -> u128 {
    // SAFETY: como em `em_registrador`.
    unsafe { std::mem::transmute(registrador) }
}

unsafe extern "C" fn atoi(texto: *const u8) -> i32 {
    // SAFETY: quem chama passa um texto terminado em NUL.
    unsafe { strtol(texto, std::ptr::null_mut(), 10) as i32 }
}

unsafe extern "C" fn atoll(texto: *const u8) -> i64 {
    // SAFETY: quem chama passa um texto terminado em NUL.
    unsafe { strtol(texto, std::ptr::null_mut(), 10) }
}

/// As variantes `_l` têm um argumento a mais, o locale, que o bionic não usa e que a ABI permite
/// ignorar; `long` e `long long` são o mesmo tipo.
pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "atoi" => atoi,
        "atoll" => atoll,
        "strtod" => strtod,
        "strtof" => strtof,
        "strtol" => strtol,
        "strtold" => strtold,
        "strtold_l" => strtold,
        "strtoll" => strtol,
        "strtoll_l" => strtol,
        "strtoul" => strtoul,
        "strtoull" => strtoul,
        "strtoull_l" => strtoul,
        "wcstod" => wcstod,
        "wcstof" => wcstof,
        "wcstol" => wcstol,
        "wcstold" => wcstold,
        "wcstoll" => wcstol,
        "wcstoul" => wcstoul,
        "wcstoull" => wcstoul,
    }
}

#[cfg(test)]
mod testes;
