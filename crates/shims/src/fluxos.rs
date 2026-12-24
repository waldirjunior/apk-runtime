// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fluxos de arquivo (`stdio`). O `FILE` do Android é opaco para o app: o que as funções devolvem é
//! o ponteiro do fluxo do hospedeiro. A exceção são os três fluxos padrão, que o código do app acha
//! pelo endereço em `__sF`, uma tabela de estruturas de 152 bytes: cada endereço dela vale pelo
//! fluxo padrão do hospedeiro, e o conteúdo não é usado.

use std::ffi::{CStr, c_char, c_void};

use host::sistema::arquivos;
use host::sistema::fluxos::{self, Fluxo, Trava};

use crate::entrada_variadica;
use crate::errno::{self, EINVAL, ENOMEM, EOVERFLOW};
use crate::exportacao::{Exportacao, tabela};
use crate::formatacao::{Bloco, formatar};
use crate::largos::{self, Decodificado, Estado, FIM};
use crate::leitura;
use crate::textos;
use crate::variadicas::VaList;

/// `sizeof(FILE)` no Android de 64 bits.
const TAMANHO_DO_FILE: usize = 152;

#[repr(C, align(8))]
struct Padroes([[u8; TAMANHO_DO_FILE]; 3]);

/// `__sF`: `stdin`, `stdout` e `stderr`, nesta ordem.
static PADROES: Padroes = Padroes([[0; TAMANHO_DO_FILE]; 3]);

/// O endereço de um dos fluxos padrão, como o app o vê.
fn endereco_do_padrao(qual: usize) -> usize {
    &raw const PADROES as usize + qual * TAMANHO_DO_FILE
}

#[repr(transparent)]
struct Ponteiro(*const [u8; TAMANHO_DO_FILE]);

// SAFETY: o endereço é de uma variável constante.
unsafe impl Sync for Ponteiro {}

/// A variável `stderr`, um `FILE*`.
static STDERR: Ponteiro = Ponteiro(&raw const PADROES.0[2]);

/// O fluxo do hospedeiro de um `FILE*` do app.
fn do_app(fluxo: *mut c_void) -> Fluxo {
    let deslocamento = (fluxo as usize).wrapping_sub(endereco_do_padrao(0));
    if deslocamento < 3 * TAMANHO_DO_FILE {
        fluxos::padrao(deslocamento / TAMANHO_DO_FILE)
    } else {
        fluxo.cast()
    }
}

/// Escreve na saída de erro do processo.
pub fn escrever_no_erro_padrao(texto: &[u8]) {
    // SAFETY: a saída de erro do hospedeiro fica aberta, e a fatia tem o tamanho passado.
    unsafe { fluxos::escrever(texto.as_ptr().cast(), 1, texto.len(), fluxos::padrao(2)) };
}

unsafe extern "C" fn fopen(caminho: *const c_char, modo: *const c_char) -> Fluxo {
    // SAFETY: como fopen(3): duas strings C.
    let (caminho, modo) = unsafe { (CStr::from_ptr(caminho), CStr::from_ptr(modo)) };
    errno::ou(fluxos::abrir(caminho, modo), std::ptr::null_mut())
}

unsafe extern "C" fn fdopen(descritor: i32, modo: *const c_char) -> Fluxo {
    // SAFETY: como fdopen(3): o modo é uma string C.
    let modo = unsafe { CStr::from_ptr(modo) };
    errno::ou(fluxos::do_descritor(descritor, modo), std::ptr::null_mut())
}

unsafe extern "C" fn fclose(fluxo: *mut c_void) -> i32 {
    // SAFETY: como fclose(3): o fluxo está aberto e deixa de ser usado.
    errno::zero_ou_menos_um(unsafe { fluxos::fechar(do_app(fluxo)) })
}

unsafe extern "C" fn fflush(fluxo: *mut c_void) -> i32 {
    // SAFETY: como fflush(3); nulo vale por todos.
    errno::zero_ou_menos_um(unsafe { fluxos::descarregar(do_app(fluxo)) })
}

unsafe extern "C" fn fread(
    destino: *mut c_void,
    tamanho: usize,
    quantos: usize,
    fluxo: *mut c_void,
) -> usize {
    // SAFETY: como fread(3).
    let lidos = unsafe { fluxos::ler(destino, tamanho, quantos, do_app(fluxo)) };
    // SAFETY: o fluxo está aberto.
    if lidos < quantos && unsafe { fluxos::em_erro(do_app(fluxo)) } {
        errno::definir(fluxos::ultimo_erro());
    }
    lidos
}

