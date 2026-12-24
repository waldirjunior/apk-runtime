// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O carregador do sistema no POSIX.

use std::ffi::{CStr, CString, OsStr, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Carrega a biblioteca, que fica até o fim do processo, e devolve o endereço de uma função dela.
pub fn funcao(biblioteca: &Path, nome: &CStr) -> Result<*const c_void, String> {
    let falha = || {
        // SAFETY: dlerror devolve nulo ou um texto válido até a próxima chamada da família dl.
        let motivo = unsafe { libc::dlerror() };
        if motivo.is_null() {
            return format!("{}: não carregou", biblioteca.display());
        }
        // SAFETY: não nulo, terminado em NUL.
        unsafe { CStr::from_ptr(motivo) }
            .to_string_lossy()
            .into_owned()
    };
    let caminho = CString::new(biblioteca.as_os_str().as_bytes())
        .map_err(|_| "NUL no caminho do Runtime".to_owned())?;
    // SAFETY: os textos terminam em NUL; a biblioteca fica carregada até o fim do processo.
    let funcao: *const c_void = unsafe {
        let carregada = libc::dlopen(caminho.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
        if carregada.is_null() {
            return Err(falha());
        }
        libc::dlsym(carregada, nome.as_ptr())
    };
    if funcao.is_null() {
        return Err(falha());
    }
    Ok(funcao)
}

/// O arquivo da biblioteca que tem o endereço, sem link no caminho.
pub fn arquivo_de(endereco: *const c_void) -> Option<PathBuf> {
    let mut onde = std::mem::MaybeUninit::<libc::Dl_info>::uninit();
    // SAFETY: a função só compara o endereço com os das bibliotecas, e `onde` é gravável.
    if unsafe { libc::dladdr(endereco, onde.as_mut_ptr()) } == 0 {
        return None;
    }
    // SAFETY: a chamada acima deu certo e preencheu `onde`, com um texto que vive com a biblioteca.
    let nome = unsafe { CStr::from_ptr(onde.assume_init().dli_fname) };
    Path::new(OsStr::from_bytes(nome.to_bytes()))
        .canonicalize()
        .ok()
}
