// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fluxos de arquivo (`FILE`) do hospedeiro, identificados pelo ponteiro dele. Cada função se
//! comporta como a da libc de mesmo papel; na falha, o errno do Android sai por [`ultimo_erro`].

use std::ffi::{CStr, c_void};

use super::{Resultado, conferir};

/// Um `FILE*` do hospedeiro.
pub type Fluxo = *mut libc::FILE;

unsafe extern "C" {
    static __stdinp: Fluxo;
    static __stdoutp: Fluxo;
    static __stderrp: Fluxo;
    fn flockfile(fluxo: Fluxo);
    fn funlockfile(fluxo: Fluxo);
}

pub fn ultimo_erro() -> i32 {
    super::ultimo_erro()
}

/// Entrada (0), saída (1) ou erro (2) padrão.
pub fn padrao(qual: usize) -> Fluxo {
    // SAFETY: as três variáveis são da libc e valem desde o início do processo.
    unsafe {
        match qual {
            0 => __stdinp,
            1 => __stdoutp,
            _ => __stderrp,
        }
    }
}

/// `caminho` é do Android.
pub fn abrir(caminho: &CStr, modo: &CStr) -> Resultado<Fluxo> {
    // SAFETY: duas strings C vivas durante a chamada.
    let fluxo =
        unsafe { crate::exportacoes_da_libc::host_libc_fopen(caminho.as_ptr(), modo.as_ptr()) };
    if fluxo.is_null() {
        Err(ultimo_erro())
    } else {
        Ok(fluxo)
    }
}

pub fn do_descritor(descritor: i32, modo: &CStr) -> Resultado<Fluxo> {
    // SAFETY: o modo é uma string C; descritor inválido volta como erro.
    let fluxo = unsafe { libc::fdopen(descritor, modo.as_ptr()) };
    if fluxo.is_null() {
        Err(ultimo_erro())
    } else {
        Ok(fluxo)
    }
}

/// # Safety
/// O fluxo está aberto e deixa de ser usado.
pub unsafe fn fechar(fluxo: Fluxo) -> Resultado<()> {
    // SAFETY: pelo contrato da função.
    conferir(unsafe { libc::fclose(fluxo) }).map(drop)
}

/// Todos os fluxos, se `fluxo` for nulo.
///
/// # Safety
/// O fluxo é nulo ou está aberto.
pub unsafe fn descarregar(fluxo: Fluxo) -> Resultado<()> {
    // SAFETY: pelo contrato da função.
    conferir(unsafe { libc::fflush(fluxo) }).map(drop)
}

/// # Safety
/// O fluxo está aberto e `destino` é gravável por `tamanho * quantos` bytes.
pub unsafe fn ler(destino: *mut c_void, tamanho: usize, quantos: usize, fluxo: Fluxo) -> usize {
    // SAFETY: pelo contrato da função.
    unsafe { libc::fread(destino, tamanho, quantos, fluxo) }
}

/// # Safety
/// O fluxo está aberto e `origem` é legível por `tamanho * quantos` bytes.
pub unsafe fn escrever(
    origem: *const c_void,
    tamanho: usize,
    quantos: usize,
    fluxo: Fluxo,
) -> usize {
    // SAFETY: pelo contrato da função.
    unsafe { libc::fwrite(origem, tamanho, quantos, fluxo) }
}

/// O próximo byte, ou `None` no fim do arquivo ou em erro.
///
/// # Safety
/// O fluxo está aberto.
pub unsafe fn ler_byte(fluxo: Fluxo) -> Option<u8> {
    // SAFETY: pelo contrato da função.
    u8::try_from(unsafe { libc::fgetc(fluxo) }).ok()
}

/// Devolve o byte ao fluxo, para ser o próximo lido.
///
/// # Safety
/// O fluxo está aberto.
pub unsafe fn devolver_byte(byte: u8, fluxo: Fluxo) -> bool {
    // SAFETY: pelo contrato da função.
    unsafe { libc::ungetc(i32::from(byte), fluxo) != libc::EOF }
}

/// # Safety
/// O fluxo está aberto.
pub unsafe fn posicionar(fluxo: Fluxo, posicao: i64, origem: i32) -> Resultado<()> {
    // SAFETY: pelo contrato da função.
    conferir(unsafe { libc::fseeko(fluxo, posicao, origem) }).map(drop)
}

/// # Safety
/// O fluxo está aberto.
pub unsafe fn posicao(fluxo: Fluxo) -> Resultado<i64> {
    // SAFETY: pelo contrato da função.
    let posicao = unsafe { libc::ftello(fluxo) };
    if posicao < 0 {
        Err(ultimo_erro())
    } else {
        Ok(posicao)
    }
}

/// # Safety
/// O fluxo está aberto.
pub unsafe fn no_fim(fluxo: Fluxo) -> bool {
    // SAFETY: pelo contrato da função.
    unsafe { libc::feof(fluxo) != 0 }
}

/// # Safety
/// O fluxo está aberto.
pub unsafe fn em_erro(fluxo: Fluxo) -> bool {
    // SAFETY: pelo contrato da função.
    unsafe { libc::ferror(fluxo) != 0 }
}

/// # Safety
/// O fluxo está aberto.
pub unsafe fn descritor(fluxo: Fluxo) -> Resultado<i32> {
    // SAFETY: pelo contrato da função.
    conferir(unsafe { libc::fileno(fluxo) })
}

/// Um fluxo travado para a thread que o tem: as operações de outras threads esperam.
pub struct Trava(Fluxo);

impl Trava {
    /// # Safety
    /// O fluxo continua aberto enquanto a trava viver.
    pub unsafe fn nova(fluxo: Fluxo) -> Trava {
        // SAFETY: pelo contrato da função.
        unsafe { flockfile(fluxo) };
        Trava(fluxo)
    }
}

impl Drop for Trava {
    fn drop(&mut self) {
        // SAFETY: travado por esta thread em `nova`, e ainda aberto.
        unsafe { funlockfile(self.0) };
    }
}

/// Troca o buffer do fluxo; nulo deixa o fluxo sem buffer.
///
/// # Safety
/// O fluxo está aberto, e o bloco, se houver, tem `tamanho` bytes e vive até ele fechar.
pub unsafe fn definir_buffer(fluxo: Fluxo, bloco: *mut libc::c_char, tamanho: usize) {
    let modo = if bloco.is_null() {
        libc::_IONBF
    } else {
        libc::_IOFBF
    };
    // SAFETY: pelo contrato da função.
    unsafe { libc::setvbuf(fluxo, bloco, modo, tamanho) };
}
