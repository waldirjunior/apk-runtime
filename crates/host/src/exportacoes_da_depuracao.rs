// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C de `include/host/depuracao.h`: o registro de depuração do processo.

use std::ffi::{CStr, c_char};

use crate::depuracao::{RegistroDeDepuracao, pares};

/// # Safety
/// `texto` é uma string C válida.
unsafe fn texto(texto: *const c_char) -> String {
    // SAFETY: pelo contrato da função.
    unsafe { CStr::from_ptr(texto) }
        .to_string_lossy()
        .into_owned()
}

/// # Safety
/// `dados` aponta `quantos` strings C válidas.
unsafe fn dados(dados: *const *const c_char, quantos: usize) -> Vec<(String, String)> {
    if quantos == 0 {
        return Vec::new();
    }
    // SAFETY: pelo contrato da função.
    let lista = unsafe { std::slice::from_raw_parts(dados, quantos) };
    // SAFETY: cada elemento é uma string C válida, pelo contrato da função.
    pares(lista.iter().map(|&item| unsafe { texto(item) }).collect())
}

/// Começa uma operação e devolve o identificador que a encerra.
///
/// # Safety
/// `nome` é uma string C válida e `dados` aponta `quantos` strings C válidas.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_depuracao_iniciar(
    nome: *const c_char,
    dados_: *const *const c_char,
    quantos: usize,
    instante_ms: i64,
) -> u64 {
    // SAFETY: pelo contrato da função.
    let (nome, dados) = unsafe { (texto(nome), dados(dados_, quantos)) };
    RegistroDeDepuracao::do_processo().iniciar(nome, dados, instante_ms)
}

/// # Safety
/// `dados` aponta `quantos` strings C válidas.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_depuracao_encerrar(
    id: u64,
    dados_: *const *const c_char,
    quantos: usize,
    instante_ms: i64,
) {
    // SAFETY: pelo contrato da função.
    let dados = unsafe { dados(dados_, quantos) };
    RegistroDeDepuracao::do_processo().encerrar(id, dados, instante_ms);
}

/// # Safety
/// `nome` é uma string C válida e `dados` aponta `quantos` strings C válidas.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_depuracao_registrar(
    nome: *const c_char,
    dados_: *const *const c_char,
    quantos: usize,
    instante_ms: i64,
) {
    // SAFETY: pelo contrato da função.
    let (nome, dados) = unsafe { (texto(nome), dados(dados_, quantos)) };
    RegistroDeDepuracao::do_processo().registrar(nome, dados, instante_ms);
}
