// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A trava do carregador, que a mesma thread pode tomar mais de uma vez: um inicializador ou um
//! destrutor de biblioteca chama `dlopen`, `dlsym` e `dlclose` com a trava já na mão, como no
//! carregador do Android.

use std::sync::{Condvar, Mutex};
use std::thread::ThreadId;

#[derive(Default)]
pub struct TravaRecursiva {
    dona: Mutex<Option<(ThreadId, u32)>>,
    solta: Condvar,
}

pub struct Guarda<'a>(&'a TravaRecursiva);

impl TravaRecursiva {
    pub fn tomar(&self) -> Guarda<'_> {
        let eu = std::thread::current().id();
        let mut dona = self.dona.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match &mut *dona {
                None => {
                    *dona = Some((eu, 1));
                    return Guarda(self);
                }
                Some((thread, vezes)) if *thread == eu => {
                    *vezes += 1;
                    return Guarda(self);
                }
                Some(_) => dona = self.solta.wait(dona).unwrap_or_else(|e| e.into_inner()),
            }
        }
    }
}

impl Drop for Guarda<'_> {
    fn drop(&mut self) {
        let mut dona = self.0.dona.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, vezes)) = &mut *dona {
            *vezes -= 1;
            if *vezes == 0 {
                *dona = None;
                self.0.solta.notify_one();
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn a_mesma_thread_toma_de_novo_e_outra_espera_a_ultima_soltura() {
        let trava = TravaRecursiva::default();
        let passo = AtomicU32::new(0);
        std::thread::scope(|s| {
            let fora = trava.tomar();
            let dentro = trava.tomar();
            let outra = s.spawn(|| {
                let _guarda = trava.tomar();
                passo.load(Ordering::SeqCst)
            });
            drop(dentro);
            passo.store(1, Ordering::SeqCst);
            drop(fora);
            assert_eq!(outra.join().unwrap(), 1);
        });
    }
}
