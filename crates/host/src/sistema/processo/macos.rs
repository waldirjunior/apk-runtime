// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O consumo, os aleatórios e a CPU no macOS.

use super::super::{Resultado, conferir, erro};
use super::Consumo;
pub use super::posix::*;

/// O consumo do processo, ou o dos filhos que já acabaram.
pub fn consumo(dos_filhos: bool) -> Resultado<Consumo> {
    let quem = if dos_filhos {
        libc::RUSAGE_CHILDREN
    } else {
        libc::RUSAGE_SELF
    };
    let mut uso = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: a saída é a estrutura local.
    conferir(unsafe { libc::getrusage(quem, uso.as_mut_ptr()) })?;
    // SAFETY: a chamada preencheu a estrutura.
    let uso = unsafe { uso.assume_init() };
    Ok(Consumo {
        no_usuario: (uso.ru_utime.tv_sec, i64::from(uso.ru_utime.tv_usec)),
        no_sistema: (uso.ru_stime.tv_sec, i64::from(uso.ru_stime.tv_usec)),
        maior_memoria: uso.ru_maxrss,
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

/// O consumo da thread que chama: o macOS só sabe os tempos dela.
pub fn consumo_da_thread() -> Resultado<Consumo> {
    let mut informacao = std::mem::MaybeUninit::<libc::thread_basic_info>::zeroed();
    let mut quantos = (size_of::<libc::thread_basic_info>() / size_of::<libc::integer_t>())
        as libc::mach_msg_type_number_t;
    // SAFETY: a saída é a estrutura local, e `quantos` diz o tamanho dela; a porta é a da thread.
    let resultado = unsafe {
        libc::thread_info(
            libc::pthread_mach_thread_np(libc::pthread_self()),
            libc::THREAD_BASIC_INFO as libc::thread_flavor_t,
            informacao.as_mut_ptr().cast(),
            &mut quantos,
        )
    };
    if resultado != libc::KERN_SUCCESS {
        return Err(erro::EINVAL);
    }
    // SAFETY: a chamada preencheu a estrutura.
    let informacao = unsafe { informacao.assume_init() };
    let tempo = |t: libc::time_value_t| (i64::from(t.seconds), i64::from(t.microseconds));
    Ok(Consumo {
        no_usuario: tempo(informacao.user_time),
        no_sistema: tempo(informacao.system_time),
        ..Consumo::default()
    })
}

/// Preenche com bytes aleatórios do sistema.
pub fn aleatorios(destino: &mut [u8]) {
    // SAFETY: a fatia é gravável no tamanho passado.
    unsafe { libc::arc4random_buf(destino.as_mut_ptr().cast(), destino.len()) };
}

/// Se a CPU tem o recurso de nome `FEAT_*` da arquitetura Arm.
pub fn cpu_tem(recurso: &str) -> bool {
    let Ok(nome) = std::ffi::CString::new(format!("hw.optional.arm.{recurso}")) else {
        return false;
    };
    let mut valor = 0i32;
    let mut tamanho = size_of::<i32>();
    // SAFETY: a saída é uma variável local de `tamanho` bytes; nome desconhecido volta como erro.
    let resultado = unsafe {
        libc::sysctlbyname(
            nome.as_ptr(),
            (&raw mut valor).cast(),
            &mut tamanho,
            std::ptr::null_mut(),
            0,
        )
    };
    resultado == 0 && valor == 1
}
