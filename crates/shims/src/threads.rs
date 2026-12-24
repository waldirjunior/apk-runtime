// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Threads e valores por thread. O `pthread_t` do Android é um número opaco: aqui, o do hospedeiro.

use std::cell::Cell;
use std::ffi::{CStr, c_char, c_void};

use host::sistema::threads::{self as hospedeiro, CHAVES, Destrutor, Inicio, Opcoes};
use host::sistema::{Resultado, memoria, sinais};

use crate::errno::{EAGAIN, EINVAL, EPERM, ERANGE, ESRCH, codigo};
use crate::exportacao::{Exportacao, tabela};
use crate::registro;

thread_local! {
    static ID: Cell<i32> = const { Cell::new(0) };
}

/// O id da thread (`gettid`), guardado por thread: o mutex recursivo o lê a cada trava.
pub extern "C" fn id() -> i32 {
    match ID.get() {
        0 => {
            let id = hospedeiro::id();
            ID.set(id);
            id
        }
        id => id,
    }
}

/// `pthread_attr_t` do Android para arm64 (56 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Atributos {
    marcas: u32,
    base_da_pilha: usize,
    tamanho_da_pilha: usize,
    guarda: usize,
    politica: i32,
    prioridade: i32,
    reservado: [u8; 16],
}

const DESTACADA: u32 = 1;
/// 1 MiB menos a pilha de sinais, como no bionic de 64 bits.
const PILHA_PADRAO: usize = 1024 * 1024 - 32 * 1024;
const MENOR_PILHA: usize = 16384;

impl Atributos {
    fn padrao() -> Atributos {
        Atributos {
            marcas: 0,
            base_da_pilha: 0,
            tamanho_da_pilha: PILHA_PADRAO,
            guarda: memoria::tamanho_da_pagina(),
            politica: 0,
            prioridade: 0,
            reservado: [0; 16],
        }
    }
}

unsafe extern "C" fn attr_init(atributos: *mut Atributos) -> i32 {
    // SAFETY: como pthread_attr_init(3).
    unsafe { atributos.write(Atributos::padrao()) };
    0
}

/// Enche o bloco com um padrão, como o bionic, para o uso depois da destruição aparecer.
unsafe extern "C" fn attr_destroy(atributos: *mut Atributos) -> i32 {
    // SAFETY: como pthread_attr_destroy(3).
    unsafe { std::ptr::write_bytes(atributos.cast::<u8>(), 0x42, size_of::<Atributos>()) };
    0
}

unsafe extern "C" fn attr_setstacksize(atributos: *mut Atributos, tamanho: usize) -> i32 {
    if tamanho < MENOR_PILHA {
        return EINVAL;
    }
    // SAFETY: como pthread_attr_setstacksize(3).
    unsafe { (*atributos).tamanho_da_pilha = tamanho };
    0
}

unsafe extern "C" fn attr_getstack(
    atributos: *const Atributos,
    base: *mut usize,
    tamanho: *mut usize,
) -> i32 {
    // SAFETY: como pthread_attr_getstack(3).
    unsafe {
        *base = (*atributos).base_da_pilha;
        *tamanho = (*atributos).tamanho_da_pilha;
    }
    0
}

unsafe extern "C" fn attr_getguardsize(atributos: *const Atributos, guarda: *mut usize) -> i32 {
    // SAFETY: como pthread_attr_getguardsize(3).
    unsafe { *guarda = (*atributos).guarda };
    0
}

/// Os atributos com que uma thread viva roda: o que o hospedeiro sabe dela é a pilha.
unsafe extern "C" fn getattr_np(thread: usize, atributos: *mut Atributos) -> i32 {
    // SAFETY: como pthread_getattr_np(3): a thread existe.
    let (base_da_pilha, tamanho_da_pilha) = unsafe { hospedeiro::pilha(thread) };
    // SAFETY: como acima: o destino é gravável.
    unsafe {
        atributos.write(Atributos {
            base_da_pilha,
            tamanho_da_pilha,
            ..Atributos::padrao()
        });
    }
    0
}

