// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::espera::Fim;
use super::tempo::posix::relogio_ns;
use super::*;
use crate::quadros::agora_ns;

#[test]
fn espera_por_endereco() {
    let palavra = AtomicU32::new(1);
    let prazo = Some(Duration::from_millis(10));
    assert_eq!(espera::esperar(&palavra, 0, None), Fim::OutroValor);
    let inicio = Instant::now();
    assert_eq!(espera::esperar(&palavra, 1, prazo), Fim::TempoEsgotado);
    assert!(inicio.elapsed() >= Duration::from_millis(9));
    let ja = Some(Duration::ZERO);
    assert_eq!(espera::esperar(&palavra, 1, ja), Fim::TempoEsgotado);
    let voltaram = AtomicU32::new(0);
    std::thread::scope(|s| {
        let dormindo: Vec<_> = (0..3)
            .map(|_| {
                s.spawn(|| {
                    let fim = espera::esperar(&palavra, 1, None);
                    voltaram.fetch_add(1, Ordering::Relaxed);
                    fim
                })
            })
            .collect();
        while voltaram.load(Ordering::Relaxed) < 2 {
            espera::acordar(&palavra);
            std::thread::yield_now();
        }
        // A terceira pode ainda não ter dormido: o valor muda antes de acordar todas.
        palavra.store(2, Ordering::Relaxed);
        espera::acordar_todas(&palavra);
        for thread in dormindo {
            assert!([Fim::Acordada, Fim::OutroValor].contains(&thread.join().unwrap()));
        }
    });
}

#[test]
fn regioes_e_leitura_segura() {
    let pagina = memoria::tamanho_da_pagina();
    let pedido = memoria::Pedido {
        endereco: 0,
        tamanho: 2 * pagina,
        protecao: memoria::LEITURA | memoria::ESCRITA,
        compartilhado: false,
        fixo: false,
        sem_reserva: false,
        descritor: None,
        deslocamento: 0,
    };
    // SAFETY: os mapas são do teste, e nada os usa depois de soltos.
    unsafe {
        let base = memoria::mapear(&pedido).unwrap();
        memoria::proteger(base + pagina, pagina, 0).unwrap();
        let primeira = memoria::regiao(base).unwrap();
        assert_eq!((primeira.protecao, primeira.anonima), (3, true));
        assert_eq!(primeira.fim, base + pagina);
        assert_eq!(memoria::regiao(base + pagina).unwrap().protecao, 0);
        *(base as *mut u8) = 9;
        let mut lido = [0u8; 2];
        assert_eq!(memoria::ler(base, &mut lido), Ok(()));
        assert_eq!(lido, [9, 0]);
        assert_eq!(memoria::ler(base + pagina, &mut lido), Err(erro::EFAULT));
        memoria::desmapear(base, 2 * pagina).unwrap();
        assert_eq!(memoria::ler(base, &mut lido), Err(erro::EFAULT));
        let compartilhado = memoria::mapear(&memoria::Pedido {
            compartilhado: true,
            ..pedido
        })
        .unwrap();
        *(compartilhado as *mut u8) = 1;
        assert!(!memoria::regiao(compartilhado).unwrap().anonima);
        memoria::desmapear(compartilhado, 2 * pagina).unwrap();
    }
}

#[test]
fn erro_do_hospedeiro_sai_com_o_numero_do_android() {
    // EAGAIN é 35 no macOS e 11 no Android; ENOTEMPTY, 66 e 39.
    assert_eq!(conferir_codigo(libc::EAGAIN), Err(11));
    assert_eq!(conferir_codigo(libc::ENOTEMPTY), Err(39));
    assert_eq!(conferir_codigo(0), Ok(()));
    assert_eq!(arquivos::fechar(-1), Err(erro::EBADF));
    assert_eq!(arquivos::duplicar(-1), Err(erro::EBADF));
    assert_eq!(arquivos::posicionar(0, 0, 3), Err(erro::EINVAL));
}

static SINAL: AtomicU32 = AtomicU32::new(0);
static PILHA: AtomicU64 = AtomicU64::new(0);

fn anotar(recebido: &sinais::Recebido) {
    SINAL.store(recebido.sinal as u32, Ordering::Relaxed);
    PILHA.store(recebido.sp, Ordering::Relaxed);
}

