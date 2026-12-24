// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A `JNIEnv` e a `JavaVM` que o código Android do app vê: objetos próprios, com tabela própria.
//!
//! As funções do ART são compiladas para a ABI da Apple; as bibliotecas do app chamam pela do
//! Android. As duas só diferem, nas funções da JNI, em três pontos, e cada função da tabela trata o
//! dela:
//!
//! - a maioria troca o ambiente do app pelo do ART e salta para a função dele;
//! - as que recebem um inteiro menor que 32 bits o estendem antes, porque a ABI da Apple conta com
//!   isso e a do Android não garante;
//! - as variádicas e as de `va_list` leem os argumentos no formato do Android, pela descrição do
//!   método que o ART dá, e chamam a forma `...A` do ART, com um vetor de `jvalue`.
//!
//! O `RegisterNatives` vai direto ao ART, que pede à ponte um trampolim para cada ponteiro que é de
//! uma biblioteca do app (`ponte`).

use std::cell::UnsafeCell;
use std::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicPtr, Ordering};

use shims::variadicas::VaList;

/// Um valor de função da tabela da JNI, na ordem de `jni.h`.
#[derive(Clone, Copy)]
#[repr(usize)]
pub enum Funcao {
    Reservada0,
    Reservada1,
    Reservada2,
    Reservada3,
    GetVersion,
    DefineClass,
    FindClass,
    FromReflectedMethod,
    FromReflectedField,
    ToReflectedMethod,
    GetSuperclass,
    IsAssignableFrom,
    ToReflectedField,
    Throw,
    ThrowNew,
    ExceptionOccurred,
    ExceptionDescribe,
    ExceptionClear,
    FatalError,
    PushLocalFrame,
    PopLocalFrame,
    NewGlobalRef,
    DeleteGlobalRef,
    DeleteLocalRef,
    IsSameObject,
    NewLocalRef,
    EnsureLocalCapacity,
    AllocObject,
    NewObject,
    NewObjectV,
    NewObjectA,
    GetObjectClass,
    IsInstanceOf,
    GetMethodID,
    CallObjectMethod,
    CallObjectMethodV,
    CallObjectMethodA,
    CallBooleanMethod,
    CallBooleanMethodV,
    CallBooleanMethodA,
    CallByteMethod,
    CallByteMethodV,
    CallByteMethodA,
    CallCharMethod,
    CallCharMethodV,
    CallCharMethodA,
    CallShortMethod,
    CallShortMethodV,
    CallShortMethodA,
    CallIntMethod,
    CallIntMethodV,
    CallIntMethodA,
    CallLongMethod,
    CallLongMethodV,
    CallLongMethodA,
    CallFloatMethod,
    CallFloatMethodV,
    CallFloatMethodA,
    CallDoubleMethod,
    CallDoubleMethodV,
    CallDoubleMethodA,
    CallVoidMethod,
    CallVoidMethodV,
    CallVoidMethodA,
    CallNonvirtualObjectMethod,
    CallNonvirtualObjectMethodV,
    CallNonvirtualObjectMethodA,
    CallNonvirtualBooleanMethod,
    CallNonvirtualBooleanMethodV,
    CallNonvirtualBooleanMethodA,
    CallNonvirtualByteMethod,
    CallNonvirtualByteMethodV,
    CallNonvirtualByteMethodA,
    CallNonvirtualCharMethod,
    CallNonvirtualCharMethodV,
    CallNonvirtualCharMethodA,
    CallNonvirtualShortMethod,
    CallNonvirtualShortMethodV,
    CallNonvirtualShortMethodA,
    CallNonvirtualIntMethod,
    CallNonvirtualIntMethodV,
    CallNonvirtualIntMethodA,
    CallNonvirtualLongMethod,
    CallNonvirtualLongMethodV,
    CallNonvirtualLongMethodA,
    CallNonvirtualFloatMethod,
    CallNonvirtualFloatMethodV,
    CallNonvirtualFloatMethodA,
    CallNonvirtualDoubleMethod,
    CallNonvirtualDoubleMethodV,
    CallNonvirtualDoubleMethodA,
    CallNonvirtualVoidMethod,
    CallNonvirtualVoidMethodV,
    CallNonvirtualVoidMethodA,
    GetFieldID,
    GetObjectField,
    GetBooleanField,
    GetByteField,
    GetCharField,
    GetShortField,
    GetIntField,
    GetLongField,
    GetFloatField,
    GetDoubleField,
    SetObjectField,
    SetBooleanField,
    SetByteField,
    SetCharField,
    SetShortField,
    SetIntField,
    SetLongField,
    SetFloatField,
    SetDoubleField,
    GetStaticMethodID,
    CallStaticObjectMethod,
    CallStaticObjectMethodV,
    CallStaticObjectMethodA,
    CallStaticBooleanMethod,
    CallStaticBooleanMethodV,
    CallStaticBooleanMethodA,
    CallStaticByteMethod,
    CallStaticByteMethodV,
    CallStaticByteMethodA,
    CallStaticCharMethod,
    CallStaticCharMethodV,
    CallStaticCharMethodA,
    CallStaticShortMethod,
    CallStaticShortMethodV,
    CallStaticShortMethodA,
    CallStaticIntMethod,
    CallStaticIntMethodV,
    CallStaticIntMethodA,
    CallStaticLongMethod,
    CallStaticLongMethodV,
    CallStaticLongMethodA,
    CallStaticFloatMethod,
    CallStaticFloatMethodV,
    CallStaticFloatMethodA,
    CallStaticDoubleMethod,
    CallStaticDoubleMethodV,
    CallStaticDoubleMethodA,
    CallStaticVoidMethod,
    CallStaticVoidMethodV,
    CallStaticVoidMethodA,
    GetStaticFieldID,
    GetStaticObjectField,
    GetStaticBooleanField,
    GetStaticByteField,
    GetStaticCharField,
    GetStaticShortField,
    GetStaticIntField,
    GetStaticLongField,
    GetStaticFloatField,
    GetStaticDoubleField,
    SetStaticObjectField,
    SetStaticBooleanField,
    SetStaticByteField,
    SetStaticCharField,
    SetStaticShortField,
    SetStaticIntField,
    SetStaticLongField,
    SetStaticFloatField,
    SetStaticDoubleField,
    NewString,
    GetStringLength,
    GetStringChars,
    ReleaseStringChars,
    NewStringUTF,
    GetStringUTFLength,
    GetStringUTFChars,
    ReleaseStringUTFChars,
    GetArrayLength,
    NewObjectArray,
    GetObjectArrayElement,
    SetObjectArrayElement,
    NewBooleanArray,
    NewByteArray,
    NewCharArray,
    NewShortArray,
    NewIntArray,
    NewLongArray,
    NewFloatArray,
    NewDoubleArray,
    GetBooleanArrayElements,
    GetByteArrayElements,
    GetCharArrayElements,
    GetShortArrayElements,
    GetIntArrayElements,
    GetLongArrayElements,
    GetFloatArrayElements,
    GetDoubleArrayElements,
    ReleaseBooleanArrayElements,
    ReleaseByteArrayElements,
    ReleaseCharArrayElements,
    ReleaseShortArrayElements,
    ReleaseIntArrayElements,
    ReleaseLongArrayElements,
    ReleaseFloatArrayElements,
    ReleaseDoubleArrayElements,
    GetBooleanArrayRegion,
    GetByteArrayRegion,
    GetCharArrayRegion,
    GetShortArrayRegion,
    GetIntArrayRegion,
    GetLongArrayRegion,
    GetFloatArrayRegion,
    GetDoubleArrayRegion,
    SetBooleanArrayRegion,
    SetByteArrayRegion,
    SetCharArrayRegion,
    SetShortArrayRegion,
    SetIntArrayRegion,
    SetLongArrayRegion,
    SetFloatArrayRegion,
    SetDoubleArrayRegion,
    RegisterNatives,
    UnregisterNatives,
    MonitorEnter,
    MonitorExit,
    GetJavaVM,
    GetStringRegion,
    GetStringUTFRegion,
    GetPrimitiveArrayCritical,
    ReleasePrimitiveArrayCritical,
    GetStringCritical,
    ReleaseStringCritical,
    NewWeakGlobalRef,
    DeleteWeakGlobalRef,
    ExceptionCheck,
    NewDirectByteBuffer,
    GetDirectBufferAddress,
    GetDirectBufferCapacity,
    GetObjectRefType,
}

