// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C de `include/host/quadros.h`: o relógio de quadros do display, para os nativos
//! de `android.view.DisplayEventReceiver` em glue/jni.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::constantes;
use crate::quadros::{RITMO, RelogioDeQuadros};

fn errno(erro: &std::io::Error) -> i32 {
    constantes::errno_para_android(erro.raw_os_error().unwrap_or(libc::EIO))
}

/// A batida seguinte a `agora_ns`, no ritmo da janela, num display com o período dado, para quem bateu
/// por último em `ultima_ns`. É do RenderThread, que tem o próprio temporizador.
#[unsafe(no_mangle)]
pub extern "C" fn host_quadros_proxima_batida_ns(
    agora_ns: i64,
    ultima_ns: i64,
    periodo_ns: i64,
) -> i64 {
    RITMO.proxima_batida_ns(agora_ns, ultima_ns, periodo_ns)
}

static PIXELS_REPINTADOS: AtomicU64 = AtomicU64::new(0);

/// Soma o que o hwui repintou num quadro: a área da janela, com o que o buffer tinha perdido, e a das
/// camadas.
#[unsafe(no_mangle)]
pub extern "C" fn host_quadros_contar_pixels(pixels: u64) {
    PIXELS_REPINTADOS.fetch_add(pixels, Ordering::Relaxed);
}

/// Quantos pixels o hwui repintou desde o início do processo.
#[unsafe(no_mangle)]
pub extern "C" fn host_quadros_pixels_repintados() -> u64 {
    PIXELS_REPINTADOS.load(Ordering::Relaxed)
}

/// Relógio novo com o período dado, ou nulo com o errno do Android em `*erro`.
///
/// # Safety
/// `erro` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_relogio_criar(
    periodo_ns: i64,
    erro: *mut i32,
) -> *mut RelogioDeQuadros {
    match RelogioDeQuadros::novo(periodo_ns) {
        Ok(relogio) => Box::into_raw(Box::new(relogio)),
        Err(e) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *erro = errno(&e) };
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `relogio` veio de `host_relogio_criar` e não é usado depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_relogio_destruir(relogio: *mut RelogioDeQuadros) {
    // SAFETY: pelo contrato da função.
    drop(unsafe { Box::from_raw(relogio) });
}

/// # Safety
/// `relogio` é um relógio vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_relogio_descritor(relogio: *const RelogioDeQuadros) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { (*relogio).descritor() }
}

/// # Safety
/// `relogio` é um relógio vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_relogio_periodo_ns(relogio: *const RelogioDeQuadros) -> i64 {
    // SAFETY: pelo contrato da função.
    unsafe { (*relogio).periodo_ns() }
}

/// O instante, em ns do CLOCK_MONOTONIC, do último vsync do display até agora.
///
/// # Safety
/// `relogio` é um relógio vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_relogio_ultimo_vsync_ns(relogio: *const RelogioDeQuadros) -> i64 {
    // SAFETY: pelo contrato da função.
    unsafe { (*relogio).ultimo_vsync_ns() }
}

/// Agenda o próximo quadro, no período dado. Devolve 0 ou o errno do Android.
///
/// # Safety
/// `relogio` é um relógio vivo, usado por uma thread de cada vez.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_relogio_agendar(
    relogio: *mut RelogioDeQuadros,
    periodo_ns: i64,
) -> i32 {
    // SAFETY: pelo contrato da função.
    let relogio = unsafe { &*relogio };
    relogio.definir_periodo(periodo_ns);
    relogio.agendar().map_or_else(|e| errno(&e), |()| 0)
}

/// Deixa o descritor pronto sem quadro; pode ser chamada de qualquer thread. Devolve 0 ou o errno
/// do Android.
///
/// # Safety
/// `relogio` é um relógio vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_relogio_sinalizar(relogio: *const RelogioDeQuadros) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { (*relogio).sinalizar() }.map_or_else(|e| errno(&e), |()| 0)
}

/// Consome o evento do descritor. Devolve 1 e preenche o quadro se ele chegou, 0 se não, ou o
/// errno do Android negado.
///
/// # Safety
/// `relogio` é um relógio vivo, usado por uma thread de cada vez; `instante_ns` e `numero` são
/// graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_relogio_ler(
    relogio: *mut RelogioDeQuadros,
    instante_ns: *mut i64,
    numero: *mut u32,
) -> i32 {
    // SAFETY: pelo contrato da função.
    match unsafe { (*relogio).ler() } {
        Ok(Some(quadro)) => {
            // SAFETY: ponteiros graváveis, pelo contrato da função.
            unsafe {
                *instante_ns = quadro.instante_ns;
                *numero = quadro.numero;
            }
            1
        }
        Ok(None) => 0,
        Err(e) => -errno(&e),
    }
}
