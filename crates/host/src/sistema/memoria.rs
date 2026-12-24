// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Memória do processo: o alocador e os mapeamentos.

use std::ops::Range;

use super::{Resultado, erro};

#[cfg_attr(target_os = "macos", path = "memoria/macos.rs")]
#[cfg_attr(target_os = "linux", path = "memoria/linux.rs")]
#[cfg_attr(target_os = "windows", path = "memoria/windows.rs")]
mod do_sistema;

#[cfg(unix)]
mod posix;

pub use do_sistema::{
    aconselhar, alocar, alocar_alinhado, alocar_zerado, desmapear, destravar, ler, liberar, mapear,
    proteger, realocar, regiao, tamanho_da_pagina, travar,
};

/// `PROT_*` do Android, os mesmos números nos três sistemas.
pub const LEITURA: i32 = 1;
pub const ESCRITA: i32 = 2;

/// Um pedido de mapeamento. `descritor` nulo é memória anônima.
#[derive(Clone, Copy, Debug)]
pub struct Pedido {
    pub endereco: usize,
    pub tamanho: usize,
    /// Bits `PROT_*`.
    pub protecao: i32,
    pub compartilhado: bool,
    pub fixo: bool,
    pub sem_reserva: bool,
    pub descritor: Option<i32>,
    pub deslocamento: i64,
}

/// O uso que o programa espera fazer de uma faixa (`madvise`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conselho {
    Normal,
    Aleatorio,
    Sequencial,
    VaiPrecisar,
    /// O conteúdo pode sumir quando o sistema precisar da memória.
    Livre,
}

/// As páginas inteiras que a faixa toca; `None` se o começo não é de página ou se ela não cabe no
/// espaço de endereços.
pub fn paginas(endereco: usize, tamanho: usize) -> Option<Range<usize>> {
    let pagina = tamanho_da_pagina();
    if !endereco.is_multiple_of(pagina) {
        return None;
    }
    let fim = endereco
        .checked_add(tamanho)?
        .checked_next_multiple_of(pagina)?;
    Some(endereco..fim)
}

/// Descarta o conteúdo das páginas. No Linux, a memória anônima volta zerada na leitura seguinte, e o
/// app conta com isso; no macOS o conselho de mesmo nome não garante nada. Cada trecho anônimo é
/// mapeado de novo no lugar, com a mesma proteção; o trecho de arquivo é relido dele quando faltar.
///
/// # Safety
/// O conteúdo da faixa não é mais usado.
unsafe fn descartar(faixa: Range<usize>) -> Resultado<()> {
    let mut inicio = faixa.start;
    while inicio < faixa.end {
        let regiao = regiao(inicio)
            .filter(|r| r.inicio <= inicio)
            .ok_or(erro::ENOMEM)?;
        let fim = regiao.fim.min(faixa.end);
        if regiao.anonima {
            let pedido = Pedido {
                endereco: inicio,
                tamanho: fim - inicio,
                protecao: regiao.protecao,
                compartilhado: false,
                fixo: true,
                sem_reserva: false,
                descritor: None,
                deslocamento: 0,
            };
            // SAFETY: o trecho é do app, que não usa mais o conteúdo.
            unsafe { mapear(&pedido) }?;
        }
        inicio = fim;
    }
    Ok(())
}

/// O `madvise` do Android: `conselho` tem o valor de lá, e descartar memória anônima a deixa zerada.
///
/// # Safety
/// Como madvise(2): o conteúdo de uma faixa descartada ou livre não é mais usado.
pub unsafe fn aconselhar_como_no_linux(
    endereco: usize,
    tamanho: usize,
    conselho: i32,
) -> Resultado<()> {
    let faixa = paginas(endereco, tamanho).ok_or(erro::EINVAL)?;
    if faixa.is_empty() {
        return Ok(());
    }
    let conselho = match conselho {
        0 => Conselho::Normal,
        1 => Conselho::Aleatorio,
        2 => Conselho::Sequencial,
        3 => Conselho::VaiPrecisar,
        // SAFETY: pelo contrato da função.
        4 => return unsafe { descartar(faixa) },
        8 => Conselho::Livre,
        // Os demais são do Linux (fusão de páginas, relato de queda, páginas frias): EINVAL, como
        // num kernel sem o recurso.
        _ => return Err(erro::EINVAL),
    };
    // SAFETY: pelo contrato da função.
    unsafe { aconselhar(faixa.start, faixa.len(), conselho) }
}

/// Um trecho do mapa de memória do processo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Regiao {
    pub inicio: usize,
    pub fim: usize,
    pub protecao: i32,
    /// Memória privada do processo, sem arquivo por trás.
    pub anonima: bool,
}