/// Quantas posições a tabela tem.
pub const QUANTAS: usize = Funcao::GetObjectRefType as usize + 1;

/// A `JNIEnv` do ART: o primeiro campo é a tabela de funções; o resto é dele.
#[repr(C)]
pub struct AmbienteDoArt {
    pub funcoes: *const [*const c_void; QUANTAS],
}

/// A `JNIEnv` do app.
#[repr(C)]
pub struct Ambiente {
    funcoes: *const [*const c_void; QUANTAS],
    do_art: *mut AmbienteDoArt,
}

type Referencia = *mut c_void;
type Metodo = *mut c_void;

/// `const char* getMethodShorty(JNIEnv*, jmethodID)`, do ART: a descrição curta do método, com o
/// tipo de retorno e os dos argumentos, uma letra cada.
pub type DescricaoCurta = unsafe extern "C" fn(*mut AmbienteDoArt, Metodo) -> *const c_char;

static DESCRICAO_CURTA: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// Define de onde vem a descrição dos métodos; é a primeira coisa que a ponte faz.
pub fn definir_descricao_curta(funcao: DescricaoCurta) {
    DESCRICAO_CURTA.store(funcao as *mut c_void, Ordering::Release);
}

thread_local! {
    /// A `JNIEnv` do app desta thread. O endereço dela é o que o app guarda; ela não tem destrutor,
    /// para continuar valendo nos destrutores de thread das bibliotecas.
    static AMBIENTE: UnsafeCell<Ambiente> = const {
        UnsafeCell::new(Ambiente {
            funcoes: &raw const TABELA.0,
            do_art: std::ptr::null_mut(),
        })
    };
}

