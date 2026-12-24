// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C de `include/host/constantes.h`.

use std::ffi::{CStr, c_char};

use crate::constantes::{self, Categoria};

fn categoria(numero: u32) -> Categoria {
    Categoria::de_numero(numero)
        .unwrap_or_else(|| panic!("categoria de constante desconhecida: {numero}"))
}

/// Copia o texto para o buffer de quem chama, cortado no tamanho dele e terminado em NUL.
///
/// # Safety
/// `destino` aponta para `tamanho` bytes graváveis, e `tamanho` é maior que zero.
unsafe fn copiar(texto: &str, destino: *mut c_char, tamanho: usize) {
    let bytes = &texto.as_bytes()[..texto.len().min(tamanho - 1)];
    // SAFETY: cabem `bytes.len() + 1 <= tamanho` bytes em `destino`, pelo contrato da função.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(), destino, bytes.len());
        *destino.add(bytes.len()) = 0;
    }
}

/// # Safety
/// `hospedeiro` aponta para um `int32_t` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_constante_para_hospedeiro(
    categoria_: u32,
    android: i32,
    hospedeiro: *mut i32,
) -> i32 {
    match constantes::para_hospedeiro(categoria(categoria_), android) {
        Ok(valor) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *hospedeiro = valor };
            0
        }
        Err(erro) => erro,
    }
}

/// # Safety
/// `android` aponta para um `int32_t` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_constante_para_android(
    categoria_: u32,
    hospedeiro: i32,
    android: *mut i32,
) -> bool {
    match constantes::para_android(categoria(categoria_), hospedeiro) {
        Some(valor) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *android = valor };
            true
        }
        None => false,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn host_errno_para_android(hospedeiro: i32) -> i32 {
    constantes::errno_para_android(hospedeiro)
}

/// # Safety
/// `nivel_do_hospedeiro` e `opcao_do_hospedeiro` apontam para `int32_t` graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_opcao_de_socket_para_hospedeiro(
    nivel: i32,
    opcao: i32,
    nivel_do_hospedeiro: *mut i32,
    opcao_do_hospedeiro: *mut i32,
) -> i32 {
    match constantes::opcao_de_socket_para_hospedeiro(nivel, opcao) {
        Ok((n, o)) => {
            // SAFETY: ponteiros graváveis, pelo contrato da função.
            unsafe {
                *nivel_do_hospedeiro = n;
                *opcao_do_hospedeiro = o;
            }
            0
        }
        Err(erro) => erro,
    }
}

/// # Safety
/// `valor` aponta para um `int32_t` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_valor_fixo_de_opcao(nivel: i32, opcao: i32, valor: *mut i32) -> bool {
    match constantes::valor_fixo_de_opcao(nivel, opcao) {
        Some(v) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *valor = v };
            true
        }
        None => false,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn host_valor_de_opcao_para_android(nivel: i32, opcao: i32, valor: i32) -> i32 {
    constantes::valor_de_opcao_para_android(nivel, opcao, valor)
}

/// # Safety
/// `nome` é uma string terminada em NUL e `valor` aponta para um `int32_t` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_constante_android(nome: *const c_char, valor: *mut i32) -> bool {
    // SAFETY: string terminada em NUL, pelo contrato da função.
    let nome = unsafe { CStr::from_ptr(nome) };
    match nome.to_str().ok().and_then(constantes::android_pelo_nome) {
        Some(v) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *valor = v };
            true
        }
        None => false,
    }
}

/// # Safety
/// `destino` aponta para `tamanho` bytes graváveis, e `tamanho` é maior que zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_strerror(android: i32, destino: *mut c_char, tamanho: usize) {
    // SAFETY: mesmo contrato de `copiar`.
    unsafe { copiar(&constantes::texto_de_erro(android), destino, tamanho) }
}

/// # Safety
/// `destino` aponta para `tamanho` bytes graváveis, e `tamanho` é maior que zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_strsignal(android: i32, destino: *mut c_char, tamanho: usize) {
    // SAFETY: mesmo contrato de `copiar`.
    unsafe { copiar(&constantes::texto_de_sinal(android), destino, tamanho) }
}

/// # Safety
/// `destino` aponta para `tamanho` bytes graváveis, e `tamanho` é maior que zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_gai_strerror(android: i32, destino: *mut c_char, tamanho: usize) {
    // SAFETY: mesmo contrato de `copiar`.
    unsafe {
        copiar(
            &constantes::texto_de_erro_de_endereco(android),
            destino,
            tamanho,
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn categorias_do_cabecalho_em_c_sao_as_do_rust() {
        let cabecalho = include_str!("../include/host/constantes.h");
        let declaradas: Vec<(String, u32)> = cabecalho
            .lines()
            .filter_map(|linha| linha.trim().strip_prefix("HOST_"))
            .filter_map(|resto| resto.trim_end_matches(',').split_once(" = "))
            .map(|(nome, numero)| {
                let camelo: String = nome
                    .split('_')
                    .map(|palavra| palavra[..1].to_owned() + &palavra[1..].to_lowercase())
                    .collect();
                (camelo, numero.parse().expect("número da categoria"))
            })
            .collect();
        let esperadas: Vec<(String, u32)> = Categoria::TODAS
            .iter()
            .map(|c| (format!("{c:?}"), *c as u32))
            .collect();
        assert_eq!(declaradas, esperadas);
    }

    #[test]
    fn texto_e_cortado_no_tamanho_do_buffer() {
        let mut buffer: [c_char; 8] = [1; 8];
        // SAFETY: buffer local de 8 bytes.
        unsafe { host_strerror(2, buffer.as_mut_ptr(), buffer.len()) };
        // SAFETY: copiar termina o texto em NUL dentro do buffer.
        let texto = unsafe { CStr::from_ptr(buffer.as_ptr()) };
        assert_eq!(texto.to_str(), Ok("No such"));
    }

    #[test]
    fn interface_em_c_traduz_e_devolve_o_erro() {
        let mut valor = 0;
        // SAFETY: ponteiro para variável local.
        let erro =
            unsafe { host_constante_para_hospedeiro(Categoria::Familia as u32, 10, &mut valor) };
        assert_eq!((erro, valor), (0, libc::AF_INET6));
        // SAFETY: ponteiro para variável local.
        let erro =
            unsafe { host_constante_para_hospedeiro(Categoria::Familia as u32, 16, &mut valor) };
        assert_eq!(erro, libc::EAFNOSUPPORT);
        // SAFETY: string literal terminada em NUL e ponteiro para variável local.
        assert!(unsafe { host_constante_android(c"EAI_SYSTEM".as_ptr(), &mut valor) });
        assert_eq!(valor, 11);
    }
}
