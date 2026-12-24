// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O `errno` das bibliotecas do app: uma variável por thread, com os valores do Android, separada da
//! do hospedeiro. As bibliotecas a leem e escrevem pelo endereço que `__errno` devolve.

use std::cell::Cell;

use host::sistema::Resultado;
pub use host::sistema::erro::*;

use crate::exportacao::{Exportacao, tabela};

thread_local! {
    static ERRNO: Cell<i32> = const { Cell::new(0) };
}

pub fn definir(valor: i32) {
    ERRNO.set(valor);
}

pub fn atual() -> i32 {
    ERRNO.get()
}

extern "C" fn endereco() -> *mut i32 {
    ERRNO.with(Cell::as_ptr)
}

/// O valor, ou `falha` com o errno definido.
pub fn ou<T>(resultado: Resultado<T>, falha: T) -> T {
    resultado.unwrap_or_else(|erro| {
        definir(erro);
        falha
    })
}

/// 0, ou -1 com o errno definido: o retorno da maioria das funções da libc.
pub fn zero_ou_menos_um(resultado: Resultado<()>) -> i32 {
    ou(resultado.map(|()| 0), -1)
}

/// Um tamanho, ou -1 com o errno definido, como `read` e `write`.
pub fn tamanho_ou_menos_um(resultado: Resultado<usize>) -> isize {
    ou(resultado.map(|n| n as isize), -1)
}

/// 0 ou o próprio errno, sem mudar a variável: o retorno das funções de `pthread`.
pub fn codigo(resultado: Resultado<()>) -> i32 {
    resultado.err().unwrap_or(0)
}

pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "__errno" => endereco,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn endereco_estavel_por_thread_e_separado_entre_elas() {
        definir(ERANGE);
        // SAFETY: o endereço é o da variável desta thread.
        unsafe {
            assert_eq!(*endereco(), 34);
            *endereco() = 11;
        }
        assert_eq!(atual(), 11);
        let daqui = endereco() as usize;
        let de_la = std::thread::spawn(|| {
            // SAFETY: como acima, na outra thread.
            assert_eq!(unsafe { *endereco() }, 0);
            endereco() as usize
        });
        assert_ne!(daqui, de_la.join().unwrap());
        assert_eq!(atual(), 11);
    }

    #[test]
    fn retornos_da_libc() {
        definir(0);
        assert_eq!(zero_ou_menos_um(Ok(())), 0);
        assert_eq!(tamanho_ou_menos_um(Ok(7)), 7);
        assert_eq!(codigo(Err(EBUSY)), 16);
        assert_eq!(atual(), 0);
        assert_eq!(zero_ou_menos_um(Err(ENOENT)), -1);
        assert_eq!(atual(), 2);
        assert_eq!(tamanho_ou_menos_um(Err(EBADF)), -1);
        assert_eq!(atual(), 9);
    }
}