/// A `JNIEnv` do app que corresponde à do ART desta thread.
pub fn ambiente_do_app(do_art: *mut AmbienteDoArt) -> *mut Ambiente {
    AMBIENTE.with(|a| {
        // SAFETY: o objeto é desta thread, e ninguém guarda referência Rust a ele.
        unsafe { (*a.get()).do_art = do_art };
        a.get()
    })
}

/// Troca o ambiente e salta para a função do ART na posição (em bytes) da tabela dela.
#[unsafe(naked)]
unsafe extern "C" fn repasse<const POSICAO: usize>() {
    core::arch::naked_asm!(
        "ldr x0, [x0, #8]",
        "ldr x16, [x0]",
        "ldr x16, [x16, #{posicao}]",
        "br x16",
        posicao = const POSICAO,
    )
}

macro_rules! repasse_com_extensao {
    ($($nome:ident: $extensao:literal),+ $(,)?) => {$(
        /// O repasse que antes estende a 32 bits o quarto argumento.
        #[unsafe(naked)]
        unsafe extern "C" fn $nome<const POSICAO: usize>() {
            core::arch::naked_asm!(
                $extensao,
                "ldr x0, [x0, #8]",
                "ldr x16, [x0]",
                "ldr x16, [x16, #{posicao}]",
                "br x16",
                posicao = const POSICAO,
            )
        }
    )+};
}

repasse_com_extensao!(
    repasse_com_boolean: "uxtb w3, w3",
    repasse_com_byte: "sxtb w3, w3",
    repasse_com_char: "uxth w3, w3",
    repasse_com_short: "sxth w3, w3",
);

/// Os argumentos de uma chamada, no formato `jvalue`. Um método do Java tem no máximo 255.
struct Argumentos([u64; 255]);

impl Argumentos {
    /// Lê da lista do Android um argumento por letra da descrição, depois da do retorno.
    ///
    /// # Safety
    /// `do_art` é o ambiente da thread, `metodo` é um método válido, e a lista tem os argumentos
    /// dele.
    unsafe fn ler(do_art: *mut AmbienteDoArt, metodo: Metodo, lista: *mut VaList) -> Argumentos {
        let mut valores = [0; 255];
        let descricao_curta = DESCRICAO_CURTA.load(Ordering::Acquire);
        assert!(!descricao_curta.is_null(), "ponte JNI não iniciada");
        // SAFETY: só definir_descricao_curta grava, com uma função deste tipo; o ART devolve uma
        // string C que vive tanto quanto a classe do método.
        let curta = unsafe {
            CStr::from_ptr(std::mem::transmute::<*mut c_void, DescricaoCurta>(
                descricao_curta,
            )(do_art, metodo))
        };
        // SAFETY: pelo contrato, a lista é de quem chama e só esta função a lê.
        let lista = unsafe { &mut *lista };
        for (valor, tipo) in valores.iter_mut().zip(&curta.to_bytes()[1..]) {
            // SAFETY: a descrição diz o tipo do próximo argumento; float chega como double e os
            // inteiros menores, como int, pelas promoções do C.
            *valor = unsafe {
                match tipo {
                    b'J' | b'L' => lista.proximo::<u64>(),
                    b'D' => lista.proximo::<f64>().to_bits(),
                    b'F' => u64::from((lista.proximo::<f64>() as f32).to_bits()),
                    _ => u64::from(lista.proximo::<u32>()),
                }
            };
        }
        Argumentos(valores)
    }
}

