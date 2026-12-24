// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::ffi::CStr;

use super::*;
use crate::variadicas::de_teste::Lista;

/// Lê o texto pelo formato e devolve o retorno da `scanf`.
fn ler_texto(texto: &str, formato: &str, lista: Lista) -> i32 {
    lista.com(|lista| {
        let mut entrada = DoTexto::novo(texto.as_bytes());
        // SAFETY: cada caso passa ponteiros para variáveis do tipo que o formato pede.
        unsafe { ler(&mut entrada, formato.as_bytes(), &mut *lista) }
    })
}

#[test]
fn inteiros_e_o_que_sobra_na_entrada() {
    // Texto, formato com um inteiro de 64 bits e o resto como texto, retorno, inteiro e resto.
    let casos: [(&str, &str, i32, i64, &str); 22] = [
        ("  42abc", "%ld%s", 2, 42, "abc"),
        ("-17 x", "%ld%s", 2, -17, "x"),
        ("+5z", "%ld%s", 2, 5, "z"),
        ("12345", "%3ld%s", 2, 123, "45"),
        ("0x1fz", "%lx%s", 2, 0x1F, "z"),
        ("0xg", "%lx%s", 2, 0, "xg"),
        ("0xg", "%li%s", 2, 0, "xg"),
        ("0x10", "%li%s", 1, 16, ""),
        ("0b101z", "%li%s", 2, 5, "z"),
        ("0b2", "%li%s", 2, 0, "b2"),
        ("0b11", "%lb%s", 1, 3, ""),
        ("017", "%li%s", 1, 15, ""),
        ("09", "%li%s", 2, 0, "9"),
        ("0178", "%lo%s", 2, 15, "8"),
        ("18446744073709551615", "%lu%s", 1, -1, ""),
        ("99999999999999999999", "%ld%s", 1, i64::MAX, ""),
        ("-", "%ld%s", 0, 0, ""),
        ("-x", "%ld%s", 0, 0, ""),
        ("abc", "%ld%s", 0, 0, ""),
        ("", "%ld%s", -1, 0, ""),
        ("   ", "%ld%s", -1, 0, ""),
        ("deadBEEF!", "%lX%s", 2, 0xDEAD_BEEF, "!"),
    ];
    for (texto, formato, retorno, inteiro, resto) in casos {
        let mut valor = 0i64;
        let mut sobra = [0u8; 32];
        let lista = Lista::nova()
            .ponteiro(&raw mut valor)
            .ponteiro(sobra.as_mut_ptr());
        assert_eq!(ler_texto(texto, formato, lista), retorno, "{texto:?}");
        assert_eq!(valor, inteiro, "{texto:?}");
        let sobra = CStr::from_bytes_until_nul(&sobra).unwrap();
        assert_eq!(sobra.to_str().unwrap(), resto, "{texto:?}");
    }
}

#[test]
fn cada_tamanho_grava_so_os_bytes_dele() {
    let casos: [(&str, u64); 9] = [
        ("%hhd", 0xFFFF_FFFF_FFFF_FF85),
        ("%hd", 0xFFFF_FFFF_FFFF_0185),
        ("%d", 0xFFFF_FFFF_1234_0185),
        ("%w8d", 0xFFFF_FFFF_FFFF_FF85),
        ("%w32d", 0xFFFF_FFFF_1234_0185),
        ("%ld", 0x1234_0185),
        ("%jd", 0x1234_0185),
        ("%zd", 0x1234_0185),
        ("%wf16d", 0x1234_0185),
    ];
    for (formato, esperado) in casos {
        let mut valor = u64::MAX;
        let lista = Lista::nova().ponteiro(&raw mut valor);
        assert_eq!(ler_texto("305398149", formato, lista), 1, "{formato}");
        assert_eq!(valor, esperado, "{formato}: {valor:#x}");
    }
}

#[test]
fn reais_nas_tres_larguras() {
    let (mut simples, mut duplo, mut longo) = (0f32, 0f64, RealLongo(0));
    let lista = Lista::nova()
        .ponteiro(&raw mut simples)
        .ponteiro(&raw mut duplo)
        .ponteiro(&raw mut longo);
    assert_eq!(ler_texto("1.5 -2.25e1 0.1", "%f%lf%Lf", lista), 3);
    assert_eq!((simples, duplo), (1.5, -22.5));
    assert_eq!(longo.0, 0x3FFB_9999_9999_9999_9999_9999_9999_999A);

    let casos: [(&str, i32, f64, &str); 10] = [
        ("1e+x", 2, 1.0, "e+x"),
        ("1e5.", 2, 1e5, "."),
        (".5.5", 2, 0.5, ".5"),
        ("0x1.8p1z", 2, 3.0, "z"),
        ("0xz", 2, 0.0, "xz"),
        ("inf", 1, f64::INFINITY, ""),
        ("infinix", 2, f64::INFINITY, "inix"),
        ("-Infinity!", 2, f64::NEG_INFINITY, "!"),
        (".", 0, 0.0, ""),
        ("e5", 0, 0.0, ""),
    ];
    for (texto, retorno, esperado, resto) in casos {
        let mut valor = 0f64;
        let mut sobra = [0u8; 32];
        let lista = Lista::nova()
            .ponteiro(&raw mut valor)
            .ponteiro(sobra.as_mut_ptr());
        assert_eq!(ler_texto(texto, "%lg%s", lista), retorno, "{texto:?}");
        assert_eq!(valor, esperado, "{texto:?}");
        let sobra = CStr::from_bytes_until_nul(&sobra).unwrap();
        assert_eq!(sobra.to_str().unwrap(), resto, "{texto:?}");
    }
    let mut valor = 0f64;
    let lista = Lista::nova().ponteiro(&raw mut valor);
    assert_eq!(ler_texto("nan(abc)", "%lf", lista), 1);
    assert!(valor.is_nan());
}

