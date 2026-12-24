// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A libc de fachada ([ADR 0012]): as funções da libc que recebem ou devolvem caminho, e as de
//! identidade, com a tradução da fachada. Cada imagem que o projeto compila liga o repasse de
//! `glue/libc/repasse.c`, que só chama estas; o `libhost` é a única imagem que chama a libc do
//! sistema para elas. Cada função se comporta como a da libc: a recusa da fachada volta como
//! `-1` (ou nulo) com o errno do hospedeiro (`EACCES`, `EROFS`, `ENOTDIR`, `ENAMETOOLONG`).
//!
//! [ADR 0012]: ../../../docs/adr/0012-caminhos-do-android-no-processo-inteiro.md

use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use libc::{DIR, FILE, mode_t, size_t, ssize_t, uid_t};

use crate::fachada::{self, Fachada, Modo, Recusa};
use crate::sistema::memoria;

fn definir_errno(erro: i32) {
    // SAFETY: __error devolve o errno da thread.
    unsafe { *libc::__error() = erro };
}

/// O caminho do hospedeiro do caminho do Android, ou `None` com o errno definido.
///
/// # Safety
/// `caminho` é nulo ou uma string C válida.
unsafe fn traduzir(caminho: *const c_char, modo: Modo) -> Option<CString> {
    if caminho.is_null() {
        definir_errno(libc::EFAULT);
        return None;
    }
    // SAFETY: pelo contrato da função.
    let texto = unsafe { CStr::from_ptr(caminho) };
    let Ok(android) = texto.to_str() else {
        definir_errno(libc::ENOENT);
        return None;
    };
    match fachada::do_processo().para_hospedeiro(android, modo) {
        Ok(hospedeiro) => CString::new(hospedeiro.as_os_str().as_bytes()).ok(),
        Err(recusa) => {
            definir_errno(recusa.errno());
            None
        }
    }
}

/// Grava `valor` com o NUL em `saida` (de `tamanho` bytes), ou num bloco novo de `malloc` se
/// `saida` for nulo, como `getcwd` e `realpath` fazem.
///
/// # Safety
/// `saida` é nulo ou gravável por `tamanho` bytes.
unsafe fn devolver_texto(valor: &[u8], saida: *mut c_char, tamanho: usize) -> *mut c_char {
    if saida.is_null() {
        let Ok(copia) = CString::new(valor) else {
            definir_errno(libc::EINVAL);
            return std::ptr::null_mut();
        };
        // SAFETY: strdup copia a string C para um bloco de malloc, que quem chama libera.
        return unsafe { libc::strdup(copia.as_ptr()) };
    }
    if valor.len() >= tamanho {
        definir_errno(libc::ERANGE);
        return std::ptr::null_mut();
    }
    // SAFETY: cabe, pela conferência acima e pelo contrato da função.
    unsafe {
        std::ptr::copy_nonoverlapping(valor.as_ptr(), saida.cast::<u8>(), valor.len());
        *saida.add(valor.len()) = 0;
    }
    saida
}

fn modo_de_abertura(flags: c_int) -> Modo {
    let escrita =
        flags & libc::O_ACCMODE != libc::O_RDONLY || flags & (libc::O_CREAT | libc::O_TRUNC) != 0;
    Modo {
        escrita,
        segue_link: flags & libc::O_NOFOLLOW == 0,
        so_atributos: false,
    }
}

fn modo_de_fopen(modo: *const c_char) -> Modo {
    if modo.is_null() {
        return Modo::LEITURA;
    }
    // SAFETY: o modo de fopen é uma string C.
    let texto = unsafe { CStr::from_ptr(modo) }.to_bytes();
    Modo {
        escrita: texto.iter().any(|c| b"wa+".contains(c)),
        segue_link: true,
        so_atributos: false,
    }
}

/// Dono e grupo do Android no `stat`: o usuário do hospedeiro é o app.
fn traduzir_dono(estado: &mut libc::stat) {
    let fachada = fachada::do_processo();
    estado.st_uid = fachada.uid_para_android(estado.st_uid);
    estado.st_gid = gid_para_android(fachada, estado.st_gid);
}

/// O modo de uma pasta do Android acima das raízes: o app só passa por ela.
const MODO_DE_PASSAGEM: mode_t = libc::S_IFDIR | 0o711;

/// A pasta do hospedeiro de uma raiz abaixo de uma pasta do Android que fica acima das raízes e não
/// existe no hospedeiro; `None` se o caminho não é uma.
///
/// # Safety
/// `caminho` é nulo ou uma string C válida.
unsafe fn raiz_abaixo(caminho: *const c_char) -> Option<CString> {
    if caminho.is_null() {
        return None;
    }
    // SAFETY: pelo contrato da função.
    let texto = unsafe { CStr::from_ptr(caminho) }.to_str().ok()?;
    let pasta = fachada::do_processo().raiz_abaixo(texto)?;
    CString::new(pasta.as_os_str().as_bytes()).ok()
}

/// O `stat` de uma pasta acima das raízes: do root e sem datas; `None` se o caminho não é uma.
///
/// # Safety
/// `caminho` é nulo ou uma string C válida.
unsafe fn estado_acima_das_raizes(caminho: *const c_char) -> Option<libc::stat> {
    // SAFETY: pelo contrato da função.
    unsafe { raiz_abaixo(caminho) }.map(|_| {
        // SAFETY: stat só tem números, e zero vale para todos.
        let mut estado: libc::stat = unsafe { std::mem::zeroed() };
        estado.st_mode = MODO_DE_PASSAGEM;
        estado.st_nlink = 2;
        estado.st_blksize = 4096;
        estado
    })
}