/// `CallTIPOMethodV`, `CallStaticTIPOMethodV` e `NewObjectV`: `FUNCAO` é a posição da forma `A`. O
/// retorno inteiro ou de ponteiro passa como veio no registrador.
///
/// # Safety
/// Como a função da JNI, chamada pela ABI do Android.
unsafe extern "C" fn chamar<const FUNCAO: usize, T>(
    ambiente: *mut Ambiente,
    alvo: Referencia,
    metodo: Metodo,
    lista: *mut VaList,
) -> T {
    // SAFETY: o ambiente é o que a ponte deu ao app; os argumentos são os do método.
    unsafe {
        let do_art = (*ambiente).do_art;
        let argumentos = Argumentos::ler(do_art, metodo, lista);
        let funcao = (*(*do_art).funcoes)[FUNCAO];
        std::mem::transmute::<
            *const c_void,
            unsafe extern "C" fn(*mut AmbienteDoArt, Referencia, Metodo, *const u64) -> T,
        >(funcao)(do_art, alvo, metodo, argumentos.0.as_ptr())
    }
}

/// `CallNonvirtualTIPOMethodV`, que recebe também a classe.
///
/// # Safety
/// Como a função da JNI, chamada pela ABI do Android.
unsafe extern "C" fn chamar_da_classe<const FUNCAO: usize, T>(
    ambiente: *mut Ambiente,
    alvo: Referencia,
    classe: Referencia,
    metodo: Metodo,
    lista: *mut VaList,
) -> T {
    // SAFETY: como em `chamar`.
    unsafe {
        let do_art = (*ambiente).do_art;
        let argumentos = Argumentos::ler(do_art, metodo, lista);
        let funcao = (*(*do_art).funcoes)[FUNCAO];
        std::mem::transmute::<
            *const c_void,
            unsafe extern "C" fn(
                *mut AmbienteDoArt,
                Referencia,
                Referencia,
                Metodo,
                *const u64,
            ) -> T,
        >(funcao)(do_art, alvo, classe, metodo, argumentos.0.as_ptr())
    }
}

/// As formas variádicas: capturam os argumentos do Android e chamam as de `va_list`.
mod entradas {
    use super::{Funcao, chamar, chamar_da_classe};

    macro_rules! entradas {
        ($($nome:ident: $fixos:literal, $destino:ident, $funcao:ident, $retorno:ty;)+) => {$(
            shims::entrada_variadica!(
                pub(super) fn $nome,
                fixos = $fixos,
                $destino::<{ Funcao::$funcao as usize }, $retorno>
            );
        )+};
    }

