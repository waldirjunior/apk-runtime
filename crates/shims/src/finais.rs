// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Portions adapted from the Android Open Source Project (bionic), under BSD-2-Clause;
// see third_party/bionic/LICENSE.

//! O que o app pede para rodar no fim: do processo (`__cxa_atexit`), de uma biblioteca descarregada
//! (`__cxa_finalize`), de uma thread (`__cxa_thread_atexit_impl`) e em volta de um `fork`
//! (`__register_atfork`). Cada registro é de um dso, o endereço do `__dso_handle` da biblioteca.
//!
//! A ordem e a repetição do `__cxa_finalize` são as de `libc/bionic/atexit.cpp` do bionic (ver
//! `THIRD_PARTY.md`).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ops::Range;
use std::sync::{Mutex, MutexGuard, Once};

use host::sistema::{processo, threads};

use crate::errno::codigo;
use crate::exportacao::{Exportacao, tabela};

type Funcao = unsafe extern "C" fn(*mut c_void);

struct Registro {
    funcao: Funcao,
    argumento: usize,
    dso: usize,
}

/// Os registros, na ordem em que chegaram, e quantos já houve.
struct Finais {
    registros: Vec<Registro>,
    total: u64,
}

static FINAIS: Mutex<Finais> = Mutex::new(Finais {
    registros: Vec::new(),
    total: 0,
});

fn trava<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

extern "C" fn no_fim_do_processo() {
    finalizar(None);
}

unsafe extern "C" fn cxa_atexit(funcao: Option<Funcao>, argumento: usize, dso: usize) -> i32 {
    static NO_HOSPEDEIRO: Once = Once::new();
    let Some(funcao) = funcao else {
        return -1;
    };
    // O processo também termina pelo `exit` do Java, que é o do hospedeiro.
    NO_HOSPEDEIRO.call_once(|| {
        if processo::ao_terminar(no_fim_do_processo).is_err() {
            crate::registro::recusar("__cxa_atexit: sem registro no fim do processo");
        }
    });
    let mut finais = trava(&FINAIS);
    finais.registros.push(Registro {
        funcao,
        argumento,
        dso,
    });
    finais.total += 1;
    0
}

/// Roda, do último ao primeiro, os registros do dso, ou todos. Um registro que chega durante a
/// passagem roda também.
fn finalizar(dso: Option<usize>) {
    let mut finais = trava(&FINAIS);
    let mut total = finais.total;
    let mut restam = finais.registros.len();
    while restam > 0 {
        restam -= 1;
        if restam >= finais.registros.len()
            || dso.is_some_and(|dso| finais.registros[restam].dso != dso)
        {
            continue;
        }
        let registro = finais.registros.remove(restam);
        drop(finais);
        // SAFETY: a função e o argumento são do código do app, que os registrou para este momento; a
        // biblioteca dela ainda está na memória.
        unsafe { (registro.funcao)(registro.argumento as *mut c_void) };
        finais = trava(&FINAIS);
        if finais.total != total {
            total = finais.total;
            restam = finais.registros.len();
        }
    }
}

/// `dso` nulo é o fim do processo.
extern "C" fn cxa_finalize(dso: usize) {
    if dso == 0 {
        finalizar(None);
    } else {
        finalizar(Some(dso));
        trava(&BIFURCACOES).retain(|b| b.dso != dso);
    }
}

/// Um destrutor de variável `thread_local` do C++.
struct DaThread {
    funcao: Funcao,
    argumento: *mut c_void,
    dso: usize,
    anterior: *mut DaThread,
}

/// Quantos destrutores de thread cada dso tem por rodar.
static PENDENTES: Mutex<BTreeMap<usize, usize>> = Mutex::new(BTreeMap::new());

/// Roda os destrutores da thread quando ela acaba.
struct NoFimDaThread;

impl Drop for NoFimDaThread {
    fn drop(&mut self) {
        finalizar_a_thread();
    }
}

thread_local! {
    // A lista é um valor sem destrutor, acessível enquanto os destrutores da thread rodam e registram
    // outros.
    static DA_THREAD: Cell<*mut DaThread> = const { Cell::new(std::ptr::null_mut()) };
    static AVISO_DO_FIM: NoFimDaThread = const { NoFimDaThread };
}