unsafe extern "C" fn fwrite(
    origem: *const c_void,
    tamanho: usize,
    quantos: usize,
    fluxo: *mut c_void,
) -> usize {
    // SAFETY: como fwrite(3).
    let escritos = unsafe { fluxos::escrever(origem, tamanho, quantos, do_app(fluxo)) };
    if escritos < quantos {
        errno::definir(fluxos::ultimo_erro());
    }
    escritos
}

unsafe extern "C" fn fwrite_chk(
    origem: *const c_void,
    tamanho: usize,
    quantos: usize,
    fluxo: *mut c_void,
    bloco: usize,
) -> usize {
    if let Some(total) = tamanho.checked_mul(quantos) {
        textos::conferir_bloco("fwrite", "read from", total, bloco);
    }
    // SAFETY: como fwrite(3).
    unsafe { fwrite(origem, tamanho, quantos, fluxo) }
}

unsafe extern "C" fn fgets(destino: *mut u8, capacidade: i32, fluxo: *mut c_void) -> *mut u8 {
    let Ok(capacidade @ 1..) = usize::try_from(capacidade) else {
        errno::definir(EINVAL);
        return std::ptr::null_mut();
    };
    let fluxo = do_app(fluxo);
    let mut lidos = 0;
    // SAFETY: como fgets(3): o destino tem `capacidade` bytes, e o fluxo está aberto.
    unsafe {
        let _trava = Trava::nova(fluxo);
        while lidos < capacidade - 1 {
            let Some(byte) = fluxos::ler_byte(fluxo) else {
                if lidos == 0 {
                    return std::ptr::null_mut();
                }
                break;
            };
            *destino.add(lidos) = byte;
            lidos += 1;
            if byte == b'\n' {
                break;
            }
        }
        *destino.add(lidos) = 0;
    }
    destino
}

unsafe extern "C" fn getc(fluxo: *mut c_void) -> i32 {
    // SAFETY: como getc(3).
    unsafe { fluxos::ler_byte(do_app(fluxo)) }.map_or(-1, i32::from)
}

unsafe extern "C" fn fputc(byte: i32, fluxo: *mut c_void) -> i32 {
    let byte = byte as u8;
    // SAFETY: como fputc(3).
    if unsafe { fwrite((&raw const byte).cast(), 1, 1, fluxo) } == 1 {
        i32::from(byte)
    } else {
        -1
    }
}

unsafe extern "C" fn ungetc(byte: i32, fluxo: *mut c_void) -> i32 {
    if byte == -1 {
        return -1;
    }
    // SAFETY: como ungetc(3).
    if unsafe { fluxos::devolver_byte(byte as u8, do_app(fluxo)) } {
        i32::from(byte as u8)
    } else {
        -1
    }
}

/// O texto de um fluxo é UTF-8, em qualquer locale.
unsafe extern "C" fn getwc(fluxo: *mut c_void) -> u32 {
    let fluxo = do_app(fluxo);
    let mut estado = Estado::default();
    // SAFETY: como getwc(3).
    unsafe {
        let _trava = Trava::nova(fluxo);
        while let Some(byte) = fluxos::ler_byte(fluxo) {
            match largos::decodificar(&byte, 1, &mut estado) {
                Decodificado::Caractere(caractere, _) => return caractere,
                Decodificado::Incompleto => {}
                Decodificado::Invalido => {
                    errno::definir(errno::EILSEQ);
                    return FIM;
                }
            }
        }
    }
    if estado != Estado::default() {
        errno::definir(errno::EILSEQ);
    }
    FIM
}

unsafe extern "C" fn fputwc(caractere: u32, fluxo: *mut c_void) -> u32 {
    let mut bytes = [0; 4];
    let Some(quantos) = largos::codificar(caractere, &mut bytes) else {
        errno::definir(errno::EILSEQ);
        return FIM;
    };
    // SAFETY: como fputwc(3).
    if unsafe { fwrite(bytes.as_ptr().cast(), 1, quantos, fluxo) } == quantos {
        caractere
    } else {
        FIM
    }
}

unsafe extern "C" fn ungetwc(caractere: u32, fluxo: *mut c_void) -> u32 {
    let mut bytes = [0; 4];
    if caractere == FIM {
        return FIM;
    }
    let Some(quantos) = largos::codificar(caractere, &mut bytes) else {
        errno::definir(errno::EILSEQ);
        return FIM;
    };
    let fluxo = do_app(fluxo);
    // SAFETY: como ungetwc(3).
    unsafe {
        let _trava = Trava::nova(fluxo);
        for byte in bytes[..quantos].iter().rev() {
            if !fluxos::devolver_byte(*byte, fluxo) {
                return FIM;
            }
        }
    }
    caractere
}

