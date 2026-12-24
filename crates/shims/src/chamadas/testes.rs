// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::time::Instant;

use super::*;
use crate::errno::{EAGAIN, ETIMEDOUT};
use crate::variadicas::de_teste::Lista;

fn chamar_com(numero: i64, argumentos: &[u64]) -> Result<i64, i32> {
    errno::definir(0);
    let lista = argumentos
        .iter()
        .chain(&[0; 6])
        .take(6)
        .fold(Lista::nova(), |lista, a| lista.longo(*a));
    // SAFETY: cada caso passa os argumentos da chamada.
    let resultado = lista.com(|lista| unsafe { chamar(numero, lista) });
    if resultado == -1 {
        Err(errno::atual())
    } else {
        Ok(resultado)
    }
}

#[test]
fn numero_recusado() {
    for numero in [0, 172, 279, 9999, -1] {
        assert_eq!(chamar_com(numero, &[]), Err(ENOSYS), "{numero}");
    }
}

#[test]
fn identidade_da_thread_e_da_cpu() {
    assert_eq!(chamar_com(GETTID, &[]), Ok(i64::from(threads::id())));
    let (mut cpu, mut no) = (u32::MAX, u32::MAX);
    let argumentos = [&raw mut cpu as u64, &raw mut no as u64];
    assert_eq!(chamar_com(GETCPU, &argumentos), Ok(0));
    assert!(cpu < 1024);
    assert_eq!(no, 0);
    assert_eq!(chamar_com(GETCPU, &[0, 0]), Ok(0));
}

const ESPERAR: u64 = 128;
const ACORDAR: u64 = 129;
/// `FUTEX_WAIT_BITSET` com o prazo no relógio de parede, como a abseil usa.
const ESPERAR_ATE: u64 = 393;
const QUALQUER: u64 = 0xFFFF_FFFF;

#[test]
fn futex_sem_espera() {
    let palavra = AtomicU32::new(5);
    let endereco = palavra.as_ptr() as u64;
    assert_eq!(chamar_com(FUTEX, &[endereco, ESPERAR, 4]), Err(EAGAIN));
    assert_eq!(chamar_com(FUTEX, &[endereco, ACORDAR, 1]), Ok(0));
    assert_eq!(chamar_com(FUTEX, &[endereco + 1, ACORDAR, 1]), Err(EINVAL));
    assert_eq!(chamar_com(FUTEX, &[0, ACORDAR, 1]), Err(EFAULT));
    assert_eq!(chamar_com(FUTEX, &[endereco, 6, 1]), Err(ENOSYS));
    let invalido = Instante {
        segundos: 0,
        nanos: -1,
    };
    let prazo = &raw const invalido as u64;
    assert_eq!(
        chamar_com(FUTEX, &[endereco, ESPERAR, 5, prazo]),
        Err(EINVAL)
    );
}

#[test]
fn futex_com_prazo_relativo_e_absoluto() {
    let palavra = AtomicU32::new(5);
    let endereco = palavra.as_ptr() as u64;
    let relativo = Instante {
        segundos: 0,
        nanos: 20_000_000,
    };
    let inicio = Instant::now();
    let prazo = &raw const relativo as u64;
    assert_eq!(
        chamar_com(FUTEX, &[endereco, ESPERAR, 5, prazo]),
        Err(ETIMEDOUT)
    );
    assert!(inicio.elapsed() >= Duration::from_millis(18));
    let (segundos, nanos) = tempo::ler(0).unwrap();
    let passado = Instante {
        segundos: segundos - 1,
        nanos,
    };
    let prazo = &raw const passado as u64;
    assert_eq!(
        chamar_com(FUTEX, &[endereco, ESPERAR_ATE, 5, prazo, 0, QUALQUER]),
        Err(ETIMEDOUT)
    );
    assert_eq!(
        chamar_com(FUTEX, &[endereco, ESPERAR_ATE, 5, prazo, 0, 0]),
        Err(EINVAL)
    );
}

/// Cada chamada conta quem ela acordou, e ninguém mais: uma thread já acordada, que ainda não voltou,
/// não conta de novo.
#[test]
fn futex_conta_quem_acordou() {
    const THREADS: i64 = 4;
    let palavra = AtomicU32::new(0);
    let endereco = palavra.as_ptr() as u64;
    for _ in 0..50 {
        std::thread::scope(|s| {
            let esperas: Vec<_> = (0..THREADS)
                .map(|_| s.spawn(move || chamar_com(FUTEX, &[endereco, ESPERAR, 0])))
                .collect();
            let mut acordadas = 0;
            while acordadas < THREADS {
                acordadas += chamar_com(FUTEX, &[endereco, ACORDAR, 1]).unwrap();
            }
            for espera in esperas {
                assert_eq!(espera.join().unwrap(), Ok(0));
            }
            assert_eq!(
                chamar_com(FUTEX, &[endereco, ACORDAR, i32::MAX as u64]),
                Ok(0)
            );
        });
    }
}

