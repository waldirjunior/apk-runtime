// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os arquivos no Linux: o caminho de um descritor via `/proc/self/fd`, o `stat` e o `statvfs`.

use std::ffi::CStr;
use std::path::PathBuf;

use super::super::{Resultado, conferir, erro, ultimo_erro};
pub use super::posix::*;
use super::{Estado, Volume};
use crate::constantes;
use crate::exportacoes_da_libc as fachada;

/// O caminho do que o descritor tem aberto.
pub fn caminho_do_descritor(descritor: i32) -> Resultado<PathBuf> {
    if descritor < 0 {
        return Err(erro::EBADF);
    }
    // SAFETY: confere se o descritor está aberto antes de ler `/proc/self/fd`, para devolver EBADF
    // em vez de ENOENT quando ele não existe.
    if unsafe { libc::fcntl(descritor, libc::F_GETFD) } == -1 {
        return Err(ultimo_erro());
    }
    std::fs::read_link(format!("/proc/self/fd/{descritor}")).map_err(|e| {
        e.raw_os_error()
            .map(constantes::errno_para_android)
            .unwrap_or(erro::EIO)
    })
}

pub fn estado_do_android(estado: &libc::stat) -> Estado {
    Estado {
        aparelho: estado.st_dev,
        inode: estado.st_ino,
        modo: estado.st_mode,
        links: u32::try_from(estado.st_nlink).unwrap_or(u32::MAX),
        uid: estado.st_uid,
        gid: estado.st_gid,
        aparelho_especial: estado.st_rdev,
        tamanho: estado.st_size,
        bloco: i32::try_from(estado.st_blksize).unwrap_or(i32::MAX),
        blocos: estado.st_blocks,
        acesso: (estado.st_atime, estado.st_atime_nsec),
        modificacao: (estado.st_mtime, estado.st_mtime_nsec),
        mudanca: (estado.st_ctime, estado.st_ctime_nsec),
    }
}

pub fn volume(caminho: &CStr) -> Resultado<Volume> {
    let mut volume = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: o caminho é uma string C, e a saída é a estrutura local.
    conferir(unsafe { fachada::host_libc_statvfs(caminho.as_ptr(), volume.as_mut_ptr()) })?;
    // SAFETY: a chamada preencheu a estrutura.
    let volume = unsafe { volume.assume_init() };
    let bloco = if volume.f_frsize != 0 {
        volume.f_frsize
    } else {
        volume.f_bsize
    };
    Ok(Volume {
        bloco,
        blocos: volume.f_blocks,
        livres: volume.f_bfree,
        disponiveis: volume.f_bavail,
        arquivos: volume.f_files,
        arquivos_livres: volume.f_ffree,
        id: volume.f_fsid,
        so_leitura: volume.f_flag & libc::ST_RDONLY != 0,
        sem_setuid: volume.f_flag & libc::ST_NOSUID != 0,
        maior_nome: volume.f_namemax,
    })
}
