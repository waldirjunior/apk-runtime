// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Portions adapted from the Android Open Source Project (bionic), under BSD-2-Clause;
// see third_party/bionic/LICENSE.

//! Texto de `char`: cópia e comparação que o hospedeiro não faz igual, as versões conferidas do
//! `FORTIFY`, as mensagens de erro e as datas por extenso.

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_void};

use host::sistema::{direto, memoria};

use crate::errno::{self, ENAMETOOLONG, ENOMEM, ERANGE};
use crate::exportacao::{Exportacao, tabela};
use crate::fluxos;
use crate::registro;
use crate::unidade::{Unidade, ate_o_nul};

/// O número, o nome e a descrição de cada erro, de `libc/private/bionic_errdefs.h` do bionic (ver
/// `THIRD_PARTY.md`). A descrição não é a do hospedeiro.
const ERROS: &[(i32, &str, &str)] = &[
    (0, "0", "Success"),
    (1, "EPERM", "Operation not permitted"),
    (2, "ENOENT", "No such file or directory"),
    (3, "ESRCH", "No such process"),
    (4, "EINTR", "Interrupted system call"),
    (5, "EIO", "I/O error"),
    (6, "ENXIO", "No such device or address"),
    (7, "E2BIG", "Argument list too long"),
    (8, "ENOEXEC", "Exec format error"),
    (9, "EBADF", "Bad file descriptor"),
    (10, "ECHILD", "No child processes"),
    (11, "EAGAIN", "Try again"),
    (12, "ENOMEM", "Out of memory"),
    (13, "EACCES", "Permission denied"),
    (14, "EFAULT", "Bad address"),
    (15, "ENOTBLK", "Block device required"),
    (16, "EBUSY", "Device or resource busy"),
    (17, "EEXIST", "File exists"),
    (18, "EXDEV", "Cross-device link"),
    (19, "ENODEV", "No such device"),
    (20, "ENOTDIR", "Not a directory"),
    (21, "EISDIR", "Is a directory"),
    (22, "EINVAL", "Invalid argument"),
    (23, "ENFILE", "File table overflow"),
    (24, "EMFILE", "Too many open files"),
    (25, "ENOTTY", "Inappropriate ioctl for device"),
    (26, "ETXTBSY", "Text file busy"),
    (27, "EFBIG", "File too large"),
    (28, "ENOSPC", "No space left on device"),
    (29, "ESPIPE", "Illegal seek"),
    (30, "EROFS", "Read-only file system"),
    (31, "EMLINK", "Too many links"),
    (32, "EPIPE", "Broken pipe"),
    (33, "EDOM", "Math argument out of domain of func"),
    (34, "ERANGE", "Math result not representable"),
    (35, "EDEADLK", "Resource deadlock would occur"),
    (36, "ENAMETOOLONG", "File name too long"),
    (37, "ENOLCK", "No record locks available"),
    (38, "ENOSYS", "Function not implemented"),
    (39, "ENOTEMPTY", "Directory not empty"),
    (40, "ELOOP", "Too many symbolic links encountered"),
    (42, "ENOMSG", "No message of desired type"),
    (43, "EIDRM", "Identifier removed"),
    (44, "ECHRNG", "Channel number out of range"),
    (45, "EL2NSYNC", "Level 2 not synchronized"),
    (46, "EL3HLT", "Level 3 halted"),
    (47, "EL3RST", "Level 3 reset"),
    (48, "ELNRNG", "Link number out of range"),
    (49, "EUNATCH", "Protocol driver not attached"),
    (50, "ENOCSI", "No CSI structure available"),
    (51, "EL2HLT", "Level 2 halted"),
    (52, "EBADE", "Invalid exchange"),
    (53, "EBADR", "Invalid request descriptor"),
    (54, "EXFULL", "Exchange full"),
    (55, "ENOANO", "No anode"),
    (56, "EBADRQC", "Invalid request code"),
    (57, "EBADSLT", "Invalid slot"),
    (59, "EBFONT", "Bad font file format"),
    (60, "ENOSTR", "Device not a stream"),
    (61, "ENODATA", "No data available"),
    (62, "ETIME", "Timer expired"),
    (63, "ENOSR", "Out of streams resources"),
    (64, "ENONET", "Machine is not on the network"),
    (65, "ENOPKG", "Package not installed"),
    (66, "EREMOTE", "Object is remote"),
    (67, "ENOLINK", "Link has been severed"),
    (68, "EADV", "Advertise error"),
    (69, "ESRMNT", "Srmount error"),
    (70, "ECOMM", "Communication error on send"),
    (71, "EPROTO", "Protocol error"),
    (72, "EMULTIHOP", "Multihop attempted"),
    (73, "EDOTDOT", "RFS specific error"),
    (74, "EBADMSG", "Not a data message"),
    (75, "EOVERFLOW", "Value too large for defined data type"),
    (76, "ENOTUNIQ", "Name not unique on network"),
    (77, "EBADFD", "File descriptor in bad state"),
    (78, "EREMCHG", "Remote address changed"),
    (79, "ELIBACC", "Can not access a needed shared library"),
    (80, "ELIBBAD", "Accessing a corrupted shared library"),
    (81, "ELIBSCN", ".lib section in a.out corrupted"),
    (
        82,
        "ELIBMAX",
        "Attempting to link in too many shared libraries",
    ),
    (83, "ELIBEXEC", "Cannot exec a shared library directly"),
    (84, "EILSEQ", "Illegal byte sequence"),
    (
        85,
        "ERESTART",
        "Interrupted system call should be restarted",
    ),
    (86, "ESTRPIPE", "Streams pipe error"),
    (87, "EUSERS", "Too many users"),
    (88, "ENOTSOCK", "Socket operation on non-socket"),
    (89, "EDESTADDRREQ", "Destination address required"),
    (90, "EMSGSIZE", "Message too long"),
    (91, "EPROTOTYPE", "Protocol wrong type for socket"),
    (92, "ENOPROTOOPT", "Protocol not available"),
    (93, "EPROTONOSUPPORT", "Protocol not supported"),
    (94, "ESOCKTNOSUPPORT", "Socket type not supported"),
    (
        95,
        "EOPNOTSUPP",
        "Operation not supported on transport endpoint",
    ),
    (96, "EPFNOSUPPORT", "Protocol family not supported"),
    (
        97,
        "EAFNOSUPPORT",
        "Address family not supported by protocol",
    ),
    (98, "EADDRINUSE", "Address already in use"),
    (99, "EADDRNOTAVAIL", "Cannot assign requested address"),
    (100, "ENETDOWN", "Network is down"),
    (101, "ENETUNREACH", "Network is unreachable"),
    (
        102,
        "ENETRESET",
        "Network dropped connection because of reset",
    ),
    (103, "ECONNABORTED", "Software caused connection abort"),
    (104, "ECONNRESET", "Connection reset by peer"),
    (105, "ENOBUFS", "No buffer space available"),
    (106, "EISCONN", "Transport endpoint is already connected"),
    (107, "ENOTCONN", "Transport endpoint is not connected"),
    (
        108,
        "ESHUTDOWN",
        "Cannot send after transport endpoint shutdown",
    ),
    (109, "ETOOMANYREFS", "Too many references: cannot splice"),
    (110, "ETIMEDOUT", "Connection timed out"),
    (111, "ECONNREFUSED", "Connection refused"),
    (112, "EHOSTDOWN", "Host is down"),
    (113, "EHOSTUNREACH", "No route to host"),
    (114, "EALREADY", "Operation already in progress"),
    (115, "EINPROGRESS", "Operation now in progress"),
    (116, "ESTALE", "Stale NFS file handle"),
    (117, "EUCLEAN", "Structure needs cleaning"),
    (118, "ENOTNAM", "Not a XENIX named type file"),
    (119, "ENAVAIL", "No XENIX semaphores available"),
    (120, "EISNAM", "Is a named type file"),
    (121, "EREMOTEIO", "Remote I/O error"),
    (122, "EDQUOT", "Quota exceeded"),
    (123, "ENOMEDIUM", "No medium found"),
    (124, "EMEDIUMTYPE", "Wrong medium type"),
    (125, "ECANCELED", "Operation Canceled"),
    (126, "ENOKEY", "Required key not available"),
    (127, "EKEYEXPIRED", "Key has expired"),
    (128, "EKEYREVOKED", "Key has been revoked"),
    (129, "EKEYREJECTED", "Key was rejected by service"),
    (130, "EOWNERDEAD", "Owner died"),
    (131, "ENOTRECOVERABLE", "State not recoverable"),
    (132, "ERFKILL", "Operation not possible due to RF-kill"),
    (133, "EHWPOISON", "Memory page has hardware error"),
];

