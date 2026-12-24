// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `liblog`: as mensagens vão para o mesmo destino do `android.util.Log`.

use std::ffi::{CStr, c_char};

use crate::entrada_variadica;
use crate::exportacao::{Exportacao, tabela};
use crate::formatacao::{Bloco, formatar};
use crate::registro::{self, FATAL};
use crate::variadicas::VaList;

/// `LOG_BUF_SIZE`: o que passa disto é cortado.
const MAIOR_LINHA: usize = 1024;

/// A etiqueta do app; nula vale por vazia.
///
/// # Safety
/// `etiqueta` é nula ou uma string C que vive enquanto o resultado for usado.
unsafe fn etiqueta<'a>(etiqueta: *const c_char) -> &'a CStr {
    if etiqueta.is_null() {
        c""
    } else {
        // SAFETY: pelo contrato da função.
        unsafe { CStr::from_ptr(etiqueta) }
    }
}

/// Escreve no log; uma mensagem fatal também fica como a do fim do processo.
fn escrever(prioridade: i32, etiqueta: &CStr, texto: &CStr) -> i32 {
    if prioridade == FATAL {
        registro::definir_mensagem_final(texto);
    }
    registro::escrever(prioridade, etiqueta, texto)
}

/// Formata numa linha do log, cortada no tamanho dela.
///
/// # Safety
/// Como `vsnprintf`.
unsafe fn com_linha<T>(formato: *const u8, lista: *mut VaList, usar: impl FnOnce(&CStr) -> T) -> T {
    let mut linha = [0u8; MAIOR_LINHA];
    // SAFETY: pelo contrato da função; a linha tem o tamanho passado.
    unsafe {
        let mut bloco = Bloco::novo(linha.as_mut_ptr(), linha.len());
        // Um formato que falha no meio deixa na linha o que veio antes dele.
        let _ = formatar(&mut bloco, formato, lista);
        bloco.terminar();
    }
    usar(CStr::from_bytes_until_nul(&linha).unwrap_or_default())
}

unsafe extern "C" fn log_write(prioridade: i32, nome: *const c_char, texto: *const c_char) -> i32 {
    // SAFETY: como __android_log_write.
    unsafe { escrever(prioridade, etiqueta(nome), etiqueta(texto)) }
}

unsafe extern "C" fn log_vprint(
    prioridade: i32,
    nome: *const c_char,
    formato: *const u8,
    lista: *mut VaList,
) -> i32 {
    // SAFETY: como __android_log_vprint.
    unsafe {
        let nome = etiqueta(nome);
        com_linha(formato, lista, |texto| escrever(prioridade, nome, texto))
    }
}

unsafe extern "C" fn log_vassert(
    condicao: *const c_char,
    nome: *const c_char,
    formato: *const u8,
    lista: *mut VaList,
) {
    // SAFETY: como __android_log_assert: o formato pode ser nulo.
    unsafe {
        let nome = etiqueta(nome);
        if !formato.is_null() {
            com_linha(formato, lista, |texto| escrever(FATAL, nome, texto));
        } else if !condicao.is_null() {
            let texto = [b"Assertion failed: ", CStr::from_ptr(condicao).to_bytes()].concat();
            escrever(FATAL, nome, &registro::em_c(texto));
        } else {
            escrever(FATAL, nome, c"Unspecified assertion failed");
        }
    }
    registro::abortar()
}

entrada_variadica!(fn log_print, fixos = 3, log_vprint);
entrada_variadica!(fn log_assert, fixos = 3, log_vassert);

// Ver `fluxos::exportacoes` sobre o `inline`.
#[inline(never)]
pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "__android_log_assert" => log_assert,
        "__android_log_print" => log_print,
        "__android_log_vprint" => log_vprint,
        "__android_log_write" => log_write,
    }
}

#[cfg(test)]
mod testes;