fn gid_para_android(fachada: &Fachada, gid: libc::gid_t) -> libc::gid_t {
    // SAFETY: getgid não tem pré-condição.
    if gid == unsafe { libc::getgid() } {
        fachada.uid()
    } else {
        gid
    }
}

macro_rules! com_caminho {
    ($caminho:expr, $modo:expr, $falha:expr, |$h:ident| $corpo:expr) => {{
        // SAFETY: o caminho vem de quem chama a função da libc, que o garante válido.
        match unsafe { traduzir($caminho, $modo) } {
            Some($h) => $corpo,
            None => $falha,
        }
    }};
}

/// # Safety
/// Como `open(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_open(
    caminho: *const c_char,
    flags: c_int,
    modo: c_int,
) -> c_int {
    // SAFETY: como open(2), com o caminho traduzido.
    com_caminho!(caminho, modo_de_abertura(flags), -1, |h| unsafe {
        libc::open(h.as_ptr(), flags, modo)
    })
}

/// # Safety
/// Como `creat(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_creat(caminho: *const c_char, modo: mode_t) -> c_int {
    // SAFETY: como creat(2), com o caminho traduzido.
    com_caminho!(caminho, Modo::ESCRITA, -1, |h| unsafe {
        libc::creat(h.as_ptr(), modo)
    })
}

/// # Safety
/// Como `fopen(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_fopen(caminho: *const c_char, modo: *const c_char) -> *mut FILE {
    let ponteiro = std::ptr::null_mut();
    // SAFETY: como fopen(3), com o caminho traduzido.
    com_caminho!(caminho, modo_de_fopen(modo), ponteiro, |h| unsafe {
        libc::fopen(h.as_ptr(), modo)
    })
}

/// # Safety
/// Como `freopen(3)`; caminho nulo só troca o modo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_freopen(
    caminho: *const c_char,
    modo: *const c_char,
    fluxo: *mut FILE,
) -> *mut FILE {
    if caminho.is_null() {
        // SAFETY: como freopen(3).
        return unsafe { libc::freopen(caminho, modo, fluxo) };
    }
    let ponteiro = std::ptr::null_mut();
    // SAFETY: como freopen(3), com o caminho traduzido.
    com_caminho!(caminho, modo_de_fopen(modo), ponteiro, |h| unsafe {
        libc::freopen(h.as_ptr(), modo, fluxo)
    })
}

/// # Safety
/// Como `stat(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_stat(caminho: *const c_char, estado: *mut libc::stat) -> c_int {
    // SAFETY: como stat(2).
    if let Some(acima) = unsafe { estado_acima_das_raizes(caminho) } {
        // SAFETY: como stat(2), o estado é gravável.
        unsafe { *estado = acima };
        return 0;
    }
    com_caminho!(caminho, Modo::LEITURA, -1, |h| {
        // SAFETY: como stat(2), com o caminho traduzido.
        let resultado = unsafe { libc::stat(h.as_ptr(), estado) };
        if resultado == 0 {
            // SAFETY: stat preencheu o estado.
            traduzir_dono(unsafe { &mut *estado });
        }
        resultado
    })
}

/// # Safety
/// Como `lstat(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_lstat(caminho: *const c_char, estado: *mut libc::stat) -> c_int {
    // SAFETY: como lstat(2).
    if let Some(acima) = unsafe { estado_acima_das_raizes(caminho) } {
        // SAFETY: como lstat(2), o estado é gravável.
        unsafe { *estado = acima };
        return 0;
    }
    com_caminho!(caminho, Modo::LEITURA_SEM_SEGUIR, -1, |h| {
        // SAFETY: como lstat(2), com o caminho traduzido.
        let resultado = unsafe { libc::lstat(h.as_ptr(), estado) };
        if resultado == 0 {
            // SAFETY: lstat preencheu o estado.
            traduzir_dono(unsafe { &mut *estado });
        }
        resultado
    })
}

/// # Safety
/// Como `fstat(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_fstat(descritor: c_int, estado: *mut libc::stat) -> c_int {
    // SAFETY: como fstat(2).
    let resultado = unsafe { libc::fstat(descritor, estado) };
    if resultado == 0 {
        // SAFETY: fstat preencheu o estado.
        traduzir_dono(unsafe { &mut *estado });
    }
    resultado
}

/// # Safety
/// Como `access(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_access(caminho: *const c_char, modo: c_int) -> c_int {
    // SAFETY: como access(2).
    let acima = unsafe { raiz_abaixo(caminho) }.is_some();
    if acima && modo & (libc::R_OK | libc::W_OK) == 0 {
        return 0;
    }
    let acesso = if modo & libc::W_OK != 0 {
        Modo::ESCRITA
    } else {
        Modo::LEITURA
    };
    // SAFETY: como access(2), com o caminho traduzido.
    com_caminho!(caminho, acesso, -1, |h| unsafe {
        libc::access(h.as_ptr(), modo)
    })
}

macro_rules! de_um_caminho {
    ($nome:ident, $modo:expr, fn($($arg:ident: $tipo:ty),*) -> $retorno:ty = $falha:expr, $libc:path) => {
        /// # Safety
        /// Como a função de mesmo nome da libc.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $nome(caminho: *const c_char $(, $arg: $tipo)*) -> $retorno {
            // SAFETY: como a função da libc, com o caminho traduzido.
            com_caminho!(caminho, $modo, $falha, |h| unsafe { $libc(h.as_ptr() $(, $arg)*) })
        }
    };
}