unsafe extern "C" fn create(
    thread: *mut usize,
    atributos: *const Atributos,
    inicio: Inicio,
    argumento: *mut c_void,
) -> i32 {
    // SAFETY: como pthread_create(3): atributos nulos ou iniciados.
    let atributos = unsafe { atributos.as_ref() }
        .copied()
        .unwrap_or_else(Atributos::padrao);
    let opcoes = Opcoes {
        pilha: (atributos.base_da_pilha != 0).then_some(atributos.base_da_pilha),
        tamanho_da_pilha: atributos.tamanho_da_pilha,
        guarda: atributos.guarda,
        destacada: atributos.marcas & DESTACADA != 0,
    };
    // SAFETY: como pthread_create(3).
    codigo(
        unsafe { hospedeiro::criar(&opcoes, inicio, argumento) }.map(|nova| {
            // SAFETY: como acima: o destino é gravável.
            unsafe { *thread = nova };
        }),
    )
}

unsafe extern "C" fn join(thread: usize, retorno: *mut *mut c_void) -> i32 {
    // SAFETY: como pthread_join(3).
    codigo(unsafe { hospedeiro::esperar_fim(thread) }.map(|valor| {
        if !retorno.is_null() {
            // SAFETY: como acima: o destino, se houver, é gravável.
            unsafe { *retorno = valor };
        }
    }))
}

unsafe extern "C" fn detach(thread: usize) -> i32 {
    // SAFETY: como pthread_detach(3).
    codigo(unsafe { hospedeiro::destacar(thread) })
}

extern "C" fn atual() -> usize {
    hospedeiro::atual()
}

extern "C" fn equal(a: usize, b: usize) -> i32 {
    i32::from(a == b)
}

unsafe extern "C" fn kill(thread: usize, sinal: i32) -> i32 {
    if thread == 0 {
        return ESRCH;
    }
    // SAFETY: como pthread_kill(3).
    codigo(unsafe { hospedeiro::sinalizar(thread, sinal) })
}

/// O nome de uma thread do Android tem até 15 bytes.
const MAIOR_NOME: usize = 15;

unsafe extern "C" fn setname_np(thread: usize, nome: *const c_char) -> i32 {
    // SAFETY: como pthread_setname_np(3).
    let nome = unsafe { CStr::from_ptr(nome) };
    if nome.count_bytes() > MAIOR_NOME {
        return ERANGE;
    }
    if thread != hospedeiro::atual() {
        registro::recusar("pthread_setname_np: o hospedeiro so troca o nome da propria thread");
        return ESRCH;
    }
    codigo(hospedeiro::definir_nome(nome))
}

const NORMAL: i32 = 0;
const EM_LOTE: i32 = 3;
const OCIOSA: i32 = 5;
const FILA: i32 = 1;
const RODIZIO: i32 = 2;

/// Um app do Android só tem as políticas comuns, em que a prioridade é 0; as de tempo real são de
/// quem tem privilégio.
unsafe extern "C" fn setschedparam(thread: usize, politica: i32, prioridade: *const i32) -> i32 {
    if thread == 0 {
        return ESRCH;
    }
    // SAFETY: como pthread_setschedparam(3): sched_param é um int.
    let prioridade = unsafe { *prioridade };
    match (politica, prioridade) {
        (NORMAL | EM_LOTE | OCIOSA, 0) => 0,
        (FILA | RODIZIO, 1..=99) => EPERM,
        _ => EINVAL,
    }
}

unsafe extern "C" fn getschedparam(thread: usize, politica: *mut i32, prioridade: *mut i32) -> i32 {
    if thread == 0 {
        return ESRCH;
    }
    // SAFETY: como pthread_getschedparam(3).
    unsafe {
        *politica = NORMAL;
        *prioridade = 0;
    }
    0
}

extern "C" fn sched_yield() -> i32 {
    hospedeiro::ceder();
    0
}

/// O bit que o bionic liga nas chaves para reconhecer as que não vieram de `pthread_key_create`.
const CHAVE_VALIDA: u32 = 1 << 31;

