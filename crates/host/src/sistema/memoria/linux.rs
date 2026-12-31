// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A memória do processo no Linux: `madvise`, mapa via `/proc/self/maps` e leitura segura via
//! `process_vm_readv`.

use std::ffi::c_void;

use super::super::{Resultado, conferir, erro};
pub use super::posix::*;
use super::{Conselho, Regiao};

/// # Safety
/// Com `Livre`, o conteúdo da faixa não é mais usado.
pub unsafe fn aconselhar(endereco: usize, tamanho: usize, conselho: Conselho) -> Resultado<()> {
    let conselho = match conselho {
        Conselho::Normal => libc::MADV_NORMAL,
        Conselho::Aleatorio => libc::MADV_RANDOM,
        Conselho::Sequencial => libc::MADV_SEQUENTIAL,
        Conselho::VaiPrecisar => libc::MADV_WILLNEED,
        Conselho::Livre => libc::MADV_FREE,
    };
    // SAFETY: pelo contrato da função.
    conferir(unsafe { libc::madvise(endereco as *mut c_void, tamanho, conselho) }).map(drop)
}

/// A região que contém o endereço, ou a primeira depois dele, lida de `/proc/self/maps`.
pub fn regiao(endereco: usize) -> Option<Regiao> {
    let mapa = std::fs::read_to_string("/proc/self/maps").ok()?;
    for linha in mapa.lines() {
        let mut partes = linha.split_ascii_whitespace();
        let (inicio_hex, fim_hex) = partes.next()?.split_once('-')?;
        let inicio = usize::from_str_radix(inicio_hex, 16).ok()?;
        let fim = usize::from_str_radix(fim_hex, 16).ok()?;
        if fim <= endereco {
            continue;
        }
        let permissoes = partes.next()?.as_bytes();
        if permissoes.len() < 4 {
            return None;
        }
        let _deslocamento = partes.next()?;
        let _aparelho = partes.next()?;
        let inode: u64 = partes.next()?.parse().ok()?;
        let caminho = partes.next().unwrap_or("");
        let mut protecao = 0;
        if permissoes[0] == b'r' {
            protecao |= libc::PROT_READ;
        }
        if permissoes[1] == b'w' {
            protecao |= libc::PROT_WRITE;
        }
        if permissoes[2] == b'x' {
            protecao |= libc::PROT_EXEC;
        }
        let privada = permissoes[3] == b'p';
        let anonima = privada
            && inode == 0
            && (caminho.is_empty()
                || caminho == "[heap]"
                || caminho == "[stack]"
                || caminho.starts_with("[anon:"));
        return Some(Regiao {
            inicio,
            fim,
            protecao,
            anonima,
        });
    }
    None
}

/// Copia a memória do próprio processo em `origem` para `destino` sem derrubar o processo se ela
/// não puder ser lida.
pub fn ler(origem: usize, destino: &mut [u8]) -> Resultado<()> {
    if destino.is_empty() {
        return Ok(());
    }
    let local = libc::iovec {
        iov_base: destino.as_mut_ptr().cast(),
        iov_len: destino.len(),
    };
    let remoto = libc::iovec {
        iov_base: origem as *mut c_void,
        iov_len: destino.len(),
    };
    // SAFETY: `local` aponta para `destino` (gravável); o kernel valida `remoto` no próprio
    // processo e devolve erro em vez de gerar `SIGSEGV`.
    let lidos = unsafe { libc::process_vm_readv(libc::getpid(), &local, 1, &remoto, 1, 0) };
    if lidos == destino.len() as isize {
        Ok(())
    } else {
        Err(erro::EFAULT)
    }
}
