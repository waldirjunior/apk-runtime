// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sinais: `sigaction` e os conjuntos, com os números e as estruturas do Android.

use std::ffi::c_void;
use std::sync::Mutex;

use host::sistema::processo;
use host::sistema::sinais::{self, Acao, Entrega, Recebido};

use crate::errno::{self, EINVAL, ENOTSUP, zero_ou_menos_um};
use crate::exportacao::{Exportacao, tabela};
use crate::registro;

/// `struct sigaction` do Android para arm64: os sinalizadores vêm primeiro.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sigaction {
    opcoes: u32,
    enchimento: u32,
    tratador: usize,
    mascara: u64,
    restaurador: usize,
}

const COM_INFORMACAO: u32 = 0x4;
const PADRAO: usize = 0;
const IGNORAR: usize = 1;

/// O que o app definiu para cada sinal, de 1 a 64.
static DEFINIDAS: Mutex<[Sigaction; 65]> = Mutex::new(
    [Sigaction {
        opcoes: 0,
        enchimento: 0,
        tratador: PADRAO,
        mascara: 0,
        restaurador: 0,
    }; 65],
);

/// O tratador e se ele recebe a informação, lidos sem trava dentro do tratamento de um sinal.
static EM_USO: [(
    std::sync::atomic::AtomicUsize,
    std::sync::atomic::AtomicBool,
); 65] = [const {
    (
        std::sync::atomic::AtomicUsize::new(0),
        std::sync::atomic::AtomicBool::new(false),
    )
}; 65];

/// `siginfo_t` do Android (128 bytes). A união depois do código tem o remetente e, no sinal de um
/// filho, o estado dele: o endereço é só das falhas, que o app não trata.
#[repr(C)]
struct Siginfo {
    sinal: i32,
    errno: i32,
    codigo: i32,
    enchimento: i32,
    uniao: [u64; 14],
}

/// `ucontext_t` do Android para arm64 até os registradores; o resto é zero.
#[repr(C, align(16))]
struct Ucontext {
    opcoes: u64,
    ligacao: usize,
    pilha: [u64; 3],
    mascara: u64,
    enchimento: [u64; 16],
    endereco_da_falha: u64,
    gerais: [u64; 31],
    sp: u64,
    pc: u64,
    pstate: u64,
    reservado: [u8; 4096],
}

/// Os sinais que o processador levanta e o `SIGABRT`: o ART os usa para as próprias verificações, e
/// no Android a cadeia de sinais dele os divide com o app.
const DO_ART: [i32; 6] = [4, 5, 6, 7, 8, 11];

/// `SIGCHLD`.
const FILHO: i32 = 17;

/// Chama o tratador do app com as estruturas do Android. Mudar os registradores no contexto não tem
/// efeito.
fn receber(recebido: &Recebido) {
    use std::sync::atomic::Ordering;
    let Some((tratador, com_informacao)) = EM_USO.get(recebido.sinal as usize) else {
        return;
    };
    let tratador = tratador.load(Ordering::Acquire);
    if tratador <= IGNORAR {
        return;
    }
    if !com_informacao.load(Ordering::Acquire) {
        // SAFETY: o app definiu esta função para receber só o número do sinal.
        let tratador: extern "C" fn(i32) = unsafe { std::mem::transmute(tratador) };
        tratador(recebido.sinal);
        return;
    }
    let mut uniao = [0; 14];
    // A fachada já foi lida: o tratador é de uma biblioteca que veio por ela.
    let uid = processo::uid_para_android(recebido.uid);
    uniao[0] = u64::from(uid) << 32 | u64::from(recebido.pid as u32);
    if recebido.sinal == FILHO {
        uniao[1] = u64::from(recebido.estado as u32);
    }
    let mut informacao = Siginfo {
        sinal: recebido.sinal,
        errno: recebido.errno,
        codigo: recebido.codigo,
        enchimento: 0,
        uniao,
    };
    let mut contexto = Ucontext {
        opcoes: 0,
        ligacao: 0,
        pilha: [0; 3],
        mascara: 0,
        enchimento: [0; 16],
        endereco_da_falha: 0,
        gerais: recebido.gerais,
        sp: recebido.sp,
        pc: recebido.pc,
        pstate: recebido.pstate,
        reservado: [0; 4096],
    };
    // SAFETY: com SA_SIGINFO, o app definiu uma função que recebe o número, a informação e o contexto.
    let tratador: extern "C" fn(i32, *mut Siginfo, *mut c_void) =
        unsafe { std::mem::transmute(tratador) };
    tratador(recebido.sinal, &mut informacao, (&raw mut contexto).cast());
}

