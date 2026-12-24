// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O mapeamento de um Mach-O assinado, como o carregador do macOS o faz.

use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::ptr;

const MAGICO: u32 = 0xfeed_facf;
const TAMANHO_DO_CABECALHO: usize = 32;
/// `LC_CODE_SIGNATURE`.
const ASSINATURA: u32 = 0x1d;
/// `F_ADDFILESIGS_RETURN`.
const REGISTRAR_ASSINATURA: libc::c_int = 97;

/// `fsignatures_t`.
#[repr(C)]
struct Assinatura {
    /// Entra com o começo da parte assinada e sai com o fim dela.
    alcance: libc::off_t,
    inicio: *mut libc::c_void,
    tamanho: libc::size_t,
    tamanho_da_estrutura: libc::size_t,
    resumo: [u8; 20],
    tipo_do_resumo: libc::c_int,
}

/// Registra a assinatura do arquivo e o mapeia como executável; falso se ele não tem código do macOS.
pub fn mapear(caminho: &Path) -> io::Result<bool> {
    let arquivo = File::open(caminho)?;
    let Some((inicio, tamanho)) = assinatura(&arquivo)? else {
        return Ok(false);
    };
    let mut registro = Assinatura {
        alcance: 0,
        // Um deslocamento no arquivo, e não um endereço.
        inicio: ptr::without_provenance_mut(inicio as usize),
        tamanho: tamanho as usize,
        tamanho_da_estrutura: size_of::<Assinatura>(),
        resumo: [0; 20],
        tipo_do_resumo: 0,
    };
    // SAFETY: o descritor é válido, e o comando lê e escreve a estrutura, que tem o tamanho dito.
    if unsafe { libc::fcntl(arquivo.as_raw_fd(), REGISTRAR_ASSINATURA, &raw mut registro) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: um mapeamento novo, só de leitura e execução, que ninguém usa e que sai em seguida.
    unsafe {
        let endereco = libc::mmap(
            ptr::null_mut(),
            TAMANHO_DO_CABECALHO,
            libc::PROT_READ | libc::PROT_EXEC,
            libc::MAP_PRIVATE,
            arquivo.as_raw_fd(),
            0,
        );
        if endereco == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        libc::munmap(endereco, TAMANHO_DO_CABECALHO);
    }
    Ok(true)
}

/// Onde a assinatura fica num Mach-O de 64 bits, e o tamanho dela; `None` em outro arquivo.
pub fn assinatura(arquivo: &File) -> io::Result<Option<(u32, u32)>> {
    let mut cabecalho = [0; TAMANHO_DO_CABECALHO];
    if arquivo.read_at(&mut cabecalho, 0)? != TAMANHO_DO_CABECALHO
        || numero(&cabecalho, 0) != MAGICO
    {
        return Ok(None);
    }
    let mut comandos = vec![0; numero(&cabecalho, 20) as usize];
    arquivo.read_exact_at(&mut comandos, TAMANHO_DO_CABECALHO as u64)?;
    let mut resto = comandos.as_slice();
    while resto.len() >= 16 {
        if numero(resto, 0) == ASSINATURA {
            return Ok(Some((numero(resto, 8), numero(resto, 12))));
        }
        let tamanho = numero(resto, 4) as usize;
        resto = resto.get(tamanho.max(8)..).unwrap_or_default();
    }
    Ok(None)
}

fn numero(bytes: &[u8], posicao: usize) -> u32 {
    let quatro = bytes[posicao..].first_chunk().copied().unwrap_or_default();
    u32::from_le_bytes(quatro)
}
