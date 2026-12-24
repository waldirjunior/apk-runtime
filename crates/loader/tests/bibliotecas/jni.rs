// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A ponte JNI entre as duas ABIs, sem o ART: o teste faz o papel dele, com uma `JNIEnv` e uma
//! `JavaVM` próprias pela ABI da Apple, que é a deste programa, e uma biblioteca do NDK no do app.

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void};
use std::ptr::null_mut;

use crate::comum::{Instalacao, abrir, carregador};
use loader::carregador::{Aberta, Carregador};
use loader::jni::{AmbienteDoArt, Funcao, QUANTAS, definir_descricao_curta};
use loader::trampolim::{Primeiro, para};

type Ref = *mut c_void;

/// A descrição dos argumentos das chamadas do app (`METODO` em `jni.c`), e os valores no formato
/// `jvalue`, só com os bits do tipo.
const DESCRICAO: &[u8] = b"IJFDZBCSLDDDDDDDFJI";

fn esperados() -> Vec<u64> {
    let d = f64::to_bits;
    let f = |x: f32| u64::from(x.to_bits());
    let mut valores = vec![0xffff_ffff, -2i64 as u64, f(3.25), d(4.5), 1, 0xfa, 0xfff9];
    valores.extend([0xfce0, 0x99]);
    valores.extend((1..8).map(|x| d(f64::from(x))));
    valores.extend([f(8.25), 1 << 40, 18]);
    valores
}

/// Os valores de um vetor de `jvalue`, cada um só com os bits do tipo dele.
unsafe fn valores(argumentos: *const u64) -> Vec<u64> {
    DESCRICAO
        .iter()
        .enumerate()
        .map(|(i, tipo)| {
            // SAFETY: a ponte entrega um valor por letra da descrição.
            let valor = unsafe { *argumentos.add(i) };
            match tipo {
                b'Z' | b'B' => valor & 0xff,
                b'C' | b'S' => valor & 0xffff,
                b'I' | b'F' => valor & 0xffff_ffff,
                _ => valor,
            }
        })
        .collect()
}

#[derive(Debug, PartialEq)]
struct Chamada {
    funcao: usize,
    alvo: usize,
    classe: usize,
    argumentos: Vec<u64>,
}

thread_local! {
    static CHAMADAS: RefCell<Vec<Chamada>> = const { RefCell::new(Vec::new()) };
    static CAMPOS: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
    static ANEXADA: Cell<bool> = const { Cell::new(true) };
}

/// O valor que cada função do ART de mentira devolve: a posição dela na tabela.
trait Retorno {
    fn de(funcao: usize) -> Self;
}
macro_rules! retornos {
    ($($tipo:ty),+) => {$(
        impl Retorno for $tipo {
            fn de(funcao: usize) -> Self {
                funcao as $tipo
            }
        }
    )+};
}
retornos!(Ref, u8, i8, u16, i16, i32, i64, f32, f64);
impl Retorno for () {
    fn de(_: usize) {}
}

unsafe extern "C" fn com_vetor<const F: usize, T: Retorno>(
    _: *mut AmbienteDoArt,
    alvo: Ref,
    _metodo: Ref,
    argumentos: *const u64,
) -> T {
    let chamada = Chamada {
        funcao: F,
        alvo: alvo as usize,
        classe: 0,
        // SAFETY: a ponte entrega o vetor dos argumentos.
        argumentos: unsafe { valores(argumentos) },
    };
    CHAMADAS.with_borrow_mut(|c| c.push(chamada));
    T::de(F)
}

unsafe extern "C" fn da_classe_com_vetor<const F: usize, T: Retorno>(
    _: *mut AmbienteDoArt,
    alvo: Ref,
    classe: Ref,
    _metodo: Ref,
    argumentos: *const u64,
) -> T {
    let chamada = Chamada {
        funcao: F,
        alvo: alvo as usize,
        classe: classe as usize,
        // SAFETY: a ponte entrega o vetor dos argumentos.
        argumentos: unsafe { valores(argumentos) },
    };
    CHAMADAS.with_borrow_mut(|c| c.push(chamada));
    T::de(F)
}

