// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O ambiente, os limites e o fim do processo no POSIX.

use std::ffi::{CStr, c_char};

use super::super::do_sistema::{definir_errno, errno};
use super::super::{Resultado, erro, traduzir, ultimo_erro};
use crate::constantes::Categoria;

/// O valor de uma variável do ambiente do Android, um texto do ambiente do processo; nulo se ela não
/// existe.
pub fn variavel(nome: &CStr) -> *mut c_char {
    // SAFETY: o nome é uma string C.
    unsafe { crate::exportacoes_da_libc::host_libc_getenv(nome.as_ptr()) }
}

/// Termina o processo rodando os registros de `atexit` do hospedeiro.
pub fn terminar(estado: i32) -> ! {
    // SAFETY: exit não volta.
    unsafe { libc::exit(estado) }
}

/// Termina o processo na hora, sem rodar nada.
pub fn terminar_ja(estado: i32) -> ! {
    // SAFETY: _exit não volta.
    unsafe { libc::_exit(estado) }
}

/// Termina o processo por `SIGABRT`.
pub fn abortar() -> ! {
    // SAFETY: abort não volta.
    unsafe { libc::abort() }
}

/// Registra o que roda quando o processo termina por [`terminar`] ou pelo `exit` de outra
/// biblioteca.
pub fn ao_terminar(funcao: extern "C" fn()) -> Resultado<()> {
    // SAFETY: a função é do próprio executável ou de biblioteca que não sai da memória.
    if unsafe { libc::atexit(funcao) } == 0 {
        Ok(())
    } else {
        Err(erro::ENOMEM)
    }
}

/// O que `sysconf` diz do nome do Android.
pub fn limite_do_sistema(nome_android: i32) -> Resultado<i64> {
    let nome = traduzir(Categoria::NomeDeSysconf, nome_android)?;
    // Zerado para distinguir "sem limite" de erro.
    definir_errno(0);
    // SAFETY: sysconf não tem pré-condição.
    let valor = unsafe { libc::sysconf(nome) };
    if valor == -1 && errno() != 0 {
        return Err(ultimo_erro());
    }
    Ok(valor)
}
