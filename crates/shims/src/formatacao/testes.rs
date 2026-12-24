// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::ffi::c_int;

use super::*;
use crate::variadicas::de_teste::Lista;

/// Formata com os argumentos da lista e devolve o texto e o retorno.
fn em_char(formato: &str, lista: Lista) -> (String, Result<i32, i32>) {
    let mut texto = Vec::new();
    let formato = std::ffi::CString::new(formato).unwrap();
    let resultado = lista.com(|lista| {
        // SAFETY: cada caso passa os argumentos que o formato pede.
        unsafe { formatar::<u8>(&mut texto, formato.as_ptr().cast(), lista) }
    });
    (String::from_utf8(texto).unwrap(), resultado)
}

fn em_largo(formato: &str, lista: Lista) -> (String, Result<i32, i32>) {
    let mut texto: Vec<u32> = Vec::new();
    let formato: Vec<u32> = formato.chars().chain(['\0']).map(u32::from).collect();
    let resultado = lista.com(|lista| {
        // SAFETY: como em `em_char`.
        unsafe { formatar::<u32>(&mut texto, formato.as_ptr(), lista) }
    });
    let texto = texto
        .into_iter()
        .map(|c| char::from_u32(c).unwrap())
        .collect();
    (texto, resultado)
}

fn conferir(formato: &str, lista: Lista, esperado: &str) {
    let tamanho = Ok(esperado.chars().count() as i32);
    assert_eq!(
        em_largo(formato, lista.clone()),
        (esperado.to_owned(), tamanho),
        "{formato} largo"
    );
    assert_eq!(
        em_char(formato, lista),
        (esperado.to_owned(), Ok(esperado.len() as i32)),
        "{formato}"
    );
}

#[test]
fn inteiros() {
    let i = |v: i32| Lista::nova().int(v);
    let l = |v: i64| Lista::nova().longo(v as u64);
    for (formato, lista, esperado) in [
        ("%d", i(-5), "-5"),
        ("%i|", i(i32::MIN), "-2147483648|"),
        ("%u", i(-1), "4294967295"),
        ("%5d|%-5d|", i(42).int(42), "   42|42   |"),
        ("%05d", i(-42), "-0042"),
        ("%-05d|", i(42), "42   |"),
        ("%.3d", i(-7), "-007"),
        ("%05.3d", i(7), "  007"),
        ("%+d% d%+ d", i(1).int(2).int(3), "+1 2+3"),
        ("%.0d|", i(0), "|"),
        ("%5.0d|", i(0), "     |"),
        ("%x%X", i(0xBEEF).int(0xBEEF), "beefBEEF"),
        ("%#x %#x %#X", i(255).int(0).int(255), "0xff 0 0XFF"),
        ("%#010x", i(255), "0x000000ff"),
        ("%o %#o %#o", i(8).int(8).int(0), "10 010 0"),
        ("%#.0o|%#.3o", i(0).int(8), "|010"),
        ("%b %#b", i(5).int(5), "101 0b101"),
        ("%hhd %hhu", i(0x1FF).int(0x1FF), "-1 255"),
        ("%hd %hu", i(0x1_8000).int(-1), "-32768 65535"),
        ("%ld %lld", l(i64::MIN).longo(7), "-9223372036854775808 7"),
        (
            "%zu %jd %td %qd",
            l(-1).longo(2).longo(3).longo(4),
            "18446744073709551615 2 3 4",
        ),
        ("%lx", l(-1), "ffffffffffffffff"),
        (
            "%D %U %O",
            l(1 << 40).longo(1 << 40).longo(8),
            "1099511627776 1099511627776 10",
        ),
        (
            "%w8d %w16d %w32d %w64d",
            i(0x181).int(0x1_0001).int(-3).longo(1 << 33),
            "-127 1 -3 8589934592",
        ),
        (
            "%wf16d %wf32d",
            l(1 << 40).longo(1 << 41),
            "1099511627776 2199023255552",
        ),
        (
            "%*d|%-*d|%*d|",
            i(4).int(1).int(4).int(2).int(-4).int(3),
            "   1|2   |3   |",
        ),
        ("%.*d %.*d", i(3).int(5).int(-1).int(5), "005 5"),
        ("%p %p", l(0x1234).longo(0), "0x1234 0x0"),
        ("%12p|%-8p|", l(0xAB).longo(0xAB), "        0xab|0xab    |"),
    ] {
        conferir(formato, lista, esperado);
    }
}

