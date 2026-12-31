// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os sinais no Linux, em que o conjunto (`sigset_t`) é manipulado por `sigemptyset`/`sigaddset`.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::do_sistema::{definir_errno, errno};
use super::super::{Resultado, conferir, conferir_codigo, erro, traduzir};
pub use super::posix::*;
use super::{Acao, Entrega, Mudanca, Recebido};
use crate::constantes::{self, Categoria};

/// Os sinais do Android que esta tabela cobre vão de 1 a 31.
const MAIOR_SINAL: i32 = 31;

impl Entrega {
    fn bits_do_hospedeiro(self) -> c_int {
        [
            (self.na_pilha_alternativa, libc::SA_ONSTACK),
            (self.refaz_chamadas, libc::SA_RESTART),
            (self.sem_adiar, libc::SA_NODEFER),
            (self.uma_vez, libc::SA_RESETHAND),
            (self.sem_aviso_de_filho_parado, libc::SA_NOCLDSTOP),
            (self.sem_filho_zumbi, libc::SA_NOCLDWAIT),
        ]
        .into_iter()
        .filter(|(pedido, _)| *pedido)
        .fold(0, |bits, (_, bit)| bits | bit)
    }
}

/// Os tratadores do Android, pelo número do sinal do hospedeiro.
static TRATADORES: [AtomicUsize; 32] = [const { AtomicUsize::new(0) }; 32];

#[cfg(target_arch = "x86_64")]
fn registradores(contexto: &libc::ucontext_t) -> ([u64; 31], u64, u64, u64) {
    let regs = &contexto.uc_mcontext.gregs;
    (
        [0; 31],
        regs[libc::REG_RSP as usize] as u64,
        regs[libc::REG_RIP as usize] as u64,
        regs[libc::REG_EFL as usize] as u64,
    )
}

#[cfg(target_arch = "aarch64")]
fn registradores(contexto: &libc::ucontext_t) -> ([u64; 31], u64, u64, u64) {
    let estado = &contexto.uc_mcontext;
    (estado.regs, estado.sp, estado.pc, estado.pstate)
}

extern "C" fn receber(sinal: c_int, informacao: *mut libc::siginfo_t, contexto: *mut c_void) {
    let Some(tratador) = TRATADORES.get(sinal as usize) else {
        return;
    };
    let tratador = tratador.load(Ordering::Acquire);
    if tratador == 0 {
        return;
    }
    // SAFETY: só `tratar` grava na tabela, e sempre uma função deste tipo.
    let tratador: fn(&Recebido) = unsafe { std::mem::transmute(tratador) };
    // O tratador não pode mudar o errno para o código interrompido.
    let anterior = errno();
    // SAFETY: com SA_SIGINFO, o kernel passa a informação e o contexto válidos.
    let recebido = unsafe {
        let informacao = &*informacao;
        let contexto = &*contexto.cast::<libc::ucontext_t>();
        let (gerais, sp, pc, pstate) = registradores(contexto);
        let estado_bruto = informacao.si_status();
        Recebido {
            sinal: constantes::para_android(Categoria::Sinal, sinal).unwrap_or(sinal),
            codigo: informacao.si_code,
            errno: constantes::errno_para_android(informacao.si_errno),
            pid: informacao.si_pid(),
            uid: informacao.si_uid(),
            estado: if sinal == libc::SIGCHLD && informacao.si_code != libc::CLD_EXITED {
                constantes::para_android(Categoria::Sinal, estado_bruto).unwrap_or(estado_bruto)
            } else {
                estado_bruto
            },
            gerais,
            sp,
            pc,
            pstate,
        }
    };
    tratador(&recebido);
    definir_errno(anterior);
}