    entradas! {
        new_object: 3, chamar, NewObjectA, u64;
        call_object_method: 3, chamar, CallObjectMethodA, u64;
        call_boolean_method: 3, chamar, CallBooleanMethodA, u64;
        call_byte_method: 3, chamar, CallByteMethodA, u64;
        call_char_method: 3, chamar, CallCharMethodA, u64;
        call_short_method: 3, chamar, CallShortMethodA, u64;
        call_int_method: 3, chamar, CallIntMethodA, u64;
        call_long_method: 3, chamar, CallLongMethodA, u64;
        call_float_method: 3, chamar, CallFloatMethodA, f32;
        call_double_method: 3, chamar, CallDoubleMethodA, f64;
        call_void_method: 3, chamar, CallVoidMethodA, u64;
        call_nonvirtual_object_method: 4, chamar_da_classe, CallNonvirtualObjectMethodA, u64;
        call_nonvirtual_boolean_method: 4, chamar_da_classe, CallNonvirtualBooleanMethodA, u64;
        call_nonvirtual_byte_method: 4, chamar_da_classe, CallNonvirtualByteMethodA, u64;
        call_nonvirtual_char_method: 4, chamar_da_classe, CallNonvirtualCharMethodA, u64;
        call_nonvirtual_short_method: 4, chamar_da_classe, CallNonvirtualShortMethodA, u64;
        call_nonvirtual_int_method: 4, chamar_da_classe, CallNonvirtualIntMethodA, u64;
        call_nonvirtual_long_method: 4, chamar_da_classe, CallNonvirtualLongMethodA, u64;
        call_nonvirtual_float_method: 4, chamar_da_classe, CallNonvirtualFloatMethodA, f32;
        call_nonvirtual_double_method: 4, chamar_da_classe, CallNonvirtualDoubleMethodA, f64;
        call_nonvirtual_void_method: 4, chamar_da_classe, CallNonvirtualVoidMethodA, u64;
        call_static_object_method: 3, chamar, CallStaticObjectMethodA, u64;
        call_static_boolean_method: 3, chamar, CallStaticBooleanMethodA, u64;
        call_static_byte_method: 3, chamar, CallStaticByteMethodA, u64;
        call_static_char_method: 3, chamar, CallStaticCharMethodA, u64;
        call_static_short_method: 3, chamar, CallStaticShortMethodA, u64;
        call_static_int_method: 3, chamar, CallStaticIntMethodA, u64;
        call_static_long_method: 3, chamar, CallStaticLongMethodA, u64;
        call_static_float_method: 3, chamar, CallStaticFloatMethodA, f32;
        call_static_double_method: 3, chamar, CallStaticDoubleMethodA, f64;
        call_static_void_method: 3, chamar, CallStaticVoidMethodA, u64;
    }
}

/// `GetJavaVM`.
///
/// # Safety
/// Como a função da JNI.
unsafe extern "C" fn obter_maquina(ambiente: *mut Ambiente, saida: *mut *mut Maquina) -> i32 {
    // SAFETY: o ambiente é o que a ponte deu ao app, e a saída é gravável.
    unsafe {
        let do_art = (*ambiente).do_art;
        let mut maquina = std::ptr::null_mut();
        let funcao = (*(*do_art).funcoes)[Funcao::GetJavaVM as usize];
        let resultado = std::mem::transmute::<
            *const c_void,
            unsafe extern "C" fn(*mut AmbienteDoArt, *mut *mut MaquinaDoArt) -> i32,
        >(funcao)(do_art, &mut maquina);
        if resultado == JNI_OK {
            *saida = maquina_do_app(maquina);
        }
        resultado
    }
}

struct Tabela([*const c_void; QUANTAS]);
// SAFETY: endereços de funções, que não mudam.
unsafe impl Sync for Tabela {}

