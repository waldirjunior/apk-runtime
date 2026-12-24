// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O `futex(2)` do Linux dentro do processo: esperar enquanto uma palavra tem um valor, e acordar quem
//! espera, com a conta exata de quantas threads acordaram.
//!
//! A espera por endereço do macOS não serve direto: ela diz que acordou alguém enquanto a thread já
//! acordada não sai do kernel, e não tem máscara. Como no Linux, quem espera entra numa fila, sob a
//! trava dela, depois de conferir a palavra; quem acorda a tira da fila. Cada uma dorme na própria
//! marca.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use host::sistema::Resultado;
use host::sistema::espera::{self, Fim};

use crate::errno::{EAGAIN, EINTR, ETIMEDOUT};

/// Uma thread que espera. Fica na pilha dela, e só está na fila enquanto ela dorme.
struct Espera {
    palavra: usize,
    mascara: u32,
    acordada: AtomicU32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct NaFila(*const Espera);
// SAFETY: a espera só é lida sob a trava da fila, e sai dela antes de deixar de existir.
unsafe impl Send for NaFila {}

static FILAS: [Mutex<Vec<NaFila>>; 64] = [const { Mutex::new(Vec::new()) }; 64];

fn fila(palavra: usize) -> MutexGuard<'static, Vec<NaFila>> {
    FILAS[palavra / size_of::<AtomicU32>() % FILAS.len()]
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Dorme enquanto a palavra tiver o valor esperado, até alguém a acordar com uma máscara que tenha um
/// bit desta, ou passar o limite.
pub fn esperar(
    palavra: &AtomicU32,
    esperado: u32,
    limite: Option<Duration>,
    mascara: u32,
) -> Resultado<()> {
    // O prazo que não cabe no relógio é o de quem espera para sempre.
    let prazo = limite.and_then(|limite| Instant::now().checked_add(limite));
    let espera = Espera {
        palavra: palavra.as_ptr() as usize,
        mascara,
        acordada: AtomicU32::new(0),
    };
    let na_fila = NaFila(&raw const espera);
    {
        let mut fila = fila(espera.palavra);
        if palavra.load(Ordering::SeqCst) != esperado {
            return Err(EAGAIN);
        }
        fila.push(na_fila);
    }
    loop {
        let falta = prazo.map(|prazo| prazo.saturating_duration_since(Instant::now()));
        let erro = match espera::esperar(&espera.acordada, 0, falta) {
            Fim::TempoEsgotado => ETIMEDOUT,
            Fim::Interrompida => EINTR,
            Fim::Acordada | Fim::OutroValor => {
                if espera.acordada.load(Ordering::Acquire) == 0 {
                    continue;
                }
                return Ok(());
            }
        };
        let mut fila = fila(espera.palavra);
        let Some(posicao) = fila.iter().position(|e| *e == na_fila) else {
            // Acordada depois de o prazo passar.
            return Ok(());
        };
        fila.remove(posicao);
        return Err(erro);
    }
}

/// Acorda até `quantas` das que esperam na palavra com um bit da máscara, na ordem em que chegaram, e
/// devolve quantas eram.
pub fn acordar(palavra: *const AtomicU32, quantas: u32, mascara: u32) -> u32 {
    let mut acordadas = 0;
    fila(palavra as usize).retain(|na_fila| {
        // SAFETY: a espera está na fila, cuja trava está tomada.
        let espera = unsafe { &*na_fila.0 };
        if acordadas == quantas
            || espera.palavra != palavra as usize
            || espera.mascara & mascara == 0
        {
            return true;
        }
        acordadas += 1;
        // Marcada, a thread pode voltar, e a espera, deixar de existir: dela só se usa o endereço.
        let marca = &raw const espera.acordada;
        espera.acordada.store(1, Ordering::Release);
        espera::acordar_todas(marca);
        false
    });
    acordadas
}
