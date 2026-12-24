// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

fn largo(texto: &str) -> Vec<u32> {
    texto.chars().map(u32::from).collect()
}

#[test]
fn inteiros_com_sinal_nas_duas_larguras() {
    let casos: [(&str, i32, i64, usize, Option<i32>); 22] = [
        ("42", 10, 42, 2, None),
        ("  -17x", 10, -17, 5, None),
        ("+8", 0, 8, 2, None),
        ("0x1F", 0, 31, 4, None),
        ("0x1F", 16, 31, 4, None),
        ("0xg", 16, 0, 1, None),
        ("0b101", 0, 5, 5, None),
        ("0b2", 0, 0, 1, None),
        ("017", 0, 15, 3, None),
        ("08", 0, 0, 1, None),
        ("zz", 36, 1295, 2, None),
        ("", 10, 0, 0, None),
        ("  -", 10, 0, 0, None),
        ("abc", 10, 0, 0, None),
        ("9223372036854775807", 10, i64::MAX, 19, None),
        ("9223372036854775808", 10, i64::MAX, 19, Some(ERANGE)),
        ("-9223372036854775808", 10, i64::MIN, 20, None),
        ("-9223372036854775809", 10, i64::MIN, 20, Some(ERANGE)),
        ("99999999999999999999z", 10, i64::MAX, 20, Some(ERANGE)),
        ("1", 1, 0, 0, Some(EINVAL)),
        ("1", 37, 0, 0, Some(EINVAL)),
        ("\t\n\x0b\x0c\r 7", 10, 7, 7, None),
    ];
    for (texto, base, valor, consumido, erro) in casos {
        let esperado = Lido {
            valor,
            consumido,
            erro,
        };
        assert_eq!(com_sinal(texto.as_bytes(), base), esperado, "{texto:?}");
        assert_eq!(com_sinal(&largo(texto), base), esperado, "{texto:?} largo");
    }
}

#[test]
fn inteiros_sem_sinal() {
    let casos: [(&str, u64, Option<i32>); 5] = [
        ("18446744073709551615", u64::MAX, None),
        ("18446744073709551616", u64::MAX, Some(ERANGE)),
        ("-1", u64::MAX, None),
        ("-18446744073709551616", u64::MAX, Some(ERANGE)),
        ("0xFFFFFFFFFFFFFFFF", u64::MAX, None),
    ];
    for (texto, valor, erro) in casos {
        let lido = sem_sinal(texto.as_bytes(), 0);
        assert_eq!((lido.valor, lido.erro), (valor, erro), "{texto:?}");
        assert_eq!(lido.consumido, texto.len());
    }
}

#[test]
fn reais() {
    let casos: [(&str, f64, usize, Option<i32>); 24] = [
        ("3.25", 3.25, 4, None),
        (" -1e3x", -1000.0, 5, None),
        (".5", 0.5, 2, None),
        ("5.", 5.0, 2, None),
        (".", 0.0, 0, None),
        ("e5", 0.0, 0, None),
        ("1e", 1.0, 1, None),
        ("1e+", 1.0, 1, None),
        ("1.2.3", 1.2, 3, None),
        ("0x1.8p1", 3.0, 7, None),
        ("0x.8", 0.5, 4, None),
        ("0x", 0.0, 1, None),
        ("0xp1", 0.0, 1, None),
        ("0x1p-1074", 5e-324, 9, None),
        ("0x1p-1076", 0.0, 9, Some(ERANGE)),
        ("0x1p1024", f64::INFINITY, 8, Some(ERANGE)),
        ("inf", f64::INFINITY, 3, None),
        ("-InFiNiTyX", f64::NEG_INFINITY, 9, None),
        ("infinit", f64::INFINITY, 3, None),
        ("1e400", f64::INFINITY, 5, Some(ERANGE)),
        ("-1e400", f64::NEG_INFINITY, 6, Some(ERANGE)),
        ("1e-400", 0.0, 6, Some(ERANGE)),
        ("4.9e-324", 5e-324, 8, None),
        ("0e999999999999", 0.0, 14, None),
    ];
    for (texto, valor, consumido, erro) in casos {
        for lido in [real(texto.as_bytes(), DOUBLE), real(&largo(texto), DOUBLE)] {
            assert_eq!(f64::from_bits(lido.valor as u64), valor, "{texto:?}");
            assert_eq!((lido.consumido, lido.erro), (consumido, erro), "{texto:?}");
        }
    }
    assert!(f64::from_bits(real(b"-0", DOUBLE).valor as u64).is_sign_negative());
    for (texto, consumido) in [("nan", 3), ("NAN(12_z)k", 9), ("nan(", 3), ("nan(-)", 3)] {
        let lido = real(texto.as_bytes(), DOUBLE);
        assert!(f64::from_bits(lido.valor as u64).is_nan(), "{texto:?}");
        assert_eq!(lido.consumido, consumido, "{texto:?}");
    }
}