de_um_caminho!(host_libc_mkdir, Modo::ESCRITA_SEM_SEGUIR, fn(modo: mode_t) -> c_int = -1, libc::mkdir);
de_um_caminho!(host_libc_rmdir, Modo::ESCRITA_SEM_SEGUIR, fn() -> c_int = -1, libc::rmdir);
de_um_caminho!(host_libc_unlink, Modo::ESCRITA_SEM_SEGUIR, fn() -> c_int = -1, libc::unlink);
de_um_caminho!(host_libc_remove, Modo::ESCRITA_SEM_SEGUIR, fn() -> c_int = -1, libc::remove);
de_um_caminho!(host_libc_chmod, Modo::ATRIBUTOS, fn(modo: mode_t) -> c_int = -1, libc::chmod);
de_um_caminho!(host_libc_truncate, Modo::ESCRITA, fn(tamanho: libc::off_t) -> c_int = -1, libc::truncate);
de_um_caminho!(host_libc_utimes, Modo::ATRIBUTOS, fn(tempos: *const libc::timeval) -> c_int = -1, libc::utimes);
de_um_caminho!(host_libc_mkfifo, Modo::ESCRITA_SEM_SEGUIR, fn(modo: mode_t) -> c_int = -1, libc::mkfifo);
de_um_caminho!(host_libc_mknod, Modo::ESCRITA_SEM_SEGUIR, fn(modo: mode_t, aparelho: libc::dev_t) -> c_int = -1, libc::mknod);
de_um_caminho!(host_libc_pathconf, Modo::LEITURA, fn(nome: c_int) -> libc::c_long = -1, libc::pathconf);
de_um_caminho!(host_libc_opendir, Modo::LEITURA, fn() -> *mut DIR = std::ptr::null_mut(), libc::opendir);
de_um_caminho!(
    host_libc_getxattr, Modo::LEITURA,
    fn(nome: *const c_char, valor: *mut c_void, tamanho: size_t, posicao: u32, opcoes: c_int) -> ssize_t = -1,
    libc::getxattr
);
de_um_caminho!(
    host_libc_setxattr, Modo::ATRIBUTOS,
    fn(nome: *const c_char, valor: *const c_void, tamanho: size_t, posicao: u32, opcoes: c_int) -> c_int = -1,
    libc::setxattr
);
de_um_caminho!(
    host_libc_listxattr, Modo::LEITURA,
    fn(nomes: *mut c_char, tamanho: size_t, opcoes: c_int) -> ssize_t = -1,
    libc::listxattr
);
de_um_caminho!(host_libc_removexattr, Modo::ATRIBUTOS, fn(nome: *const c_char, opcoes: c_int) -> c_int = -1, libc::removexattr);

/// O volume de um caminho; o de uma pasta acima das raízes é o da raiz abaixo dela.
macro_rules! do_volume {
    ($nome:ident, $estado:ty, $libc:path) => {
        /// # Safety
        /// Como a função de mesmo nome da libc.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $nome(caminho: *const c_char, estado: *mut $estado) -> c_int {
            // SAFETY: como a função da libc.
            if let Some(abaixo) = unsafe { raiz_abaixo(caminho) } {
                // SAFETY: como a função da libc, com a pasta da raiz.
                return unsafe { $libc(abaixo.as_ptr(), estado) };
            }
            // SAFETY: como a função da libc, com o caminho traduzido.
            com_caminho!(caminho, Modo::LEITURA, -1, |h| unsafe {
                $libc(h.as_ptr(), estado)
            })
        }
    };
}

do_volume!(host_libc_statfs, libc::statfs, libc::statfs);
do_volume!(host_libc_statvfs, libc::statvfs, libc::statvfs);

/// # Safety
/// Como `chown(2)`; o uid do app vira o usuário do hospedeiro.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_chown(
    caminho: *const c_char,
    uid: uid_t,
    gid: libc::gid_t,
) -> c_int {
    let (uid, gid) = dono_do_hospedeiro(uid, gid);
    // SAFETY: como chown(2), com o caminho traduzido.
    com_caminho!(caminho, Modo::ATRIBUTOS, -1, |h| unsafe {
        libc::chown(h.as_ptr(), uid, gid)
    })
}

/// # Safety
/// Como `lchown(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_lchown(
    caminho: *const c_char,
    uid: uid_t,
    gid: libc::gid_t,
) -> c_int {
    let (uid, gid) = dono_do_hospedeiro(uid, gid);
    // SAFETY: como lchown(2), com o caminho traduzido.
    com_caminho!(caminho, Modo::ATRIBUTOS_SEM_SEGUIR, -1, |h| unsafe {
        libc::lchown(h.as_ptr(), uid, gid)
    })
}

/// # Safety
/// Como `fchown(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_fchown(descritor: c_int, uid: uid_t, gid: libc::gid_t) -> c_int {
    let (uid, gid) = dono_do_hospedeiro(uid, gid);
    // SAFETY: como fchown(2).
    unsafe { libc::fchown(descritor, uid, gid) }
}

fn dono_do_hospedeiro(uid: uid_t, gid: libc::gid_t) -> (uid_t, libc::gid_t) {
    let fachada = fachada::do_processo();
    let uid = if uid == uid_t::MAX {
        uid
    } else {
        fachada.uid_para_hospedeiro(uid)
    };
    let gid = if gid == libc::gid_t::MAX {
        gid
    } else {
        fachada.gid_para_hospedeiro(gid)
    };
    (uid, gid)
}