extern "C" fn versao(_: *mut AmbienteDoArt) -> i32 {
    0x0001_0006
}

/// As funções que recebem um valor menor que 32 bits: o que importa é o registrador inteiro, que a
/// ABI da Apple manda vir estendido.
extern "C" fn campo(_: *mut AmbienteDoArt, _: Ref, _: Ref, registrador: i32) -> Ref {
    CAMPOS.with_borrow_mut(|c| c.push(registrador));
    null_mut()
}

#[repr(C)]
struct Maquina {
    funcoes: *const [*const c_void; 8],
}

extern "C" fn anexar(_: *mut Maquina, saida: *mut *mut AmbienteDoArt, _: Ref) -> i32 {
    ANEXADA.set(true);
    // SAFETY: a ponte dá uma saída gravável.
    unsafe { *saida = ambiente() };
    0
}

extern "C" fn soltar(_: *mut Maquina) -> i32 {
    ANEXADA.set(false);
    0
}

extern "C" fn obter_ambiente(_: *mut Maquina, saida: *mut *mut AmbienteDoArt, versao: i32) -> i32 {
    assert_eq!(versao, 0x0001_0006, "a versão de outra interface não passa");
    let anexada = ANEXADA.get();
    // SAFETY: a ponte dá uma saída gravável.
    unsafe { *saida = if anexada { ambiente() } else { null_mut() } };
    if anexada { 0 } else { -2 }
}

fn maquina() -> *mut Maquina {
    let funcoes = Box::leak(Box::new([std::ptr::null(); 8]));
    funcoes[4] = anexar as *const c_void;
    funcoes[5] = soltar as *const c_void;
    funcoes[6] = obter_ambiente as *const c_void;
    funcoes[7] = anexar as *const c_void;
    Box::leak(Box::new(Maquina { funcoes }))
}

extern "C" fn obter_maquina(_: *mut AmbienteDoArt, saida: *mut *mut Maquina) -> i32 {
    // SAFETY: a ponte dá uma saída gravável.
    unsafe { *saida = maquina() };
    0
}

/// A descrição de um método do teste é o próprio ponteiro dele.
unsafe extern "C" fn descricao_curta(_: *mut AmbienteDoArt, metodo: Ref) -> *const c_char {
    metodo.cast()
}

/// As funções `A` por tipo de retorno: a normal, a da classe e a estática.
macro_rules! por_tipo {
    ($t:ident; $($n:ident, $c:ident, $e:ident: $tipo:ty;)+) => {$(
        $t[Funcao::$n as usize] = com_vetor::<{ Funcao::$n as usize }, $tipo> as *const c_void;
        $t[Funcao::$c as usize] = da_classe_com_vetor::<{ Funcao::$c as usize }, $tipo> as *const c_void;
        $t[Funcao::$e as usize] = com_vetor::<{ Funcao::$e as usize }, $tipo> as *const c_void;
    )+};
}

/// As funções na ordem em que `Java_chamar` as usa, duas vezes cada (a variádica e a de `va_list`).
const POR_TIPO: [[Funcao; 3]; 9] = [
    [
        Funcao::CallObjectMethodA,
        Funcao::CallNonvirtualObjectMethodA,
        Funcao::CallStaticObjectMethodA,
    ],
    [
        Funcao::CallBooleanMethodA,
        Funcao::CallNonvirtualBooleanMethodA,
        Funcao::CallStaticBooleanMethodA,
    ],
    [
        Funcao::CallByteMethodA,
        Funcao::CallNonvirtualByteMethodA,
        Funcao::CallStaticByteMethodA,
    ],
    [
        Funcao::CallCharMethodA,
        Funcao::CallNonvirtualCharMethodA,
        Funcao::CallStaticCharMethodA,
    ],
    [
        Funcao::CallShortMethodA,
        Funcao::CallNonvirtualShortMethodA,
        Funcao::CallStaticShortMethodA,
    ],
    [
        Funcao::CallIntMethodA,
        Funcao::CallNonvirtualIntMethodA,
        Funcao::CallStaticIntMethodA,
    ],
    [
        Funcao::CallLongMethodA,
        Funcao::CallNonvirtualLongMethodA,
        Funcao::CallStaticLongMethodA,
    ],
    [
        Funcao::CallFloatMethodA,
        Funcao::CallNonvirtualFloatMethodA,
        Funcao::CallStaticFloatMethodA,
    ],
    [
        Funcao::CallDoubleMethodA,
        Funcao::CallNonvirtualDoubleMethodA,
        Funcao::CallStaticDoubleMethodA,
    ],
];

