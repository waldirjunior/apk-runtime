// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C do estado da rede (`include/host/rede.h`), para o serviço `connectivity`.

use std::ffi::{CStr, c_char};

use crate::rede::{self, Endereco, Rede, Transporte};

/// O de `include/host/rede.h`, em que cabe o `IFNAMSIZ` do macOS e do Linux.
const TAMANHO_DO_NOME: usize = 16;
const TAMANHO_DOS_ENDERECOS: usize = 1024;

/// `host_rede`.
#[repr(C)]
pub struct RedeEmC {
    versao: u64,
    numero: u32,
    ha_rede: bool,
    tarifada: bool,
    transporte: i32,
    interface: [c_char; TAMANHO_DO_NOME],
    enderecos: [c_char; TAMANHO_DOS_ENDERECOS],
}

/// Escreve o texto e o NUL do fim, com o que couber.
fn escrever(saida: &mut [c_char], texto: &str) {
    let cabem = saida.len() - 1;
    let bytes = texto.bytes().take(cabem).chain([0]);
    for (letra, byte) in saida.iter_mut().zip(bytes) {
        *letra = byte as c_char;
    }
}

/// # Safety
/// O texto termina em NUL.
unsafe fn ler(texto: &[c_char]) -> String {
    // SAFETY: pelo contrato da função.
    let texto = unsafe { CStr::from_ptr(texto.as_ptr()) };
    texto.to_string_lossy().into_owned()
}

/// Os endereços como o Android os escreve, só os que cabem inteiros.
fn em_texto(enderecos: &[Endereco]) -> String {
    let mut texto = String::new();
    for endereco in enderecos {
        let item = format!("{}/{}", endereco.ip, endereco.prefixo);
        if texto.len() + 1 + item.len() < TAMANHO_DOS_ENDERECOS {
            texto.extend([if texto.is_empty() { "" } else { " " }, &item]);
        }
    }
    texto
}

fn de_texto(texto: &str) -> Vec<Endereco> {
    let mut enderecos: Vec<Endereco> = texto
        .split_whitespace()
        .filter_map(|item| {
            let (ip, prefixo) = item.split_once('/')?;
            Some(Endereco {
                ip: ip.parse().ok()?,
                prefixo: prefixo.parse().ok()?,
            })
        })
        .collect();
    enderecos.sort();
    enderecos
}

/// # Safety
/// `saida` aponta para um `host_rede` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_rede_esperar(versao: u64, saida: *mut RedeEmC) {
    let situacao = rede::esperar_mudanca(versao);
    let mut em_c = RedeEmC {
        versao: situacao.versao,
        numero: situacao.numero,
        ha_rede: situacao.rede.is_some(),
        tarifada: false,
        transporte: Transporte::Cabo as i32,
        interface: [0; TAMANHO_DO_NOME],
        enderecos: [0; TAMANHO_DOS_ENDERECOS],
    };
    if let Some(rede) = situacao.rede {
        em_c.tarifada = rede.tarifada;
        em_c.transporte = rede.transporte as i32;
        escrever(&mut em_c.interface, &rede.interface);
        escrever(&mut em_c.enderecos, &em_texto(&rede.enderecos));
    }
    // SAFETY: pelo contrato da função.
    unsafe { saida.write(em_c) };
}

/// # Safety
/// `rede` é nulo ou aponta para um `host_rede` válido, com os textos terminados em NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_rede_sintetizar(rede: *const RedeEmC) -> bool {
    // SAFETY: pelo contrato da função.
    let rede = unsafe { rede.as_ref() }.map(|r| Rede {
        // SAFETY: idem.
        interface: unsafe { ler(&r.interface) },
        transporte: match r.transporte {
            0 => Transporte::WiFi,
            1 => Transporte::Celular,
            _ => Transporte::Cabo,
        },
        tarifada: r.tarifada,
        // SAFETY: idem.
        enderecos: de_texto(&unsafe { ler(&r.enderecos) }),
        roteadores: Vec::new(),
    });
    rede::sintetizar(rede)
}

#[unsafe(no_mangle)]
pub extern "C" fn host_rede_negar_internet() {
    rede::negar_internet();
}
