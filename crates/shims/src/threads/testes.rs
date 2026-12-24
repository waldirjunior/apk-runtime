// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::mem::offset_of;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

const EDEADLK: i32 = 35;

/// Cria pela função do Android e espera o fim.
fn rodar(atributos: *const Atributos, inicio: Inicio, argumento: usize) -> usize {
    let (mut thread, mut retorno) = (0, std::ptr::null_mut());
    // SAFETY: saídas locais; a thread é esperada aqui.
    unsafe {
        assert_eq!(
            create(&mut thread, atributos, inicio, argumento as *mut c_void),
            0
        );
        assert_eq!(join(thread, &mut retorno), 0);
    }
    retorno as usize
}

#[test]
fn atributos_no_layout_do_android() {
    assert_eq!(size_of::<Atributos>(), 56);
    assert_eq!(offset_of!(Atributos, tamanho_da_pilha), 16);
    assert_eq!(offset_of!(Atributos, politica), 32);
    let mut atributos = Atributos::padrao();
    let (mut base, mut tamanho, mut guarda) = (1, 0, 0);
    // SAFETY: atributos e saídas locais.
    unsafe {
        assert_eq!(attr_init(&mut atributos), 0);
        assert_eq!(attr_setstacksize(&mut atributos, 1000), EINVAL);
        assert_eq!(attr_setstacksize(&mut atributos, 1 << 20), 0);
        assert_eq!(attr_getstack(&atributos, &mut base, &mut tamanho), 0);
        assert_eq!(attr_getguardsize(&atributos, &mut guarda), 0);
        assert_eq!((base, tamanho, guarda), (0, 1 << 20, 16384));
        assert_eq!(attr_destroy(&mut atributos), 0);
    }
    assert_eq!(atributos.marcas, 0x4242_4242);
}

extern "C" fn pilha_da_thread(_: *mut c_void) -> *mut c_void {
    let mut atributos = Atributos::padrao();
    let (mut base, mut tamanho) = (0, 0);
    // SAFETY: a thread é a própria, e as saídas são locais.
    unsafe {
        assert_eq!(getattr_np(atual(), &mut atributos), 0);
        attr_getstack(&atributos, &mut base, &mut tamanho);
    }
    // Uma variável local está dentro da pilha informada.
    assert!((base..base + tamanho).contains(&(&raw const tamanho as usize)));
    tamanho as *mut c_void
}

#[test]
fn pilha_pedida_e_padrao() {
    let mut atributos = Atributos::padrao();
    assert!(rodar(std::ptr::null(), pilha_da_thread, 0) >= PILHA_PADRAO);
    // SAFETY: atributos locais.
    unsafe { attr_setstacksize(&mut atributos, (3 << 20) + 1) };
    assert!(rodar(&atributos, pilha_da_thread, 0) > 3 << 20);
}

extern "C" fn nome_e_id(_: *mut c_void) -> *mut c_void {
    // SAFETY: nomes constantes.
    unsafe {
        assert_eq!(setname_np(atual(), c"quinze_letras_".as_ptr()), 0);
        assert_eq!(setname_np(atual(), c"dezesseis_letras".as_ptr()), ERANGE);
        assert_eq!(setname_np(atual() + 16, c"outra".as_ptr()), ESRCH);
    }
    assert_eq!(hospedeiro::nome(), b"quinze_letras_");
    assert_eq!(id(), hospedeiro::id());
    id() as usize as *mut c_void
}

#[test]
fn identidade() {
    let da_outra = rodar(std::ptr::null(), nome_e_id, 0) as i32;
    assert!(da_outra > 0);
    assert_ne!(da_outra, id());
    assert_eq!(equal(atual(), atual()), 1);
    assert_eq!(equal(atual(), 1), 0);
    assert_eq!(sched_yield(), 0);
}

#[test]
fn politicas_de_um_app() {
    let eu = atual();
    // SAFETY: parâmetros locais.
    unsafe {
        assert_eq!(setschedparam(eu, 0, &0), 0);
        assert_eq!(setschedparam(eu, 0, &5), EINVAL);
        assert_eq!(setschedparam(eu, 1, &10), EPERM);
        assert_eq!(setschedparam(eu, 9, &0), EINVAL);
        let (mut politica, mut prioridade) = (9, 9);
        assert_eq!(getschedparam(eu, &mut politica, &mut prioridade), 0);
        assert_eq!((politica, prioridade), (0, 0));
    }
}

static DESTRUIDOS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn destruir(valor: *mut c_void) {
    DESTRUIDOS.fetch_add(valor as usize, Ordering::Relaxed);
}

extern "C" fn usar_chave(chave: *mut c_void) -> *mut c_void {
    let chave = chave as usize as u32;
    assert!(getspecific(chave).is_null());
    // SAFETY: o destrutor aceita qualquer valor.
    assert_eq!(unsafe { setspecific(chave, 40 as *const c_void) }, 0);
    getspecific(chave)
}

#[test]
fn valores_por_thread() {
    let mut chave = 0;
    // SAFETY: saída local; o destrutor aceita qualquer valor.
    unsafe {
        assert_eq!(key_create(&mut chave, Some(destruir)), 0);
        // Como no bionic, a chave é negativa: serve de marca de que é válida.
        assert!((chave as i32) < 0);
        assert_eq!(rodar(std::ptr::null(), usar_chave, chave as usize), 40);
        assert_eq!(DESTRUIDOS.load(Ordering::Relaxed), 40);
        assert!(getspecific(chave).is_null());
        assert_eq!(key_delete(chave), 0);
        assert_ne!(key_delete(chave), 0);
        for invalida in [0, 5, CHAVE_VALIDA | 5000] {
            assert!(getspecific(invalida).is_null());
            assert_eq!(setspecific(invalida, std::ptr::null()), EINVAL);
            assert_eq!(key_delete(invalida), EINVAL);
        }
    }
}

#[test]
fn erros_das_threads() {
    // SAFETY: a própria thread existe.
    unsafe {
        assert_eq!(join(atual(), std::ptr::null_mut()), EDEADLK);
        assert_eq!(kill(0, 0), ESRCH);
        assert_eq!(kill(atual(), 0), 0);
        assert_eq!(kill(atual(), 1000), EINVAL);
    }
}

#[test]
fn mascara_de_sinais_com_os_numeros_do_android() {
    std::thread::spawn(|| {
        // SIGUSR1 é 10 no Android e 30 no macOS; SIGCHLD, 17 e 20.
        let (usr1, chld) = (1u64 << 9, 1u64 << 16);
        let mut anterior = 0;
        // SAFETY: conjuntos locais.
        unsafe {
            assert_eq!(sigmask(2, &(usr1 | chld), &mut anterior), 0);
            assert_eq!(sigmask(0, std::ptr::null(), &mut anterior), 0);
            assert_eq!(anterior, usr1 | chld);
            assert_eq!(sigmask(1, &usr1, std::ptr::null_mut()), 0);
            assert_eq!(sigmask(0, &0, &mut anterior), 0);
            assert_eq!(anterior, chld);
            assert_eq!(sigmask(3, &usr1, std::ptr::null_mut()), EINVAL);
        }
    })
    .join()
    .unwrap();
}