/// O número da chave no hospedeiro, que indexa a tabela da thread sem conferir.
fn chave_do_hospedeiro(chave: u32) -> Option<usize> {
    let numero = (chave & !CHAVE_VALIDA) as usize;
    (chave & CHAVE_VALIDA != 0 && numero < CHAVES).then_some(numero)
}

unsafe extern "C" fn key_create(chave: *mut u32, destrutor: Option<Destrutor>) -> i32 {
    match hospedeiro::criar_chave(destrutor) {
        Ok(numero) => {
            // SAFETY: como pthread_key_create(3).
            unsafe { *chave = numero as u32 | CHAVE_VALIDA };
            0
        }
        Err(_) => EAGAIN,
    }
}

unsafe extern "C" fn key_delete(chave: u32) -> i32 {
    match chave_do_hospedeiro(chave) {
        // SAFETY: como pthread_key_delete(3); o número está na faixa do hospedeiro.
        Some(numero) => codigo(unsafe { hospedeiro::apagar_chave(numero) }),
        None => EINVAL,
    }
}

extern "C" fn getspecific(chave: u32) -> *mut c_void {
    match chave_do_hospedeiro(chave) {
        // SAFETY: o número está na faixa do hospedeiro.
        Some(numero) => unsafe { hospedeiro::valor(numero) },
        None => std::ptr::null_mut(),
    }
}

unsafe extern "C" fn setspecific(chave: u32, valor: *const c_void) -> i32 {
    match chave_do_hospedeiro(chave) {
        // SAFETY: como pthread_setspecific(3); o número está na faixa do hospedeiro.
        Some(numero) => codigo(unsafe { hospedeiro::definir_valor(numero, valor) }),
        None => EINVAL,
    }
}

/// Muda a máscara de sinais da thread, se há uma nova, e devolve a que valia. `SIG_BLOCK`,
/// `SIG_UNBLOCK` e `SIG_SETMASK` do Android são 0, 1 e 2; no macOS, 1, 2 e 3.
pub fn mudar_mascara(como: i32, nova: Option<u64>) -> Resultado<u64> {
    let Some(conjunto) = nova else {
        return sinais::mudar_mascara(None);
    };
    let mudanca = match como {
        0 => sinais::Mudanca::Bloquear,
        1 => sinais::Mudanca::Liberar,
        2 => sinais::Mudanca::Trocar,
        _ => return Err(EINVAL),
    };
    sinais::mudar_mascara(Some((mudanca, conjunto)))
}

unsafe extern "C" fn sigmask(como: i32, nova: *const u64, anterior: *mut u64) -> i32 {
    // SAFETY: como pthread_sigmask(3): nulo ou um sigset_t, de 64 bits.
    let nova = unsafe { nova.as_ref() }.copied();
    codigo(mudar_mascara(como, nova).map(|valia| {
        if !anterior.is_null() {
            // SAFETY: como acima.
            unsafe { *anterior = valia };
        }
    }))
}

pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "gettid" => id,
        "pthread_attr_destroy" => attr_destroy,
        "pthread_attr_getguardsize" => attr_getguardsize,
        "pthread_attr_getstack" => attr_getstack,
        "pthread_attr_init" => attr_init,
        "pthread_attr_setstacksize" => attr_setstacksize,
        "pthread_create" => create,
        "pthread_detach" => detach,
        "pthread_equal" => equal,
        "pthread_getattr_np" => getattr_np,
        "pthread_getschedparam" => getschedparam,
        "pthread_getspecific" => getspecific,
        "pthread_join" => join,
        "pthread_key_create" => key_create,
        "pthread_key_delete" => key_delete,
        "pthread_kill" => kill,
        "pthread_self" => atual,
        "pthread_setname_np" => setname_np,
        "pthread_setschedparam" => setschedparam,
        "pthread_setspecific" => setspecific,
        "pthread_sigmask" => sigmask,
        "sched_yield" => sched_yield,
    }
}

#[cfg(test)]
mod testes;