unsafe extern "C" fn fseek(fluxo: *mut c_void, posicao: i64, origem: i32) -> i32 {
    if !(0..=2).contains(&origem) {
        errno::definir(EINVAL);
        return -1;
    }
    // SAFETY: como fseeko(3).
    errno::zero_ou_menos_um(unsafe { fluxos::posicionar(do_app(fluxo), posicao, origem) })
}

unsafe extern "C" fn ftell(fluxo: *mut c_void) -> i64 {
    // SAFETY: como ftello(3).
    errno::ou(unsafe { fluxos::posicao(do_app(fluxo)) }, -1)
}

unsafe extern "C" fn feof(fluxo: *mut c_void) -> i32 {
    // SAFETY: como feof(3).
    i32::from(unsafe { fluxos::no_fim(do_app(fluxo)) })
}

unsafe extern "C" fn fileno(fluxo: *mut c_void) -> i32 {
    // SAFETY: como fileno(3).
    errno::ou(unsafe { fluxos::descritor(do_app(fluxo)) }, -1)
}

/// `BUFSIZ` do Android: o tamanho do bloco que `setbuf` recebe.
const TAMANHO_DO_BUFFER: usize = 1024;

unsafe extern "C" fn setbuf(fluxo: *mut c_void, bloco: *mut c_char) {
    // SAFETY: como setbuf(3): o bloco é nulo ou tem BUFSIZ bytes e vive até o fluxo fechar.
    unsafe { fluxos::definir_buffer(do_app(fluxo), bloco, TAMANHO_DO_BUFFER) };
}

/// Um comando roda pelo `/system/bin/sh`, que o app não tem no Runtime: falha como no Android sem
/// ele, com o motivo no log.
unsafe extern "C" fn popen(comando: *const c_char, _modo: *const c_char) -> *mut c_void {
    let shell = arquivos::conferir_acesso(c"/system/bin/sh", 1);
    // SAFETY: como popen(3): o comando é uma string C.
    let comando = unsafe { CStr::from_ptr(comando) }.to_bytes();
    let programa = comando.split(u8::is_ascii_whitespace).next();
    crate::registro::recusar(
        [
            b"popen: o Runtime nao executa processo filho; pedido: ".as_slice(),
            programa.unwrap_or_default(),
        ]
        .concat(),
    );
    errno::definir(shell.err().unwrap_or(errno::ENOSYS));
    std::ptr::null_mut()
}

/// Sem fluxo de [`popen`], o que chega aqui é um fluxo comum, que o bionic fecha.
unsafe extern "C" fn pclose(fluxo: *mut c_void) -> i32 {
    // SAFETY: como fclose(3).
    unsafe { fclose(fluxo) }
}

unsafe extern "C" fn vfprintf(fluxo: *mut c_void, formato: *const u8, lista: *mut VaList) -> i32 {
    let mut texto = Vec::new();
    // SAFETY: como vfprintf(3): o formato termina em NUL, a lista tem os argumentos dele e o fluxo
    // está aberto; o vetor tem o tamanho passado.
    unsafe {
        let tamanho = errno::ou(formatar(&mut texto, formato, lista), -1);
        if tamanho >= 0 && fwrite(texto.as_ptr().cast(), 1, texto.len(), fluxo) < texto.len() {
            return -1;
        }
        tamanho
    }
}

unsafe extern "C" fn vsnprintf(
    destino: *mut u8,
    capacidade: usize,
    formato: *const u8,
    lista: *mut VaList,
) -> i32 {
    // SAFETY: como vsnprintf(3).
    unsafe {
        let mut bloco = Bloco::novo(destino, capacidade);
        let resultado = formatar(&mut bloco, formato, lista);
        bloco.terminar();
        errno::ou(resultado, -1)
    }
}

unsafe extern "C" fn vsnprintf_chk(
    destino: *mut u8,
    capacidade: usize,
    _opcoes: i32,
    tamanho: usize,
    formato: *const u8,
    lista: *mut VaList,
) -> i32 {
    textos::conferir_bloco("vsnprintf", "write into", capacidade, tamanho);
    // SAFETY: como vsnprintf(3).
    unsafe { vsnprintf(destino, capacidade, formato, lista) }
}

