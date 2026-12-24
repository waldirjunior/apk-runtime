// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A zona de alocação provisória, num processo só dela e sem as threads do executor de testes: ela
//! precisa entrar antes da segunda thread. Repete a troca que o Chromium faz ao carregar, com as outras
//! threads alocando e soltando memória, que sem a zona derruba o processo.

#[cfg(target_os = "macos")]
fn main() {
    use std::ffi::{c_int, c_void};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    unsafe extern "C" {
        fn malloc_create_zone(tamanho: usize, opcoes: u32) -> *mut c_void;
        fn malloc_zone_unregister(zona: *mut c_void);
        fn malloc_zone_from_ptr(endereco: *const c_void) -> *mut c_void;
        fn malloc_zone_check(zona: *mut c_void) -> c_int;
    }

    let antes = vec![7u8; 5000];
    // SAFETY: uma vez, com uma thread só.
    let provisoria = unsafe { host::zona_de_alocacao::instalar() };
    assert_eq!(antes[4999], 7);
    drop(antes);

    let mut cresce = Vec::new();
    for i in 0..100_000u32 {
        cresce.push(i);
    }
    assert_eq!(
        cresce.iter().map(|i| u64::from(*i)).sum::<u64>(),
        4_999_950_000
    );
    // SAFETY: tamanhos e alinhamento válidos; cada bloco é solto uma vez.
    unsafe {
        let zerado = libc::calloc(300, 7).cast::<u8>();
        assert!((0..2100).all(|i| *zerado.add(i) == 0));
        libc::free(zerado.cast());
        let mut alinhado = std::ptr::null_mut();
        assert_eq!(libc::posix_memalign(&mut alinhado, 4096, 10_000), 0);
        assert_eq!(alinhado as usize % 4096, 0);
        assert!(
            !std::ptr::eq(malloc_zone_from_ptr(alinhado), provisoria.cast()),
            "a provisória não é dona de nada"
        );
        libc::free(alinhado);
        assert_eq!(malloc_zone_check(std::ptr::null_mut()), 1);
    }

    static ACABOU: AtomicBool = AtomicBool::new(false);
    let threads: Vec<_> = (1..=4usize)
        .map(|n| {
            std::thread::spawn(move || {
                let mut voltas = 0u64;
                while !ACABOU.load(Ordering::Relaxed) {
                    let blocos: Vec<Box<[usize]>> = (1..200)
                        .map(|i| vec![n; i * n].into_boxed_slice())
                        .collect();
                    assert!(blocos.iter().all(|b| b.iter().all(|v| *v == n)));
                    voltas += 1;
                }
                voltas
            })
        })
        .collect();
    std::thread::sleep(Duration::from_millis(100));
    // SAFETY: a zona nova entra no fim da lista e, ao sair a provisória, passa à frente.
    unsafe {
        malloc_create_zone(0, 0);
        malloc_zone_unregister(provisoria.cast());
    }
    std::thread::sleep(Duration::from_millis(200));
    ACABOU.store(true, Ordering::Relaxed);
    for thread in threads {
        assert!(thread.join().unwrap() > 0);
    }
    println!("ok a zona de alocação trocada com quatro threads alocando");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