macro_rules! de_dois_caminhos {
    ($nome:ident, $primeiro:expr, $libc:path) => {
        /// # Safety
        /// Como a função de mesmo nome da libc.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $nome(origem: *const c_char, destino: *const c_char) -> c_int {
            com_caminho!(origem, $primeiro, -1, |o| {
                // SAFETY: como a função da libc, com os dois caminhos traduzidos.
                com_caminho!(destino, Modo::ESCRITA_SEM_SEGUIR, -1, |d| unsafe {
                    $libc(o.as_ptr(), d.as_ptr())
                })
            })
        }
    };
}

de_dois_caminhos!(host_libc_rename, Modo::ESCRITA_SEM_SEGUIR, libc::rename);
de_dois_caminhos!(host_libc_link, Modo::LEITURA_SEM_SEGUIR, libc::link);

/// O alvo de um link simbólico é texto guardado no link: o relativo fica como está e é resolvido
/// depois, dentro da pasta do link; o absoluto é um caminho do Android, guardado como o do
/// hospedeiro.
///
/// # Safety
/// Como `symlink(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_symlink(alvo: *const c_char, link: *const c_char) -> c_int {
    if alvo.is_null() {
        definir_errno(libc::EFAULT);
        return -1;
    }
    // SAFETY: o alvo é uma string C, pelo contrato da função.
    let absoluto = unsafe { *alvo } == b'/' as c_char;
    com_caminho!(link, Modo::ESCRITA_SEM_SEGUIR, -1, |l| {
        if absoluto {
            // SAFETY: como symlink(2), com os dois caminhos traduzidos.
            com_caminho!(alvo, Modo::LEITURA_SEM_SEGUIR, -1, |a| unsafe {
                libc::symlink(a.as_ptr(), l.as_ptr())
            })
        } else {
            // SAFETY: como symlink(2), com o link traduzido.
            unsafe { libc::symlink(alvo, l.as_ptr()) }
        }
    })
}

/// O alvo absoluto volta como caminho do Android; fora das raízes, `EACCES`.
///
/// # Safety
/// Como `readlink(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_readlink(
    caminho: *const c_char,
    saida: *mut c_char,
    tamanho: size_t,
) -> ssize_t {
    com_caminho!(caminho, Modo::LEITURA_SEM_SEGUIR, -1, |h| {
        let mut alvo = vec![0u8; libc::PATH_MAX as usize];
        // SAFETY: o buffer tem PATH_MAX bytes.
        let lido = unsafe { libc::readlink(h.as_ptr(), alvo.as_mut_ptr().cast(), alvo.len()) };
        if lido < 0 {
            return -1;
        }
        alvo.truncate(lido as usize);
        let texto = if alvo.first() == Some(&b'/') {
            match fachada::do_processo().para_android(Path::new(std::ffi::OsStr::from_bytes(&alvo)))
            {
                Some(android) => android.into_bytes(),
                None => {
                    definir_errno(libc::EACCES);
                    return -1;
                }
            }
        } else {
            alvo
        };
        // readlink trunca sem NUL.
        let copiado = texto.len().min(tamanho);
        // SAFETY: cabe, pelo mínimo acima e pelo contrato da função.
        unsafe { std::ptr::copy_nonoverlapping(texto.as_ptr(), saida.cast::<u8>(), copiado) };
        copiado as ssize_t
    })
}

/// # Safety
/// Como `realpath(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_realpath(
    caminho: *const c_char,
    saida: *mut c_char,
) -> *mut c_char {
    com_caminho!(caminho, Modo::LEITURA, std::ptr::null_mut(), |h| {
        let Ok(resolvido) = Path::new(std::ffi::OsStr::from_bytes(h.as_bytes())).canonicalize()
        else {
            // SAFETY: refaz a chamada da libc só para que o errno seja o dela.
            unsafe { libc::realpath(h.as_ptr(), std::ptr::null_mut()) };
            return std::ptr::null_mut();
        };
        match fachada::do_processo().para_android(&resolvido) {
            // SAFETY: saida é nula ou tem PATH_MAX bytes, como realpath exige.
            Some(android) => unsafe {
                devolver_texto(android.as_bytes(), saida, libc::PATH_MAX as usize)
            },
            None => {
                definir_errno(libc::EACCES);
                std::ptr::null_mut()
            }
        }
    })
}

/// O diretório de trabalho do Android, que começa em `/`.
///
/// # Safety
/// Como `getcwd(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_getcwd(saida: *mut c_char, tamanho: size_t) -> *mut c_char {
    let atual = fachada::do_processo().diretorio_atual();
    // SAFETY: pelo contrato da função.
    unsafe { devolver_texto(atual.as_bytes(), saida, tamanho) }
}

/// Muda o diretório de trabalho do Android; os caminhos relativos partem dele.
///
/// # Safety
/// Como `chdir(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_chdir(caminho: *const c_char) -> c_int {
    if caminho.is_null() {
        definir_errno(libc::EFAULT);
        return -1;
    }
    // SAFETY: pelo contrato da função.
    let Ok(android) = unsafe { CStr::from_ptr(caminho) }.to_str() else {
        definir_errno(libc::ENOENT);
        return -1;
    };
    match fachada::do_processo().mudar_de_diretorio(android) {
        Ok(()) => 0,
        Err(erro) => {
            definir_errno(erro);
            -1
        }
    }
}

