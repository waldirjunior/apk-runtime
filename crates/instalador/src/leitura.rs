// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Leitura de inteiros little-endian de um arquivo, com erro no lugar de pânico no fim dele.

use std::cell::Cell;

pub type Resultado<T> = Result<T, String>;

/// Quanto ainda se faz com um arquivo. Os formatos dizem quantos itens há e onde cada um está, e um arquivo
/// pequeno pode apontar milhões de vezes para o mesmo lugar: quem o lê gasta daqui, e o que acabaria com a
/// memória ou com o tempo é só um erro.
pub struct Folego(Cell<usize>);

impl Folego {
    pub fn novo(quanto: usize) -> Folego {
        Folego(Cell::new(quanto))
    }

    pub fn gastar(&self, quanto: usize) -> Resultado<()> {
        let resto = self.0.get().checked_sub(quanto);
        self.0.set(resto.unwrap_or(0));
        resto
            .map(|_| ())
            .ok_or_else(|| "pede mais trabalho do que um arquivo deste tamanho daria".into())
    }
}

pub fn bytes(dados: &[u8], posicao: usize, tamanho: usize) -> Resultado<&[u8]> {
    posicao
        .checked_add(tamanho)
        .and_then(|fim| dados.get(posicao..fim))
        .ok_or_else(|| format!("arquivo truncado na posição {posicao}"))
}

pub fn u8_em(dados: &[u8], posicao: usize) -> Resultado<u8> {
    Ok(bytes(dados, posicao, 1)?[0])
}

pub fn u16_em(dados: &[u8], posicao: usize) -> Resultado<u16> {
    let b = bytes(dados, posicao, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

pub fn u32_em(dados: &[u8], posicao: usize) -> Resultado<u32> {
    let b = bytes(dados, posicao, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub fn u64_em(dados: &[u8], posicao: usize) -> Resultado<u64> {
    let baixo = u64::from(u32_em(dados, posicao)?);
    let alto = u64::from(u32_em(dados, posicao + 4)?);
    Ok(alto << 32 | baixo)
}
