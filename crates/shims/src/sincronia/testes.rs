// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::sync::atomic::AtomicUsize;
use std::time::Instant;

use super::*;

/// Um objeto do app com os bytes de um inicializador estático: o primeiro inteiro, e zeros.
fn estatico<T>(primeiro: u32) -> T {
    let mut objeto = std::mem::MaybeUninit::<T>::zeroed();
    // SAFETY: os objetos são só inteiros, e o primeiro tem 4 bytes.
    unsafe {
        objeto.as_mut_ptr().cast::<u32>().write(primeiro);
        objeto.assume_init()
    }
}

/// Os três tipos, pelos inicializadores estáticos e pelo `pthread_mutex_init`.
fn mutexes(tipo: i32) -> [Mutex; 2] {
    let mut iniciado = estatico(0xAAAA_AAAA);
    let mut atributo = -1;
    // SAFETY: objetos locais.
    unsafe {
        assert_eq!(mutexattr_init(&mut atributo), 0);
        assert_eq!(mutexattr_settype(&mut atributo, tipo), 0);
        assert_eq!(mutex_init(&mut iniciado, &atributo), 0);
        assert_eq!(mutexattr_destroy(&mut atributo), 0);
    }
    [estatico((tipo as u32) << 14), iniciado]
}

fn em_outra_thread<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| s.spawn(f).join().unwrap())
}

#[test]
fn tamanhos_do_android() {
    assert_eq!(size_of::<Mutex>(), 40);
    assert_eq!(size_of::<Condicao>(), 48);
    assert_eq!(size_of::<TravaDeLeitura>(), 56);
    assert_eq!(size_of::<Semaforo>(), 16);
    for alinhamento in [
        align_of::<Mutex>(),
        align_of::<Condicao>(),
        align_of::<Semaforo>(),
    ] {
        assert_eq!(alinhamento, 4);
    }
}

#[test]
fn cada_tipo_de_mutex() {
    // SAFETY: mutexes locais.
    unsafe {
        for mutex in mutexes(0) {
            assert_eq!(mutex_lock(&mutex), 0);
            assert_eq!(mutex_trylock(&mutex), EBUSY);
            assert_eq!(mutex_destroy(&mutex), EBUSY);
            assert_eq!(mutex_unlock(&mutex), 0);
            assert_eq!(mutex_destroy(&mutex), 0);
        }
        for mutex in mutexes(1) {
            assert_eq!(mutex_lock(&mutex), 0);
            assert_eq!(mutex_lock(&mutex), 0);
            assert_eq!(mutex_trylock(&mutex), 0);
            assert_eq!(em_outra_thread(|| mutex_trylock(&mutex)), EBUSY);
            assert_eq!(em_outra_thread(|| mutex_unlock(&mutex)), EPERM);
            for _ in 0..3 {
                assert_eq!(mutex_unlock(&mutex), 0);
            }
            assert_eq!(mutex_unlock(&mutex), EPERM);
            assert_eq!(em_outra_thread(|| mutex_trylock(&mutex)), 0);
        }
        for mutex in mutexes(2) {
            assert_eq!(mutex_lock(&mutex), 0);
            assert_eq!(mutex_lock(&mutex), EDEADLK);
            assert_eq!(mutex_trylock(&mutex), EBUSY);
            assert_eq!(mutex_unlock(&mutex), 0);
            assert_eq!(mutex_unlock(&mutex), EPERM);
            assert_eq!(mutex_destroy(&mutex), 0);
        }
        let mut atributo = 0;
        assert_eq!(mutexattr_settype(&mut atributo, 3), EINVAL);
    }
}

#[test]
fn recursao_tem_limite() {
    let [mutex, _] = mutexes(1);
    // SAFETY: mutex local.
    unsafe {
        for _ in 0..2048 {
            assert_eq!(mutex_lock(&mutex), 0);
        }
        assert_eq!(mutex_lock(&mutex), EAGAIN);
        for _ in 0..2048 {
            assert_eq!(mutex_unlock(&mutex), 0);
        }
    }
}

