// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! D2.3: exceções de C++ entre bibliotecas, com a `libc++_shared.so` do NDK, os shims e a `libdl` do
//! loader. O desenrolador de pilha acha as tabelas de exceção pelo `dl_iterate_phdr`, que consulta o
//! carregador do processo: por isso é um teste só, com ele definido uma vez.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

use crate::comum::{Instalacao, abrir, carregador, chamar, ndk};
use loader::libdl;
use loader::processo::bibliotecas_de_sistema;

#[test]
fn excecoes_entre_bibliotecas_e_variavel_por_thread() {
    let i = Instalacao::nova();
    let padrao = "libc++_shared.so";
    let origem = ndk().join("sysroot/usr/lib/aarch64-linux-android");
    std::fs::copy(origem.join(padrao), i.bibliotecas().join(padrao)).unwrap();
    i.compilar_com("clang++", "liblanca.so", "lanca.cpp", &[]);
    i.compilar_com("clang++", "libcaptura.so", "captura.cpp", &["-llanca"]);
    let c = libdl::instalar(
        carregador(&i.app(), bibliotecas_de_sistema())
            .com_codigo_pendente(shims::destrutores_de_thread_pendentes),
    );
    let b = abrir(c, "libcaptura.so");
    for vez in 0..3 {
        assert_eq!(chamar(c, &b, "pelo_tipo", 40 + vez), 40 + vez);
        assert_eq!(chamar(c, &b, "pela_base", vez), 1000 + vez);
        assert_eq!(chamar(c, &b, "da_libcxx", 9), -3);
    }
    assert_eq!(chamar(c, &b, "quantas_saidas", 0), 6, "os quadros do meio");
    std::thread::scope(|s| {
        for t in 0..4 {
            let b = &b;
            s.spawn(move || {
                for vez in 0..200 {
                    assert_eq!(chamar(c, b, "pelo_tipo", t * 1000 + vez), t * 1000 + vez);
                }
            });
        }
    });

    // Quem percorre a lista vê bibliotecas inteiras enquanto outras entram e saem.
    i.compilar_com("clang++", "libpassageira.so", "lanca.cpp", &[]);
    let abrindo = AtomicU32::new(2);
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                for _ in 0..300 {
                    let passageira = abrir(c, "libpassageira.so");
                    c.fechar(passageira.alca()).unwrap();
                }
                abrindo.fetch_sub(1, Ordering::Relaxed);
            });
            s.spawn(|| {
                let mut quantas = [0; 2];
                while abrindo.load(Ordering::Relaxed) > 0 {
                    match chamar(c, &b, "percorrer", 0) {
                        vistas @ (3 | 4) => quantas[vistas as usize - 3] += 1,
                        outra => panic!("percorrer: {outra}"),
                    }
                    assert_eq!(chamar(c, &b, "pelo_tipo", 7), 7);
                }
                assert!(quantas.iter().all(|q| *q > 0), "{quantas:?}");
            });
        }
    });
    assert_eq!(c.lista().len(), 3);

    // Fechada com uma thread que ainda vai rodar um destrutor dela, a biblioteca fica até o próximo
    // fechamento depois do fim da thread.
    let mut aviso = 0i64;
    let endereco = &raw mut aviso as i64;
    let (marcou, marcada) = mpsc::channel();
    let (soltar, solta) = mpsc::channel::<()>();
    let thread = std::thread::spawn({
        let b = b.clone();
        move || {
            chamar(c, &b, "avisar_no_fim_da_thread", endereco);
            drop(b);
            marcou.send(()).unwrap();
            solta.recv().unwrap();
        }
    });
    marcada.recv().unwrap();
    let alca = b.alca();
    drop(b);
    c.fechar(alca).unwrap();
    assert_eq!(c.lista().len(), 3, "a biblioteca saiu com código pendente");
    soltar.send(()).unwrap();
    thread.join().unwrap();
    // SAFETY: a thread que grava já acabou.
    assert_eq!(unsafe { (endereco as *const i64).read() }, 1);
    let lanca = abrir(c, "liblanca.so");
    c.fechar(lanca.alca()).unwrap();
    assert!(c.lista().is_empty());
}