pub fn nome_do_erro(erro: i32) -> Option<&'static str> {
    ERROS.iter().find(|e| e.0 == erro).map(|e| e.1)
}

pub fn texto_do_erro(erro: i32) -> String {
    ERROS
        .iter()
        .find(|e| e.0 == erro)
        .map_or_else(|| format!("Unknown error {erro}"), |e| e.2.to_owned())
}

/// Copia o que couber com o NUL e devolve o tamanho do texto inteiro, como `strlcpy`.
///
/// # Safety
/// `destino` é gravável por `capacidade` unidades; pode ser nulo se ela for 0.
pub unsafe fn copiar_cortando<U: Unidade>(
    destino: *mut U,
    texto: &[U],
    capacidade: usize,
) -> usize {
    if capacidade > 0 {
        let cabem = texto.len().min(capacidade - 1);
        // SAFETY: cabem no destino, com o NUL, pelo mínimo acima.
        unsafe {
            std::ptr::copy_nonoverlapping(texto.as_ptr(), destino, cabem);
            *destino.add(cabem) = U::de_ascii(0);
        }
    }
    texto.len()
}

unsafe extern "C" fn strerror_r(erro: i32, destino: *mut u8, capacidade: usize) -> i32 {
    let texto = texto_do_erro(erro);
    // SAFETY: como strerror_r(3).
    if unsafe { copiar_cortando(destino, texto.as_bytes(), capacidade) } < capacidade {
        0
    } else {
        ERANGE
    }
}

