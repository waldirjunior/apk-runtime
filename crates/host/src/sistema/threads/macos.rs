// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que o macOS tem de próprio nas threads.

use std::ffi::CStr;

use super::super::{Resultado, conferir_codigo};
pub use super::posix::*;

/// Quantas chaves de valor por thread o hospedeiro numera; a chave é menor que isto.
pub const CHAVES: usize = 768;

/// O id da thread no processo, como o `gettid` do Android vê: positivo e único entre as vivas. O da
/// principal é o do processo, como no Linux; o das outras é o que o libcore do Runtime dá ao Java
/// (`Process.myTid`).
pub fn id() -> i32 {
    // SAFETY: pthread_main_np e getpid não têm pré-condição.
    if unsafe { libc::pthread_main_np() } == 1 {
        // SAFETY: como acima.
        return unsafe { libc::getpid() };
    }
    let mut id = 0u64;
    // SAFETY: thread 0 é a própria, e a saída é uma variável local.
    unsafe { libc::pthread_threadid_np(0, &mut id) };
    id as i32
}

/// O endereço mais baixo e o tamanho da pilha de uma thread.
///
/// # Safety
/// A thread existe.
pub unsafe fn pilha(thread: usize) -> (usize, usize) {
    // SAFETY: pelo contrato da função.
    let (topo, tamanho) = unsafe {
        (
            libc::pthread_get_stackaddr_np(thread) as usize,
            libc::pthread_get_stacksize_np(thread),
        )
    };
    (topo - tamanho, tamanho)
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

/// O nome da thread que chama; o macOS não troca o de outra.
pub fn definir_nome(nome: &CStr) -> Resultado<()> {
    // SAFETY: o nome é uma string C viva durante a chamada.
    conferir_codigo(unsafe { libc::pthread_setname_np(nome.as_ptr()) })
}

/// A CPU em que a thread está.
pub fn cpu() -> u32 {
    let mut cpu = 0usize;
    // SAFETY: a saída é uma variável local.
    unsafe { libc::pthread_cpu_number_np(&mut cpu) };
    cpu as u32
}
