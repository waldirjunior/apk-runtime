// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Arquivos, diretórios e descritores. Os caminhos são do Android, traduzidos pela fachada, e os
//! sinalizadores têm os valores do Android.

#[cfg_attr(target_os = "macos", path = "arquivos/macos.rs")]
#[cfg_attr(target_os = "linux", path = "arquivos/linux.rs")]
#[cfg_attr(target_os = "windows", path = "arquivos/windows.rs")]
mod do_sistema;
#[cfg(unix)]
mod posix;

use super::Resultado;
use crate::fachada::do_processo;

pub use do_sistema::{
    Diretorio, abrir, apagar, conferir_acesso, controlar, cortar, cortar_descritor,
    criar_diretorio, criar_link, criar_link_simbolico, datar, duplicar, eh_terminal, escrever,
    esperar_eventos, estado_do_caminho, estado_do_descritor, fechar, ler, ler_em, ler_link,
    mudar_de_diretorio, mudar_modo, mudar_modo_do_descritor, posicionar, renomear, resolver,
    sincronizar, travar, volume,
};

/// `AT_FDCWD` do Android.
pub const DIRETORIO_ATUAL: i32 = -100;

/// O que `stat` diz de um arquivo, com o número do aparelho no formato do Android e o dono visto
/// pelo app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estado {
    pub aparelho: u64,
    pub inode: u64,
    pub modo: u32,
    pub links: u32,
    pub uid: u32,
    pub gid: u32,
    pub aparelho_especial: u64,
    pub tamanho: i64,
    pub bloco: i32,
    pub blocos: i64,
    pub acesso: (i64, i64),
    pub modificacao: (i64, i64),
    pub mudanca: (i64, i64),
}

/// O que `statvfs` diz do sistema de arquivos, em blocos de `bloco` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    pub bloco: u64,
    pub blocos: u64,
    pub livres: u64,
    pub disponiveis: u64,
    pub arquivos: u64,
    pub arquivos_livres: u64,
    pub id: u64,
    pub so_leitura: bool,
    pub sem_setuid: bool,
    pub maior_nome: u64,
}

/// O diretório de trabalho do Android.
pub fn diretorio_atual() -> Vec<u8> {
    do_processo().diretorio_atual().into_bytes()
}

/// Uma data que `utimensat` grava.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Data {
    Agora,
    Mantida,
    Em { segundos: i64, nanos: i64 },
}

/// Copia até `tamanho` bytes de um descritor para outro. Com `posicao`, lê a partir dela sem mover a
/// do descritor. Devolve quantos copiou; menos que o pedido é o fim da origem ou um erro depois de
/// ter copiado algo.
pub fn copiar(saida: i32, entrada: i32, posicao: Option<i64>, tamanho: usize) -> Resultado<usize> {
    let mut bloco = vec![0u8; tamanho.min(64 * 1024)];
    let mut copiados = 0;
    while copiados < tamanho {
        let pedido = bloco.len().min(tamanho - copiados);
        let destino = bloco.as_mut_ptr().cast();
        // SAFETY: o bloco tem pelo menos `pedido` bytes.
        let lidos = unsafe {
            match posicao {
                Some(posicao) => ler_em(entrada, destino, pedido, posicao + copiados as i64),
                None => ler(entrada, destino, pedido),
            }
        };
        let escritos = lidos.and_then(|lidos| {
            let mut feitos = 0;
            while feitos < lidos {
                // SAFETY: os bytes de `feitos` a `lidos` foram lidos acima.
                feitos +=
                    unsafe { escrever(saida, bloco[feitos..].as_ptr().cast(), lidos - feitos) }?;
            }
            Ok(lidos)
        });
        match escritos {
            Ok(0) => break,
            Ok(n) => copiados += n,
            Err(erro) if copiados == 0 => return Err(erro),
            Err(_) => break,
        }
    }
    Ok(copiados)
}

/// Uma entrada de diretório. O tipo tem os números de `DT_*`, iguais nos dois sistemas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub inode: u64,
    pub tipo: u8,
    pub nome: Vec<u8>,
}