/// A variante da GNU, que devolve o texto, cortado se não couber.
unsafe extern "C" fn gnu_strerror_r(erro: i32, destino: *mut u8, capacidade: usize) -> *mut u8 {
    // SAFETY: como strerror_r(3).
    unsafe { strerror_r(erro, destino, capacidade) };
    destino
}

thread_local! {
    static TEXTO_DO_STRERROR: RefCell<[u8; 256]> = const { RefCell::new([0; 256]) };
    static PASTA_DO_DIRNAME: RefCell<[u8; 4096]> = const { RefCell::new([0; 4096]) };
}

/// Guarda o texto no buffer da thread e devolve o endereço dele, que vale até a próxima chamada.
fn na_thread<const N: usize>(
    buffer: &'static std::thread::LocalKey<RefCell<[u8; N]>>,
    texto: &[u8],
) -> *const u8 {
    buffer.with(|buffer| {
        let destino = buffer.as_ptr().cast::<u8>();
        // SAFETY: o buffer tem N bytes, é desta thread e ninguém o tem emprestado.
        unsafe { copiar_cortando(destino, texto, N) };
        destino.cast_const()
    })
}

extern "C" fn strerror(erro: i32) -> *const u8 {
    na_thread(&TEXTO_DO_STRERROR, texto_do_erro(erro).as_bytes())
}

