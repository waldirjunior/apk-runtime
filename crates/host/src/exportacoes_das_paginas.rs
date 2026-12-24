// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C de `include/host/paginas.h`: as páginas dos WebViews na janela e a thread
//! principal do processo, para a cola com o motor da página (glue/cef).

use std::ffi::c_void;

use crate::exportacoes_do_hospedeiro::{do_processo, errno};
use crate::hospedeiro::Tarefa;
use crate::hospedeiro::janelas::Retangulo;
#[cfg(target_os = "macos")]
use crate::hospedeiro::macos::TexturaIoSurface;
use crate::hospedeiro::paginas::{LugarDaPagina, Pagina};
use crate::quadros::{AoCobrir, RITMO};

type TarefaEmC = unsafe extern "C" fn(*mut c_void);

struct Dados(*mut c_void);

// SAFETY: quem pede a tarefa entrega os dados à thread principal, pelo contrato das funções abaixo.
unsafe impl Send for Dados {}

/// # Safety
/// `tarefa` pode rodar com `dados` na thread principal, uma vez, a qualquer momento.
unsafe fn em_rust(tarefa: TarefaEmC, dados: *mut c_void) -> Tarefa {
    let dados = Dados(dados);
    Box::new(move || {
        let Dados(dados) = { dados };
        // SAFETY: pelo contrato da função.
        unsafe { tarefa(dados) };
    })
}

/// Roda a tarefa na thread principal, sem esperar. Devolve 0, ou o errno do Android se o hospedeiro
/// não tem o laço do sistema.
///
/// # Safety
/// `tarefa` pode rodar com `dados` na thread principal, uma vez, a qualquer momento.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_principal_rodar(tarefa: TarefaEmC, dados: *mut c_void) -> i32 {
    // SAFETY: pelo contrato da função.
    let tarefa = unsafe { em_rust(tarefa, dados) };
    do_processo()
        .na_principal(tarefa)
        .map_or_else(|e| errno(&e), |()| 0)
}

/// Para o laço da thread principal e roda `laco` no lugar; quando ele volta, o do hospedeiro continua.
/// Devolve 0, ou o errno do Android se o hospedeiro não tem o laço do sistema.
///
/// # Safety
/// `laco` pode rodar com `dados` na thread principal, uma vez, a qualquer momento.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_principal_trocar_laco(laco: TarefaEmC, dados: *mut c_void) -> i32 {
    // SAFETY: pelo contrato da função.
    let laco = unsafe { em_rust(laco, dados) };
    do_processo()
        .trocar_laco(laco)
        .map_or_else(|e| errno(&e), |()| 0)
}

/// Chama `ao_cobrir` já e a cada vez que a janela fica toda coberta ou volta à vista.
#[unsafe(no_mangle)]
pub extern "C" fn host_janela_ao_cobrir(ao_cobrir: AoCobrir) {
    RITMO.observar(ao_cobrir);
}

/// Uma página nova, fora da tela até ganhar lugar.
#[unsafe(no_mangle)]
pub extern "C" fn host_pagina_criar() -> *mut Pagina {
    Box::into_raw(Box::new(Pagina::nova(do_processo())))
}

/// Tira a página da janela e a libera.
///
/// # Safety
/// `pagina` veio de `host_pagina_criar` e não é usada depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_pagina_destruir(pagina: *mut Pagina) {
    // SAFETY: pelo contrato da função.
    drop(unsafe { Box::from_raw(pagina) });
}

/// # Safety
/// `pagina` é uma página viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_pagina_identificador(pagina: *const Pagina) -> u64 {
    // SAFETY: pelo contrato da função.
    unsafe { (*pagina).identificador() }
}

/// Põe a página no lugar, atrás da janela dona, ou a esconde com `lugar` nulo.
///
/// # Safety
/// `identificador` é de uma página viva; `lugar` é legível ou nulo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_pagina_arrumar(identificador: u64, lugar: *const LugarDaPagina) {
    // SAFETY: pelo contrato da função.
    let lugar = unsafe { lugar.as_ref() }
        .copied()
        .unwrap_or(LugarDaPagina::ESCONDIDA);
    do_processo().arrumar_pagina(identificador, Some(lugar));
}

/// Mostra o quadro que o motor pôs na textura, um `IOSurface`, em que mudou o retângulo dado. Devolve
/// 0 ou o errno do Android.
///
/// # Safety
/// `pagina` é uma página viva, usada por uma thread de cada vez; `textura` é um `IOSurfaceRef` válido
/// durante a chamada.
#[cfg(target_os = "macos")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_pagina_entregar(
    pagina: *mut Pagina,
    textura: *mut c_void,
    mudou: Retangulo,
    densidade_dpi: u32,
) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { TexturaIoSurface::abrir(textura) }
        .and_then(|textura| {
            // SAFETY: pelo contrato da função.
            unsafe { &mut *pagina }.entregar(&textura, mudou, densidade_dpi)
        })
        .map_or_else(|e| errno(&e), |()| 0)
}