#[test]
fn textos_conjuntos_e_caracteres() {
    let casos: [(&str, &str, i32, &str); 14] = [
        ("  ola mundo", "%s", 1, "ola"),
        ("abcdef", "%3s", 1, "abc"),
        ("abc123", "%[a-z]", 1, "abc"),
        ("abc123", "%[^0-9]", 1, "abc"),
        ("]x", "%[]]", 1, "]"),
        ("^a", "%[a^]", 1, "^a"),
        ("a-z", "%[z-]", 0, ""),
        ("-z", "%[z-]", 1, "-z"),
        ("123", "%[a-z]", 0, ""),
        (" a", "%[a]", 0, ""),
        ("chave=valor", "chave=%s", 1, "valor"),
        ("chave =valor", "chave =%s", 1, "valor"),
        ("outra=valor", "chave=%s", 0, ""),
        ("5%x", "5%%%s", 1, "x"),
    ];
    for (texto, formato, retorno, esperado) in casos {
        let mut destino = [0u8; 32];
        let lista = Lista::nova().ponteiro(destino.as_mut_ptr());
        assert_eq!(ler_texto(texto, formato, lista), retorno, "{texto:?}");
        let lido = CStr::from_bytes_until_nul(&destino).unwrap();
        assert_eq!(lido.to_str().unwrap(), esperado, "{texto:?}");
    }
    // `%c` não pula espaço, não põe o NUL e lê a largura inteira.
    let mut destino = [b'#'; 5];
    let lista = Lista::nova().ponteiro(destino.as_mut_ptr());
    assert_eq!(ler_texto(" ab", "%3c", lista), 1);
    assert_eq!(&destino, b" ab##");
}

#[test]
fn descarte_contagem_e_alocacao() {
    let (mut segundo, mut lidos) = (0i32, 0i32);
    let lista = Lista::nova()
        .ponteiro(&raw mut segundo)
        .ponteiro(&raw mut lidos);
    assert_eq!(ler_texto("10 20 fim", "%*d %d%n", lista), 1);
    assert_eq!((segundo, lidos), (20, 5));

    let mut bloco: *mut std::ffi::c_char = std::ptr::null_mut();
    let lista = Lista::nova().ponteiro(&raw mut bloco);
    assert_eq!(ler_texto("alocado ja", "%ms", lista), 1);
    // SAFETY: a leitura alocou o bloco com o texto terminado em NUL.
    unsafe {
        assert_eq!(CStr::from_ptr(bloco), c"alocado");
        memoria::liberar(bloco.cast());
    }
}

#[test]
fn caracteres_largos() {
    let mut destino = [0u32; 8];
    let lista = Lista::nova().ponteiro(destino.as_mut_ptr());
    assert_eq!(ler_texto("ação fim", "%ls", lista), 1);
    let esperado: Vec<u32> = "ação\0".chars().map(u32::from).collect();
    assert_eq!(&destino[..5], esperado);

    let mut um = [7u32; 2];
    let lista = Lista::nova().ponteiro(um.as_mut_ptr());
    assert_eq!(ler_texto("€", "%lc", lista), 1);
    assert_eq!(um, [0x20AC, 7]);

    let mut resto = [0u8; 8];
    let lista = Lista::nova()
        .ponteiro(destino.as_mut_ptr())
        .ponteiro(resto.as_mut_ptr());
    assert_eq!(ler_texto("ab€1c", "%l[a-z]%s", lista), 2);
    assert_eq!(&destino[..4], [0x61, 0x62, 0x20AC, 0]);
    assert_eq!(&resto[..3], b"1c\0");
}

#[test]
fn entrada_que_acaba_no_meio() {
    let (mut a, mut b) = (0i32, 0i32);
    let mut lista = || Lista::nova().ponteiro(&raw mut a).ponteiro(&raw mut b);
    assert_eq!(ler_texto("1", "%d %d", lista()), 1);
    assert_eq!(ler_texto("1,", "%d,%d", lista()), 1);
    assert_eq!(ler_texto("1;2", "%d,%d", lista()), 1);
    assert_eq!(ler_texto("1,2", "%d,%d", lista()), 2);
}
