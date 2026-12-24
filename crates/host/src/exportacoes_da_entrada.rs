// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C de `include/host/entrada.h`: os canais de entrada e os mapas de caracteres de
//! teclado, para os nativos de `android.view.InputChannel` e `android.view.KeyCharacterMap` em
//! glue/jni.

use std::ffi::{CStr, CString, c_char, c_void};

use crate::constantes;
use crate::entrada::CanalDeEntrada;
use crate::mapa_de_teclas::{MapaDeTeclas, TeclaDoTexto};

fn errno(erro: &std::io::Error) -> i32 {
    constantes::errno_para_android(erro.raw_os_error().unwrap_or(libc::EIO))
}

/// O par de canais em `sistema` e `janela`; devolve 0 ou o errno do Android.
///
/// # Safety
/// `nome` é uma string C válida; `sistema` e `janela` são graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_canal_par(
    nome: *const c_char,
    sistema: *mut *mut CanalDeEntrada,
    janela: *mut *mut CanalDeEntrada,
) -> i32 {
    // SAFETY: pelo contrato da função.
    let nome = unsafe { CStr::from_ptr(nome) }.to_string_lossy();
    match CanalDeEntrada::par(&nome) {
        Ok((s, j)) => {
            // SAFETY: ponteiros graváveis, pelo contrato da função.
            unsafe {
                *sistema = Box::into_raw(Box::new(s));
                *janela = Box::into_raw(Box::new(j));
            }
            0
        }
        Err(e) => errno(&e),
    }
}

/// Outro canal sobre o mesmo socket, ou nulo com o errno do Android em `*erro`.
///
/// # Safety
/// `canal` é um canal vivo; `erro` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_canal_duplicar(
    canal: *const CanalDeEntrada,
    erro: *mut i32,
) -> *mut CanalDeEntrada {
    // SAFETY: pelo contrato da função.
    match unsafe { (*canal).duplicar() } {
        Ok(copia) => Box::into_raw(Box::new(copia)),
        Err(e) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *erro = errno(&e) };
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `canal` é um canal vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_canal_descritor(canal: *const CanalDeEntrada) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { (*canal).descritor() }
}

/// O número do par de canais no processo, igual nos dois lados e nas cópias deles; nunca 0.
///
/// # Safety
/// `canal` é um canal vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_canal_identificador(canal: *const CanalDeEntrada) -> u64 {
    // SAFETY: pelo contrato da função.
    unsafe { (*canal).identificador() }
}

/// # Safety
/// `canal` veio de `host_canal_par` ou `host_canal_duplicar` e não é usado depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_canal_destruir(canal: *mut CanalDeEntrada) {
    // SAFETY: pelo contrato da função.
    drop(unsafe { Box::from_raw(canal) });
}

/// O mapa de caracteres de teclado lido de `texto` (`tamanho` bytes em UTF-8), ou nulo com a
/// mensagem de erro, com o arquivo e a linha, em `*erro`, que se libera com
/// `host_mapa_de_teclas_liberar_erro`. `nome` só nomeia o mapa nos erros.
///
/// # Safety
/// `nome` é uma string C válida; `texto` tem `tamanho` bytes legíveis; `erro` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_mapa_de_teclas_ler(
    nome: *const c_char,
    texto: *const u8,
    tamanho: usize,
    erro: *mut *mut c_char,
) -> *mut MapaDeTeclas {
    // SAFETY: pelo contrato da função.
    let nome = unsafe { CStr::from_ptr(nome) }.to_string_lossy();
    // SAFETY: pelo contrato da função.
    let bytes = unsafe { std::slice::from_raw_parts(texto, tamanho) };
    let resultado = std::str::from_utf8(bytes)
        .map_err(|e| format!("{nome}: o mapa não está em UTF-8: {e}"))
        .and_then(|texto| MapaDeTeclas::ler(&nome, texto).map_err(|e| e.to_string()));
    match resultado {
        Ok(mapa) => Box::into_raw(Box::new(mapa)),
        Err(mensagem) => {
            let mensagem = CString::new(mensagem.replace('\0', " ")).expect("sem byte nulo");
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *erro = mensagem.into_raw() };
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `erro` veio de `host_mapa_de_teclas_ler` e não é usado depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_mapa_de_teclas_liberar_erro(erro: *mut c_char) {
    // SAFETY: pelo contrato da função.
    drop(unsafe { CString::from_raw(erro) });
}

/// # Safety
/// `mapa` veio de `host_mapa_de_teclas_ler` e não é usado depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_mapa_de_teclas_destruir(mapa: *mut MapaDeTeclas) {
    // SAFETY: pelo contrato da função.
    drop(unsafe { Box::from_raw(mapa) });
}

/// O tipo do teclado, com os valores de KeyCharacterMap.NUMERIC e seguintes.
///
/// # Safety
/// `mapa` é um mapa vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_mapa_de_teclas_tipo(mapa: *const MapaDeTeclas) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { (*mapa).tipo() as i32 }
}

/// O caractere UTF-16 impresso na tecla, ou 0.
///
/// # Safety
/// `mapa` é um mapa vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_mapa_de_teclas_rotulo(mapa: *const MapaDeTeclas, codigo: i32) -> u16 {
    // SAFETY: pelo contrato da função.
    unsafe { (*mapa).rotulo(codigo) }
}

/// O número ou símbolo UTF-16 que a tecla dá num teclado de telefone, ou 0.
///
/// # Safety
/// `mapa` é um mapa vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_mapa_de_teclas_numero(mapa: *const MapaDeTeclas, codigo: i32) -> u16 {
    // SAFETY: pelo contrato da função.
    unsafe { (*mapa).numero(codigo) }
}

/// O caractere UTF-16 que a tecla produz com o estado meta, ou 0.
///
/// # Safety
/// `mapa` é um mapa vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_mapa_de_teclas_caractere(
    mapa: *const MapaDeTeclas,
    codigo: i32,
    meta: i32,
) -> u16 {
    // SAFETY: pelo contrato da função.
    unsafe { (*mapa).caractere(codigo, meta) }
}

/// Chama `receber` com cada tecla, apertada e solta, que digita o texto em UTF-16; falso, sem
/// chamar, se o teclado não tem tecla para um dos caracteres.
///
/// # Safety
/// `mapa` é um mapa vivo; `texto` tem `tamanho` unidades legíveis; `receber` aceita `contexto`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_mapa_de_teclas_do_texto(
    mapa: *const MapaDeTeclas,
    texto: *const u16,
    tamanho: usize,
    receber: unsafe extern "C" fn(*mut c_void, TeclaDoTexto),
    contexto: *mut c_void,
) -> bool {
    // SAFETY: pelo contrato da função.
    let (mapa, texto) = unsafe { (&*mapa, std::slice::from_raw_parts(texto, tamanho)) };
    let Some(teclas) = mapa.teclas_do_texto(texto) else {
        return false;
    };
    for tecla in teclas {
        // SAFETY: pelo contrato da função.
        unsafe { receber(contexto, tecla) };
    }
    true
}
