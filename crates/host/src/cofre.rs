// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A chave mestra do cofre de chaves de um app (Degrau 5, D5.5; ADR 0030): 32 bytes aleatórios num
//! item do Keychain, cujo serviço é o identificador do Lançador. É lida antes de o processo trocar o
//! ambiente, porque o macOS acha o chaveiro do usuário pelo HOME, e antes de ele se fechar no sandbox,
//! que não alcança o Keychain. Fica aqui até o serviço do cofre a tirar.

use std::path::PathBuf;
use std::sync::Mutex;

#[cfg_attr(target_os = "macos", path = "cofre/macos.rs")]
#[cfg_attr(target_os = "linux", path = "cofre/linux.rs")]
#[cfg_attr(target_os = "windows", path = "cofre/windows.rs")]
mod do_sistema;

pub use do_sistema::{criar, criar_a_das_versoes, ler, ler_a_das_versoes};

pub const TAMANHO: usize = 32;
pub type Chave = [u8; TAMANHO];

/// O Keychain em que o item fica.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chaveiro {
    /// O padrão do usuário.
    DoUsuario,
    /// Um arquivo de chaveiro, para os testes.
    Arquivo(PathBuf),
}

static ABERTA: Mutex<Option<Result<Chave, String>>> = Mutex::new(None);

/// Guarda a chave lida, ou o motivo de não haver.
pub fn guardar(chave: Result<Chave, String>) {
    *ABERTA.lock().unwrap_or_else(|e| e.into_inner()) = Some(chave);
}

/// A chave guardada, que sai uma vez só. O motivo de não haver fica.
pub fn tirar() -> Result<Chave, String> {
    let mut aberta = ABERTA.lock().unwrap_or_else(|e| e.into_inner());
    let resposta = match &*aberta {
        Some(resposta) => resposta.clone(),
        None => return Err("o app não foi aberto pelo Lançador dele".to_owned()),
    };
    if let Some(Ok(guardada)) = &mut *aberta {
        apagar(guardada);
        *aberta = Some(Err("a chave mestra já saiu".to_owned()));
    }
    resposta
}

/// Zera a chave, de um jeito que o compilador não tira por ela não ser lida depois.
pub fn apagar(chave: &mut Chave) {
    for byte in chave {
        // SAFETY: a referência é válida e exclusiva.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_chave_sai_uma_vez_e_a_falta_dela_tem_sempre_o_mesmo_motivo() {
        assert!(tirar().unwrap_err().contains("Lançador"));
        guardar(Ok([7; TAMANHO]));
        assert_eq!(tirar(), Ok([7; TAMANHO]));
        assert_eq!(tirar(), Err("a chave mestra já saiu".to_owned()));
        guardar(Err("motivo".to_owned()));
        assert_eq!(tirar(), Err("motivo".to_owned()));
        assert_eq!(tirar(), Err("motivo".to_owned()));
    }

    #[test]
    fn a_chave_apagada_fica_zerada() {
        let mut chave = [7; TAMANHO];
        apagar(&mut chave);
        assert_eq!(chave, [0; TAMANHO]);
    }
}