/// Define o que fazer com um sinal.
pub fn tratar(sinal_android: i32, acao: Acao, mascara: u64, entrega: Entrega) -> Resultado<()> {
    let sinal = sinal_do_hospedeiro(sinal_android)?;
    let mut nova = std::mem::MaybeUninit::<libc::sigaction>::zeroed();
    // SAFETY: a estrutura zerada é válida.
    let nova = unsafe { nova.assume_init_mut() };
    nova.sa_mask = conjunto_do_hospedeiro(mascara);
    nova.sa_flags = entrega.bits_do_hospedeiro();
    match acao {
        Acao::Padrao => nova.sa_sigaction = libc::SIG_DFL,
        Acao::Ignorar => nova.sa_sigaction = libc::SIG_IGN,
        Acao::Tratar(tratador) => {
            TRATADORES[sinal as usize].store(tratador as usize, Ordering::Release);
            nova.sa_flags |= libc::SA_SIGINFO;
            nova.sa_sigaction = receber as *const () as usize;
        }
    }
    // SAFETY: a ação é local e está preenchida; o tratador é `receber`, que segue as regras de um
    // tratador de sinal.
    conferir(unsafe { libc::sigaction(sinal, nova, std::ptr::null_mut()) }).map(drop)
}

fn sinal_do_hospedeiro(android: i32) -> Resultado<c_int> {
    match traduzir(Categoria::Sinal, android)? {
        0 => Err(erro::EINVAL),
        sinal => Ok(sinal),
    }
}

fn conjunto_vazio() -> libc::sigset_t {
    let mut conjunto = std::mem::MaybeUninit::<libc::sigset_t>::zeroed();
    // SAFETY: inicializa o conjunto local.
    unsafe {
        libc::sigemptyset(conjunto.as_mut_ptr());
        conjunto.assume_init()
    }
}

fn conjunto_do_hospedeiro(android: u64) -> libc::sigset_t {
    let mut conjunto = conjunto_vazio();
    for n in 1..=MAIOR_SINAL {
        if (android >> (n - 1)) & 1 == 1
            && let Ok(sinal) = sinal_do_hospedeiro(n)
        {
            // SAFETY: `conjunto` foi inicializado por `sigemptyset` e `sinal` é válido.
            unsafe { libc::sigaddset(&mut conjunto, sinal) };
        }
    }
    conjunto
}

fn conjunto_do_android(hospedeiro: &libc::sigset_t) -> u64 {
    let mut mascara = 0u64;
    for n in 1..=MAIOR_SINAL {
        // SAFETY: `hospedeiro` foi preenchido por `pthread_sigmask` e `n` está em 1..=31.
        if unsafe { libc::sigismember(hospedeiro, n) } == 1
            && let Some(sinal) = constantes::para_android(Categoria::Sinal, n)
        {
            mascara |= 1u64 << (sinal - 1);
        }
    }
    mascara
}

/// Muda a máscara de sinais da thread que chama e devolve a que valia; sem mudança, só lê. O app
/// não bloqueia as falhas de memória (`SIGBUS` e `SIGSEGV`): no Android, a `libsigchain` as tira
/// do conjunto sem avisar.
pub fn mudar_mascara(mudanca: Option<(Mudanca, u64)>) -> Resultado<u64> {
    let mut anterior = conjunto_vazio();
    let (como, nova) = match mudanca {
        Some((Mudanca::Bloquear, conjunto)) => (libc::SIG_BLOCK, Some(conjunto)),
        Some((Mudanca::Liberar, conjunto)) => (libc::SIG_UNBLOCK, Some(conjunto)),
        Some((Mudanca::Trocar, conjunto)) => (libc::SIG_SETMASK, Some(conjunto)),
        None => (libc::SIG_BLOCK, None),
    };
    let nova = nova.map(|conjunto| {
        let mut conjunto = conjunto_do_hospedeiro(conjunto);
        // SAFETY: `conjunto` foi inicializado por `sigemptyset`.
        unsafe {
            libc::sigdelset(&mut conjunto, libc::SIGBUS);
            libc::sigdelset(&mut conjunto, libc::SIGSEGV);
        }
        conjunto
    });
    let ponteiro = nova.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
    // SAFETY: os dois conjuntos são locais, ou nulo o novo.
    conferir_codigo(unsafe { libc::pthread_sigmask(como, ponteiro, &mut anterior) })?;
    Ok(conjunto_do_android(&anterior))
}
