// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C de `include/host/composicao.h`: as camadas e as transações de `SurfaceControl`
//! para os nativos de `android.view.SurfaceControl` em glue/jni (ADR 0013, ADR 0015).

use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::Arc;

use crate::composicao::{Camada, Operacao, Pedido, Recusa, Transacao};

/// Uma referência a uma camada, que o objeto nativo de um `SurfaceControl` guarda.
pub struct ReferenciaDeCamada(Arc<Camada>);

fn mensagem(recusa: Recusa) -> *mut c_char {
    CString::new(recusa.0).expect("mensagem sem NUL").into_raw()
}

#[unsafe(no_mangle)]
pub extern "C" fn host_transacao_criar() -> *mut Transacao {
    Box::into_raw(Box::new(Transacao::nova()))
}

/// # Safety
/// `t` veio de `host_transacao_criar` e não é usado depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_transacao_destruir(t: *mut Transacao) {
    // SAFETY: pelo contrato da função, o Box é devolvido uma vez só.
    drop(unsafe { Box::from_raw(t) });
}

/// # Safety
/// `destino` e `origem` são transações vivas e diferentes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_transacao_juntar(destino: *mut Transacao, origem: *mut Transacao) {
    // SAFETY: pelo contrato da função.
    unsafe { (*destino).juntar(&mut *origem) }
}

/// # Safety
/// `t` é uma transação viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_transacao_limpar(t: *mut Transacao) {
    // SAFETY: pelo contrato da função.
    unsafe { (*t).limpar() }
}

/// Aplica a transação. Devolve nulo se o compositor a aceitou, ou a mensagem da recusa, que quem
/// chama libera com `host_composicao_liberar_mensagem`.
///
/// # Safety
/// `t` é uma transação viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_transacao_aplicar(t: *mut Transacao) -> *mut c_char {
    // SAFETY: pelo contrato da função.
    match unsafe { (*t).aplicar() } {
        Ok(()) => std::ptr::null_mut(),
        Err(recusa) => mensagem(recusa),
    }
}

/// Pede `setFlags` sobre a camada.
///
/// # Safety
/// `t` é uma transação viva; `camada` é uma referência viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_transacao_definir_flags(
    t: *mut Transacao,
    camada: *const ReferenciaDeCamada,
    flags: u32,
    mascara: u32,
) {
    // SAFETY: pelo contrato da função.
    let (t, camada) = unsafe { (&mut *t, &*camada) };
    t.pedir(Operacao {
        camada: Arc::clone(&camada.0),
        pedido: Pedido::Flags { flags, mascara },
    });
}

/// Pede `reparent` sobre a camada: outra em que ficar presa, ou nenhuma.
///
/// # Safety
/// `t` é uma transação viva; `camada` é uma referência viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_transacao_definir_pai(
    t: *mut Transacao,
    camada: *const ReferenciaDeCamada,
    algum: bool,
) {
    // SAFETY: pelo contrato da função.
    let (t, camada) = unsafe { (&mut *t, &*camada) };
    t.pedir(Operacao {
        camada: Arc::clone(&camada.0),
        pedido: Pedido::Pai { algum },
    });
}

/// Pede `setExtendedRangeBrightness` sobre a camada.
///
/// # Safety
/// `t` é uma transação viva; `camada` é uma referência viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_transacao_definir_brilho_estendido(
    t: *mut Transacao,
    camada: *const ReferenciaDeCamada,
    atual: f32,
    desejado: f32,
) {
    // SAFETY: pelo contrato da função.
    let (t, camada) = unsafe { (&mut *t, &*camada) };
    t.pedir(Operacao {
        camada: Arc::clone(&camada.0),
        pedido: Pedido::BrilhoEstendido { atual, desejado },
    });
}

/// O recorte de uma camada, que o Runtime recusa quando a transação é aplicada.
///
/// # Safety
/// `t` é uma transação viva e `camada`, uma referência viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_transacao_recortar(
    t: *mut Transacao,
    camada: *const ReferenciaDeCamada,
) {
    // SAFETY: pelo contrato da função.
    let (t, camada) = unsafe { (&mut *t, &*camada) };
    t.pedir(Operacao {
        camada: Arc::clone(&camada.0),
        pedido: Pedido::Recorte,
    });
}

/// O retorno em C de conclusão de uma transação, com o contexto que ele recebe.
struct RetornoEmC {
    chamar: unsafe extern "C" fn(*mut c_void, i64),
    liberar: unsafe extern "C" fn(*mut c_void),
    contexto: *mut c_void,
}