/// A `JNIEnv` do ART de mentira, uma por thread.
fn ambiente() -> *mut AmbienteDoArt {
    thread_local! {
        static AMBIENTE: *mut AmbienteDoArt = {
            let t = Box::leak(Box::new([std::ptr::null(); QUANTAS]));
            por_tipo! { t;
                CallObjectMethodA, CallNonvirtualObjectMethodA, CallStaticObjectMethodA: Ref;
                CallBooleanMethodA, CallNonvirtualBooleanMethodA, CallStaticBooleanMethodA: u8;
                CallByteMethodA, CallNonvirtualByteMethodA, CallStaticByteMethodA: i8;
                CallCharMethodA, CallNonvirtualCharMethodA, CallStaticCharMethodA: u16;
                CallShortMethodA, CallNonvirtualShortMethodA, CallStaticShortMethodA: i16;
                CallIntMethodA, CallNonvirtualIntMethodA, CallStaticIntMethodA: i32;
                CallLongMethodA, CallNonvirtualLongMethodA, CallStaticLongMethodA: i64;
                CallFloatMethodA, CallNonvirtualFloatMethodA, CallStaticFloatMethodA: f32;
                CallDoubleMethodA, CallNonvirtualDoubleMethodA, CallStaticDoubleMethodA: f64;
                CallVoidMethodA, CallNonvirtualVoidMethodA, CallStaticVoidMethodA: ();
            }
            t[Funcao::NewObjectA as usize] =
                com_vetor::<{ Funcao::NewObjectA as usize }, Ref> as *const c_void;
            t[Funcao::GetVersion as usize] = versao as *const c_void;
            t[Funcao::GetJavaVM as usize] = obter_maquina as *const c_void;
            for f in [
                Funcao::SetBooleanField, Funcao::SetByteField, Funcao::SetCharField,
                Funcao::SetShortField, Funcao::SetStaticBooleanField, Funcao::SetStaticByteField,
                Funcao::SetStaticCharField, Funcao::SetStaticShortField,
                Funcao::ToReflectedMethod, Funcao::ToReflectedField,
            ] {
                t[f as usize] = campo as *const c_void;
            }
            Box::leak(Box::new(AmbienteDoArt { funcoes: t }))
        };
    }
    AMBIENTE.with(|a| *a)
}

struct Cenario {
    _instalacao: Instalacao,
    carregador: Carregador,
    aberta: Aberta,
}

impl Cenario {
    fn novo() -> Self {
        definir_descricao_curta(descricao_curta);
        let instalacao = Instalacao::nova();
        // As funções de teste não usam todos os argumentos da JNI.
        instalacao.compilar("libjni.so", "jni.c", &[]);
        let carregador = carregador(&instalacao.app(), Vec::new());
        let aberta = abrir(&carregador, "libjni.so");
        Self {
            _instalacao: instalacao,
            carregador,
            aberta,
        }
    }

    /// O que o ART recebe para o método: o trampolim.
    fn metodo(&self, nome: &str, curta: &[u8], primeiro: Primeiro) -> usize {
        let funcao = self.carregador.procurar(&self.aberta, nome).unwrap();
        para(funcao, curta, primeiro).unwrap()
    }
}

