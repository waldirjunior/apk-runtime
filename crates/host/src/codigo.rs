// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O código de um Runtime recém-instalado, conferido pelo macOS antes de um app precisar dele.
//!
//! Na primeira vez que um arquivo com código é mapeado como executável, o macOS o examina à procura de
//! programas maliciosos, e quem espera é o app: de 5 a 10 s na abertura e mais 5 s no primeiro WebView. O
//! resultado vale enquanto o arquivo for o mesmo. Aqui cada um é mapeado como o carregador do macOS faz, e
//! nada dele roda.

use std::fs::{self, File};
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

/// Prepara cada arquivo com código da pasta e das de dentro. Devolve quantos eram.
pub fn preparar(pasta: &Path) -> Result<usize, String> {
    let em = |caminho: &Path, erro: io::Error| format!("{}: {erro}", caminho.display());
    let mut quantos = 0;
    for item in fs::read_dir(pasta).map_err(|e| em(pasta, e))? {
        let item = item.map_err(|e| em(pasta, e))?;
        let caminho = item.path();
        let tipo = item.file_type().map_err(|e| em(&caminho, e))?;
        if tipo.is_dir() {
            quantos += preparar(&caminho)?;
        } else if tipo.is_file() && mapear(&caminho).map_err(|e| em(&caminho, e))? {
            quantos += 1;
        }
    }
    Ok(quantos)
}

/// Registra a assinatura do arquivo e o mapeia como executável; falso se ele não tem código do macOS.
fn mapear(caminho: &Path) -> io::Result<bool> {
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
fn assinatura(arquivo: &File) -> io::Result<Option<(u32, u32)>> {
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

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_que_tem_codigo_e_preparado() {
        let pasta = std::env::temp_dir().join(format!("codigo-{}", std::process::id()));
        fs::create_dir_all(pasta.join("dentro")).unwrap();
        let programa = std::env::current_exe().unwrap();
        fs::copy(&programa, pasta.join("dentro/programa")).unwrap();
        fs::write(pasta.join("curto"), "x").unwrap();
        fs::write(pasta.join("texto"), "x".repeat(100)).unwrap();
        assert_eq!(preparar(&pasta), Ok(1));

        // Com o código mudado depois de assinado, o arquivo ainda é mapeado: quem recusa é a execução. A
        // assinatura ilegível não é, e o motivo diz qual arquivo.
        let quebrado = pasta.join("quebrado");
        let mut bytes = fs::read(&programa).unwrap();
        let (inicio, _) = assinatura(&File::open(&programa).unwrap())
            .unwrap()
            .unwrap();
        bytes[inicio as usize..][..64].fill(0);
        fs::write(&quebrado, bytes).unwrap();
        let erro = preparar(&pasta).unwrap_err();
        assert!(erro.starts_with(&quebrado.display().to_string()), "{erro}");
        fs::remove_dir_all(&pasta).unwrap();
    }
}
