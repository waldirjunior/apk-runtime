// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O consumo, os aleatórios e a CPU no Linux.

use super::super::do_sistema::errno;
use super::super::{Resultado, conferir};
use super::Consumo;
pub use super::posix::*;

fn consumo_de(quem: libc::c_int) -> Resultado<Consumo> {
    let mut uso = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: a saída é a estrutura local.
    conferir(unsafe { libc::getrusage(quem, uso.as_mut_ptr()) })?;
    // SAFETY: a chamada preencheu a estrutura.
    let uso = unsafe { uso.assume_init() };
    Ok(Consumo {
        no_usuario: (uso.ru_utime.tv_sec, uso.ru_utime.tv_usec),
        no_sistema: (uso.ru_stime.tv_sec, uso.ru_stime.tv_usec),
        // No Linux, `ru_maxrss` vem em KiB; o contrato de `Consumo` é em bytes (ADR 0050).
        maior_memoria: uso.ru_maxrss.saturating_mul(1024),
        faltas_leves: uso.ru_minflt,
        faltas_pesadas: uso.ru_majflt,
        trocas: uso.ru_nswap,
        blocos_lidos: uso.ru_inblock,
        blocos_escritos: uso.ru_oublock,
        mensagens_enviadas: uso.ru_msgsnd,
        mensagens_recebidas: uso.ru_msgrcv,
        sinais: uso.ru_nsignals,
        trocas_voluntarias: uso.ru_nvcsw,
        trocas_forcadas: uso.ru_nivcsw,
    })
}

/// O consumo do processo, ou o dos filhos que já acabaram.
pub fn consumo(dos_filhos: bool) -> Resultado<Consumo> {
    let quem = if dos_filhos {
        libc::RUSAGE_CHILDREN
    } else {
        libc::RUSAGE_SELF
    };
    consumo_de(quem)
}

/// O consumo da thread que chama.
pub fn consumo_da_thread() -> Resultado<Consumo> {
    consumo_de(libc::RUSAGE_THREAD)
}

/// Preenche com bytes aleatórios do gerador do kernel (`getrandom(2)`).
pub fn aleatorios(destino: &mut [u8]) {
    let mut feitos = 0;
    while feitos < destino.len() {
        let fatia = &mut destino[feitos..];
        // SAFETY: `fatia` é gravável no tamanho passado; `flags = 0` usa `/dev/urandom` do kernel.
        let lidos = unsafe { libc::getrandom(fatia.as_mut_ptr().cast(), fatia.len(), 0) };
        if lidos > 0 {
            feitos += lidos as usize;
        } else if lidos < 0 && errno() == libc::EINTR {
            continue;
        } else {
            panic!("getrandom falhou com errno {}", errno());
        }
    }
}

/// Se a CPU tem o recurso de nome `FEAT_*` da arquitetura Arm. Só responde sim ao que confirmou.
pub fn cpu_tem(_recurso: &str) -> bool {
    false
}