unsafe extern "C" fn perror(prefixo: *const c_char) {
    let mut linha = Vec::new();
    // SAFETY: como perror(3): nulo ou uma string C.
    if !prefixo.is_null() && unsafe { *prefixo } != 0 {
        // SAFETY: não nulo.
        linha.extend_from_slice(unsafe { CStr::from_ptr(prefixo) }.to_bytes());
        linha.extend_from_slice(b": ");
    }
    linha.extend_from_slice(texto_do_erro(errno::atual()).as_bytes());
    linha.push(b'\n');
    fluxos::escrever_no_erro_padrao(&linha);
}

/// O pai de um caminho, como `dirname(3)`.
fn pai(caminho: &[u8]) -> &[u8] {
    let sem_barras = |texto: &[u8]| texto.iter().rposition(|b| *b != b'/').map_or(0, |i| i + 1);
    let fim = sem_barras(caminho);
    if fim == 0 {
        return if caminho.is_empty() { b"." } else { b"/" };
    }
    match caminho[..fim].iter().rposition(|b| *b == b'/') {
        None => b".",
        Some(barra) => match sem_barras(&caminho[..barra]) {
            0 => b"/",
            fim => &caminho[..fim],
        },
    }
}

unsafe extern "C" fn dirname(caminho: *const c_char) -> *const u8 {
    let caminho = if caminho.is_null() {
        &[]
    } else {
        // SAFETY: como dirname(3): nulo ou uma string C.
        unsafe { CStr::from_ptr(caminho) }.to_bytes()
    };
    let pasta = pai(caminho);
    if pasta.len() >= 4096 {
        errno::definir(ENAMETOOLONG);
        return std::ptr::null();
    }
    na_thread(&PASTA_DO_DIRNAME, pasta)
}

/// Um bloco do alocador das bibliotecas do app com a cópia do texto e o NUL; nulo se faltar memória.
pub fn duplicar(texto: &[u8]) -> *mut u8 {
    // SAFETY: quem recebe libera com free, que é o do mesmo alocador.
    let bloco = unsafe { memoria::alocar(texto.len() + 1) }.cast::<u8>();
    if bloco.is_null() {
        errno::definir(ENOMEM);
    } else {
        // SAFETY: o bloco tem o tamanho do texto com o NUL.
        unsafe { copiar_cortando(bloco, texto, texto.len() + 1) };
    }
    bloco
}

unsafe extern "C" fn strdup(texto: *const u8) -> *mut u8 {
    // SAFETY: como strdup(3).
    duplicar(unsafe { ate_o_nul(texto) })
}

/// A ordem do bionic é a dos bytes, em qualquer locale.
unsafe extern "C" fn strcoll(a: *const u8, b: *const u8) -> i32 {
    // SAFETY: como strcoll(3).
    unsafe { ate_o_nul(a).cmp(ate_o_nul(b)) as i32 }
}

unsafe extern "C" fn strxfrm(destino: *mut u8, origem: *const u8, capacidade: usize) -> usize {
    // SAFETY: como strxfrm(3).
    unsafe { copiar_cortando(destino, ate_o_nul(origem), capacidade) }
}

/// Só as letras do ASCII têm caixa, em qualquer locale.
unsafe extern "C" fn strcasecmp(a: *const u8, b: *const u8) -> i32 {
    // SAFETY: como strcasecmp(3).
    let (a, b) = unsafe { (ate_o_nul(a), ate_o_nul(b)) };
    a.iter()
        .map(u8::to_ascii_lowercase)
        .cmp(b.iter().map(u8::to_ascii_lowercase)) as i32
}

/// Encerra o processo, com a mensagem do bionic, se a função for passar do fim do bloco.
pub fn conferir_bloco(funcao: &str, acao: &str, pedido: usize, tamanho: usize) {
    if pedido > tamanho {
        registro::fatal(format!(
            "FORTIFY: {funcao}: prevented {pedido}-byte {acao} {tamanho}-byte buffer"
        ));
    }
}