#[test]
fn reais() {
    let d = |v: f64| Lista::nova().real(v);
    for (formato, lista, esperado) in [
        ("%f", d(3.5), "3.500000"),
        ("%.2f", d(-0.005), "-0.01"),
        ("%.2f", d(2.675), "2.67"),
        ("%.0f %.0f %.0f", d(0.5).real(1.5).real(2.5), "0 2 2"),
        ("%#.0f", d(3.0), "3."),
        (
            "%8.3f|%-8.3f|%08.3f",
            d(2.34567).real(2.34567).real(-2.34567),
            "   2.346|2.346   |-002.346",
        ),
        ("%+.1f% .1f", d(1.0).real(1.0), "+1.0 1.0"),
        ("%.1f", d(1e22), "10000000000000000000000.0"),
        ("%.3f", d(f64::MIN_POSITIVE), "0.000"),
        ("%.20f", d(0.1), "0.10000000000000000555"),
        ("%e", d(12345.678), "1.234568e+04"),
        ("%.0e %#.0e", d(15.0).real(15.0), "2e+01 2.e+01"),
        ("%E", d(1e-300), "1.000000E-300"),
        ("%e", d(0.0), "0.000000e+00"),
        ("%.2e", d(9.999), "1.00e+01"),
        (
            "%g %g %g",
            d(100000.0).real(1e6).real(1e-5),
            "100000 1e+06 1e-05",
        ),
        ("%g %g", d(0.0001).real(0.00001234), "0.0001 1.234e-05"),
        ("%g %g", d(0.0).real(-0.0), "0 -0"),
        (
            "%.3g %.10g %G",
            d(1234.0).real(0.1).real(1e-10),
            "1.23e+03 0.1 1E-10",
        ),
        ("%#g %#.3g", d(1.0).real(100.0), "1.00000 100."),
        ("%.0g", d(0.05), "0.05"),
        ("%g", d(999999.5), "1e+06"),
        (
            "%a %a %a",
            d(1.0).real(3.0).real(-0.5),
            "0x1p+0 0x1.8p+1 -0x1p-1",
        ),
        (
            "%.1a %.0a %A",
            d(1.99).real(1.5).real(1.0 / 3.0),
            "0x2.0p+0 0x1p+0 0X1.5555555555555P-2",
        ),
        ("%a %.3a", d(0.0).real(0.0), "0x0p+0 0x0.000p+0"),
        ("%a", d(5e-324), "0x1p-1074"),
        (
            "%f %F %e %g %a",
            d(f64::INFINITY)
                .real(f64::INFINITY)
                .real(f64::NEG_INFINITY)
                .real(f64::NAN)
                .real(f64::INFINITY),
            "inf INF -inf nan inf",
        ),
        (
            "%05f|%-5f|",
            d(f64::INFINITY).real(f64::INFINITY),
            "  inf|inf  |",
        ),
        ("%lf", d(1.25), "1.250000"),
    ] {
        conferir(formato, lista, esperado);
    }
}

#[test]
fn long_double_com_a_precisao_dele() {
    // 0.1L e 1/3 em 128 bits.
    let decimo = 0x3FFB_9999_9999_9999_9999_9999_9999_999A;
    let terco = 0x3FFD_5555_5555_5555_5555_5555_5555_5555;
    let longo = |bits| Lista::nova().real_longo(bits);
    for (formato, lista, esperado) in [
        ("%Lf", longo(decimo), "0.100000"),
        (
            "%.36Lf",
            longo(decimo),
            "0.100000000000000000000000000000000005",
        ),
        (
            "%.33Lg",
            longo(terco),
            "0.333333333333333333333333333333333",
        ),
        ("%La", longo(terco), "0x1.5555555555555555555555555555p-2"),
        ("%Le", longo(0x7FFE << 112), "5.948657e+4931"),
        ("%.1Lf|%d", longo(decimo).int(7), "0.1|7"),
        (
            "%Lf %LF",
            longo(0x7FFF << 112).real_longo(0xFFFF << 112),
            "inf -INF",
        ),
    ] {
        conferir(formato, lista, esperado);
    }
}