/// O modelo é um caminho do Android terminado em `XXXXXX`; o nome escolhido volta nele.
///
/// # Safety
/// `modelo` é gravável e termina em `X`s.
unsafe fn com_modelo(modelo: *mut c_char, f: impl FnOnce(*mut c_char) -> bool) -> bool {
    com_caminho!(modelo, Modo::ESCRITA_SEM_SEGUIR, false, |h| {
        let mut hospedeiro = h.into_bytes_with_nul();
        if !f(hospedeiro.as_mut_ptr().cast()) {
            return false;
        }
        // SAFETY: o modelo é uma string C, pelo contrato da função.
        let texto = unsafe { CStr::from_ptr(modelo) }.to_bytes();
        let tamanho = texto.len();
        // Só os X do fim mudam; o caminho do hospedeiro termina no mesmo nome.
        let fim = hospedeiro.len() - 1;
        let sufixo = texto
            .iter()
            .rev()
            .take_while(|&&c| c == b'X')
            .count()
            .min(fim);
        // SAFETY: o sufixo cabe nos dois, pelo mínimo acima.
        unsafe {
            std::ptr::copy_nonoverlapping(
                hospedeiro[fim - sufixo..fim].as_ptr(),
                modelo.add(tamanho - sufixo).cast::<u8>(),
                sufixo,
            );
        }
        true
    })
}

/// # Safety
/// Como `mkstemp(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_mkstemp(modelo: *mut c_char) -> c_int {
    let mut descritor = -1;
    // SAFETY: como mkstemp(3), no modelo traduzido.
    unsafe {
        com_modelo(modelo, |h| {
            descritor = libc::mkstemp(h);
            descritor >= 0
        })
    };
    descritor
}

/// # Safety
/// Como `mkdtemp(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_mkdtemp(modelo: *mut c_char) -> *mut c_char {
    // SAFETY: como mkdtemp(3), no modelo traduzido.
    if unsafe { com_modelo(modelo, |h| !libc::mkdtemp(h).is_null()) } {
        modelo
    } else {
        std::ptr::null_mut()
    }
}

/// Arquivo temporário já apagado, na pasta de `TMPDIR` (caminho do Android), como no bionic.
///
/// # Safety
/// Como `tmpfile(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_tmpfile() -> *mut FILE {
    let pasta = std::env::var("TMPDIR").unwrap_or_else(|_| "/data/local/tmp".to_owned());
    let Ok(modelo) = CString::new(format!("{}/tmp.XXXXXX", pasta.trim_end_matches('/'))) else {
        definir_errno(libc::EINVAL);
        return std::ptr::null_mut();
    };
    let mut modelo = modelo.into_bytes_with_nul();
    // SAFETY: o modelo é gravável e termina em X.
    let descritor = unsafe { host_libc_mkstemp(modelo.as_mut_ptr().cast()) };
    if descritor < 0 {
        return std::ptr::null_mut();
    }
    // SAFETY: o modelo agora tem o nome criado; o arquivo fica só no descritor.
    unsafe { host_libc_unlink(modelo.as_ptr().cast()) };
    // SAFETY: o descritor é válido e passa ao FILE.
    let arquivo = unsafe { libc::fdopen(descritor, c"w+".as_ptr()) };
    if arquivo.is_null() {
        // SAFETY: o descritor ainda é nosso.
        unsafe { libc::close(descritor) };
    }
    arquivo
}

/// # Safety
/// Como `execv(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_execv(
    caminho: *const c_char,
    argv: *const *const c_char,
) -> c_int {
    // SAFETY: como execv(3), com o caminho traduzido.
    com_caminho!(caminho, Modo::LEITURA, -1, |h| unsafe {
        libc::execv(h.as_ptr(), argv)
    })
}

/// # Safety
/// Como `execve(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_execve(
    caminho: *const c_char,
    argv: *const *const c_char,
    envp: *const *const c_char,
) -> c_int {
    // SAFETY: como execve(2), com o caminho traduzido.
    com_caminho!(caminho, Modo::LEITURA, -1, |h| unsafe {
        libc::execve(h.as_ptr(), argv, envp)
    })
}

/// O programa sem `/` é procurado nas pastas do `PATH` do Android.
///
/// # Safety
/// Como `execvp(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_execvp(
    arquivo: *const c_char,
    argv: *const *const c_char,
) -> c_int {
    if arquivo.is_null() {
        definir_errno(libc::EFAULT);
        return -1;
    }
    // SAFETY: pelo contrato da função.
    let nome = unsafe { CStr::from_ptr(arquivo) }.to_bytes();
    if nome.contains(&b'/') {
        // SAFETY: pelo contrato da função.
        return unsafe { host_libc_execv(arquivo, argv) };
    }
    let pastas = std::env::var("PATH").unwrap_or_else(|_| "/system/bin".to_owned());
    for pasta in pastas.split(':').filter(|p| !p.is_empty()) {
        let Ok(candidato) = CString::new([pasta.as_bytes(), b"/", nome].concat()) else {
            continue;
        };
        // SAFETY: candidato é uma string C; execv só volta se falhar.
        unsafe { host_libc_execv(candidato.as_ptr(), argv) };
    }
    definir_errno(libc::ENOENT);
    -1
}

