// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `libandroid`: os assets, pelas funções do `libandroidfw` que a cola registra; as marcas de
//! rastreamento, com ele desligado; e as janelas nativas, que o Runtime não tem para o app.

use std::ffi::{c_char, c_int, c_void};

use crate::errno::EINVAL;
use crate::exportacao::{Exportacao, tabela};
use crate::ligacoes::{self, Ligacoes, env_do_art};
use crate::registro;

/// A ligação pedida, ou o registro da falta dela.
fn ligadas(funcao: &str) -> Option<&'static Ligacoes> {
    let ligacoes = ligacoes::atuais();
    if ligacoes.is_none() {
        registro::recusar(format!("{funcao}: a cola nao registrou as ligacoes"));
    }
    ligacoes
}

macro_rules! dos_assets {
    ($($nome:ident => $campo:ident($($arg:ident: $tipo:ty),+) -> $retorno:ty, $falha:expr;)+) => {$(
        unsafe extern "C" fn $nome($($arg: $tipo),+) -> $retorno {
            match ligadas(stringify!($nome)) {
                // SAFETY: a função registrada tem o contrato da de mesmo nome no Android.
                Some(ligacoes) => unsafe { (ligacoes.$campo)($($arg),+) },
                None => $falha,
            }
        }
    )+};
}

mod assets {
    #![allow(non_snake_case, reason = "os nomes são os da API do NDK")]
    use super::*;

    dos_assets! {
        AAssetManager_open => abrir_asset(gerente: *mut c_void, nome: *const c_char, modo: c_int)
            -> *mut c_void, std::ptr::null_mut();
        AAsset_read => ler_asset(asset: *mut c_void, destino: *mut c_void, tamanho: usize)
            -> c_int, -1;
        AAsset_getBuffer => conteudo_do_asset(asset: *mut c_void)
            -> *const c_void, std::ptr::null();
        AAsset_getLength => tamanho_do_asset(asset: *mut c_void) -> i64, 0;
        AAsset_close => fechar_asset(asset: *mut c_void) -> (), ();
    }

    unsafe extern "C" fn AAssetManager_fromJava(
        env: *mut c_void,
        gerente: *mut c_void,
    ) -> *mut c_void {
        match ligadas("AAssetManager_fromJava") {
            // SAFETY: a função registrada tem o contrato da de mesmo nome, com a JNIEnv do ART.
            Some(ligacoes) => unsafe { (ligacoes.assets_do_java)(env_do_art(env), gerente) },
            None => std::ptr::null_mut(),
        }
    }

    pub fn exportacoes() -> Vec<Exportacao> {
        tabela! {
            "AAssetManager_fromJava" => AAssetManager_fromJava,
            "AAssetManager_open" => AAssetManager_open,
            "AAsset_close" => AAsset_close,
            "AAsset_getBuffer" => AAsset_getBuffer,
            "AAsset_getLength" => AAsset_getLength,
            "AAsset_read" => AAsset_read,
        }
    }
}

/// Uma marca só existe com o rastreamento ligado, e no Runtime ele não tem quem o ligue: é o que
/// estas funções fazem num aparelho sem rastreador, como o `android.os.Trace` da cola.
extern "C" fn iniciar_trecho(_nome: *const c_char) {}

extern "C" fn terminar_trecho() {}

fn sem_janela(funcao: &str) -> i32 {
    registro::recusar(format!(
        "{funcao}: o Runtime nao tem janela nativa para o app"
    ));
    -EINVAL
}

extern "C" fn janela_da_superficie(_env: *mut c_void, _superficie: *mut c_void) -> *mut c_void {
    sem_janela("ANativeWindow_fromSurface");
    std::ptr::null_mut()
}

extern "C" fn soltar_janela(_janela: *mut c_void) {
    sem_janela("ANativeWindow_release");
}

extern "C" fn largura(_janela: *mut c_void) -> i32 {
    sem_janela("ANativeWindow_getWidth")
}

extern "C" fn altura(_janela: *mut c_void) -> i32 {
    sem_janela("ANativeWindow_getHeight")
}

extern "C" fn formato(_janela: *mut c_void) -> i32 {
    sem_janela("ANativeWindow_getFormat")
}

extern "C" fn definir_geometria(_janela: *mut c_void, _l: i32, _a: i32, _formato: i32) -> i32 {
    sem_janela("ANativeWindow_setBuffersGeometry")
}

extern "C" fn travar(_janela: *mut c_void, _bloco: *mut c_void, _sujo: *mut c_void) -> i32 {
    sem_janela("ANativeWindow_lock")
}

extern "C" fn destravar(_janela: *mut c_void) -> i32 {
    sem_janela("ANativeWindow_unlockAndPost")
}

pub fn exportacoes() -> Vec<Exportacao> {
    let mut funcoes = tabela! {
        "ANativeWindow_fromSurface" => janela_da_superficie,
        "ANativeWindow_getFormat" => formato,
        "ANativeWindow_getHeight" => altura,
        "ANativeWindow_getWidth" => largura,
        "ANativeWindow_lock" => travar,
        "ANativeWindow_release" => soltar_janela,
        "ANativeWindow_setBuffersGeometry" => definir_geometria,
        "ANativeWindow_unlockAndPost" => destravar,
        "ATrace_beginSection" => iniciar_trecho,
        "ATrace_endSection" => terminar_trecho,
    };
    funcoes.extend(assets::exportacoes());
    funcoes
}

#[cfg(test)]
mod testes;