#[test]
fn textos_e_caracteres() {
    let texto = c"mundo".as_ptr();
    let largos: Vec<u32> = "año€𝄞\0".chars().map(u32::from).collect();
    let s = || Lista::nova().ponteiro(texto);
    let w = || Lista::nova().ponteiro(largos.as_ptr());
    for (formato, lista, esperado) in [
        ("ola %s!", s(), "ola mundo!"),
        (
            "%.3s|%8s|%-8s|",
            s().ponteiro(texto).ponteiro(texto),
            "mun|   mundo|mundo   |",
        ),
        ("%.0s|", s(), "|"),
        (
            "%s %.3s",
            Lista::nova()
                .ponteiro::<u8>(std::ptr::null())
                .ponteiro::<u8>(std::ptr::null()),
            "(null) (nu",
        ),
        (
            "%c%c%5c|",
            Lista::nova()
                .int(i32::from(b'a'))
                .int(0x141)
                .int(i32::from(b'z')),
            "aA    z|",
        ),
        ("100%% %y", Lista::nova(), "100% y"),
        ("%", Lista::nova(), ""),
        ("fim %5", Lista::nova(), "fim "),
    ] {
        conferir(formato, lista, esperado);
    }
    // Em `char`, a precisão de `%ls` conta bytes e não corta um caractere no meio.
    assert_eq!(em_char("%ls", w()).0, "año€𝄞");
    assert_eq!(em_char("%S", w()).0, "año€𝄞");
    assert_eq!(em_char("%.6ls|", w()).0, "año|");
    assert_eq!(em_char("%.7ls|", w()).0, "año€|");
    assert_eq!(
        em_char("%lc%C", Lista::nova().int(0x20AC).int(0xF1)).0,
        "€ñ"
    );
    // Em `wchar_t`, conta caracteres.
    assert_eq!(em_largo("%.4ls|", w()).0, "año€|");
    let utf8 = "año€𝄞\0";
    assert_eq!(
        em_largo(
            "%.4s|%s",
            Lista::nova()
                .ponteiro(utf8.as_ptr())
                .ponteiro(utf8.as_ptr())
        )
        .0,
        "año€|año€𝄞"
    );
    let invalido = [0x20_0000u32, 0];
    assert_eq!(
        em_char("%ls", Lista::nova().ponteiro(invalido.as_ptr())).1,
        Err(EILSEQ)
    );
    assert_eq!(
        em_largo("%s", Lista::nova().ponteiro(c"\xFF".as_ptr())).1,
        Err(EILSEQ)
    );
}

#[test]
fn texto_sem_nul_dentro_da_precisao() {
    let sem_nul = [b'a', b'b', b'c'];
    assert_eq!(
        em_char("%.3s", Lista::nova().ponteiro(sem_nul.as_ptr())).0,
        "abc"
    );
}

#[test]
fn argumentos_por_posicao() {
    let texto = c"x".as_ptr();
    conferir(
        "%2$s %1$d %2$s",
        Lista::nova().int(5).ponteiro(texto),
        "x 5 x",
    );
    conferir(
        "%3$*1$.*2$f|",
        Lista::nova().int(8).int(2).real(2.34567),
        "    2.35|",
    );
    conferir(
        "%2$Lf %1$ld",
        Lista::nova().longo(1 << 40).real_longo(0x3FFF << 112),
        "1.000000 1099511627776",
    );
}

#[test]
fn mensagem_do_errno() {
    errno::definir(2);
    conferir(
        "%m|%#m|%.7m",
        Lista::nova(),
        "No such file or directory|ENOENT|No such",
    );
    errno::definir(4095);
    conferir("%m|%#m", Lista::nova(), "Unknown error 4095|4095");
}

#[test]
fn largura_que_estoura() {
    assert_eq!(
        em_char("%2147483648d", Lista::nova().int(1)).1,
        Err(EOVERFLOW)
    );
    assert_eq!(em_char("%.*d", Lista::nova().int(c_int::MIN).int(1)).0, "1");
}

#[test]
fn bloco_que_nao_cabe_o_texto() {
    for (capacidade, esperado) in [(0, "#####"), (1, "\0####"), (3, "ab\0##"), (5, "abcd\0")] {
        let mut destino = [b'#'; 5];
        // SAFETY: a capacidade não passa do tamanho do vetor.
        let mut bloco = unsafe { Bloco::novo(destino.as_mut_ptr(), capacidade) };
        bloco.escrever(b"a");
        bloco.escrever(b"bcd");
        bloco.terminar();
        assert_eq!(std::str::from_utf8(&destino).unwrap(), esperado);
    }
}
