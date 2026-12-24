// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

#[test]
fn seno_e_cosseno_juntos() {
    let (mut seno, mut cosseno) = (0.0, 0.0);
    let (mut seno_f, mut cosseno_f) = (0.0, 0.0);
    // SAFETY: destinos locais.
    unsafe {
        sincos(0.5, &mut seno, &mut cosseno);
        sincosf(0.5, &mut seno_f, &mut cosseno_f);
    }
    assert_eq!((seno, cosseno), (0.479425538604203, 0.8775825618903728));
    assert_eq!((seno_f, cosseno_f), (0.47942555, 0.87758255));
}

#[test]
fn expoente_com_as_constantes_do_android() {
    for (valor, esperado) in [
        (1.0, 0),
        (-0.75, -1),
        (1e10, 33),
        (f64::MIN_POSITIVE, -1022),
        (f64::MIN_POSITIVE / 2.0, -1023),
        (5e-324, -1074),
        (0.0, -i32::MAX),
        (-0.0, -i32::MAX),
        (f64::NAN, i32::MAX),
        (f64::INFINITY, i32::MAX),
    ] {
        assert_eq!(ilogb(valor), esperado, "{valor:e}");
    }
}

#[test]
fn raiz_no_registrador_de_128_bits() {
    let quatro = em_registrador(0x4001 << 112);
    assert_eq!(do_registrador(sqrtl(quatro)), 0x4000 << 112);
}

#[test]
fn excecoes_do_ponto_flutuante() {
    const INVALIDA: i32 = 1;
    const DIVISAO: i32 = 2;
    const TODAS: i32 = 0x9F;
    assert_eq!(feclearexcept(TODAS), 0);
    assert_eq!(fetestexcept(TODAS), 0);
    let zero = std::hint::black_box(0.0f64);
    std::hint::black_box(1.0 / zero);
    std::hint::black_box(zero / zero);
    assert_eq!(fetestexcept(DIVISAO), DIVISAO);
    assert_eq!(
        fetestexcept(TODAS) & (INVALIDA | DIVISAO),
        INVALIDA | DIVISAO
    );
    feclearexcept(DIVISAO);
    assert_eq!(fetestexcept(DIVISAO | INVALIDA), INVALIDA);
    feclearexcept(TODAS);
}