// SAFETY: o contrato de `host_transacao_ao_concluir` exige que o contexto possa ser usado e
// liberado de qualquer thread.
unsafe impl Send for RetornoEmC {}

impl RetornoEmC {
    fn executar(self, instante: i64) {
        // SAFETY: o contexto ainda não foi liberado; o drop de `self`, ao fim, o libera.
        unsafe { (self.chamar)(self.contexto, instante) }
    }
}

impl Drop for RetornoEmC {
    fn drop(&mut self) {
        // SAFETY: o contexto é liberado uma vez, por quem o deu.
        unsafe { (self.liberar)(self.contexto) }
    }
}

/// Chama `chamar(contexto, instante_ns)` quando a transação for aplicada; `liberar(contexto)` vem
/// depois, ou sem a chamada se a transação for descartada, limpa ou recusada.
///
/// # Safety
/// `t` é uma transação viva; o contexto pode ser usado e liberado de qualquer thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_transacao_ao_concluir(
    t: *mut Transacao,
    chamar: unsafe extern "C" fn(*mut c_void, i64),
    liberar: unsafe extern "C" fn(*mut c_void),
    contexto: *mut c_void,
) {
    let retorno = RetornoEmC {
        chamar,
        liberar,
        contexto,
    };
    // SAFETY: pelo contrato da função.
    unsafe { &mut *t }.ao_concluir(Box::new(move |instante| retorno.executar(instante)));
}

/// # Safety
/// `mensagem` veio desta interface e não é usada depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_composicao_liberar_mensagem(mensagem: *mut c_char) {
    // SAFETY: pelo contrato da função.
    drop(unsafe { CString::from_raw(mensagem) });
}

/// Uma camada nova, ou nulo com a mensagem da recusa em `*recusa`.
///
/// # Safety
/// `nome` é um texto UTF-8 terminado em NUL; `recusa` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_camada_criar(
    nome: *const c_char,
    largura: u32,
    altura: u32,
    flags_de_criacao: u32,
    com_pai: bool,
    recusa: *mut *mut c_char,
) -> *mut ReferenciaDeCamada {
    // SAFETY: pelo contrato da função.
    let nome = unsafe { CStr::from_ptr(nome) }.to_string_lossy();
    match Camada::nova(&nome, largura, altura, flags_de_criacao, com_pai) {
        Ok(camada) => Box::into_raw(Box::new(ReferenciaDeCamada(camada))),
        Err(r) => {
            // SAFETY: pelo contrato da função.
            unsafe { *recusa = mensagem(r) };
            std::ptr::null_mut()
        }
    }
}

/// Outra referência à mesma camada.
///
/// # Safety
/// `camada` é uma referência viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_camada_copiar(
    camada: *const ReferenciaDeCamada,
) -> *mut ReferenciaDeCamada {
    // SAFETY: pelo contrato da função.
    let camada = unsafe { &*camada };
    Box::into_raw(Box::new(ReferenciaDeCamada(Arc::clone(&camada.0))))
}

/// # Safety
/// `camada` veio desta interface e não é usada depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_camada_liberar(camada: *mut ReferenciaDeCamada) {
    // SAFETY: pelo contrato da função.
    drop(unsafe { Box::from_raw(camada) });
}

/// O identificador da camada, o mesmo para todas as referências a ela.
///
/// # Safety
/// `camada` é uma referência viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_camada_identificador(camada: *const ReferenciaDeCamada) -> u64 {
    // SAFETY: pelo contrato da função.
    Arc::as_ptr(unsafe { &(*camada).0 }) as u64
}

/// # Safety
/// `camada` é uma referência viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_camada_definir_dica_de_transformacao(
    camada: *const ReferenciaDeCamada,
    dica: i32,
) {
    // SAFETY: pelo contrato da função.
    unsafe { (*camada).0.definir_dica_de_transformacao(dica) }
}

/// # Safety
/// `camada` é uma referência viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_camada_flags(camada: *const ReferenciaDeCamada) -> u32 {
    // SAFETY: pelo contrato da função.
    unsafe { (*camada).0.estado().flags }
}

/// # Safety
/// `camada` é uma referência viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_camada_dica_de_transformacao(
    camada: *const ReferenciaDeCamada,
) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { (*camada).0.estado().dica_de_transformacao }
}