fn entrega(opcoes: u32) -> Entrega {
    Entrega {
        sem_aviso_de_filho_parado: opcoes & 0x1 != 0,
        sem_filho_zumbi: opcoes & 0x2 != 0,
        na_pilha_alternativa: opcoes & 0x0800_0000 != 0,
        refaz_chamadas: opcoes & 0x1000_0000 != 0,
        sem_adiar: opcoes & 0x4000_0000 != 0,
        uma_vez: opcoes & 0x8000_0000 != 0,
    }
}

unsafe extern "C" fn sigaction(
    sinal: i32,
    nova: *const Sigaction,
    anterior: *mut Sigaction,
) -> i32 {
    use std::sync::atomic::Ordering;
    if !(1..=64).contains(&sinal) {
        errno::definir(EINVAL);
        return -1;
    }
    let mut definidas = DEFINIDAS.lock().unwrap_or_else(|e| e.into_inner());
    let definida = &mut definidas[sinal as usize];
    // SAFETY: como sigaction(2): nulo ou uma estrutura do app. A nova é lida antes de a anterior ser
    // escrita, porque podem ser a mesma.
    let nova = unsafe { nova.as_ref() }.copied();
    if !anterior.is_null() {
        // SAFETY: como acima.
        unsafe { anterior.write(*definida) };
    }
    let Some(nova) = nova else {
        return 0;
    };
    if DO_ART.contains(&sinal) {
        registro::recusar(format!("sigaction: o sinal {sinal} e do ART"));
        errno::definir(ENOTSUP);
        return -1;
    }
    let (tratador, com_informacao) = &EM_USO[sinal as usize];
    com_informacao.store(nova.opcoes & COM_INFORMACAO != 0, Ordering::Release);
    tratador.store(nova.tratador, Ordering::Release);
    let acao = match nova.tratador {
        PADRAO => Acao::Padrao,
        IGNORAR => Acao::Ignorar,
        _ => Acao::Tratar(receber),
    };
    let resultado = sinais::tratar(sinal, acao, nova.mascara, entrega(nova.opcoes));
    if resultado.is_ok() {
        *definida = nova;
    }
    zero_ou_menos_um(resultado)
}

/// `sigset_t` do Android: 64 bits, em que o sinal `n` é o bit `n - 1`.
unsafe extern "C" fn sigemptyset(conjunto: *mut u64) -> i32 {
    if conjunto.is_null() {
        errno::definir(EINVAL);
        return -1;
    }
    // SAFETY: como sigemptyset(3).
    unsafe { *conjunto = 0 };
    0
}

unsafe extern "C" fn sigfillset(conjunto: *mut u64) -> i32 {
    if conjunto.is_null() {
        errno::definir(EINVAL);
        return -1;
    }
    // SAFETY: como sigfillset(3).
    unsafe { *conjunto = u64::MAX };
    0
}

extern "C" fn raise(sinal: i32) -> i32 {
    zero_ou_menos_um(sinais::levantar(sinal))
}

pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "raise" => raise,
        "sigaction" => sigaction,
        "sigemptyset" => sigemptyset,
        "sigfillset" => sigfillset,
    }
}

#[cfg(test)]
mod testes;