thread_local! {
    /// A mensagem do último `dlopen` que falhou nesta thread, para `dlerror`.
    static ERRO_DO_DLOPEN: RefCell<Option<CString>> = const { RefCell::new(None) };
    static ULTIMO_DLERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

/// O nome com `/` é traduzido; o nome sem `/` é procurado em `/system/lib64`, como no carregador
/// do Android, e depois pelo carregador do sistema; o com o prefixo de busca do carregador
/// (`@rpath/`, `@loader_path/`) vai direto a ele. O nome terminado em `.so`, que é o que o Android dá
/// às bibliotecas dele, também acha a do Runtime de mesmo nome terminada em `.dylib`. A falha deixa para `dlerror` a mensagem do
/// Android, com o caminho do Android: a do carregador do sistema lista as pastas do hospedeiro em
/// que procurou, e o nome que não está em `/system/lib64` nem é do sistema não foi achado.
///
/// # Safety
/// Como `dlopen(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_dlopen(caminho: *const c_char, modo: c_int) -> *mut c_void {
    if caminho.is_null() {
        // SAFETY: dlopen(NULL) devolve o programa principal.
        return unsafe { libc::dlopen(caminho, modo) };
    }
    // SAFETY: pelo contrato da função.
    let nome = unsafe { CStr::from_ptr(caminho) };
    let android = nome.to_string_lossy().into_owned();
    if nome.to_bytes().starts_with(b"@") {
        // Nome com o prefixo de busca do carregador (@rpath, @loader_path): o carregador do sistema
        // procura relativo a quem carrega.
        // SAFETY: como dlopen(3).
        return unsafe { libc::dlopen(caminho, modo) };
    }
    if !nome.to_bytes().contains(&b'/') {
        // Nome sem pasta: como o carregador do Android, procura em /system/lib64 (as bibliotecas do
        // Runtime); o que não está lá (as do sistema, como o libSystem) é do carregador do sistema.
        let na_pasta = format!("/system/lib64/{android}");
        let hospedeiro = fachada::do_processo().para_hospedeiro(&na_pasta, Modo::LEITURA);
        if let Ok(hospedeiro) = hospedeiro
            && let Some(hospedeiro) = arquivo_da_biblioteca(hospedeiro)
        {
            // SAFETY: como dlopen(3), com o caminho traduzido.
            return unsafe { libc::dlopen(hospedeiro.as_ptr(), modo) };
        }
        // SAFETY: como dlopen(3).
        let biblioteca = unsafe { libc::dlopen(caminho, modo) };
        if biblioteca.is_null() {
            return erro_do_dlopen(format!("dlopen failed: library \"{android}\" not found"));
        }
        return biblioteca;
    }
    // SAFETY: pelo contrato da função.
    let Some(hospedeiro) = (unsafe { traduzir(caminho, Modo::LEITURA) }) else {
        return erro_do_dlopen(format!("dlopen failed: library \"{android}\" not found"));
    };
    let hospedeiro = PathBuf::from(std::ffi::OsStr::from_bytes(hospedeiro.as_bytes()));
    let Some(hospedeiro) = arquivo_da_biblioteca(hospedeiro) else {
        return erro_do_dlopen(format!("dlopen failed: library \"{android}\" not found"));
    };
    // SAFETY: como dlopen(3), com o caminho traduzido.
    let biblioteca = unsafe { libc::dlopen(hospedeiro.as_ptr(), modo) };
    if biblioteca.is_null() {
        return erro_do_dlopen(format!("dlopen failed: \"{android}\" could not be loaded"));
    }
    biblioteca
}

/// O arquivo do hospedeiro de uma biblioteca pedida pelo nome do Android: ele mesmo, se existe, ou o
/// `.dylib` ao lado, para um nome `.so`.
fn arquivo_da_biblioteca(pedido: PathBuf) -> Option<CString> {
    let achado = if pedido.exists() {
        pedido
    } else if pedido.extension()? == "so" {
        Some(pedido.with_extension("dylib")).filter(|p| p.exists())?
    } else {
        return None;
    };
    CString::new(achado.into_os_string().into_encoded_bytes()).ok()
}

/// Guarda para `dlerror` a mensagem do Android de um `dlopen` que falhou.
fn erro_do_dlopen(mensagem: String) -> *mut c_void {
    ERRO_DO_DLOPEN.with(|e| *e.borrow_mut() = CString::new(mensagem).ok());
    std::ptr::null_mut()
}

/// # Safety
/// Como `dlerror(3)`: o texto vale até a próxima chamada na mesma thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_dlerror() -> *const c_char {
    let mensagem = ERRO_DO_DLOPEN.with(|e| e.borrow_mut().take()).or_else(|| {
        // SAFETY: dlerror devolve nulo ou um texto da thread.
        let original = unsafe { libc::dlerror() };
        if original.is_null() {
            return None;
        }
        // SAFETY: texto do dlerror.
        let texto = unsafe { CStr::from_ptr(original) }
            .to_string_lossy()
            .into_owned();
        CString::new(reescrever_caminhos(&texto)).ok()
    });
    ULTIMO_DLERROR.with(|u| {
        let mut ultimo = u.borrow_mut();
        *ultimo = mensagem;
        ultimo.as_ref().map_or(std::ptr::null(), |m| m.as_ptr())
    })
}

/// Troca, no texto do carregador do sistema, o caminho do hospedeiro de cada raiz pelo do
/// Android.
fn reescrever_caminhos(texto: &str) -> String {
    let mut resultado = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(inicio) = resto.find('/') {
        resultado.push_str(&resto[..inicio]);
        let fim = resto[inicio..]
            .find(|c: char| c == '\'' || c == '"' || c == ',' || c == ')' || c.is_whitespace())
            .map_or(resto.len(), |f| inicio + f);
        let caminho = &resto[inicio..fim];
        match fachada::do_processo().para_android(Path::new(caminho)) {
            Some(android) => resultado.push_str(&android),
            None => resultado.push_str(caminho),
        }
        resto = &resto[fim..];
    }
    resultado.push_str(resto);
    resultado
}

/// Os nomes de imagem que `dladdr` devolve, traduzidos uma vez e guardados até o fim do processo.
static NOMES_DE_IMAGEM: Mutex<Option<HashSet<&'static CStr>>> = Mutex::new(None);

