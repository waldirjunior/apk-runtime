// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C da abertura de um app instalado (`include/host/lancamento.h`).

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr;

use crate::biblioteca;
use crate::cofre::Chaveiro;
use crate::exportacoes_do_hospedeiro::copiar_texto;
use crate::lancamento::{self, MODOS};

/// `apkruntime_processo_do_app`, da biblioteca do processo do app (`glue/processo/processo_do_app.h`).
type ProcessoDoApp = unsafe extern "C" fn(c_int, *mut *mut c_char) -> c_int;

/// # Safety
///
/// Os caminhos são textos terminados em NUL, e `modo`, também ou nulo; `erro` tem espaço para `tamanho`
/// bytes, maior que zero; quem chama está na thread principal, a única do processo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_lancamento_abrir(
    runtime: *const c_char,
    instalacao: *const c_char,
    modo: *const c_char,
    erro: *mut c_char,
    tamanho: usize,
) -> c_int {
    let modo = (!modo.is_null()).then(|| {
        // SAFETY: não nulo e, pelo contrato da função, terminado em NUL.
        unsafe { CStr::from_ptr(modo) }.to_string_lossy()
    });
    let opcoes = match modo.as_deref() {
        None => Vec::new(),
        Some(modo) if MODOS.contains(&modo) => vec![modo.to_owned()],
        Some(outra) => {
            let motivo = format!("o Lançador só aceita o modo da janela, e não {outra}");
            // SAFETY: pelo contrato da função.
            unsafe { copiar_texto(&motivo, erro, tamanho) };
            return -1;
        }
    };
    // SAFETY: pelo contrato da função, que é o de `abrir`.
    unsafe {
        abrir(
            runtime,
            instalacao,
            &opcoes,
            Some(Chaveiro::DoUsuario),
            erro,
            tamanho,
        )
    }
}

/// # Safety
///
/// Os caminhos e as opções são textos terminados em NUL; `opcoes` tem `quantas`; `erro` tem espaço
/// para `tamanho` bytes, maior que zero; quem chama está na thread principal, a única do processo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_lancamento_abrir_com_opcoes(
    runtime: *const c_char,
    instalacao: *const c_char,
    quantas: c_int,
    opcoes: *const *const c_char,
    erro: *mut c_char,
    tamanho: usize,
) -> c_int {
    let opcoes: Vec<String> = (0..quantas as usize)
        .map(|i| {
            // SAFETY: pelo contrato da função, `opcoes` tem `quantas` textos.
            unsafe { CStr::from_ptr(*opcoes.add(i)) }
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    // SAFETY: pelo contrato da função, que é o de `abrir`.
    unsafe { abrir(runtime, instalacao, &opcoes, None, erro, tamanho) }
}

/// # Safety
///
/// O de `host_lancamento_abrir`.
unsafe fn abrir(
    runtime: *const c_char,
    instalacao: *const c_char,
    opcoes: &[String],
    chaveiro: Option<Chaveiro>,
    erro: *mut c_char,
    tamanho: usize,
) -> c_int {
    // SAFETY: pelo contrato da função, é um texto terminado em NUL.
    let caminho = |p| lancamento::caminho(unsafe { CStr::from_ptr(p) });
    let (runtime, instalacao) = (caminho(runtime), caminho(instalacao));
    // SAFETY: pelo contrato da função, não há outra thread.
    let aberto = unsafe { lancamento::preparar(runtime, instalacao, opcoes, chaveiro) }
        .and_then(|p| {
            Ok((
                carregar(&lancamento::processo_do_app(&p.runtime))?,
                p.argumentos,
            ))
        })
        .and_then(|(processo_do_app, argumentos)| {
            let textos = argumentos
                .into_iter()
                .map(|a| CString::new(a).map_err(|_| "argumento com NUL no meio".to_owned()))
                .collect::<Result<Vec<_>, _>>()?;
            let mut ponteiros: Vec<*mut c_char> =
                textos.iter().map(|t| t.as_ptr().cast_mut()).collect();
            ponteiros.push(ptr::null_mut());
            // SAFETY: a função tem este tipo no cabeçalho dela; os argumentos são textos terminados
            // em NUL, seguidos de nulo, e vivem enquanto ela não volta.
            Ok(unsafe { processo_do_app(textos.len() as c_int, ponteiros.as_mut_ptr()) })
        });
    match aberto {
        Ok(codigo) => codigo,
        Err(e) => {
            // SAFETY: pelo contrato da função.
            unsafe { copiar_texto(&e, erro, tamanho) };
            -1
        }
    }
}

/// # Safety
///
/// `argumentos` tem `quantos` textos terminados em NUL, seguidos de nulo; `erro` tem espaço para
/// `tamanho` bytes, maior que zero; quem chama está na thread principal.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_processo_do_app(
    quantos: c_int,
    argumentos: *mut *mut c_char,
    erro: *mut c_char,
    tamanho: usize,
) -> c_int {
    match carregar(&lancamento::processo_do_app_ao_lado()) {
        // SAFETY: pelo contrato desta função, que é o da biblioteca.
        Ok(processo_do_app) => unsafe { processo_do_app(quantos, argumentos) },
        Err(e) => {
            // SAFETY: pelo contrato da função.
            unsafe { copiar_texto(&e, erro, tamanho) };
            -1
        }
    }
}

/// Carrega a biblioteca do processo do app, já com o ambiente do Android e o sandbox no processo.
fn carregar(biblioteca: &Path) -> Result<ProcessoDoApp, String> {
    let funcao = biblioteca::funcao(biblioteca, c"apkruntime_processo_do_app")?;
    // SAFETY: o símbolo é a função deste tipo.
    Ok(unsafe { std::mem::transmute::<*const c_void, ProcessoDoApp>(funcao) })
}
