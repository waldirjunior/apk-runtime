// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As threads do POSIX.

use std::ffi::c_void;

use super::super::{Resultado, conferir_codigo, memoria, traduzir};
use super::{Destrutor, Inicio, Opcoes};
use crate::constantes::Categoria;

unsafe extern "C" {
    fn pthread_attr_setstack(
        atributos: *mut libc::pthread_attr_t,
        base: *mut c_void,
        tamanho: usize,
    ) -> i32;
    fn pthread_attr_setguardsize(atributos: *mut libc::pthread_attr_t, tamanho: usize) -> i32;
}

/// # Safety
/// `inicio` pode rodar com `argumento` em outra thread, e a pilha dada, se houver, vive até a
/// thread acabar.
pub unsafe fn criar(opcoes: &Opcoes, inicio: Inicio, argumento: *mut c_void) -> Resultado<usize> {
    let pagina = memoria::tamanho_da_pagina();
    let mut atributos = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
    // SAFETY: inicia os atributos locais.
    conferir_codigo(unsafe { libc::pthread_attr_init(atributos.as_mut_ptr()) })?;
    // SAFETY: iniciados acima.
    let mut atributos = unsafe { atributos.assume_init() };
    let tamanho = opcoes.tamanho_da_pilha.next_multiple_of(pagina);
    // SAFETY: os atributos estão iniciados; a pilha dada vale pelo contrato da função.
    let configurado = conferir_codigo(unsafe {
        match opcoes.pilha {
            Some(base) => pthread_attr_setstack(&mut atributos, base as *mut c_void, tamanho),
            None => libc::pthread_attr_setstacksize(&mut atributos, tamanho),
        }
    })
    .and_then(|()| {
        // SAFETY: os atributos estão iniciados.
        conferir_codigo(unsafe {
            pthread_attr_setguardsize(&mut atributos, opcoes.guarda.next_multiple_of(pagina))
        })
    })
    .and_then(|()| {
        let estado = if opcoes.destacada {
            libc::PTHREAD_CREATE_DETACHED
        } else {
            libc::PTHREAD_CREATE_JOINABLE
        };
        // SAFETY: os atributos estão iniciados.
        conferir_codigo(unsafe { libc::pthread_attr_setdetachstate(&mut atributos, estado) })
    });
    let mut thread: libc::pthread_t = 0;
    let resultado = configurado.and_then(|()| {
        // SAFETY: atributos iniciados; início e argumento valem pelo contrato da função.
        conferir_codigo(unsafe { libc::pthread_create(&mut thread, &atributos, inicio, argumento) })
    });
    // SAFETY: os atributos foram iniciados e não são mais usados.
    unsafe { libc::pthread_attr_destroy(&mut atributos) };
    resultado.map(|()| thread as usize)
}

/// # Safety
/// A thread existe, não é destacada e ninguém mais espera por ela.
pub unsafe fn esperar_fim(thread: usize) -> Resultado<*mut c_void> {
    let mut retorno = std::ptr::null_mut();
    // SAFETY: pelo contrato da função.
    conferir_codigo(unsafe { libc::pthread_join(thread as libc::pthread_t, &mut retorno) })?;
    Ok(retorno)
}

/// # Safety
/// A thread existe e não é destacada.
pub unsafe fn destacar(thread: usize) -> Resultado<()> {
    // SAFETY: pelo contrato da função.
    conferir_codigo(unsafe { libc::pthread_detach(thread as libc::pthread_t) })
}

pub fn atual() -> usize {
    // SAFETY: pthread_self não tem pré-condição.
    unsafe { libc::pthread_self() as usize }
}

/// Manda o sinal (número do Android) a uma thread do processo.
///
/// # Safety
/// A thread existe.
pub unsafe fn sinalizar(thread: usize, sinal_android: i32) -> Resultado<()> {
    let sinal = traduzir(Categoria::Sinal, sinal_android)?;
    // SAFETY: pelo contrato da função.
    conferir_codigo(unsafe { libc::pthread_kill(thread as libc::pthread_t, sinal) })
}

pub fn ceder() {
    // SAFETY: sched_yield não tem pré-condição.
    unsafe { libc::sched_yield() };
}

pub fn criar_chave(destrutor: Option<Destrutor>) -> Resultado<usize> {
    let mut chave: libc::pthread_key_t = 0;
    // SAFETY: a saída é uma variável local; o destrutor recebe o valor que a própria thread gravou.
    conferir_codigo(unsafe { libc::pthread_key_create(&mut chave, destrutor) })?;
    Ok(chave as usize)
}

/// # Safety
/// A chave veio de [`criar_chave`] e não foi apagada.
pub unsafe fn apagar_chave(chave: usize) -> Resultado<()> {
    // SAFETY: pelo contrato da função.
    conferir_codigo(unsafe { libc::pthread_key_delete(chave as libc::pthread_key_t) })
}

/// # Safety
/// `chave` é menor que [`CHAVES`](super::CHAVES).
pub unsafe fn valor(chave: usize) -> *mut c_void {
    // SAFETY: pelo contrato da função.
    unsafe { libc::pthread_getspecific(chave as libc::pthread_key_t) }
}

/// # Safety
/// `chave` é menor que [`CHAVES`](super::CHAVES), e o destrutor dela aceita `valor`.
pub unsafe fn definir_valor(chave: usize, valor: *const c_void) -> Resultado<()> {
    // SAFETY: pelo contrato da função.
    conferir_codigo(unsafe { libc::pthread_setspecific(chave as libc::pthread_key_t, valor) })
}

/// Funções que rodam em volta de um `fork` do processo, vindo de qualquer biblioteca.
///
/// # Safety
/// As funções vivem até o fim do processo.
pub unsafe fn ao_bifurcar(
    antes: extern "C" fn(),
    no_pai: extern "C" fn(),
    no_filho: extern "C" fn(),
) -> Resultado<()> {
    // SAFETY: pelo contrato da função.
    conferir_codigo(unsafe { libc::pthread_atfork(Some(antes), Some(no_pai), Some(no_filho)) })
}
