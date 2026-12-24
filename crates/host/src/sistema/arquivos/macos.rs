// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os arquivos no macOS: o caminho de um descritor, o `stat` e o `statfs`.

use std::ffi::{CStr, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use super::super::{Resultado, conferir, erro};
pub use super::posix::*;
use super::{Estado, Volume};
use crate::exportacoes_da_libc as fachada;

/// O caminho do que o descritor tem aberto.
pub fn caminho_do_descritor(descritor: i32) -> Resultado<PathBuf> {
    let mut caminho = [0u8; libc::PATH_MAX as usize];
    // SAFETY: F_GETPATH grava até PATH_MAX bytes no buffer.
    conferir(unsafe { libc::fcntl(descritor, libc::F_GETPATH, caminho.as_mut_ptr()) })?;
    let caminho = CStr::from_bytes_until_nul(&caminho).map_err(|_| erro::EIO)?;
    Ok(Path::new(OsStr::from_bytes(caminho.to_bytes())).to_owned())
}

/// O número de aparelho do macOS (8 bits de maior, 24 de menor) no formato de 64 bits do Linux.
fn aparelho(hospedeiro: libc::dev_t) -> u64 {
    let maior = u64::from((hospedeiro as u32) >> 24);
    let menor = u64::from(hospedeiro as u32 & 0xFF_FFFF);
    (maior & 0xFFFF_F000) << 32 | (maior & 0xFFF) << 8 | (menor & 0xFFFF_FF00) << 12 | menor & 0xFF
}

pub fn estado_do_android(estado: &libc::stat) -> Estado {
    Estado {
        aparelho: aparelho(estado.st_dev),
        inode: estado.st_ino,
        modo: u32::from(estado.st_mode),
        links: u32::from(estado.st_nlink),
        uid: estado.st_uid,
        gid: estado.st_gid,
        aparelho_especial: aparelho(estado.st_rdev),
        tamanho: estado.st_size,
        bloco: estado.st_blksize,
        blocos: estado.st_blocks,
        acesso: (estado.st_atime, estado.st_atime_nsec),
        modificacao: (estado.st_mtime, estado.st_mtime_nsec),
        mudanca: (estado.st_ctime, estado.st_ctime_nsec),
    }
}

pub fn volume(caminho: &CStr) -> Resultado<Volume> {
    let mut volume = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: o caminho é uma string C, e a saída é a estrutura local.
    conferir(unsafe { fachada::host_libc_statfs(caminho.as_ptr(), volume.as_mut_ptr()) })?;
    // SAFETY: a chamada preencheu a estrutura.
    let volume = unsafe { volume.assume_init() };
    // SAFETY: fsid_t são dois inteiros de 32 bits.
    let id: [u32; 2] = unsafe { std::mem::transmute(volume.f_fsid) };
    Ok(Volume {
        bloco: u64::from(volume.f_bsize),
        blocos: volume.f_blocks,
        livres: volume.f_bfree,
        disponiveis: volume.f_bavail,
        arquivos: volume.f_files,
        arquivos_livres: volume.f_ffree,
        id: u64::from(id[1]) << 32 | u64::from(id[0]),
        so_leitura: volume.f_flags & libc::MNT_RDONLY as u32 != 0,
        sem_setuid: volume.f_flags & libc::MNT_NOSUID as u32 != 0,
        maior_nome: 255,
    })
}