#[test]
fn metodo_com_argumentos_de_todos_os_tipos_na_pilha() {
    let c = Cenario::novo();
    let endereco = c.metodo(
        "Java_muitos",
        b"JIJLIIIZBSIJCLDDDDFFFFFDZ",
        Primeiro::Ambiente,
    );
    type Muitos = extern "C" fn(
        *mut AmbienteDoArt,
        Ref,
        i32,
        i64,
        Ref,
        i32,
        i32,
        i32,
        u8,
        i8,
        i16,
        i32,
        i64,
        u16,
        Ref,
        f64,
        f64,
        f64,
        f64,
        f32,
        f32,
        f32,
        f32,
        f32,
        f64,
        u8,
    ) -> i64;
    // SAFETY: o trampolim é o de um método com esta assinatura.
    let muitos: Muitos = unsafe { std::mem::transmute(endereco) };
    let erros = muitos(
        ambiente(),
        0x1111 as Ref,
        -1,
        0x0123_4567_89ab_cdef,
        0x2222 as Ref,
        4,
        5,
        6,
        1,
        -8,
        -900,
        -10,
        -11,
        0xfffe,
        0x3333 as Ref,
        0.5,
        1.5,
        2.5,
        3.5,
        4.5,
        5.5,
        6.5,
        7.5,
        8.5,
        9.5,
        1,
    );
    assert_eq!(erros, 0, "{erros:#b}");
}

#[test]
fn metodo_critico_sem_ambiente() {
    let c = Cenario::novo();
    let endereco = c.metodo("critica", b"JIIIIIIIIBI", Primeiro::DoMetodo);
    type Critica = extern "C" fn(i32, i32, i32, i32, i32, i32, i32, i32, i8, i32) -> i64;
    // SAFETY: o trampolim é o de um método com esta assinatura.
    let critica: Critica = unsafe { std::mem::transmute(endereco) };
    assert_eq!(critica(1, 2, 3, 4, 5, 6, 7, 8, -9, 10), 36 - 900 + 10_000);
    let funcao = c.carregador.procurar(&c.aberta, "critica").unwrap();
    assert_eq!(
        para(funcao, b"JIIIIIIII", Primeiro::DoMetodo).unwrap(),
        funcao,
        "sem argumento na pilha, a função é chamada direto"
    );
}

#[test]
fn retornos_e_trampolim_repetido() {
    let c = Cenario::novo();
    let real = c.metodo("devolve_float", b"FF", Primeiro::Ambiente);
    // SAFETY: o trampolim é o de um método com esta assinatura.
    let real: extern "C" fn(*mut AmbienteDoArt, Ref, f32) -> f32 =
        unsafe { std::mem::transmute(real) };
    assert_eq!(real(ambiente(), null_mut(), 1.25), 2.5);
    let logico = c.metodo("devolve_boolean", b"ZI", Primeiro::Ambiente);
    assert_eq!(
        logico,
        c.metodo("devolve_boolean", b"ZI", Primeiro::Ambiente)
    );
    // SAFETY: o trampolim é o de um método com esta assinatura.
    let logico: extern "C" fn(*mut AmbienteDoArt, Ref, i32) -> u8 =
        unsafe { std::mem::transmute(logico) };
    assert_eq!(logico(ambiente(), null_mut(), 5), 1);
    assert_eq!(logico(ambiente(), null_mut(), -5), 0);
}

#[test]
fn trampolins_criados_e_executados_ao_mesmo_tempo() {
    let c = Cenario::novo();
    let funcao = c.carregador.procurar(&c.aberta, "devolve_boolean").unwrap();
    std::thread::scope(|s| {
        for thread in 0..4u8 {
            s.spawn(move || {
                for i in 0..600u16 {
                    // Uma descrição por volta, com os argumentos a mais em registradores ou não.
                    let mut curta = b"ZI".to_vec();
                    curta.extend((0..10).map(|b| if i >> b & 1 == 1 { b'F' } else { b'D' }));
                    curta.extend(std::iter::repeat_n(b'J', thread as usize));
                    let endereco = para(funcao, &curta, Primeiro::Ambiente).unwrap();
                    // SAFETY: a função só lê o primeiro argumento do método.
                    let metodo: extern "C" fn(*mut AmbienteDoArt, Ref, i32) -> u8 =
                        unsafe { std::mem::transmute(endereco) };
                    assert_eq!(metodo(ambiente(), null_mut(), 1), 1);
                }
            });
        }
    });
}

