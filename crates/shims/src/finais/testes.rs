// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::cell::RefCell;

use super::*;

// Os registros rodam na thread que finaliza: cada teste guarda a ordem na própria thread.
thread_local! {
    static ORDEM: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn anotar(argumento: *mut c_void) {
    ORDEM.with(|o| o.borrow_mut().push(argumento as usize));
}

fn ordem() -> Vec<usize> {
    ORDEM.with(|o| o.take())
}

#[test]
fn cada_biblioteca_finaliza_so_os_seus() {
    let (a, b) = (0xA0, 0xB0);
    // SAFETY: a função aceita qualquer argumento.
    unsafe {
        for (argumento, dso) in [(1, a), (2, b), (3, a), (4, b)] {
            assert_eq!(cxa_atexit(Some(anotar), argumento, dso), 0);
        }
        assert_eq!(cxa_atexit(None, 0, a), -1);
    }
    cxa_finalize(a);
    assert_eq!(ordem(), [3, 1]);
    cxa_finalize(a);
    assert_eq!(ordem(), []);
    cxa_finalize(b);
    assert_eq!(ordem(), [4, 2]);
}

unsafe extern "C" fn registrar_outro(argumento: *mut c_void) {
    // SAFETY: a função aceita qualquer argumento.
    unsafe {
        anotar(argumento);
        cxa_atexit(Some(anotar), argumento as usize + 1, 0xC0);
    }
}

#[test]
fn registro_feito_durante_a_passagem_tambem_roda() {
    // SAFETY: as funções aceitam qualquer argumento.
    unsafe {
        cxa_atexit(Some(anotar), 1, 0xC0);
        cxa_atexit(Some(registrar_outro), 10, 0xC0);
    }
    cxa_finalize(0xC0);
    assert_eq!(ordem(), [10, 11, 1]);
}

static DA_THREAD_NA_ORDEM: Mutex<Vec<usize>> = Mutex::new(Vec::new());

unsafe extern "C" fn anotar_da_thread(argumento: *mut c_void) {
    let argumento = argumento as usize;
    trava(&DA_THREAD_NA_ORDEM).push(argumento);
    if argumento == 3 {
        // O destrutor de uma variável pode criar outra.
        cxa_thread_atexit(anotar_da_thread, 30 as *mut c_void, 0xD0);
    }
}

#[test]
fn destrutores_da_thread_ao_contrario_e_contados_por_biblioteca() {
    std::thread::spawn(|| {
        for i in 1..=3usize {
            cxa_thread_atexit(anotar_da_thread, i as *mut c_void, 0xD0);
        }
        assert_eq!(destrutores_de_thread_pendentes(0xC0..0xD1), 3);
        assert_eq!(destrutores_de_thread_pendentes(0xD1..0xE0), 0);
    })
    .join()
    .unwrap();
    assert_eq!(*trava(&DA_THREAD_NA_ORDEM), [3, 30, 2, 1]);
    assert_eq!(destrutores_de_thread_pendentes(0xC0..0xD1), 0);
}

extern "C" fn tratador() {}

#[test]
fn tratadores_de_fork_saem_com_a_biblioteca() {
    let quantos = |dso| trava(&BIFURCACOES).iter().filter(|b| b.dso == dso).count();
    assert_eq!(register_atfork(Some(tratador), None, None, 0xE0), 0);
    assert_eq!(
        register_atfork(None, Some(tratador), Some(tratador), 0xE1),
        0
    );
    assert_eq!((quantos(0xE0), quantos(0xE1)), (1, 1));
    cxa_finalize(0xE0);
    assert_eq!((quantos(0xE0), quantos(0xE1)), (0, 1));
    cxa_finalize(0xE1);
}
