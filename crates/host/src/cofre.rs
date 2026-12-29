// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A chave mestra do cofre de chaves de um app (Degrau 5, D5.5; ADR 0030): 32 bytes aleatórios num
//! item do Keychain, cujo serviço é o identificador do Lançador. É lida antes de o processo trocar o
//! ambiente, porque o macOS acha o chaveiro do usuário pelo HOME, e antes de ele se fechar no sandbox,
//! que não alcança o Keychain. Fica aqui até o serviço do cofre a tirar.

use std::fmt;
use std::mem;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::Mutex;

#[cfg_attr(target_os = "macos", path = "cofre/macos.rs")]
#[cfg_attr(target_os = "linux", path = "cofre/linux.rs")]
#[cfg_attr(target_os = "windows", path = "cofre/windows.rs")]
mod do_sistema;

pub use do_sistema::{criar, criar_a_das_versoes, ler, ler_a_das_versoes};

pub const TAMANHO: usize = 32;

/// Os 32 bytes de uma chave. Passar a chave adiante não os copia, porque eles ficam num lugar só, que é zerado
/// quando ela é solta. O que isto não alcança: as cópias que o sistema faz, dentro do processo ou no serviço do
/// chaveiro, e as dos registradores e da pilha de quem usa os bytes.
pub struct Chave(Box<Bytes>);

struct Bytes([u8; TAMANHO]);

impl Drop for Bytes {
    fn drop(&mut self) {
        zerar(&mut self.0);
    }
}

impl Chave {
    /// A chave que `escrever` põe no lugar dela, sem passar por outro.
    fn com<E>(escrever: impl FnOnce(&mut [u8; TAMANHO]) -> Result<(), E>) -> Result<Chave, E> {
        let mut chave = Chave(Box::new(Bytes([0; TAMANHO])));
        escrever(&mut chave.0.0)?;
        Ok(chave)
    }

    /// Nada se não são 32 bytes.
    fn de(bytes: &[u8]) -> Option<Chave> {
        let copiar = |lugar: &mut [u8; TAMANHO]| {
            let bytes = <&[u8; TAMANHO]>::try_from(bytes).map_err(|_| ())?;
            lugar.copy_from_slice(bytes);
            Ok(())
        };
        Chave::com::<()>(copiar).ok()
    }
}

impl Deref for Chave {
    type Target = [u8; TAMANHO];

    fn deref(&self) -> &[u8; TAMANHO] {
        &self.0.0
    }
}

/// Sem os bytes, para nenhuma mensagem os levar.
impl fmt::Debug for Chave {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Chave")
    }
}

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
    match &mut *aberta {
        Some(Err(motivo)) => Err(motivo.clone()),
        Some(guardada) => mem::replace(guardada, Err("a chave mestra já saiu".to_owned())),
        None => Err("o app não foi aberto pelo Lançador dele".to_owned()),
    }
}

/// Zera os bytes, de um jeito que o compilador não tira por eles não serem lidos depois.
pub(crate) fn zerar(bytes: &mut [u8]) {
    for byte in bytes {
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
        guardar(Ok(Chave::de(&[7; TAMANHO]).unwrap()));
        assert_eq!(*tirar().unwrap(), [7; TAMANHO]);
        assert_eq!(tirar().unwrap_err(), "a chave mestra já saiu");
        guardar(Err("motivo".to_owned()));
        assert_eq!(tirar().unwrap_err(), "motivo");
        assert_eq!(tirar().unwrap_err(), "motivo");
    }

    #[test]
    fn a_chave_solta_fica_zerada() {
        let mut bytes = mem::ManuallyDrop::new(Bytes([7; TAMANHO]));
        // SAFETY: solto uma vez só; o lugar dele continua a ser deste teste, e são só bytes.
        unsafe { mem::ManuallyDrop::drop(&mut bytes) };
        assert_eq!(bytes.0, [0; TAMANHO]);
    }

    #[test]
    fn a_chave_fica_num_lugar_so_e_nao_aparece_escrita() {
        let chave = Chave::de(&[7; TAMANHO]).unwrap();
        let lugar = chave.as_ptr();
        let passar = |chave: Chave| chave;
        let passada = passar(chave);
        assert_eq!(passada.as_ptr(), lugar);
        assert_eq!(format!("{passada:?}"), "Chave");
        assert!(Chave::de(&[7; TAMANHO - 1]).is_none());
    }
}
