// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

const PROT_RW: i32 = 3;

fn mapa(paginas: usize, protecao: i32) -> usize {
    let tamanho = paginas * memoria::tamanho_da_pagina();
    // SAFETY: mapeamento novo, em endereço livre.
    let endereco = unsafe { mmap(0, tamanho, protecao, PRIVADO | ANONIMO, -1, 0) };
    assert_ne!(endereco, FALHA);
    endereco
}

fn soltar(endereco: usize, paginas: usize) {
    // SAFETY: o mapa é do teste.
    let resultado = unsafe { munmap(endereco, paginas * memoria::tamanho_da_pagina()) };
    assert_eq!(resultado, 0);
}

#[test]
fn alocador() {
    // SAFETY: cada bloco é usado dentro do tamanho e liberado uma vez.
    unsafe {
        let bloco = malloc(10).cast::<u8>();
        bloco.write_bytes(7, 10);
        let maior = realloc(bloco.cast(), 1000).cast::<u8>();
        assert_eq!(*maior.add(9), 7);
        assert!(realloc(maior.cast(), 0).is_null());
        assert!(!malloc(0).is_null());
        let zerado = calloc(3, 5).cast::<[u8; 15]>();
        assert_eq!(*zerado, [0; 15]);
        memoria::liberar(zerado.cast());
        errno::definir(0);
        assert!(calloc(usize::MAX, 2).is_null());
        assert_eq!(errno::atual(), ENOMEM);
        errno::definir(0);
        assert!(malloc(usize::MAX / 2).is_null());
        assert_eq!(errno::atual(), ENOMEM);
    }
}

#[test]
fn alinhamento() {
    // O bionic aceita e arredonda o que a libc do macOS recusaria.
    for (pedido, minimo) in [(1, 8), (8, 8), (24, 32), (64, 64), (16384, 16384)] {
        let bloco = memalign(pedido, 100);
        assert_eq!(bloco as usize % minimo, 0, "{pedido}");
        // SAFETY: o bloco é do teste.
        unsafe { memoria::liberar(bloco) };
    }
    let mut bloco = std::ptr::null_mut();
    // SAFETY: destino local.
    unsafe {
        errno::definir(0);
        assert_eq!(posix_memalign(&mut bloco, 24, 8), EINVAL);
        assert_eq!(posix_memalign(&mut bloco, 4, 8), EINVAL);
        assert_eq!(errno::atual(), 0);
        assert_eq!(posix_memalign(&mut bloco, 4096, 8), 0);
        assert_eq!(bloco as usize % 4096, 0);
        memoria::liberar(bloco);
    }
}

#[test]
fn mapeamento_com_as_opcoes_do_android() {
    let pagina = memoria::tamanho_da_pagina();
    assert_eq!(getpagesize() as usize, pagina);
    // SAFETY: cada mapa é do teste e usado dentro dele.
    unsafe {
        // O que as bibliotecas pedem: 34, 50 e 16418 são PRIVATE|ANONYMOUS com FIXED e NORESERVE.
        let base = mmap(0, 4 * pagina, 0, 16418, -1, 0);
        assert_ne!(base, FALHA);
        assert_eq!(
            mmap(base + pagina, pagina, PROT_RW, 50, -1, 0),
            base + pagina
        );
        *((base + pagina) as *mut u32) = 5;
        assert_eq!(mprotect(base + pagina, pagina, 1), 0);
        assert_eq!(memoria::regiao(base + pagina).unwrap().protecao, 1);
        errno::definir(0);
        assert_eq!(
            mmap(
                base,
                pagina,
                PROT_RW,
                PRIVADO | ANONIMO | FIXO_SEM_TROCAR,
                -1,
                0
            ),
            FALHA
        );
        assert_eq!(errno::atual(), errno::EEXIST);
        soltar(base, 4);
        assert_eq!(mmap(0, pagina, PROT_RW, ANONIMO, -1, 0), FALHA);
        assert_eq!(errno::atual(), EINVAL);
        assert_eq!(mmap(0, 0, PROT_RW, PRIVADO | ANONIMO, -1, 0), FALHA);
        assert_eq!(errno::atual(), EINVAL);
        assert_eq!(mmap(0, pagina, 1, COMPARTILHADO, 9999, 0), FALHA);
        assert_eq!(errno::atual(), errno::EBADF);
    }
}

#[test]
fn trava_na_memoria() {
    let base = mapa(1, PROT_RW);
    assert_eq!(mlock(base, 100), 0);
    assert_eq!(munlock(base, 100), 0);
    soltar(base, 1);
}

