// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

fn formatar(valor: f64, casas: usize) -> String {
    let Classe::Finito {
        significando,
        expoente,
    } = Partes::from(valor).classe
    else {
        panic!("só finitos")
    };
    let mut decimal = Decimal::exato(significando, expoente);
    decimal.arredondar(i64::from(decimal.ponto) + casas as i64);
    let mut inteira = String::new();
    let mut fracao = String::new();
    for posicao in decimal.ponto.min(0)..=(casas as i32).max(decimal.ponto) + decimal.ponto.max(0) {
        let digito = usize::try_from(posicao)
            .ok()
            .and_then(|p| decimal.digitos.get(p))
            .map_or('0', |d| *d as char);
        if posicao < decimal.ponto {
            inteira.push(digito);
        } else if fracao.len() < casas {
            fracao.push(digito);
        }
    }
    if inteira.is_empty() {
        inteira.push('0');
    }
    if casas == 0 {
        inteira
    } else {
        format!("{inteira}.{fracao}")
    }
}

/// Uma sequência fixa de padrões de bits que passa por todos os expoentes.
fn amostras() -> impl Iterator<Item = u64> {
    let mut estado = 0x9E37_79B9_7F4A_7C15u64;
    (0..4000).map(move |_| {
        estado ^= estado << 13;
        estado ^= estado >> 7;
        estado ^= estado << 17;
        estado
    })
}

#[test]
fn digitos_iguais_aos_da_biblioteca_do_rust() {
    let limites = [
        0.1,
        0.5,
        1.5,
        2.5,
        0.125,
        999.9995,
        1e23,
        f64::MIN_POSITIVE,
        5e-324,
    ];
    let sorteados = amostras()
        .take(300)
        .map(f64::from_bits)
        .filter(|v| v.is_finite())
        .map(f64::abs);
    for valor in limites.into_iter().chain(sorteados) {
        for casas in [0, 1, 3, 17] {
            assert_eq!(
                formatar(valor, casas),
                format!("{valor:.casas$}"),
                "{valor:e}"
            );
        }
    }
}

#[test]
fn leitura_igual_a_da_biblioteca_do_rust() {
    for bits in amostras() {
        let valor = f64::from_bits(bits);
        if !valor.is_finite() {
            continue;
        }
        for texto in [
            format!("{:e}", valor.abs()),
            format!("{:.25e}", valor.abs()),
        ] {
            let (mantissa, expoente) = texto.split_once('e').unwrap();
            let digitos: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
            let ponto = expoente.parse::<i64>().unwrap() + 1;
            let lido: f64 = texto.parse().unwrap();
            assert_eq!(
                de_decimal(DOUBLE, &digitos, ponto).0,
                u128::from(lido.to_bits())
            );
            let lido: f32 = texto.parse().unwrap();
            assert_eq!(
                de_decimal(FLOAT, &digitos, ponto).0,
                u128::from(lido.to_bits()),
                "{texto}"
            );
        }
    }
}

#[test]
fn perdas_nos_limites_de_cada_formato() {
    let casos: [(Formato, &str, i64, u128, Perda); 9] = [
        (
            DOUBLE,
            "17976931348623157",
            309,
            0x7FEF_FFFF_FFFF_FFFF,
            Perda::Nenhuma,
        ),
        (
            DOUBLE,
            "17976931348623159",
            309,
            0x7FF0_0000_0000_0000,
            Perda::Estourou,
        ),
        (DOUBLE, "1", 400, 0x7FF0_0000_0000_0000, Perda::Estourou),
        (
            DOUBLE,
            "22250738585072014",
            -307,
            0x0010_0000_0000_0000,
            Perda::Nenhuma,
        ),
        (DOUBLE, "49406564584124654", -323, 1, Perda::Subnormal),
        (DOUBLE, "24", -323, 0, Perda::Zerou),
        (DOUBLE, "1", -400, 0, Perda::Zerou),
        (FLOAT, "1", -45, 0, Perda::Zerou),
        (LONG_DOUBLE, "1", 5000, 0x7FFF << 112, Perda::Estourou),
    ];
    for (formato, digitos, ponto, bits, perda) in casos {
        assert_eq!(
            de_decimal(formato, digitos.as_bytes(), ponto),
            (bits, perda),
            "0,{digitos}e{ponto}"
        );
    }
}

#[test]
fn long_double_de_valores_conhecidos() {
    // Os bits são os que o clang do NDK dá às constantes `L` do C.
    let casos: [(&str, i64, u128); 6] = [
        ("1", 1, 0x3FFF_0000_0000_0000_0000_0000_0000_0000),
        ("5", 0, 0x3FFE_0000_0000_0000_0000_0000_0000_0000),
        ("1", 0, 0x3FFB_9999_9999_9999_9999_9999_9999_999A),
        (
            "314159265358979323846264338327950288419716939937510",
            1,
            0x4000_921F_B544_42D1_8469_898C_C517_01B8,
        ),
        (
            "118973149535723176508575932662800702",
            4933,
            0x7FFE_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF,
        ),
        ("6475175119438025110924438958227646552", -4965, 1),
    ];
    for (digitos, ponto, bits) in casos {
        let (lido, _) = de_decimal(LONG_DOUBLE, digitos.as_bytes(), ponto);
        assert_eq!(lido, bits, "0,{digitos}e{ponto}: {lido:#034x}");
    }
    let Classe::Finito {
        significando,
        expoente,
    } = LONG_DOUBLE
        .separar(0x3FFB_9999_9999_9999_9999_9999_9999_999A)
        .classe
    else {
        panic!("0.1L é finito")
    };
    let mut decimo = Decimal::exato(significando, expoente);
    decimo.arredondar(40);
    assert_eq!(decimo.ponto, 0);
    assert_eq!(decimo.digitos, b"1000000000000000000000000000000000048148");
}

#[test]
fn raiz_do_long_double() {
    let um = 0x3FFF_u128 << 112;
    let casos = [
        (um, um),
        (0x4001 << 112, 0x4000 << 112),
        (0x4000 << 112, 0x3FFF_6A09_E667_F3BC_C908_B2FB_1366_EA95),
        (0, 0),
        (1 << 127, 1 << 127),
        (0x7FFF << 112, 0x7FFF << 112),
        // O menor subnormal, 2^-16494.
        (1, (16383 - 8247) << 112),
    ];
    for (entrada, saida) in casos {
        assert_eq!(raiz(RealLongo(entrada)).0, saida, "{entrada:#034x}");
    }
    let negativo = Partes::from(raiz(RealLongo(um | 1 << 127)));
    assert_eq!(negativo.classe, Classe::Nan);
}
