// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::mem::offset_of;
use std::sync::atomic::{AtomicI64, AtomicU64, AtomicUsize, Ordering};

use super::*;

// SIGURG é 23 no Android e 16 no macOS; SIGWINCH é 28 nos dois; SIGIO é 29 e 23.
const SIGURG: i32 = 23;
const SIGWINCH: i32 = 28;
const SIGIO: i32 = 29;

#[test]
fn estruturas_do_android() {
    assert_eq!(size_of::<Sigaction>(), 32);
    assert_eq!(offset_of!(Sigaction, tratador), 8);
    assert_eq!(offset_of!(Sigaction, mascara), 16);
    assert_eq!(size_of::<Siginfo>(), 128);
    assert_eq!(offset_of!(Siginfo, uniao), 16);
    assert_eq!(offset_of!(Ucontext, mascara), 40);
    assert_eq!(offset_of!(Ucontext, endereco_da_falha), 176);
    assert_eq!(offset_of!(Ucontext, gerais), 184);
    assert_eq!(offset_of!(Ucontext, sp), 432);
    assert_eq!(size_of::<Ucontext>(), 4560);
}

fn acao(tratador: usize, opcoes: u32) -> Sigaction {
    Sigaction {
        opcoes,
        tratador,
        ..Sigaction::default()
    }
}

static SIMPLES: AtomicUsize = AtomicUsize::new(0);

extern "C" fn simples(sinal: i32) {
    SIMPLES.store(sinal as usize, Ordering::Relaxed);
}

static DO_CONTEXTO: AtomicU64 = AtomicU64::new(0);
static REMETENTE: AtomicU64 = AtomicU64::new(0);

/// O código, o remetente, o usuário e o estado do último filho que acabou ou parou.
static DO_FILHO: [AtomicI64; 4] = [const { AtomicI64::new(0) }; 4];

extern "C" fn do_filho(_: i32, informacao: *mut Siginfo, _: *mut c_void) {
    // SAFETY: a informação vale durante o tratador.
    let informacao = unsafe { &*informacao };
    let [quem, estado, ..] = informacao.uniao;
    let recebidos = [
        informacao.codigo.into(),
        i64::from(quem as u32),
        (quem >> 32) as i64,
        i64::from(estado as i32),
    ];
    for (guardado, recebido) in DO_FILHO.iter().zip(recebidos) {
        guardado.store(recebido, Ordering::Relaxed);
    }
}