static TABELA: Tabela = Tabela([
    std::ptr::null(),
    std::ptr::null(),
    std::ptr::null(),
    std::ptr::null(),
    repasse::<{ Funcao::GetVersion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::DefineClass as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::FindClass as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::FromReflectedMethod as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::FromReflectedField as usize * 8 }> as *const c_void,
    repasse_com_boolean::<{ Funcao::ToReflectedMethod as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetSuperclass as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::IsAssignableFrom as usize * 8 }> as *const c_void,
    repasse_com_boolean::<{ Funcao::ToReflectedField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::Throw as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ThrowNew as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ExceptionOccurred as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ExceptionDescribe as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ExceptionClear as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::FatalError as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::PushLocalFrame as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::PopLocalFrame as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewGlobalRef as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::DeleteGlobalRef as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::DeleteLocalRef as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::IsSameObject as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewLocalRef as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::EnsureLocalCapacity as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::AllocObject as usize * 8 }> as *const c_void,
    entradas::new_object as *const c_void,
    chamar::<{ Funcao::NewObjectA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::NewObjectA as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetObjectClass as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::IsInstanceOf as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetMethodID as usize * 8 }> as *const c_void,
    entradas::call_object_method as *const c_void,
    chamar::<{ Funcao::CallObjectMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallObjectMethodA as usize * 8 }> as *const c_void,
    entradas::call_boolean_method as *const c_void,
    chamar::<{ Funcao::CallBooleanMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallBooleanMethodA as usize * 8 }> as *const c_void,
    entradas::call_byte_method as *const c_void,
    chamar::<{ Funcao::CallByteMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallByteMethodA as usize * 8 }> as *const c_void,
    entradas::call_char_method as *const c_void,
    chamar::<{ Funcao::CallCharMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallCharMethodA as usize * 8 }> as *const c_void,
    entradas::call_short_method as *const c_void,
    chamar::<{ Funcao::CallShortMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallShortMethodA as usize * 8 }> as *const c_void,
    entradas::call_int_method as *const c_void,
    chamar::<{ Funcao::CallIntMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallIntMethodA as usize * 8 }> as *const c_void,
    entradas::call_long_method as *const c_void,
    chamar::<{ Funcao::CallLongMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallLongMethodA as usize * 8 }> as *const c_void,
    entradas::call_float_method as *const c_void,
    chamar::<{ Funcao::CallFloatMethodA as usize }, f32> as *const c_void,
    repasse::<{ Funcao::CallFloatMethodA as usize * 8 }> as *const c_void,
    entradas::call_double_method as *const c_void,
    chamar::<{ Funcao::CallDoubleMethodA as usize }, f64> as *const c_void,
    repasse::<{ Funcao::CallDoubleMethodA as usize * 8 }> as *const c_void,
    entradas::call_void_method as *const c_void,
    chamar::<{ Funcao::CallVoidMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallVoidMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_object_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualObjectMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualObjectMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_boolean_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualBooleanMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualBooleanMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_byte_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualByteMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualByteMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_char_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualCharMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualCharMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_short_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualShortMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualShortMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_int_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualIntMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualIntMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_long_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualLongMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualLongMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_float_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualFloatMethodA as usize }, f32> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualFloatMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_double_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualDoubleMethodA as usize }, f64> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualDoubleMethodA as usize * 8 }> as *const c_void,
    entradas::call_nonvirtual_void_method as *const c_void,
    chamar_da_classe::<{ Funcao::CallNonvirtualVoidMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallNonvirtualVoidMethodA as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetFieldID as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetObjectField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetBooleanField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetByteField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetCharField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetShortField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetIntField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetLongField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetFloatField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetDoubleField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetObjectField as usize * 8 }> as *const c_void,
    repasse_com_boolean::<{ Funcao::SetBooleanField as usize * 8 }> as *const c_void,
    repasse_com_byte::<{ Funcao::SetByteField as usize * 8 }> as *const c_void,
    repasse_com_char::<{ Funcao::SetCharField as usize * 8 }> as *const c_void,
    repasse_com_short::<{ Funcao::SetShortField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetIntField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetLongField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetFloatField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetDoubleField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticMethodID as usize * 8 }> as *const c_void,
    entradas::call_static_object_method as *const c_void,
    chamar::<{ Funcao::CallStaticObjectMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallStaticObjectMethodA as usize * 8 }> as *const c_void,
    entradas::call_static_boolean_method as *const c_void,
    chamar::<{ Funcao::CallStaticBooleanMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallStaticBooleanMethodA as usize * 8 }> as *const c_void,
    entradas::call_static_byte_method as *const c_void,
    chamar::<{ Funcao::CallStaticByteMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallStaticByteMethodA as usize * 8 }> as *const c_void,
    entradas::call_static_char_method as *const c_void,
    chamar::<{ Funcao::CallStaticCharMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallStaticCharMethodA as usize * 8 }> as *const c_void,
    entradas::call_static_short_method as *const c_void,
    chamar::<{ Funcao::CallStaticShortMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallStaticShortMethodA as usize * 8 }> as *const c_void,
    entradas::call_static_int_method as *const c_void,
    chamar::<{ Funcao::CallStaticIntMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallStaticIntMethodA as usize * 8 }> as *const c_void,
    entradas::call_static_long_method as *const c_void,
    chamar::<{ Funcao::CallStaticLongMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallStaticLongMethodA as usize * 8 }> as *const c_void,
    entradas::call_static_float_method as *const c_void,
    chamar::<{ Funcao::CallStaticFloatMethodA as usize }, f32> as *const c_void,
    repasse::<{ Funcao::CallStaticFloatMethodA as usize * 8 }> as *const c_void,
    entradas::call_static_double_method as *const c_void,
    chamar::<{ Funcao::CallStaticDoubleMethodA as usize }, f64> as *const c_void,
    repasse::<{ Funcao::CallStaticDoubleMethodA as usize * 8 }> as *const c_void,
    entradas::call_static_void_method as *const c_void,
    chamar::<{ Funcao::CallStaticVoidMethodA as usize }, u64> as *const c_void,
    repasse::<{ Funcao::CallStaticVoidMethodA as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticFieldID as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticObjectField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticBooleanField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticByteField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticCharField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticShortField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticIntField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticLongField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticFloatField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStaticDoubleField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetStaticObjectField as usize * 8 }> as *const c_void,
    repasse_com_boolean::<{ Funcao::SetStaticBooleanField as usize * 8 }> as *const c_void,
    repasse_com_byte::<{ Funcao::SetStaticByteField as usize * 8 }> as *const c_void,
    repasse_com_char::<{ Funcao::SetStaticCharField as usize * 8 }> as *const c_void,
    repasse_com_short::<{ Funcao::SetStaticShortField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetStaticIntField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetStaticLongField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetStaticFloatField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetStaticDoubleField as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewString as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStringLength as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStringChars as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseStringChars as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewStringUTF as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStringUTFLength as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStringUTFChars as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseStringUTFChars as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetArrayLength as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewObjectArray as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetObjectArrayElement as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetObjectArrayElement as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewBooleanArray as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewByteArray as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewCharArray as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewShortArray as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewIntArray as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewLongArray as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewFloatArray as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewDoubleArray as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetBooleanArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetByteArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetCharArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetShortArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetIntArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetLongArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetFloatArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetDoubleArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseBooleanArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseByteArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseCharArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseShortArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseIntArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseLongArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseFloatArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseDoubleArrayElements as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetBooleanArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetByteArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetCharArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetShortArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetIntArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetLongArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetFloatArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetDoubleArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetBooleanArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetByteArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetCharArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetShortArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetIntArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetLongArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetFloatArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::SetDoubleArrayRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::RegisterNatives as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::UnregisterNatives as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::MonitorEnter as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::MonitorExit as usize * 8 }> as *const c_void,
    obter_maquina as *const c_void,
    repasse::<{ Funcao::GetStringRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStringUTFRegion as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetPrimitiveArrayCritical as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleasePrimitiveArrayCritical as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetStringCritical as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ReleaseStringCritical as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewWeakGlobalRef as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::DeleteWeakGlobalRef as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::ExceptionCheck as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::NewDirectByteBuffer as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetDirectBufferAddress as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetDirectBufferCapacity as usize * 8 }> as *const c_void,
    repasse::<{ Funcao::GetObjectRefType as usize * 8 }> as *const c_void,
]);