/// O nome da imagem volta como caminho do Android (`/system/lib64/...`).
///
/// # Safety
/// Como `dladdr(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_dladdr(
    endereco: *const c_void,
    info: *mut libc::Dl_info,
) -> c_int {
    // SAFETY: como dladdr(3).
    let resultado = unsafe { libc::dladdr(endereco, info) };
    // SAFETY: com resultado diferente de zero, dladdr preencheu info.
    if resultado == 0 || unsafe { (*info).dli_fname }.is_null() {
        return resultado;
    }
    // SAFETY: dli_fname é uma string C do carregador.
    let nome = unsafe { CStr::from_ptr((*info).dli_fname) };
    let Some(android) = fachada::do_processo()
        .para_android(Path::new(std::ffi::OsStr::from_bytes(nome.to_bytes())))
    else {
        return resultado;
    };
    let Ok(android) = CString::new(android) else {
        return resultado;
    };
    let mut nomes = NOMES_DE_IMAGEM.lock().unwrap_or_else(|e| e.into_inner());
    let nomes = nomes.get_or_insert_with(HashSet::new);
    let guardado = match nomes.get(android.as_c_str()) {
        Some(guardado) => *guardado,
        None => {
            let guardado: &'static CStr = Box::leak(android.into_boxed_c_str());
            nomes.insert(guardado);
            guardado
        }
    };
    // SAFETY: info foi preenchido por dladdr; o nome guardado vive até o fim do processo.
    unsafe { (*info).dli_fname = guardado.as_ptr() };
    resultado
}

/// O caminho do hospedeiro de um caminho do Android, para o repasse de `std::filebuf::open`, que
/// chama a função original da libc++ com ele. Devolve 0 ou o errno do hospedeiro.
///
/// # Safety
/// `caminho` é uma string C válida e `saida` é gravável por `tamanho` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_caminho(
    caminho: *const c_char,
    escrita: bool,
    saida: *mut c_char,
    tamanho: size_t,
) -> c_int {
    let modo = if escrita {
        Modo::ESCRITA
    } else {
        Modo::LEITURA
    };
    // SAFETY: pelo contrato da função.
    match unsafe { traduzir(caminho, modo) } {
        // SAFETY: pelo contrato da função.
        Some(h) if !unsafe { devolver_texto(h.as_bytes(), saida, tamanho) }.is_null() => 0,
        Some(_) => Recusa::LongoDemais.errno(),
        // SAFETY: __error devolve o errno da thread, que traduzir definiu.
        None => unsafe { *libc::__error() },
    }
}

fn variavel_do_hospedeiro(nome: &[u8]) -> bool {
    fachada::VARIAVEIS_DO_HOSPEDEIRO
        .iter()
        .any(|v| v.as_bytes() == nome)
}

/// # Safety
/// Como `getenv(3)`; as variáveis do hospedeiro não existem para quem chama.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_getenv(nome: *const c_char) -> *mut c_char {
    // SAFETY: pelo contrato da função.
    if nome.is_null() || variavel_do_hospedeiro(unsafe { CStr::from_ptr(nome) }.to_bytes()) {
        return std::ptr::null_mut();
    }
    // SAFETY: como getenv(3).
    unsafe { libc::getenv(nome) }
}

/// As variáveis do `environ` de cada imagem do build carregada (o repasse as registra ao carregar e
/// as retira ao descarregar), que apontam para o ambiente sem as variáveis do hospedeiro, refeito a
/// cada mudança.
struct Ambientes {
    variaveis: Vec<usize>,
    atual: usize,
}

static AMBIENTES: Mutex<Ambientes> = Mutex::new(Ambientes {
    variaveis: Vec::new(),
    atual: 0,
});

/// O ambiente do processo sem as variáveis do hospedeiro, num vetor novo terminado em nulo; os
/// textos são os do próprio ambiente. O vetor anterior não é liberado: quem leu o `environ` pode
/// ainda percorrê-lo.
fn ambiente_do_android() -> *mut *mut c_char {
    // SAFETY: _NSGetEnviron devolve o environ do processo, terminado em nulo.
    let mut entrada = unsafe { *libc::_NSGetEnviron() };
    let mut filtrado: Vec<*mut c_char> = Vec::new();
    // SAFETY: percorre o environ até o nulo; cada entrada é um texto NOME=valor.
    unsafe {
        while !entrada.is_null() && !(*entrada).is_null() {
            let texto = CStr::from_ptr(*entrada).to_bytes();
            let nome = texto.split(|&c| c == b'=').next().unwrap_or_default();
            if !variavel_do_hospedeiro(nome) {
                filtrado.push(*entrada);
            }
            entrada = entrada.add(1);
        }
    }
    filtrado.push(std::ptr::null_mut());
    Box::leak(filtrado.into_boxed_slice()).as_mut_ptr()
}

fn atualizar_ambientes(ambientes: &mut Ambientes) {
    let novo = ambiente_do_android();
    ambientes.atual = novo as usize;
    for &variavel in &ambientes.variaveis {
        // SAFETY: cada endereço registrado é o de uma variável `environ` de imagem carregada: a que
        // sai da memória o retira antes, com a mesma trava.
        unsafe { *(variavel as *mut *mut *mut c_char) = novo };
    }
}

/// Registra a variável `environ` de uma imagem do build e a faz apontar para o ambiente sem as
/// variáveis do hospedeiro.
///
/// # Safety
/// `variavel` é o endereço da variável `environ` da imagem, que vale até o fim do processo ou até
/// `host_libc_esquecer_environ`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_registrar_environ(variavel: *mut *mut *mut c_char) {
    let mut ambientes = AMBIENTES.lock().unwrap_or_else(|e| e.into_inner());
    ambientes.variaveis.push(variavel as usize);
    atualizar_ambientes(&mut ambientes);
}