#[test]
fn sinal_de_filho_diz_quem_e_como_acabou() {
    crate::de_teste::raiz();
    let guardados = || DO_FILHO.each_ref().map(|g| g.load(Ordering::Relaxed));
    let uid = i64::from(host::sistema::processo::uid());
    let nova = acao(do_filho as *const () as usize, COM_INFORMACAO);
    // SAFETY: a ação é local.
    assert_eq!(unsafe { sigaction(FILHO, &nova, std::ptr::null_mut()) }, 0);
    // CLD_EXITED com o código de saída, e CLD_KILLED com o número do Android do SIGUSR1.
    for (comando, codigo, estado) in [("exit 3", 1, 3), ("kill -USR1 $$", 2, 10)] {
        let mut filho = std::process::Command::new("/bin/sh")
            .args(["-c", comando])
            .spawn()
            .unwrap();
        let esperado = [codigo, i64::from(filho.id()), uid, estado];
        filho.wait().unwrap();
        let limite = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while guardados() != esperado {
            assert!(
                std::time::Instant::now() < limite,
                "{comando}: {:?}, e não {esperado:?}",
                guardados()
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    // SAFETY: como acima.
    unsafe { sigaction(FILHO, &acao(PADRAO, 0), std::ptr::null_mut()) };
}

extern "C" fn com_informacao(sinal: i32, informacao: *mut Siginfo, contexto: *mut c_void) {
    // SAFETY: as estruturas valem durante o tratador.
    unsafe {
        assert_eq!((*informacao).sinal, sinal);
        REMETENTE.store((*informacao).uniao[0], Ordering::Relaxed);
        DO_CONTEXTO.store((*contexto.cast::<Ucontext>()).sp, Ordering::Relaxed);
    }
}

#[test]
fn tratador_recebe_o_numero_do_android() {
    let nova = acao(simples as *const () as usize, 0x1000_0000);
    let mut anterior = acao(9, 9);
    // SAFETY: as ações são locais, e o tratador só grava numa variável atômica.
    unsafe {
        assert_eq!(sigaction(SIGURG, &nova, &mut anterior), 0);
        assert_eq!(anterior, Sigaction::default());
        assert_eq!(raise(SIGURG), 0);
        assert_eq!(SIMPLES.load(Ordering::Relaxed), SIGURG as usize);
        assert_eq!(sigaction(SIGURG, std::ptr::null(), &mut anterior), 0);
        assert_eq!(anterior, nova);
        assert_eq!(
            sigaction(SIGURG, &acao(IGNORAR, 0), std::ptr::null_mut()),
            0
        );
        SIMPLES.store(0, Ordering::Relaxed);
        assert_eq!(raise(SIGURG), 0);
        assert_eq!(SIMPLES.load(Ordering::Relaxed), 0);
    }
}

#[test]
fn tratador_com_informacao_e_contexto() {
    crate::de_teste::raiz();
    let nova = acao(com_informacao as *const () as usize, COM_INFORMACAO);
    let local = 0u64;
    // SAFETY: como acima.
    unsafe {
        assert_eq!(sigaction(SIGIO, &nova, std::ptr::null_mut()), 0);
        assert_eq!(raise(SIGIO), 0);
        assert_eq!(sigaction(SIGIO, &acao(PADRAO, 0), std::ptr::null_mut()), 0);
    }
    let remetente = REMETENTE.load(Ordering::Relaxed);
    assert_eq!(remetente as u32, std::process::id());
    assert_eq!((remetente >> 32) as u32, host::sistema::processo::uid());
    let sp = DO_CONTEXTO.load(Ordering::Relaxed);
    // A thread foi interrompida perto daqui, na mesma pilha.
    assert!((&raw const local as u64).abs_diff(sp) < 1 << 20);
}

#[test]
fn entregue_uma_vez() {
    let nova = acao(simples as *const () as usize, 0x8000_0000);
    // SAFETY: como acima; o padrão de SIGWINCH é ignorar.
    unsafe {
        assert_eq!(sigaction(SIGWINCH, &nova, std::ptr::null_mut()), 0);
        SIMPLES.store(0, Ordering::Relaxed);
        assert_eq!(raise(SIGWINCH), 0);
        SIMPLES.store(0, Ordering::Relaxed);
        assert_eq!(raise(SIGWINCH), 0);
    }
    assert_ne!(SIMPLES.load(Ordering::Relaxed), SIGWINCH as usize);
}

#[test]
fn recusas() {
    let nova = acao(simples as *const () as usize, 0);
    let erro = |sinal| {
        errno::definir(0);
        // SAFETY: ação local.
        assert_eq!(unsafe { sigaction(sinal, &nova, std::ptr::null_mut()) }, -1);
        errno::atual()
    };
    for sinal in [0, 65, -1, 9, 19, 16, 34] {
        assert_eq!(erro(sinal), EINVAL, "{sinal}");
    }
    for sinal in DO_ART {
        assert_eq!(erro(sinal), ENOTSUP, "{sinal}");
    }
    errno::definir(0);
    assert_eq!(raise(100), -1);
    assert_eq!(errno::atual(), EINVAL);
}

#[test]
fn conjuntos_de_64_bits() {
    let mut conjunto = [5u64, 5];
    // SAFETY: conjuntos locais ou nulos.
    unsafe {
        assert_eq!(sigfillset(conjunto.as_mut_ptr()), 0);
        assert_eq!(conjunto, [u64::MAX, 5]);
        assert_eq!(sigemptyset(conjunto.as_mut_ptr()), 0);
        assert_eq!(conjunto, [0, 5]);
        assert_eq!(sigemptyset(std::ptr::null_mut()), -1);
        assert_eq!(sigfillset(std::ptr::null_mut()), -1);
    }
}
