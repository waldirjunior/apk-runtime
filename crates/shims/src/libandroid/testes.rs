// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

#[test]
fn sem_a_cola_e_sem_janela_as_funcoes_falham() {
    let nulo = std::ptr::null_mut::<c_void>();
    let chamar = |nome: &str| {
        let tabela = exportacoes();
        let endereco = tabela.iter().find(|e| e.nome == nome).unwrap().endereco;
        // SAFETY: as funções testadas recebem até quatro argumentos de registrador e devolvem um
        // número ou ponteiro.
        let funcao: extern "C" fn(*mut c_void, *mut c_void, usize, usize) -> usize =
            unsafe { std::mem::transmute(endereco) };
        funcao(nulo, nulo, 0, 0)
    };
    for nome in [
        "AAssetManager_fromJava",
        "AAssetManager_open",
        "AAsset_getBuffer",
        "ANativeWindow_fromSurface",
    ] {
        assert_eq!(chamar(nome), 0, "{nome}");
    }
    for nome in [
        "ANativeWindow_getFormat",
        "ANativeWindow_getHeight",
        "ANativeWindow_getWidth",
        "ANativeWindow_lock",
        "ANativeWindow_setBuffersGeometry",
        "ANativeWindow_unlockAndPost",
    ] {
        assert_eq!(chamar(nome) as i32, -22, "{nome}");
    }
    assert_eq!(chamar("AAsset_read") as i32, -1);
}

#[test]
fn a_jnienv_do_art_e_o_segundo_campo() {
    let mut do_app = [0x10usize, 0x20];
    // SAFETY: o objeto tem os dois ponteiros da JNIEnv do app.
    unsafe {
        assert_eq!(env_do_art(do_app.as_mut_ptr().cast()) as usize, 0x20);
        assert!(env_do_art(std::ptr::null_mut()).is_null());
    }
}
