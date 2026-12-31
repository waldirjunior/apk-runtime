// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que o Linux tem de próprio nas threads.

use std::ffi::{CStr, c_void};

use super::super::{Resultado, conferir_codigo};
pub use super::posix::*;

/// O `PTHREAD_KEYS_MAX` da glibc: a chave é menor que isto.
pub const CHAVES: usize = 1024;

/// O id da thread no kernel (`gettid(2)`): positivo, único entre as vivas, e igual ao pid na
/// thread principal.
pub fn id() -> i32 {
    // SAFETY: `SYS_gettid` não tem pré-condição e não falha.
    unsafe { libc::syscall(libc::SYS_gettid) as i32 }
}

/// O endereço mais baixo e o tamanho da pilha de uma thread, também na principal.
///
/// # Safety
/// A thread existe.
pub unsafe fn pilha(thread: usize) -> (usize, usize) {
    let mut atributos = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
    // SAFETY: pelo contrato da função, a thread existe; `pthread_getattr_np` inicializa `atributos`.
    let obtido =
        unsafe { libc::pthread_getattr_np(thread as libc::pthread_t, atributos.as_mut_ptr()) };
    assert_eq!(obtido, 0, "pthread_getattr_np falhou com {obtido}");
    // SAFETY: inicializado por `pthread_getattr_np`.
    let mut atributos = unsafe { atributos.assume_init() };
    let mut base: *mut c_void = std::ptr::null_mut();
    let mut tamanho: usize = 0;
    // SAFETY: `atributos` está inicializado; as saídas são variáveis locais.
    let lido = unsafe { libc::pthread_attr_getstack(&atributos, &mut base, &mut tamanho) };
    // SAFETY: `atributos` foi inicializado acima e não é mais usado.
    unsafe { libc::pthread_attr_destroy(&mut atributos) };
    assert_eq!(lido, 0, "pthread_attr_getstack falhou com {lido}");
    (base as usize, tamanho)
}

pub fn nome() -> Vec<u8> {
    let mut nome = [0 as libc::c_char; 64];
    // SAFETY: o buffer tem o tamanho passado, e a função termina o nome em NUL.
    unsafe { libc::pthread_getname_np(libc::pthread_self(), nome.as_mut_ptr(), nome.len()) };
    // SAFETY: terminado em NUL, pela chamada acima ou pelo valor inicial.
    unsafe { CStr::from_ptr(nome.as_ptr()) }
        .to_bytes()
        .to_owned()
}

/// O nome da thread que chama (aceita os 15 bytes do Linux/Android; mais que isso devolve `ERANGE`).
pub fn definir_nome(nome: &CStr) -> Resultado<()> {
    // SAFETY: o nome é uma string C viva durante a chamada.
    conferir_codigo(unsafe { libc::pthread_setname_np(libc::pthread_self(), nome.as_ptr()) })
}

/// A CPU em que a thread está.
pub fn cpu() -> u32 {
    // SAFETY: `sched_getcpu` não tem pré-condição.
    let numero = unsafe { libc::sched_getcpu() };
    u32::try_from(numero).unwrap_or(0)
}