#[test]
fn futex_acorda_pela_mascara() {
    const ACORDAR_PELA_MASCARA: u64 = 138;
    let palavra = AtomicU32::new(0);
    let endereco = palavra.as_ptr() as u64;
    let acordar =
        |mascara| chamar_com(FUTEX, &[endereco, ACORDAR_PELA_MASCARA, 9, 0, 0, mascara]).unwrap();
    std::thread::scope(|s| {
        let [par, impar] = [0b10, 0b01].map(|mascara| {
            s.spawn(move || chamar_com(FUTEX, &[endereco, ESPERAR_ATE, 0, 0, 0, mascara]))
        });
        while acordar(0b10) == 0 {
            std::thread::yield_now();
        }
        assert_eq!(par.join().unwrap(), Ok(0));
        assert_eq!(acordar(0b10), 0);
        while acordar(0b11) == 0 {
            std::thread::yield_now();
        }
        assert_eq!(impar.join().unwrap(), Ok(0));
    });
}

#[test]
fn leitura_segura_da_propria_memoria() {
    let origem = *b"0123456789";
    let (mut a, mut b) = ([0u8; 3], [0u8; 7]);
    let daqui = [
        Trecho {
            endereco: a.as_mut_ptr() as usize,
            tamanho: 3,
        },
        Trecho {
            endereco: b.as_mut_ptr() as usize,
            tamanho: 7,
        },
    ];
    let mut de_la = [
        Trecho {
            endereco: origem.as_ptr() as usize,
            tamanho: 5,
        },
        Trecho {
            endereco: origem.as_ptr() as usize + 5,
            tamanho: 4,
        },
    ];
    let pid = processo::id() as u64;
    let ler = |de_la: &[Trecho], pid| {
        let argumentos = [
            pid,
            daqui.as_ptr() as u64,
            2,
            de_la.as_ptr() as u64,
            de_la.len() as u64,
            0,
        ];
        chamar_com(PROCESS_VM_READV, &argumentos)
    };
    assert_eq!(ler(&de_la, pid), Ok(9));
    assert_eq!((&a, &b), (b"012", b"345678\0"));
    // Endereço inválido não derruba o processo: erro, ou o que deu para ler antes.
    de_la[1].endereco = 8;
    assert_eq!(ler(&de_la, pid), Ok(5));
    assert_eq!(ler(&de_la[1..], pid), Err(EFAULT));
    assert_eq!(ler(&de_la, 1), Err(EPERM));
    assert_eq!(
        chamar_com(PROCESS_VM_READV, &[pid, 0, 0, 0, 0, 1]),
        Err(EINVAL)
    );
}

#[test]
fn bytes_aleatorios() {
    let mut bloco = [0u8; 64];
    let endereco = bloco.as_mut_ptr() as u64;
    assert_eq!(chamar_com(GETRANDOM, &[endereco, 60, 0]), Ok(60));
    assert!(bloco[..60].iter().any(|b| *b != 0));
    assert_eq!(bloco[60..], [0; 4]);
    assert_eq!(chamar_com(GETRANDOM, &[endereco, 0, 1]), Ok(0));
    assert_eq!(chamar_com(GETRANDOM, &[0, 4, 0]), Err(EFAULT));
    assert_eq!(chamar_com(GETRANDOM, &[endereco, 4, 8]), Err(EINVAL));
}

/// O desenrolador de pilha do C++ usa a chamada com uma operação inválida só para saber se o endereço
/// pode ser lido: `EFAULT` se não pode, `EINVAL` se pode.
#[test]
fn mascara_de_sinais_e_endereco_ilegivel() {
    std::thread::spawn(|| {
        const NENHUMA: u64 = u32::MAX as u64;
        const SIGUSR1: u64 = 1 << 9;
        let (nova, mut anterior) = (SIGUSR1, 0u64);
        let nova = &raw const nova as u64;
        let destino = &raw mut anterior as u64;
        let mascara = |a: &[u64]| chamar_com(RT_SIGPROCMASK, a);
        assert_eq!(mascara(&[NENHUMA, nova, 0, 8]), Err(EINVAL));
        assert_eq!(mascara(&[NENHUMA, 16, 0, 8]), Err(EFAULT));
        assert_eq!(mascara(&[0, nova, 0, 16]), Err(EINVAL));
        assert_eq!(mascara(&[0, nova, 0, 8]), Ok(0));
        assert_eq!(mascara(&[NENHUMA, 0, destino, 8]), Ok(0));
        assert_eq!(anterior, SIGUSR1);
    })
    .join()
    .unwrap();
}