#[test]
fn cada_largura_arredonda_uma_vez_so() {
    // 1 + 2^-24 + 2^-60: lido como double e depois como float, o empate iria para baixo.
    let texto = b"1.000000059604644776257986737988403547205962240695953369140625";
    assert_eq!(real(texto, FLOAT).valor as u32, 0x3F80_0001);
    assert_eq!(real(b"16777217", FLOAT).valor as u32, 0x4B80_0000);
    assert_eq!(real(b"0x1.000001p0", FLOAT).valor as u32, 0x3F80_0000);
    assert_eq!(
        real(b"0x1.0000010000001p0", FLOAT).valor as u32,
        0x3F80_0001
    );
}

#[test]
fn long_double_vai_e_volta_no_registrador() {
    let texto = c"0.1!";
    let mut fim = std::ptr::null();
    // SAFETY: texto terminado em NUL e fim local.
    let bits = do_registrador(unsafe { strtold(texto.as_ptr().cast(), &mut fim) });
    assert_eq!(bits, 0x3FFB_9999_9999_9999_9999_9999_9999_999A);
    // SAFETY: o fim aponta para dentro do texto.
    assert_eq!(unsafe { *fim }, b'!');
    assert_eq!(real(b"1e-4950", LONG_DOUBLE).erro, Some(ERANGE));
    assert_eq!(real(b"1e-4930", LONG_DOUBLE).erro, None);
}

#[test]
fn funcoes_do_c() {
    errno::definir(0);
    let texto = c"  99999999999999999999 resto";
    let mut fim = std::ptr::null();
    // SAFETY: textos terminados em NUL; o fim é local ou nulo.
    unsafe {
        assert_eq!(strtol(texto.as_ptr().cast(), &mut fim, 10), i64::MAX);
        assert_eq!(fim.offset_from(texto.as_ptr().cast()), 22);
        assert_eq!(errno::atual(), ERANGE);
        errno::definir(0);
        assert_eq!(
            strtoul(c"-1".as_ptr().cast(), std::ptr::null_mut(), 10),
            u64::MAX
        );
        assert_eq!(errno::atual(), 0);
        assert_eq!(atoi(c" 12abc".as_ptr().cast()), 12);
        assert_eq!(atoi(c"4294967297".as_ptr().cast()), 1);
        assert_eq!(atoll(c"-4294967297".as_ptr().cast()), -4_294_967_297);
        let largo: Vec<u32> = largo("0x10z\0");
        let mut fim_largo = std::ptr::null();
        assert_eq!(wcstol(largo.as_ptr(), &mut fim_largo, 0), 16);
        assert_eq!(fim_largo.offset_from(largo.as_ptr()), 4);
        assert_eq!(wcstof(largo.as_ptr(), std::ptr::null_mut()), 16.0);
        assert_eq!(
            strtof(c"1e39".as_ptr().cast(), std::ptr::null_mut()),
            f32::INFINITY
        );
        assert_eq!(errno::atual(), ERANGE);
        assert_eq!(
            strtod(c"-2.5e-1".as_ptr().cast(), std::ptr::null_mut()),
            -0.25
        );
    }
}