/// O valor de cada função do hospedeiro que vai direto para a tabela, num ponto conhecido: pega um
/// nome ligado à função errada.
#[test]
#[expect(
    clippy::approx_constant,
    reason = "são os valores das funções nos pontos, e alguns coincidem com constantes"
)]
fn funcoes_diretas() {
    let tabela = exportacoes();
    let endereco = |nome: &str| tabela.iter().find(|e| e.nome == nome).unwrap().endereco;
    let perto = |obtido: f64, esperado: f64, nome: &str| {
        let erro = (obtido - esperado).abs();
        assert!(
            erro <= esperado.abs() * 4e-7,
            "{nome}: {obtido} != {esperado}"
        );
    };
    for (nome, x, esperado) in [
        ("acos", 0.5, 1.0471975511965979),
        ("acosh", 2.0, 1.3169578969248166),
        ("asin", 0.5, 0.5235987755982989),
        ("asinh", 0.5, 0.48121182505960347),
        ("atan", 0.5, 0.4636476090008061),
        ("atanh", 0.5, 0.5493061443340549),
        ("cbrt", 27.0, 3.0),
        ("ceil", 1.2, 2.0),
        ("cos", 0.5, 0.8775825618903728),
        ("cosh", 0.5, 1.1276259652063807),
        ("exp", 0.5, 1.6487212707001282),
        ("exp2", 0.5, 1.4142135623730951),
        ("expm1", 0.5, 0.6487212707001282),
        ("floor", -1.2, -2.0),
        ("log", 0.5, -0.6931471805599453),
        ("log10", 0.5, -0.3010299956639812),
        ("log1p", 0.5, 0.4054651081081644),
        ("log2", 0.5, -1.0),
        ("sin", 0.5, 0.479425538604203),
        ("sinh", 0.5, 0.5210953054937474),
        ("sqrt", 2.0, 1.4142135623730951),
        ("tan", 0.5, 0.5463024898437905),
        ("tanh", 0.5, 0.46211715726000973),
        ("trunc", -1.7, -1.0),
    ] {
        // SAFETY: a função de mesmo nome da libm recebe e devolve double.
        let funcao: extern "C" fn(f64) -> f64 = unsafe { std::mem::transmute(endereco(nome)) };
        perto(funcao(x), esperado, nome);
    }
    for (nome, x, esperado) in [
        ("acosf", 0.5, 1.0471976),
        ("atanf", 0.5, 0.46364760),
        ("cosf", 0.5, 0.87758255),
        ("erfcf", 0.5, 0.4795001),
        ("expf", 0.5, 1.6487213),
        ("expm1f", 0.5, 0.6487213),
        ("logf", 0.5, -0.6931472),
        ("sinf", 0.5, 0.47942554),
        ("tanf", 0.5, 0.5463025),
        ("tanhf", 0.5, 0.46211717),
    ] {
        // SAFETY: a função de mesmo nome da libm recebe e devolve float.
        let funcao: extern "C" fn(f32) -> f32 = unsafe { std::mem::transmute(endereco(nome)) };
        perto(f64::from(funcao(x)), esperado, nome);
    }
    for (nome, x, y, esperado) in [
        ("atan2", 1.0, -1.0, 2.356194490192345),
        ("fmod", 5.5, 2.0, 1.5),
        ("hypot", 3.0, 4.0, 5.0),
        ("nextafter", 1.0, 2.0, 1.0000000000000002),
        ("pow", 2.0, 0.5, 1.4142135623730951),
        ("remainder", 5.5, 2.0, -0.5),
    ] {
        // SAFETY: a função de mesmo nome da libm recebe dois double e devolve um.
        let funcao: extern "C" fn(f64, f64) -> f64 = unsafe { std::mem::transmute(endereco(nome)) };
        perto(funcao(x, y), esperado, nome);
        if nome == "nextafter" {
            assert_eq!(funcao(x, y), esperado);
        }
    }
    for (nome, x, y, esperado) in [
        ("atan2f", 1.0, -1.0, 2.3561945),
        ("fmodf", 5.5, 2.0, 1.5),
        ("hypotf", 3.0, 4.0, 5.0),
        ("nextafterf", 1.0, 2.0, 1.0000001),
        ("powf", 2.0, 0.5, 1.4142135),
        ("remainderf", 5.5, 2.0, -0.5),
    ] {
        // SAFETY: a função de mesmo nome da libm recebe dois float e devolve um.
        let funcao: extern "C" fn(f32, f32) -> f32 = unsafe { std::mem::transmute(endereco(nome)) };
        perto(f64::from(funcao(x, y)), esperado, nome);
    }
    // SAFETY: as assinaturas são as das funções de mesmo nome, com destinos locais.
    unsafe {
        let frexp: extern "C" fn(f64, *mut i32) -> f64 = std::mem::transmute(endereco("frexp"));
        let modf: extern "C" fn(f64, *mut f64) -> f64 = std::mem::transmute(endereco("modf"));
        let nan: extern "C" fn(*const u8) -> f64 = std::mem::transmute(endereco("nan"));
        let nanf: extern "C" fn(*const u8) -> f32 = std::mem::transmute(endereco("nanf"));
        let (mut expoente, mut inteira) = (0, 0.0);
        assert_eq!(frexp(10.0, &mut expoente), 0.625);
        assert_eq!(expoente, 4);
        assert_eq!(modf(-2.5, &mut inteira), -0.5);
        assert_eq!(inteira, -2.0);
        assert!(nan(c"".as_ptr().cast()).is_nan());
        assert!(nanf(c"".as_ptr().cast()).is_nan());
    }
}
