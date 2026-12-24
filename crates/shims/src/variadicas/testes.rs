// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::arch::aarch64::uint8x16_t;
use std::cell::RefCell;
use std::ffi::{c_char, c_int};

use super::*;
use crate::entrada_variadica;

/// Um valor lido da lista, para comparar o que a implementação recebeu com o que foi passado.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Valor {
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    Ponteiro(usize),
    F64(f64),
    Longo(u128),
}

thread_local! {
    static LIDOS: RefCell<Vec<Valor>> = const { RefCell::new(Vec::new()) };
}

/// Lê a lista pelos tipos de `formato`: `i` int, `u` unsigned, `l` long, `m` unsigned long,
/// `p` ponteiro, `d` double e `L` long double.
///
/// # Safety
/// A lista tem os argumentos que o formato diz.
unsafe fn ler(formato: &str, lista: *mut VaList) {
    // SAFETY: a lista é a da entrada, ou a do teste, válida durante a chamada.
    let lista = unsafe { &mut *lista };
    let valores = formato.chars().map(|tipo| {
        // SAFETY: o próximo argumento tem o tipo do formato, pelo contrato da função.
        unsafe {
            match tipo {
                'i' => Valor::I32(lista.proximo()),
                'u' => Valor::U32(lista.proximo()),
                'l' => Valor::I64(lista.proximo()),
                'm' => Valor::U64(lista.proximo()),
                'p' => Valor::Ponteiro(lista.proximo::<*const c_char>() as usize),
                'd' => Valor::F64(lista.proximo()),
                'L' => Valor::Longo(lista.proximo::<RealLongo>().0),
                outro => panic!("tipo {outro} no formato do teste"),
            }
        }
    });
    let valores: Vec<Valor> = valores.collect();
    LIDOS.with(|l| *l.borrow_mut() = valores);
}

fn lidos() -> Vec<Valor> {
    LIDOS.with(|l| l.take())
}

