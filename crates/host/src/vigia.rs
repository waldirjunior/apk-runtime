// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Um valor do sistema hospedeiro que muda com o processo aberto, com aviso a quem espera a mudança.

use std::sync::{Condvar, Mutex, MutexGuard};

/// O valor e quantas vezes ele mudou. A versão zero é a de antes do primeiro.
pub struct Situacao<T> {
    versao: u64,
    valor: Option<T>,
}

pub struct Vigia<T> {
    situacao: Mutex<Situacao<T>>,
    mudou: Condvar,
}

impl<T: PartialEq> Vigia<T> {
    pub const fn novo() -> Vigia<T> {
        Vigia {
            situacao: Mutex::new(Situacao {
                versao: 0,
                valor: None,
            }),
            mudou: Condvar::new(),
        }
    }

    fn trava(&self) -> MutexGuard<'_, Situacao<T>> {
        self.situacao.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// O mesmo valor de novo não é uma mudança.
    pub fn definir(&self, valor: T) {
        let mut situacao = self.trava();
        if situacao.valor.as_ref() != Some(&valor) {
            situacao.versao += 1;
            situacao.valor = Some(valor);
            self.mudou.notify_all();
        }
    }

    /// Lê o valor de agora, ou o primeiro, quando ele chegar.
    pub fn ler<R>(&self, ler: impl FnOnce(&T) -> R) -> R {
        self.esperar(0, ler).1
    }

    /// Espera, sem gastar CPU, o valor ser outro que o da `versao` e o lê, com a versão dele.
    pub fn esperar<R>(&self, versao: u64, ler: impl FnOnce(&T) -> R) -> (u64, R) {
        let mut situacao = self.trava();
        loop {
            match &situacao.valor {
                Some(valor) if situacao.versao != versao => return (situacao.versao, ler(valor)),
                _ => {
                    situacao = self.mudou.wait(situacao).unwrap_or_else(|e| e.into_inner());
                }
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn quem_espera_acorda_so_quando_o_valor_muda() {
        let vigia = Vigia::novo();
        std::thread::scope(|escopo| {
            let (avisar, avisos) = mpsc::channel();
            let vigia = &vigia;
            escopo.spawn(move || {
                let mut versao = 0;
                while versao < 2 {
                    let (nova, valor) = vigia.esperar(versao, |v: &i32| *v);
                    versao = nova;
                    avisar.send(valor).unwrap();
                }
            });
            let prazo = Duration::from_secs(10);
            vigia.definir(7);
            assert_eq!(avisos.recv_timeout(prazo), Ok(7));
            vigia.definir(7);
            vigia.definir(8);
            assert_eq!(avisos.recv_timeout(prazo), Ok(8));
        });
        assert_eq!(vigia.ler(|v| *v), 8);
    }
}