/// Encerra o processo se o tamanho pedido só pode ser um número negativo convertido.
pub fn conferir_quantidade(funcao: &str, identificador: &str, valor: usize) {
    if valor > isize::MAX as usize {
        registro::fatal(format!(
            "FORTIFY: {funcao}: {identificador} {valor} > SSIZE_MAX"
        ));
    }
}

unsafe extern "C" fn memcpy_chk(
    destino: *mut c_void,
    origem: *const c_void,
    quantos: usize,
    tamanho: usize,
) -> *mut c_void {
    conferir_quantidade("memcpy", "count", quantos);
    conferir_bloco("memcpy", "write into", quantos, tamanho);
    // SAFETY: como memcpy(3), com o destino conferido.
    unsafe {
        std::ptr::copy_nonoverlapping(origem.cast::<u8>(), destino.cast::<u8>(), quantos);
    }
    destino
}

unsafe extern "C" fn memset_chk(
    destino: *mut c_void,
    byte: i32,
    quantos: usize,
    tamanho: usize,
) -> *mut c_void {
    conferir_quantidade("memset", "count", quantos);
    conferir_bloco("memset", "write into", quantos, tamanho);
    // SAFETY: como memset(3), com o destino conferido.
    unsafe { std::ptr::write_bytes(destino.cast::<u8>(), byte as u8, quantos) };
    destino
}

unsafe extern "C" fn strchr_chk(texto: *const u8, byte: i32, tamanho: usize) -> *const u8 {
    for i in 0..tamanho {
        // SAFETY: dentro do bloco, cujo tamanho o compilador passou.
        let ponteiro = unsafe { texto.add(i) };
        // SAFETY: como acima.
        let atual = unsafe { *ponteiro };
        if atual == byte as u8 {
            return ponteiro;
        }
        if atual == 0 {
            return std::ptr::null();
        }
    }
    registro::fatal("FORTIFY: strchr: prevented read past end of buffer")
}

unsafe extern "C" fn strlen_chk(texto: *const u8, tamanho: usize) -> usize {
    // SAFETY: não lê além do bloco, cujo tamanho o compilador passou.
    let quantos = unsafe { crate::unidade::ate_o_nul_ou(texto, tamanho) }.len();
    if quantos == tamanho {
        registro::fatal("FORTIFY: strlen: detected read past end of buffer");
    }
    quantos
}

unsafe extern "C" fn strncat_chk(
    destino: *mut u8,
    origem: *const u8,
    quantos: usize,
    tamanho: usize,
) -> *mut u8 {
    if quantos == 0 {
        return destino;
    }
    // SAFETY: como strncat(3), com o destino conferido antes da escrita.
    unsafe {
        let ja_tem = strlen_chk(destino, tamanho);
        let texto = crate::unidade::ate_o_nul_ou(origem, quantos);
        if ja_tem + texto.len() >= tamanho {
            registro::fatal("FORTIFY: strncat: prevented write past end of buffer");
        }
        copiar_cortando(destino.add(ja_tem), texto, texto.len() + 1);
    }
    destino
}

pub fn exportacoes() -> Vec<Exportacao> {
    let mut funcoes = tabela! {
        "__gnu_strerror_r" => gnu_strerror_r,
        "__memcpy_chk" => memcpy_chk,
        "__memset_chk" => memset_chk,
        "__strchr_chk" => strchr_chk,
        "__strlen_chk" => strlen_chk,
        "__strncat_chk" => strncat_chk,
        "dirname" => dirname,
        "perror" => perror,
        "strcasecmp" => strcasecmp,
        "strcoll_l" => strcoll,
        "strdup" => strdup,
        "strerror" => strerror,
        "strerror_r" => strerror_r,
        "strxfrm_l" => strxfrm,
    };
    funcoes.extend(
        direto::da_libc::funcoes()
            .into_iter()
            .map(|(nome, endereco)| Exportacao { nome, endereco }),
    );
    funcoes
}

#[cfg(test)]
mod testes;