extern "C" fn cxa_thread_atexit(funcao: Funcao, argumento: *mut c_void, dso: usize) -> i32 {
    // Na thread que já está acabando, a passagem em curso roda o que chega.
    let _ = AVISO_DO_FIM.try_with(|_| ());
    let anterior = DA_THREAD.get();
    DA_THREAD.set(Box::into_raw(Box::new(DaThread {
        funcao,
        argumento,
        dso,
        anterior,
    })));
    *trava(&PENDENTES).entry(dso).or_insert(0) += 1;
    0
}

fn finalizar_a_thread() {
    while !DA_THREAD.get().is_null() {
        // SAFETY: a lista só tem blocos de `cxa_thread_atexit`, e cada um sai dela antes de ser usado.
        let registro = unsafe { Box::from_raw(DA_THREAD.get()) };
        DA_THREAD.set(registro.anterior);
        // SAFETY: a função e o argumento são do código do app, que os registrou para este momento.
        unsafe { (registro.funcao)(registro.argumento) };
        let mut pendentes = trava(&PENDENTES);
        if let Some(quantos) = pendentes.get_mut(&registro.dso) {
            *quantos -= 1;
            if *quantos == 0 {
                pendentes.remove(&registro.dso);
            }
        }
    }
}

/// Quantos destrutores de variável por thread ainda vão rodar código da biblioteca que ocupa esta faixa
/// da memória, onde está o `__dso_handle` dela: enquanto houver, ela não pode sair de lá. É para o
/// loader, como o `__loader_add_thread_local_dtor` do bionic.
pub fn destrutores_de_thread_pendentes(imagem: Range<usize>) -> usize {
    trava(&PENDENTES)
        .range(imagem)
        .map(|(_, quantos)| quantos)
        .sum()
}

type Tratador = Option<extern "C" fn()>;

struct Bifurcacao {
    antes: Tratador,
    no_pai: Tratador,
    no_filho: Tratador,
    dso: usize,
}

static BIFURCACOES: Mutex<Vec<Bifurcacao>> = Mutex::new(Vec::new());

/// As funções de um momento do `fork`, copiadas para rodar sem a trava.
fn tratadores(qual: fn(&Bifurcacao) -> Tratador) -> Vec<extern "C" fn()> {
    trava(&BIFURCACOES).iter().filter_map(qual).collect()
}

extern "C" fn antes_do_fork() {
    for tratador in tratadores(|b| b.antes).into_iter().rev() {
        tratador();
    }
}

extern "C" fn no_pai() {
    for tratador in tratadores(|b| b.no_pai) {
        tratador();
    }
}

extern "C" fn no_filho() {
    for tratador in tratadores(|b| b.no_filho) {
        tratador();
    }
}

extern "C" fn register_atfork(antes: Tratador, pai: Tratador, filho: Tratador, dso: usize) -> i32 {
    static NO_HOSPEDEIRO: Mutex<bool> = Mutex::new(false);
    let mut registrado = trava(&NO_HOSPEDEIRO);
    if !*registrado {
        // SAFETY: as três funções são deste crate e vivem até o fim do processo.
        let resultado = unsafe { threads::ao_bifurcar(antes_do_fork, no_pai, no_filho) };
        if resultado.is_err() {
            return codigo(resultado);
        }
        *registrado = true;
    }
    trava(&BIFURCACOES).push(Bifurcacao {
        antes,
        no_pai: pai,
        no_filho: filho,
        dso,
    });
    0
}

extern "C" fn exit(estado: i32) {
    finalizar_a_thread();
    processo::terminar(estado)
}

extern "C" fn exit_ja(estado: i32) {
    processo::terminar_ja(estado)
}

pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "__cxa_atexit" => cxa_atexit,
        "__cxa_finalize" => cxa_finalize,
        "__cxa_thread_atexit_impl" => cxa_thread_atexit,
        "__register_atfork" => register_atfork,
        "_exit" => exit_ja,
        "exit" => exit,
    }
}

#[cfg(test)]
mod testes;
