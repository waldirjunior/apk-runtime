// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que os shims pedem às bibliotecas C++ do Runtime (o log e as propriedades do sistema, os assets
//! do `libandroidfw`, os bitmaps do `libhwui`), por funções C que a cola registra: este crate não
//! liga com elas. A interface em C é `include/shims/ligacoes.h`.
//!
//! Sem registro, a função do Android falha como falharia num aparelho e escreve o motivo no log.

use std::ffi::{c_char, c_int, c_void};
use std::sync::OnceLock;

/// `struct shims_ligacoes` do cabeçalho em C. As funções têm a assinatura e o comportamento das de
/// mesmo papel no Android; nenhum tipo delas muda entre as duas ABIs.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Ligacoes {
    /// `__android_log_write`
    pub escrever_log: unsafe extern "C" fn(c_int, *const c_char, *const c_char) -> c_int,
    /// `__system_property_get`
    pub propriedade: unsafe extern "C" fn(*const c_char, *mut c_char) -> c_int,
    /// `AAssetManager_fromJava`
    pub assets_do_java: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void,
    /// `AAssetManager_open`
    pub abrir_asset: unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> *mut c_void,
    /// `AAsset_read`
    pub ler_asset: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> c_int,
    /// `AAsset_getBuffer`
    pub conteudo_do_asset: unsafe extern "C" fn(*mut c_void) -> *const c_void,
    /// `AAsset_getLength`
    pub tamanho_do_asset: unsafe extern "C" fn(*mut c_void) -> i64,
    /// `AAsset_close`
    pub fechar_asset: unsafe extern "C" fn(*mut c_void),
    /// `AndroidBitmap_getInfo`
    pub informacao_do_bitmap: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int,
    /// `AndroidBitmap_lockPixels`
    pub travar_pixels: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> c_int,
    /// `AndroidBitmap_unlockPixels`
    pub destravar_pixels: unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int,
}

static LIGACOES: OnceLock<Ligacoes> = OnceLock::new();

/// Registra as funções, uma vez no processo; devolve `false` se já havia um registro.
///
/// # Safety
/// `ligacoes` aponta para a estrutura preenchida, com funções que vivem até o fim do processo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shims_ligar(ligacoes: *const Ligacoes) -> bool {
    // SAFETY: pelo contrato da função.
    LIGACOES.set(unsafe { *ligacoes }).is_ok()
}

pub fn atuais() -> Option<&'static Ligacoes> {
    LIGACOES.get()
}

/// A `JNIEnv` do ART por trás da que o app tem. O loader dá ao app uma própria, com as funções na
/// ABI do Android e a do ART no segundo campo (`Ambiente`, em `crates/loader/src/jni.rs`); as
/// bibliotecas do Runtime só conhecem a do ART.
///
/// # Safety
/// `env` é nula ou a `JNIEnv` que o loader deu ao app.
pub unsafe fn env_do_art(env: *mut c_void) -> *mut c_void {
    if env.is_null() {
        return env;
    }
    // SAFETY: pelo contrato da função, o objeto tem dois ponteiros.
    unsafe { *env.cast::<*mut c_void>().add(1) }
}