#[test]
fn descarte_zera_a_memoria_anonima() {
    let pagina = memoria::tamanho_da_pagina();
    let base = mapa(3, PROT_RW);
    // SAFETY: o mapa é do teste.
    unsafe {
        std::slice::from_raw_parts_mut(base as *mut u8, 3 * pagina).fill(0xAA);
        assert_eq!(mprotect(base + 2 * pagina, pagina, 1), 0);
        // As duas últimas páginas, cada uma com a sua proteção.
        assert_eq!(madvise(base + pagina, pagina + 1, 4), 0);
        let bytes = std::slice::from_raw_parts(base as *const u8, 3 * pagina);
        assert!(bytes[..pagina].iter().all(|b| *b == 0xAA));
        assert!(bytes[pagina..].iter().all(|b| *b == 0));
        assert_eq!(memoria::regiao(base + 2 * pagina).unwrap().protecao, 1);
        for conselho in [0, 1, 2, 3, 8] {
            assert_eq!(madvise(base, pagina, conselho), 0, "{conselho}");
        }
        assert_eq!(madvise(base, 0, 4), 0);
        for (endereco, conselho) in [(base + 1, 0), (base, 12), (base, 16), (base, 21)] {
            errno::definir(0);
            assert_eq!(madvise(endereco, pagina, conselho), -1);
            assert_eq!(errno::atual(), EINVAL);
        }
    }
    soltar(base, 3);
}

/// O Linux relê o arquivo na página escrita; aqui ela fica como está, e nunca zerada.
#[test]
fn descarte_de_mapeamento_privado_de_arquivo_nao_zera() {
    let pagina = memoria::tamanho_da_pagina();
    let pasta = crate::de_teste::Pasta::nova("descarte");
    std::fs::write(pasta.hospedeiro.join("a"), vec![7; 3 * pagina]).unwrap();
    const DA_RAIZ: i32 = -100;
    let aberto = host::sistema::arquivos::abrir(DA_RAIZ, &pasta.caminho("a"), 0, 0).unwrap();
    // SAFETY: o mapa é do teste, e os endereços lidos e escritos ficam nele.
    unsafe {
        let base = mmap(0, 3 * pagina, PROT_RW, PRIVADO, aberto, 0);
        assert_ne!(base, FALHA);
        host::sistema::arquivos::fechar(aberto).unwrap();
        std::ptr::write_bytes((base + pagina) as *mut u8, 9, pagina);
        assert_eq!(madvise(base, 3 * pagina, 4), 0);
        let bytes = std::slice::from_raw_parts(base as *const u8, 3 * pagina);
        for (indice, esperado) in [7, 9, 7].into_iter().enumerate() {
            let da_pagina = &bytes[indice * pagina..(indice + 1) * pagina];
            assert!(da_pagina.iter().all(|b| *b == esperado), "{indice}");
        }
        soltar(base, 3);
    }
}

#[test]
fn remapeamento_do_que_o_macos_dividiu() {
    let pagina = memoria::tamanho_da_pagina();
    let base = mapa(3, PROT_RW);
    // SAFETY: os mapas são do teste, e os endereços lidos e escritos ficam neles.
    unsafe {
        std::ptr::write_bytes(base as *mut u8, 0x5A, 3 * pagina);
        assert_eq!(madvise(base + pagina, pagina, 4), 0);
        let novo = mremap(base, 3 * pagina, 5 * pagina, PODE_MOVER);
        assert_ne!(novo, FALHA);
        let bytes = std::slice::from_raw_parts(novo as *const u8, 5 * pagina);
        for (indice, esperado) in [0x5A, 0, 0x5A, 0, 0].into_iter().enumerate() {
            let da_pagina = &bytes[indice * pagina..(indice + 1) * pagina];
            assert!(da_pagina.iter().all(|b| *b == esperado), "{indice}");
        }
        assert_eq!(mprotect(novo + pagina, pagina, 1), 0);
        errno::definir(0);
        assert_eq!(mremap(novo, 5 * pagina, 6 * pagina, PODE_MOVER), FALHA);
        assert_eq!(errno::atual(), EFAULT);
        soltar(novo, 5);
    }
}

#[test]
fn remapeamento() {
    let pagina = memoria::tamanho_da_pagina();
    let base = mapa(2, PROT_RW);
    // SAFETY: os mapas são do teste.
    unsafe {
        *(base as *mut u32) = 77;
        assert_eq!(mremap(base, 2 * pagina, pagina, 0), base);
        assert!(memoria::regiao(base).unwrap().fim >= base + pagina);
        errno::definir(0);
        assert_eq!(mremap(base, pagina, 4 * pagina, 0), FALHA);
        assert_eq!(errno::atual(), ENOMEM);
        let novo = mremap(base, pagina, 4 * pagina, PODE_MOVER);
        assert_ne!(novo, FALHA);
        assert_eq!(*(novo as *const u32), 77);
        *((novo + 4 * pagina - 4) as *mut u32) = 1;
        soltar(novo, 4);
        assert_eq!(mremap(novo + 1, pagina, pagina, 1), FALHA);
        assert_eq!(errno::atual(), EINVAL);
    }
}
