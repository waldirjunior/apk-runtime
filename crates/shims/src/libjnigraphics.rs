// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `libjnigraphics`: os pixels de um `android.graphics.Bitmap`, pelas funções do `libhwui` que a cola
//! registra.

use std::ffi::{c_int, c_void};

use crate::exportacao::{Exportacao, tabela};
use crate::ligacoes::{self, env_do_art};
use crate::registro;

/// `ANDROID_BITMAP_RESULT_JNI_EXCEPTION`.
const FALHA: c_int = -2;

fn sem_ligacao(funcao: &str) -> c_int {
    registro::recusar(format!("{funcao}: a cola nao registrou as ligacoes"));
    FALHA
}

unsafe extern "C" fn informacao(
    env: *mut c_void,
    bitmap: *mut c_void,
    destino: *mut c_void,
) -> c_int {
    match ligacoes::atuais() {
        // SAFETY: a função registrada tem o contrato de AndroidBitmap_getInfo.
        Some(ligacoes) => unsafe {
            (ligacoes.informacao_do_bitmap)(env_do_art(env), bitmap, destino)
        },
        None => sem_ligacao("AndroidBitmap_getInfo"),
    }
}

unsafe extern "C" fn travar(
    env: *mut c_void,
    bitmap: *mut c_void,
    pixels: *mut *mut c_void,
) -> c_int {
    match ligacoes::atuais() {
        // SAFETY: a função registrada tem o contrato de AndroidBitmap_lockPixels.
        Some(ligacoes) => unsafe { (ligacoes.travar_pixels)(env_do_art(env), bitmap, pixels) },
        None => sem_ligacao("AndroidBitmap_lockPixels"),
    }
}

unsafe extern "C" fn destravar(env: *mut c_void, bitmap: *mut c_void) -> c_int {
    match ligacoes::atuais() {
        // SAFETY: a função registrada tem o contrato de AndroidBitmap_unlockPixels.
        Some(ligacoes) => unsafe { (ligacoes.destravar_pixels)(env_do_art(env), bitmap) },
        None => sem_ligacao("AndroidBitmap_unlockPixels"),
    }
}

pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "AndroidBitmap_getInfo" => informacao,
        "AndroidBitmap_lockPixels" => travar,
        "AndroidBitmap_unlockPixels" => destravar,
    }
}