const JNI_OK: i32 = 0;
const JNI_EVERSION: i32 = -3;

/// A `JavaVM` do ART.
#[repr(C)]
pub struct MaquinaDoArt {
    funcoes: *const FuncoesDaMaquinaDoArt,
}

#[repr(C)]
struct FuncoesDaMaquinaDoArt {
    reservadas: [*const c_void; 3],
    destruir: unsafe extern "C" fn(*mut MaquinaDoArt) -> i32,
    anexar: Anexar,
    soltar: unsafe extern "C" fn(*mut MaquinaDoArt) -> i32,
    ambiente: unsafe extern "C" fn(*mut MaquinaDoArt, *mut *mut AmbienteDoArt, i32) -> i32,
    anexar_auxiliar: Anexar,
}

type Anexar = unsafe extern "C" fn(*mut MaquinaDoArt, *mut *mut AmbienteDoArt, *mut c_void) -> i32;

/// A `JavaVM` do app: uma no processo, como a do ART.
#[repr(C)]
pub struct Maquina {
    funcoes: &'static FuncoesDaMaquina,
    do_art: AtomicPtr<MaquinaDoArt>,
}

#[repr(C)]
struct FuncoesDaMaquina {
    reservadas: [usize; 3],
    destruir: unsafe extern "C" fn(*mut Maquina) -> i32,
    anexar: unsafe extern "C" fn(*mut Maquina, *mut *mut Ambiente, *mut c_void) -> i32,
    soltar: unsafe extern "C" fn(*mut Maquina) -> i32,
    ambiente: unsafe extern "C" fn(*mut Maquina, *mut *mut Ambiente, i32) -> i32,
    anexar_auxiliar: unsafe extern "C" fn(*mut Maquina, *mut *mut Ambiente, *mut c_void) -> i32,
}