/// Retira do registro a variável `environ` de uma imagem que vai sair da memória.
#[unsafe(no_mangle)]
pub extern "C" fn host_libc_esquecer_environ(variavel: *mut *mut *mut c_char) {
    AMBIENTES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .variaveis
        .retain(|&registrada| registrada != variavel as usize);
}

/// Como `_NSGetEnviron`: o endereço de um `environ` sem as variáveis do hospedeiro.
#[unsafe(no_mangle)]
pub extern "C" fn host_libc_nsgetenviron() -> *mut *mut *mut c_char {
    static VARIAVEL: Mutex<usize> = Mutex::new(0);
    let mut variavel = VARIAVEL.lock().unwrap_or_else(|e| e.into_inner());
    if *variavel == 0 {
        *variavel = Box::leak(Box::new(std::ptr::null_mut::<*mut c_char>())) as *mut _ as usize;
        // SAFETY: o endereço acabou de ser criado e vive até o fim do processo.
        unsafe { host_libc_registrar_environ(*variavel as *mut *mut *mut c_char) };
    }
    *variavel as *mut *mut *mut c_char
}

/// # Safety
/// Como `setenv(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_setenv(
    nome: *const c_char,
    valor: *const c_char,
    substituir: c_int,
) -> c_int {
    // SAFETY: como setenv(3).
    let resultado = unsafe { libc::setenv(nome, valor, substituir) };
    atualizar_ambientes(&mut AMBIENTES.lock().unwrap_or_else(|e| e.into_inner()));
    resultado
}

/// # Safety
/// Como `unsetenv(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_unsetenv(nome: *const c_char) -> c_int {
    // SAFETY: como unsetenv(3).
    let resultado = unsafe { libc::unsetenv(nome) };
    atualizar_ambientes(&mut AMBIENTES.lock().unwrap_or_else(|e| e.into_inner()));
    resultado
}

/// # Safety
/// Como `putenv(3)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_putenv(texto: *mut c_char) -> c_int {
    // SAFETY: como putenv(3).
    let resultado = unsafe { libc::putenv(texto) };
    atualizar_ambientes(&mut AMBIENTES.lock().unwrap_or_else(|e| e.into_inner()));
    resultado
}

/// O uid do Android do processo: o do app da Instalação.
#[unsafe(no_mangle)]
pub extern "C" fn host_libc_getuid() -> uid_t {
    fachada::do_processo().uid()
}

/// O gid do Android do processo: o do app é o próprio uid.
#[unsafe(no_mangle)]
pub extern "C" fn host_libc_getgid() -> libc::gid_t {
    fachada::do_processo().uid()
}

/// # Safety
/// Como madvise(2), com os conselhos do Android.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_madvise(
    endereco: *mut c_void,
    tamanho: size_t,
    conselho: c_int,
) -> c_int {
    // SAFETY: pelo contrato da função.
    match unsafe { memoria::aconselhar_como_no_linux(endereco as usize, tamanho, conselho) } {
        Ok(()) => 0,
        Err(erro) => {
            // Os erros possíveis (ENOMEM, EACCES e EINVAL) têm o mesmo número nos dois sistemas.
            definir_errno(erro);
            -1
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn modos_de_abertura() {
        assert_eq!(modo_de_abertura(libc::O_RDONLY), Modo::LEITURA);
        assert_eq!(
            modo_de_abertura(libc::O_RDONLY | libc::O_NOFOLLOW),
            Modo::LEITURA_SEM_SEGUIR
        );
        assert_eq!(modo_de_abertura(libc::O_WRONLY), Modo::ESCRITA);
        assert_eq!(
            modo_de_abertura(libc::O_RDONLY | libc::O_CREAT),
            Modo::ESCRITA
        );
        assert_eq!(
            modo_de_abertura(libc::O_RDWR | libc::O_TRUNC),
            Modo::ESCRITA
        );
        for (texto, escrita) in [
            (c"r", false),
            (c"rb", false),
            (c"r+", true),
            (c"w", true),
            (c"ae", true),
        ] {
            assert_eq!(modo_de_fopen(texto.as_ptr()).escrita, escrita, "{texto:?}");
        }
    }

    #[test]
    fn texto_que_nao_cabe() {
        let mut saida = [0 as c_char; 4];
        // SAFETY: a saída tem 4 bytes.
        let longo = unsafe { devolver_texto(b"abcd", saida.as_mut_ptr(), saida.len()) };
        assert!(longo.is_null());
        // SAFETY: a saída tem 4 bytes.
        let cabe = unsafe { devolver_texto(b"abc", saida.as_mut_ptr(), saida.len()) };
        assert_eq!(cabe, saida.as_mut_ptr());
    }

    #[test]
    fn nome_do_android_acha_a_biblioteca_do_runtime() {
        let pasta = std::env::temp_dir().join(format!("dlopen-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        for nome in ["libart.dylib", "libc.so", "libc.dylib"] {
            std::fs::write(pasta.join(nome), "").unwrap();
        }
        let achado = |nome: &str| {
            arquivo_da_biblioteca(pasta.join(nome)).map(|c| {
                let caminho = c.into_string().unwrap();
                caminho.rsplit('/').next().unwrap().to_owned()
            })
        };
        assert_eq!(achado("libart.so").as_deref(), Some("libart.dylib"));
        assert_eq!(achado("libart.dylib").as_deref(), Some("libart.dylib"));
        assert_eq!(achado("libc.so").as_deref(), Some("libc.so"), "o próprio");
        assert_eq!(achado("libausente.so"), None);
        assert_eq!(achado("libart"), None);
        std::fs::remove_dir_all(&pasta).unwrap();
    }
}