#[test]
fn funcoes_variadicas_e_de_lista_de_cada_tipo() {
    let c = Cenario::novo();
    let endereco = c.metodo("Java_chamar", b"VJ", Primeiro::Ambiente);
    let mut voltou = [0f64; 56];
    // SAFETY: o trampolim é o de um método com esta assinatura.
    let chamar: extern "C" fn(*mut AmbienteDoArt, Ref, *mut f64) =
        unsafe { std::mem::transmute(endereco) };
    chamar(ambiente(), 0x44 as Ref, voltou.as_mut_ptr());

    let mut chamadas = CHAMADAS.take().into_iter();
    let mut conferir = |funcao: Funcao, alvo: usize, classe: usize| {
        let chamada = chamadas.next().expect("chamada a menos");
        let esperada = Chamada {
            funcao: funcao as usize,
            alvo,
            classe,
            argumentos: esperados(),
        };
        assert_eq!(chamada, esperada);
    };
    let mut valores = voltou.iter();
    for (tipo, [normal, da_classe, estatica]) in POR_TIPO.into_iter().enumerate() {
        for (funcao, alvo, classe) in [
            (normal, 0x44, 0),
            (da_classe, 0x44, 0x77),
            (estatica, 0x77, 0),
        ] {
            for _ in 0..2 {
                conferir(funcao, alvo, classe);
                let voltou = *valores.next().unwrap();
                // O byte com sinal não chega à posição das estáticas.
                let esperado = if tipo == 2 {
                    f64::from(funcao as usize as i8)
                } else {
                    funcao as usize as f64
                };
                assert_eq!(voltou, esperado, "{}", funcao as usize);
            }
        }
    }
    for _ in 0..2 {
        conferir(Funcao::NewObjectA, 0x77, 0);
        assert_eq!(*valores.next().unwrap(), Funcao::NewObjectA as usize as f64);
    }
    conferir(Funcao::CallVoidMethodA, 0x44, 0);
    conferir(Funcao::CallNonvirtualVoidMethodA, 0x44, 0x77);
    conferir(Funcao::CallStaticVoidMethodA, 0x77, 0);
    assert_eq!(chamadas.next(), None);
}

#[test]
fn inteiros_pequenos_chegam_ao_art_estendidos() {
    let c = Cenario::novo();
    let endereco = c.metodo("Java_campos", b"VI", Primeiro::Ambiente);
    // SAFETY: o trampolim é o de um método com esta assinatura.
    let campos: extern "C" fn(*mut AmbienteDoArt, Ref, i32) =
        unsafe { std::mem::transmute(endereco) };
    campos(ambiente(), null_mut(), 0x7654_f0f1);
    let boolean = 0xf1;
    let conjunto = [boolean, -15, 0xf0f1, i32::from(0xf0f1u16 as i16)];
    let esperados = [&conjunto[..], &conjunto[..], &[boolean, boolean]].concat();
    assert_eq!(CAMPOS.take(), esperados);
}

#[test]
fn maquina_e_ambientes_do_app() {
    let c = Cenario::novo();
    let onload = c.metodo("JNI_OnLoad", b"IL", Primeiro::Maquina);
    // SAFETY: o trampolim é o do JNI_OnLoad.
    let onload: extern "C" fn(*mut Maquina, Ref) -> i32 = unsafe { std::mem::transmute(onload) };
    assert_eq!(onload(maquina(), null_mut()), 0x0001_0006);
    let conferir = c.metodo("Java_maquina", b"I", Primeiro::Ambiente);
    // SAFETY: o trampolim é o de um método com esta assinatura.
    let conferir: extern "C" fn(*mut AmbienteDoArt, Ref) -> i32 =
        unsafe { std::mem::transmute(conferir) };
    let erros = conferir(ambiente(), null_mut());
    assert_eq!(erros, 0, "{erros:#b}");
}