static MAQUINA: Maquina = Maquina {
    funcoes: &FuncoesDaMaquina {
        reservadas: [0; 3],
        destruir,
        anexar,
        soltar,
        ambiente,
        anexar_auxiliar,
    },
    do_art: AtomicPtr::new(std::ptr::null_mut()),
};

/// A `JavaVM` do app que corresponde à do ART.
pub fn maquina_do_app(do_art: *mut MaquinaDoArt) -> *mut Maquina {
    MAQUINA.do_art.store(do_art, Ordering::Release);
    (&raw const MAQUINA).cast_mut()
}

/// A máquina do ART e a tabela dela.
///
/// # Safety
/// `maquina` é a que `maquina_do_app` deu ao app.
unsafe fn do_art(maquina: *mut Maquina) -> (*mut MaquinaDoArt, &'static FuncoesDaMaquinaDoArt) {
    // SAFETY: pelo contrato; a tabela do ART é estática.
    unsafe {
        let do_art = (*maquina).do_art.load(Ordering::Acquire);
        (do_art, &*(*do_art).funcoes)
    }
}

/// # Safety
/// Como `DestroyJavaVM`.
unsafe extern "C" fn destruir(maquina: *mut Maquina) -> i32 {
    // SAFETY: pelo contrato da função da JNI.
    unsafe {
        let (maquina, funcoes) = do_art(maquina);
        (funcoes.destruir)(maquina)
    }
}

/// # Safety
/// Como `DetachCurrentThread`.
unsafe extern "C" fn soltar(maquina: *mut Maquina) -> i32 {
    // SAFETY: pelo contrato da função da JNI.
    unsafe {
        let (maquina, funcoes) = do_art(maquina);
        (funcoes.soltar)(maquina)
    }
}

/// # Safety
/// Como `AttachCurrentThread`.
unsafe extern "C" fn anexar(
    maquina: *mut Maquina,
    saida: *mut *mut Ambiente,
    argumentos: *mut c_void,
) -> i32 {
    // SAFETY: pelo contrato da função da JNI; a estrutura dos argumentos é a mesma nas duas ABIs.
    unsafe {
        let (maquina, funcoes) = do_art(maquina);
        entregar_ambiente(saida, |a| (funcoes.anexar)(maquina, a, argumentos))
    }
}

/// # Safety
/// Como `AttachCurrentThreadAsDaemon`.
unsafe extern "C" fn anexar_auxiliar(
    maquina: *mut Maquina,
    saida: *mut *mut Ambiente,
    argumentos: *mut c_void,
) -> i32 {
    // SAFETY: como em `anexar`.
    unsafe {
        let (maquina, funcoes) = do_art(maquina);
        entregar_ambiente(saida, |a| (funcoes.anexar_auxiliar)(maquina, a, argumentos))
    }
}

/// `GetEnv`. Só há ambiente da JNI: a versão de outra interface (JVMTI) é recusada.
///
/// # Safety
/// Como `GetEnv`.
unsafe extern "C" fn ambiente(
    maquina: *mut Maquina,
    saida: *mut *mut Ambiente,
    versao: i32,
) -> i32 {
    const INTERFACE: i32 = 0x7000_0000;
    // SAFETY: pelo contrato da função da JNI.
    unsafe {
        if versao & INTERFACE != 0 {
            *saida = std::ptr::null_mut();
            return JNI_EVERSION;
        }
        let (maquina, funcoes) = do_art(maquina);
        entregar_ambiente(saida, |a| (funcoes.ambiente)(maquina, a, versao))
    }
}

/// Pede o ambiente ao ART e entrega ao app o correspondente, ou nulo se não há.
///
/// # Safety
/// `saida` é gravável.
unsafe fn entregar_ambiente(
    saida: *mut *mut Ambiente,
    pedir: impl FnOnce(*mut *mut AmbienteDoArt) -> i32,
) -> i32 {
    let mut do_art = std::ptr::null_mut();
    let resultado = pedir(&mut do_art);
    let do_app = if resultado == JNI_OK && !do_art.is_null() {
        ambiente_do_app(do_art)
    } else {
        std::ptr::null_mut()
    };
    // SAFETY: pelo contrato da função.
    unsafe { *saida = do_app };
    resultado
}