#[test]
fn exclusao_com_disputa() {
    const THREADS: usize = 4;
    const VOLTAS: usize = 20_000;
    for tipo in 0..=2 {
        let [mutex, _] = mutexes(tipo);
        // Contador sem operação atômica de soma: só o mutex evita perder uma.
        let contador = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..THREADS {
                s.spawn(|| {
                    for _ in 0..VOLTAS {
                        // SAFETY: o mutex vive até o fim do escopo.
                        unsafe {
                            assert_eq!(mutex_lock(&mutex), 0);
                            let valor = contador.load(Ordering::Relaxed);
                            contador.store(valor + 1, Ordering::Relaxed);
                            assert_eq!(mutex_unlock(&mutex), 0);
                        }
                    }
                });
            }
        });
        assert_eq!(contador.into_inner(), THREADS * VOLTAS);
    }
}

fn daqui_a(relogio: i32, ms: i64) -> Instante {
    let (segundos, nanos) = tempo::ler(relogio).unwrap();
    let total = nanos + ms * 1_000_000;
    Instante {
        segundos: segundos + total.div_euclid(1_000_000_000),
        nanos: total.rem_euclid(1_000_000_000),
    }
}

#[test]
fn condicao_com_prazo_em_cada_relogio() {
    let [mutex, _] = mutexes(0);
    let mut iniciada: Condicao = estatico(0xAAAA_AAAA);
    let monotonic: i64 = 1 << 1;
    // SAFETY: objetos locais.
    unsafe {
        cond_init(&mut iniciada, &monotonic);
        // PTHREAD_COND_INITIALIZER, o do relógio monotônico e a condição iniciada com ele.
        for (condicao, relogio) in [
            (estatico(0), REALTIME),
            (estatico(1 << 1), MONOTONIC),
            (iniciada, MONOTONIC),
        ] {
            mutex_lock(&mutex);
            let inicio = Instant::now();
            assert_eq!(
                cond_timedwait(&condicao, &mutex, &daqui_a(relogio, 30)),
                ETIMEDOUT
            );
            assert!(inicio.elapsed() >= Duration::from_millis(25));
            assert_eq!(
                cond_timedwait(&condicao, &mutex, &daqui_a(relogio, -1000)),
                ETIMEDOUT
            );
            let invalido = Instante {
                segundos: 1,
                nanos: 1_000_000_000,
            };
            assert_eq!(cond_timedwait(&condicao, &mutex, &invalido), EINVAL);
            mutex_unlock(&mutex);
            assert_eq!(cond_destroy(&condicao), 0);
        }
    }
}

#[test]
fn fila_com_condicao_nao_perde_aviso() {
    const ITENS: usize = 5000;
    let [mutex, _] = mutexes(0);
    let (tem, cabe): (Condicao, Condicao) = (estatico(0), estatico(0));
    let fila = AtomicUsize::new(0);
    // SAFETY: os objetos vivem até o fim do escopo.
    std::thread::scope(|s| unsafe {
        s.spawn(|| {
            for _ in 0..ITENS {
                mutex_lock(&mutex);
                while fila.load(Ordering::Relaxed) == 3 {
                    cond_wait(&cabe, &mutex);
                }
                fila.fetch_add(1, Ordering::Relaxed);
                cond_signal(&tem);
                mutex_unlock(&mutex);
            }
        });
        for _ in 0..ITENS {
            mutex_lock(&mutex);
            while fila.load(Ordering::Relaxed) == 0 {
                cond_wait(&tem, &mutex);
            }
            fila.fetch_sub(1, Ordering::Relaxed);
            cond_signal(&cabe);
            mutex_unlock(&mutex);
        }
    });
    assert_eq!(fila.into_inner(), 0);
}

#[test]
fn aviso_a_todas() {
    let [mutex, _] = mutexes(0);
    let condicao: Condicao = estatico(0);
    let (esperando, abertas) = (AtomicUsize::new(0), AtomicUsize::new(0));
    // SAFETY: os objetos vivem até o fim do escopo.
    std::thread::scope(|s| unsafe {
        for _ in 0..4 {
            s.spawn(|| {
                mutex_lock(&mutex);
                esperando.fetch_add(1, Ordering::Relaxed);
                while abertas.load(Ordering::Relaxed) == 0 {
                    cond_wait(&condicao, &mutex);
                }
                mutex_unlock(&mutex);
            });
        }
        loop {
            mutex_lock(&mutex);
            let todas = esperando.load(Ordering::Relaxed) == 4;
            if todas {
                abertas.store(1, Ordering::Relaxed);
                cond_broadcast(&condicao);
            }
            mutex_unlock(&mutex);
            if todas {
                break;
            }
            std::thread::yield_now();
        }
    });
}

