// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A troca de duas pastas e o que protege um item do disco contra o próprio dono, no macOS: as marcas, a lista de acesso e as
//! permissões.

use std::ffi::{CString, c_char, c_int, c_uint, c_void};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

// De <sys/fcntl.h> e <sys/acl.h>.
const AT_FDCWD: c_int = -2;
const AT_SYMLINK_NOFOLLOW: c_int = 0x20;
const ACL_TYPE_EXTENDED: c_int = 0x100;
// De <sys/unistd.h>: o access também responde se dá para apagar.
const DELETE_OK: c_int = 1 << 12;

unsafe extern "C" {
    fn lchflags(caminho: *const c_char, marcas: c_uint) -> c_int;
    fn fchmodat(pasta: c_int, caminho: *const c_char, modo: u16, como: c_int) -> c_int;
    fn acl_init(entradas: c_int) -> *mut c_void;
    fn acl_set_link_np(caminho: *const c_char, tipo: c_int, lista: *mut c_void) -> c_int;
    fn acl_free(lista: *mut c_void) -> c_int;
}

/// Tira do item o que impede o dono de apagá-lo. Se não der, é a remoção que diz o erro.
pub fn liberar(caminho: &Path, pasta: bool) {
    let Ok(caminho) = CString::new(caminho.as_os_str().as_bytes()) else {
        return;
    };
    // SAFETY: o caminho vale durante as chamadas, nenhuma segue um link, e a lista de acesso, que é vazia,
    // é solta uma vez, depois do uso.
    unsafe {
        lchflags(caminho.as_ptr(), 0);
        let vazia = acl_init(0);
        if !vazia.is_null() {
            acl_set_link_np(caminho.as_ptr(), ACL_TYPE_EXTENDED, vazia);
            acl_free(vazia);
        }
        if pasta {
            fchmodat(AT_FDCWD, caminho.as_ptr(), 0o700, AT_SYMLINK_NOFOLLOW);
        }
    }
}

pub fn conferir_que_sai(caminho: &Path) -> io::Result<()> {
    let caminho = CString::new(caminho.as_os_str().as_bytes())?;
    // SAFETY: o caminho termina em NUL.
    let sai =
        unsafe { libc::faccessat(AT_FDCWD, caminho.as_ptr(), DELETE_OK, AT_SYMLINK_NOFOLLOW) };
    match sai {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

pub fn ligar(alvo: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(alvo, link)
}

pub fn trocar(uma: &Path, outra: &Path) -> io::Result<()> {
    let uma = CString::new(uma.as_os_str().as_bytes())?;
    let outra = CString::new(outra.as_os_str().as_bytes())?;
    // SAFETY: os dois caminhos terminam em NUL.
    let trocado = unsafe { libc::renamex_np(uma.as_ptr(), outra.as_ptr(), libc::RENAME_SWAP) };
    match trocado {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}