#[test]
fn sinal_tratado_e_mascara_com_os_numeros_do_android() {
    // SIGCHLD: 17 no Android e 20 no macOS. O padrão dele é não fazer nada.
    const SIGCHLD: i32 = 17;
    let bit = 1u64 << (SIGCHLD - 1);
    std::thread::spawn(move || {
        let entrega = sinais::Entrega::default();
        sinais::tratar(SIGCHLD, sinais::Acao::Tratar(anotar), 0, entrega).unwrap();
        sinais::mudar_mascara(Some((sinais::Mudanca::Bloquear, bit))).unwrap();
        assert_eq!(sinais::mudar_mascara(None).unwrap() & bit, bit);
        sinais::levantar(SIGCHLD).unwrap();
        assert_eq!(SINAL.load(Ordering::Relaxed), 0);
        sinais::mudar_mascara(Some((sinais::Mudanca::Liberar, bit))).unwrap();
        assert_eq!(SINAL.load(Ordering::Relaxed), SIGCHLD as u32);
        assert_ne!(PILHA.load(Ordering::Relaxed), 0);
        sinais::tratar(SIGCHLD, sinais::Acao::Padrao, 0, entrega).unwrap();
    })
    .join()
    .unwrap();
    assert_eq!(sinais::levantar(0), Ok(()));
    let ignorar =
        |sinal| sinais::tratar(sinal, sinais::Acao::Ignorar, 0, sinais::Entrega::default());
    assert_eq!(ignorar(0), Err(erro::EINVAL));
    assert_eq!(ignorar(64), Err(erro::EINVAL));
}

/// O ART usa as falhas de memória, e no Android a `libsigchain` não deixa o app bloqueá-las.
#[test]
fn falhas_de_memoria_nao_ficam_bloqueadas() {
    // SIGBUS e SIGSEGV; SIGUSR1 mostra que o resto do conjunto vale.
    const FALHAS: u64 = 1 << 6 | 1 << 10;
    const SIGUSR1: u64 = 1 << 9;
    std::thread::spawn(|| {
        for mudanca in [sinais::Mudanca::Bloquear, sinais::Mudanca::Trocar] {
            sinais::mudar_mascara(Some((mudanca, u64::MAX))).unwrap();
            let valendo = sinais::mudar_mascara(None).unwrap();
            assert_eq!(valendo & (FALHAS | SIGUSR1), SIGUSR1, "{mudanca:?}");
        }
    })
    .join()
    .unwrap();
}

#[test]
fn relogios_pelos_numeros_do_android() {
    // O que o Mac dormiu desde que ligou só está no BOOTTIME: MONOTONIC, MONOTONIC_RAW e
    // MONOTONIC_COARSE param no sono, como no Linux, junto com as esperas.
    for (android, hospedeiro) in [
        (1, libc::CLOCK_UPTIME_RAW),
        (4, libc::CLOCK_UPTIME_RAW),
        (6, libc::CLOCK_UPTIME_RAW),
        (7, libc::CLOCK_MONOTONIC_RAW),
    ] {
        let antes = relogio_ns(hospedeiro);
        let (segundos, nanos) = tempo::ler(android).unwrap();
        let lido = segundos * 1_000_000_000 + nanos;
        let faixa = antes..=relogio_ns(hospedeiro);
        assert!(faixa.contains(&lido), "{android}: {lido} fora de {faixa:?}");
    }
    let antes = relogio_ns(libc::CLOCK_UPTIME_RAW);
    let do_quadro = agora_ns();
    assert!((antes..=relogio_ns(libc::CLOCK_UPTIME_RAW)).contains(&do_quadro));
    // O da thread que quase não rodou é menor que o do processo.
    let da_thread = std::thread::spawn(|| tempo::ler(3).unwrap())
        .join()
        .unwrap();
    assert!(da_thread < (1, 0));
    assert_eq!(tempo::ler(8), Err(erro::EINVAL));
}

#[test]
fn thread_com_a_pilha_pedida() {
    extern "C" fn tamanho(_: *mut std::ffi::c_void) -> *mut std::ffi::c_void {
        // SAFETY: a thread é a própria.
        let (_, tamanho) = unsafe { threads::pilha(threads::atual()) };
        tamanho as *mut std::ffi::c_void
    }
    let opcoes = threads::Opcoes {
        pilha: None,
        tamanho_da_pilha: 700_000,
        guarda: 1,
        destacada: false,
    };
    // SAFETY: a função aceita qualquer argumento, e a thread é esperada uma vez.
    let tamanho = unsafe {
        let thread = threads::criar(&opcoes, tamanho, std::ptr::null_mut()).unwrap();
        threads::esperar_fim(thread).unwrap() as usize
    };
    // O sistema soma o que é dele ao pedido.
    assert!((700_000..800_000).contains(&tamanho), "{tamanho}");
}

#[test]
fn funcoes_diretas_sem_repeticao() {
    let mut nomes: Vec<_> = direto::da_libc::funcoes()
        .into_iter()
        .chain(direto::da_libm::funcoes())
        .collect();
    assert!(nomes.iter().all(|(_, endereco)| *endereco != 0));
    let quantas = nomes.len();
    nomes.sort_unstable();
    nomes.dedup_by_key(|(nome, _)| *nome);
    assert_eq!(nomes.len(), quantas);
}