fn formato_de(formato: *const &'static str) -> &'static str {
    // SAFETY: os testes passam o endereço de um &'static str vivo durante a chamada.
    unsafe { *formato }
}

unsafe extern "C" fn com_um_fixo(formato: *const &'static str, lista: *mut VaList) -> c_int {
    // SAFETY: os testes passam os argumentos que o formato diz.
    unsafe { ler(formato_de(formato), lista) };
    -7
}

unsafe extern "C" fn com_tres_fixos(
    a: u64,
    b: u64,
    formato: *const &'static str,
    lista: *mut VaList,
) -> f64 {
    assert_eq!((a, b), (0xA, 0xB));
    // SAFETY: os testes passam os argumentos que o formato diz.
    unsafe { ler(formato_de(formato), lista) };
    2.5
}

unsafe extern "C" fn com_sete_fixos(
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    e: u64,
    f: u64,
    formato: *const &'static str,
    lista: *mut VaList,
) -> u64 {
    assert_eq!([a, b, c, d, e, f], [1, 2, 3, 4, 5, 6]);
    // SAFETY: os testes passam os argumentos que o formato diz.
    unsafe { ler(formato_de(formato), lista) };
    u64::MAX - 1
}

entrada_variadica!(fn entrada_de_um, fixos = 1, com_um_fixo);
entrada_variadica!(fn entrada_de_tres, fixos = 3, com_tres_fixos);
entrada_variadica!(fn entrada_de_sete, fixos = 7, com_sete_fixos);

/// A entrada vista com os argumentos nos registradores e na pilha onde a ABI do Android os põe. Com
/// argumentos fixos de 8 bytes, as duas ABIs concordam nas posições.
macro_rules! como {
    ($entrada:ident, fn($($tipo:ty),* $(,)?) -> $retorno:ty) => {
        // SAFETY: a entrada é código sem prólogo próprio, que aceita qualquer lista de argumentos.
        unsafe {
            std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn($($tipo),*) -> $retorno>(
                $entrada,
            )
        }
    };
}

fn vetor(valor: u128) -> uint8x16_t {
    // SAFETY: os dois tipos têm 16 bytes e qualquer padrão de bits é válido.
    unsafe { std::mem::transmute(valor) }
}

#[test]
fn inteiros_nos_registradores_que_sobram_dos_fixos_e_depois_na_pilha() {
    let formato = "iulmpiulmi";
    let texto = c"alvo".as_ptr() as u64;
    let f = como!(
        entrada_de_um,
        fn(*const &'static str, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64) -> c_int
    );
    // Os inteiros de 32 bits vão com lixo na metade alta: o Android não a limpa.
    // SAFETY: os argumentos são os do formato.
    let resultado = unsafe {
        f(
            &formato,
            0xDEAD_BEEF_FFFF_FFFF,
            0xDEAD_BEEF_FFFF_FFFE,
            i64::MIN as u64,
            u64::MAX,
            texto,
            0x1111_1111_8000_0000,
            0x2222_2222_0000_0007,
            7,
            8,
            0x3333_3333_7FFF_FFFF,
        )
    };
    assert_eq!(resultado, -7);
    assert_eq!(
        lidos(),
        [
            Valor::I32(-1),
            Valor::U32(0xFFFF_FFFE),
            Valor::I64(i64::MIN),
            Valor::U64(u64::MAX),
            Valor::Ponteiro(texto as usize),
            Valor::I32(i32::MIN),
            Valor::U32(7),
            Valor::I64(7),
            Valor::U64(8),
            Valor::I32(i32::MAX),
        ]
    );
}

#[test]
fn reais_nos_oito_registradores_e_depois_na_pilha() {
    let formato = "dddddddddd";
    let f = como!(
        entrada_de_tres,
        fn(u64, u64, *const &'static str, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64) -> f64
    );
    // SAFETY: os argumentos são os do formato.
    let resultado = unsafe {
        f(
            0xA,
            0xB,
            &formato,
            1.0,
            -2.0,
            f64::MAX,
            f64::MIN_POSITIVE,
            5.0,
            f64::INFINITY,
            7.0,
            8.0,
            9.5,
            -10.5,
        )
    };
    assert_eq!(resultado, 2.5);
    let esperado = [
        1.0,
        -2.0,
        f64::MAX,
        f64::MIN_POSITIVE,
        5.0,
        f64::INFINITY,
        7.0,
        8.0,
        9.5,
        -10.5,
    ];
    assert_eq!(lidos(), esperado.map(Valor::F64));
}

#[test]
fn inteiros_e_reais_intercalados_nas_tres_areas() {
    // Com três fixos sobram cinco registradores gerais; os reais têm os oito deles. A pilha recebe,
    // na ordem dos argumentos, os que não couberam de cada tipo.
    let formato = "idididididdddid";
    let f = como!(
        entrada_de_tres,
        fn(
            u64,
            u64,
            *const &'static str,
            u64,
            f64,
            u64,
            f64,
            u64,
            f64,
            u64,
            f64,
            u64,
            f64,
            f64,
            f64,
            f64,
            u64,
            f64,
        ) -> f64
    );
    // SAFETY: os argumentos são os do formato.
    unsafe {
        f(
            0xA, 0xB, &formato, 1, 1.5, 2, 2.5, 3, 3.5, 4, 4.5, 5, 5.5, 6.5, 7.5, 8.5, 6, 9.5,
        )
    };
    let i = Valor::I32;
    let d = Valor::F64;
    assert_eq!(
        lidos(),
        [
            i(1),
            d(1.5),
            i(2),
            d(2.5),
            i(3),
            d(3.5),
            i(4),
            d(4.5),
            i(5),
            d(5.5),
            d(6.5),
            d(7.5),
            d(8.5),
            i(6),
            d(9.5)
        ]
    );
}

#[test]
fn long_double_ocupa_o_registrador_inteiro_e_vaga_alinhada_na_pilha() {
    let formato = "dLLLLLLLdLd";
    let f = como!(
        entrada_de_um,
        fn(
            *const &'static str,
            f64,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            uint8x16_t,
            f64,
            uint8x16_t,
            f64,
        ) -> c_int
    );
    let longo = |n: u128| (0x3FFF_u128 << 112) + n;
    // Na pilha: o double, 8 bytes de enchimento, o long double alinhado em 16 e outro double.
    // SAFETY: os argumentos são os do formato.
    unsafe {
        f(
            &formato,
            0.5,
            vetor(longo(1)),
            vetor(longo(2)),
            vetor(longo(3)),
            vetor(longo(4)),
            vetor(longo(5)),
            vetor(longo(6)),
            vetor(longo(7)),
            8.5,
            vetor(longo(9)),
            10.5,
        )
    };
    let l = |n| Valor::Longo(longo(n));
    assert_eq!(
        lidos(),
        [
            Valor::F64(0.5),
            l(1),
            l(2),
            l(3),
            l(4),
            l(5),
            l(6),
            l(7),
            Valor::F64(8.5),
            l(9),
            Valor::F64(10.5)
        ]
    );
}

#[test]
fn sete_fixos_deixam_um_registrador_geral() {
    let formato = "llld";
    let f = como!(
        entrada_de_sete,
        fn(u64, u64, u64, u64, u64, u64, *const &'static str, u64, u64, u64, f64) -> u64
    );
    // SAFETY: os argumentos são os do formato.
    let resultado = unsafe { f(1, 2, 3, 4, 5, 6, &formato, 70, 80, 90, 0.25) };
    assert_eq!(resultado, u64::MAX - 1);
    assert_eq!(
        lidos(),
        [
            Valor::I64(70),
            Valor::I64(80),
            Valor::I64(90),
            Valor::F64(0.25)
        ]
    );
}

/// A lista que o código do Android monta para `vsnprintf` ou `CallObjectMethodV`: a estrutura de 32
/// bytes, com as áreas onde o prólogo da função variádica dele guardou os registradores.
#[test]
fn va_list_montada_pelo_codigo_do_android() {
    #[repr(C)]
    struct NoAndroid {
        pilha: *const u64,
        fim_dos_gerais: *const u8,
        fim_dos_reais: *const u8,
        proximo_geral: i32,
        proximo_real: i32,
    }
    assert_eq!(size_of::<VaList>(), 32);
    assert_eq!(size_of::<NoAndroid>(), size_of::<VaList>());
    // Só os registradores depois do fixo são guardados: a área pode ser menor que a inteira.
    let gerais: [u64; 2] = [11, 22];
    let reais: [u128; 1] = [f64::to_bits(3.25) as u128];
    let pilha: [u64; 3] = [33, f64::to_bits(-4.5), 44];
    let mut no_android = NoAndroid {
        pilha: pilha.as_ptr(),
        fim_dos_gerais: gerais.as_ptr_range().end.cast(),
        fim_dos_reais: reais.as_ptr_range().end.cast(),
        proximo_geral: -16,
        proximo_real: -16,
    };
    let formato = "ldlldl";
    let lista = std::ptr::from_mut(&mut no_android).cast::<VaList>();
    // SAFETY: a estrutura tem o layout da VaList, e as áreas têm os argumentos do formato.
    unsafe { ler(formato, lista) };
    assert_eq!(
        lidos(),
        [
            Valor::I64(11),
            Valor::F64(3.25),
            Valor::I64(22),
            Valor::I64(33),
            Valor::F64(-4.5),
            Valor::I64(44)
        ]
    );
}

#[test]
fn copia_da_lista_nao_anda_com_a_original() {
    let gerais: [u64; 2] = [5, 6];
    let mut lista = VaList {
        pilha: std::ptr::null(),
        fim_dos_gerais: gerais.as_ptr_range().end.cast(),
        fim_dos_reais: std::ptr::null(),
        proximo_geral: -16,
        proximo_real: 0,
    };
    let mut copia = lista;
    // SAFETY: as duas listas têm os dois inteiros da área.
    unsafe {
        assert_eq!(copia.proximo::<i32>(), 5);
        assert_eq!(copia.proximo::<i32>(), 6);
        assert_eq!(lista.proximo::<i32>(), 5);
    }
}