#[test]
fn leitura_e_escrita() {
    let mut trava: TravaDeLeitura = estatico(0);
    // SAFETY: a trava vive até o fim do teste.
    unsafe {
        assert_eq!(rwlock_rdlock(&trava), 0);
        assert_eq!(rwlock_rdlock(&trava), 0);
        assert_eq!(rwlock_destroy(&trava), EBUSY);
        assert_eq!(rwlock_unlock(&trava), 0);
        assert_eq!(rwlock_unlock(&trava), 0);
        assert_eq!(rwlock_unlock(&trava), EPERM);
        assert_eq!(rwlock_wrlock(&trava), 0);
        assert_eq!(rwlock_wrlock(&trava), EDEADLK);
        assert_eq!(rwlock_rdlock(&trava), EDEADLK);
        assert_eq!(em_outra_thread(|| rwlock_unlock(&trava)), EPERM);
        assert_eq!(rwlock_unlock(&trava), 0);
        assert_eq!(rwlock_init(&mut trava, std::ptr::null()), 0);
    }
    let (a, b) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| {
        for escreve in [true, true, false, false] {
            let (trava, a, b) = (&trava, &a, &b);
            s.spawn(move || {
                for _ in 0..5000 {
                    // SAFETY: a trava vive até o fim do escopo.
                    unsafe {
                        if escreve {
                            rwlock_wrlock(trava);
                            let valor = a.load(Ordering::Relaxed) + 1;
                            a.store(valor, Ordering::Relaxed);
                            b.store(valor, Ordering::Relaxed);
                        } else {
                            rwlock_rdlock(trava);
                            assert_eq!(a.load(Ordering::Relaxed), b.load(Ordering::Relaxed));
                        }
                        assert_eq!(rwlock_unlock(trava), 0);
                    }
                }
            });
        }
    });
    assert_eq!(a.into_inner(), 10_000);
    // SAFETY: ninguém mais usa a trava.
    assert_eq!(unsafe { rwlock_destroy(&trava) }, 0);
}

static INICIOS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn iniciar() {
    std::thread::sleep(Duration::from_millis(5));
    INICIOS.fetch_add(1, Ordering::Relaxed);
}

#[test]
fn uma_vez_so() {
    let controle = AtomicU32::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                // SAFETY: o controle vive até o fim do escopo.
                assert_eq!(unsafe { once(&controle, iniciar) }, 0);
                // Quem volta já vê a iniciação feita.
                assert_eq!(INICIOS.load(Ordering::Relaxed), 1);
            });
        }
    });
}

#[test]
fn semaforo() {
    let mut semaforo: Semaforo = estatico(7);
    // SAFETY: o semáforo vive até o fim do teste.
    unsafe {
        errno::definir(0);
        assert_eq!(sem_init(&mut semaforo, 0, MAIOR_VALOR as u32 + 1), -1);
        assert_eq!(errno::atual(), EINVAL);
        assert_eq!(sem_init(&mut semaforo, 0, MAIOR_VALOR as u32), 0);
        assert_eq!(sem_post(&semaforo), -1);
        assert_eq!(errno::atual(), EOVERFLOW);
        for compartilhado in [0, 1] {
            assert_eq!(sem_init(&mut semaforo, compartilhado, 1), 0);
            assert_eq!(sem_wait(&semaforo), 0);
            assert_eq!(semaforo.contagem.load(Ordering::Relaxed) >> 1, 0);
        }
        assert_eq!(sem_init(&mut semaforo, 0, 0), 0);
    }
    let passaram = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                for _ in 0..1000 {
                    // SAFETY: o semáforo vive até o fim do escopo.
                    assert_eq!(unsafe { sem_wait(&semaforo) }, 0);
                    passaram.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
        for _ in 0..3000 {
            // SAFETY: como acima.
            assert_eq!(unsafe { sem_post(&semaforo) }, 0);
        }
    });
    assert_eq!(passaram.into_inner(), 3000);
    // SAFETY: ninguém mais o usa.
    assert_eq!(unsafe { sem_destroy(&mut semaforo) }, 0);
}
