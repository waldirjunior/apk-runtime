// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A escolha de fonte do macOS, pelo Core Text: a fonte com que o sistema desenha um texto num
//! idioma quando a do app não o cobre.

use std::ffi::{CStr, OsStr, c_char, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

pub use super::posix::*;

type CfTypeRef = *const c_void;

#[repr(C)]
struct CfRange {
    posicao: isize,
    tamanho: isize,
}

const UTF8: u32 = 0x0800_0100;
const MAIOR_TEXTO: usize = 1024;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithBytes(
        alocador: CfTypeRef,
        bytes: *const u8,
        tamanho: isize,
        codificacao: u32,
        externo: u8,
    ) -> CfTypeRef;
    fn CFStringGetLength(texto: CfTypeRef) -> isize;
    fn CFStringGetCString(
        texto: CfTypeRef,
        destino: *mut c_char,
        tamanho: isize,
        codificacao: u32,
    ) -> u8;
    fn CFURLGetFileSystemRepresentation(
        url: CfTypeRef,
        absoluto: u8,
        destino: *mut u8,
        tamanho: isize,
    ) -> u8;
    fn CFRelease(objeto: CfTypeRef);
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTFontURLAttribute: CfTypeRef;
    fn CTFontCreateWithName(nome: CfTypeRef, tamanho: f64, matriz: *const c_void) -> CfTypeRef;
    fn CTFontCreateForStringWithLanguage(
        fonte: CfTypeRef,
        texto: CfTypeRef,
        trecho: CfRange,
        idioma: CfTypeRef,
    ) -> CfTypeRef;
    fn CTFontCopyPostScriptName(fonte: CfTypeRef) -> CfTypeRef;
    fn CTFontCopyAttribute(fonte: CfTypeRef, atributo: CfTypeRef) -> CfTypeRef;
}

/// Um objeto do Core Foundation, liberado no fim; nulo se a função não o devolveu.
struct Objeto(CfTypeRef);

impl Drop for Objeto {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: referência recebida de uma função Create ou Copy, liberada uma vez.
            unsafe { CFRelease(self.0) };
        }
    }
}

fn texto(texto: &str) -> Objeto {
    // SAFETY: os bytes são UTF-8 e copiados pela função.
    Objeto(unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            texto.as_ptr(),
            texto.len() as isize,
            UTF8,
            0,
        )
    })
}

/// O arquivo e o nome PostScript de uma fonte do Core Text; nulo se ela não está num arquivo.
fn arquivo_e_nome(fonte: &Objeto) -> Option<(PathBuf, String)> {
    // SAFETY: fonte válida; os destinos têm o tamanho dado, e só são lidos quando a função diz que os
    // preencheu.
    unsafe {
        let nome = Objeto(CTFontCopyPostScriptName(fonte.0));
        let url = Objeto(CTFontCopyAttribute(fonte.0, kCTFontURLAttribute));
        if url.0.is_null() {
            return None;
        }
        let mut caminho = [0u8; MAIOR_TEXTO];
        let mut postscript = [0; MAIOR_TEXTO];
        let tamanho = MAIOR_TEXTO as isize;
        if CFURLGetFileSystemRepresentation(url.0, 1, caminho.as_mut_ptr(), tamanho) == 0
            || CFStringGetCString(nome.0, postscript.as_mut_ptr(), tamanho, UTF8) == 0
        {
            return None;
        }
        let caminho = CStr::from_bytes_until_nul(&caminho).ok()?;
        Some((
            PathBuf::from(OsStr::from_bytes(caminho.to_bytes())),
            CStr::from_ptr(postscript.as_ptr())
                .to_str()
                .ok()?
                .to_owned(),
        ))
    }
}

fn com_nome(nome: &str) -> Objeto {
    // SAFETY: a função copia o que usa do nome.
    Objeto(unsafe { CTFontCreateWithName(texto(nome).0, 16.0, std::ptr::null()) })
}

/// A fonte de nome PostScript dado, se o macOS a tem.
pub fn fonte_de_nome(nome: &str) -> Option<(PathBuf, String)> {
    // Sem a fonte pedida, o Core Text dá outra.
    arquivo_e_nome(&com_nome(nome)).filter(|(_, achado)| achado == nome)
}

/// A fonte com que o macOS desenha a amostra no idioma.
pub fn fonte_do_sistema(amostra: &str, idioma: &str) -> Option<(PathBuf, String)> {
    let (amostra, idioma_pedido) = (texto(amostra), texto(idioma));
    let idioma = if idioma.is_empty() {
        std::ptr::null()
    } else {
        idioma_pedido.0
    };
    let base = com_nome("Helvetica");
    // SAFETY: objetos válidos, com a posse do que a função cria em `Objeto`.
    let fonte = Objeto(unsafe {
        let trecho = CfRange {
            posicao: 0,
            tamanho: CFStringGetLength(amostra.0),
        };
        CTFontCreateForStringWithLanguage(base.0, amostra.0, trecho, idioma)
    });
    arquivo_e_nome(&fonte)
}