unsafe extern "C" fn vasprintf(
    destino: *mut *mut u8,
    formato: *const u8,
    lista: *mut VaList,
) -> i32 {
    let mut texto = Vec::new();
    // SAFETY: como vasprintf(3): o destino é gravável, e a lista tem os argumentos do formato.
    unsafe {
        let resultado = formatar(&mut texto, formato, lista);
        *destino = match resultado {
            Ok(_) => textos::duplicar(&texto),
            Err(_) => std::ptr::null_mut(),
        };
        if resultado.is_ok() && (*destino).is_null() {
            errno::definir(ENOMEM);
            return -1;
        }
        errno::ou(resultado, -1)
    }
}

/// O texto largo que não cabe é erro, e não corte.
unsafe extern "C" fn vswprintf(
    destino: *mut u32,
    capacidade: usize,
    formato: *const u32,
    lista: *mut VaList,
) -> i32 {
    if capacidade == 0 {
        errno::definir(EINVAL);
        return -1;
    }
    // SAFETY: como vswprintf(3).
    unsafe {
        let mut bloco = Bloco::novo(destino, capacidade);
        let resultado = formatar(&mut bloco, formato, lista);
        bloco.terminar();
        match resultado {
            Ok(tamanho) if tamanho as usize >= capacidade => {
                errno::definir(EOVERFLOW);
                -1
            }
            outro => errno::ou(outro, -1),
        }
    }
}

unsafe extern "C" fn vsscanf(texto: *const u8, formato: *const u8, lista: *mut VaList) -> i32 {
    // SAFETY: como vsscanf(3): os dois textos terminam em NUL, e a lista tem os ponteiros que o
    // formato pede.
    unsafe {
        let mut entrada = leitura::DoTexto::novo(crate::unidade::ate_o_nul(texto));
        leitura::ler(
            &mut entrada,
            crate::unidade::ate_o_nul(formato),
            &mut *lista,
        )
    }
}

unsafe extern "C" fn vfscanf(fluxo: *mut c_void, formato: *const u8, lista: *mut VaList) -> i32 {
    let fluxo = do_app(fluxo);
    // SAFETY: como vfscanf(3).
    unsafe {
        let _trava = Trava::nova(fluxo);
        let mut entrada = leitura::DoFluxo::novo(fluxo);
        leitura::ler(
            &mut entrada,
            crate::unidade::ate_o_nul(formato),
            &mut *lista,
        )
    }
}

entrada_variadica!(fn fprintf, fixos = 2, vfprintf);
entrada_variadica!(fn snprintf, fixos = 3, vsnprintf);
entrada_variadica!(fn swprintf, fixos = 3, vswprintf);
entrada_variadica!(fn sscanf, fixos = 2, vsscanf);
entrada_variadica!(fn fscanf, fixos = 2, vfscanf);

// As entradas em assembly só são citadas daqui: expandida em outro módulo, a função levaria a
// referência para onde elas não são geradas.
#[inline(never)]
pub fn exportacoes() -> Vec<Exportacao> {
    let mut simbolos = tabela! {
        "__fwrite_chk" => fwrite_chk,
        "__vsnprintf_chk" => vsnprintf_chk,
        "fclose" => fclose,
        "fdopen" => fdopen,
        "feof" => feof,
        "fflush" => fflush,
        "fgets" => fgets,
        "fileno" => fileno,
        "fopen" => fopen,
        "fprintf" => fprintf,
        "fputc" => fputc,
        "fputwc" => fputwc,
        "fread" => fread,
        "fscanf" => fscanf,
        "fseek" => fseek,
        "fseeko" => fseek,
        "ftell" => ftell,
        "ftello" => ftell,
        "fwrite" => fwrite,
        "getc" => getc,
        "getwc" => getwc,
        "pclose" => pclose,
        "popen" => popen,
        "setbuf" => setbuf,
        "snprintf" => snprintf,
        "sscanf" => sscanf,
        "swprintf" => swprintf,
        "ungetc" => ungetc,
        "ungetwc" => ungetwc,
        "vasprintf" => vasprintf,
        "vfprintf" => vfprintf,
        "vsnprintf" => vsnprintf,
        "vsscanf" => vsscanf,
    };
    simbolos.push(Exportacao {
        nome: "__sF",
        endereco: endereco_do_padrao(0),
    });
    simbolos.push(Exportacao {
        nome: "stderr",
        endereco: &raw const STDERR as usize,
    });
    simbolos
}

#[cfg(test)]
mod testes;
