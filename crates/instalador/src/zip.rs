// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O APK como arquivo ZIP: as entradas do diretório central e o conteúdo de uma delas. Só o que um
//! APK usa: sem ZIP64, sem cifra, entradas guardadas ou comprimidas por deflate.

use std::collections::HashMap;

use crate::leitura::{Resultado, bytes, u16_em, u32_em};

const FIM_DO_DIRETORIO: u32 = 0x0605_4b50;
const ENTRADA_DO_DIRETORIO: u32 = 0x0201_4b50;
const ENTRADA_LOCAL: u32 = 0x0403_4b50;
const TAMANHO_DO_FIM: usize = 22;
const MAIOR_COMENTARIO: usize = 0xffff;
const GUARDADA: u16 = 0;
const DEFLATE: u16 = 8;

#[derive(Debug)]
struct Entrada {
    nome: String,
    metodo: u16,
    crc: u32,
    comprimido: usize,
    tamanho: usize,
    local: usize,
}

#[derive(Debug)]
pub struct Zip<'a> {
    dados: &'a [u8],
    entradas: Vec<Entrada>,
    /// O lugar de cada uma na lista.
    lugares: HashMap<String, usize>,
    /// Onde começa o diretório central; antes dele fica o bloco de assinatura do APK.
    pub diretorio: usize,
    /// Onde começa o registro de fim do diretório.
    pub fim: usize,
}

impl<'a> Zip<'a> {
    pub fn ler(dados: &'a [u8]) -> Resultado<Zip<'a>> {
        let fim = dados
            .len()
            .checked_sub(TAMANHO_DO_FIM)
            .and_then(|ultimo| {
                (ultimo.saturating_sub(MAIOR_COMENTARIO)..=ultimo)
                    .rev()
                    .find(|&p| {
                        u32_em(dados, p) == Ok(FIM_DO_DIRETORIO)
                            && u16_em(dados, p + 20)
                                .is_ok_and(|c| p + TAMANHO_DO_FIM + usize::from(c) == dados.len())
                    })
            })
            .ok_or("não é um arquivo ZIP")?;
        let quantas = u16_em(dados, fim + 10)?;
        let diretorio = u32_em(dados, fim + 16)? as usize;
        if diretorio.checked_add(u32_em(dados, fim + 12)? as usize) != Some(fim) {
            return Err("diretório do ZIP inválido".into());
        }
        let mut entradas = Vec::with_capacity(usize::from(quantas));
        let mut lugares = HashMap::with_capacity(usize::from(quantas));
        let mut p = diretorio;
        for _ in 0..quantas {
            if u32_em(dados, p)? != ENTRADA_DO_DIRETORIO {
                return Err(format!("diretório do ZIP inválido na posição {p}"));
            }
            let nome = usize::from(u16_em(dados, p + 28)?);
            let extra = usize::from(u16_em(dados, p + 30)?);
            let comentario = usize::from(u16_em(dados, p + 32)?);
            let entrada = Entrada {
                metodo: u16_em(dados, p + 10)?,
                crc: u32_em(dados, p + 16)?,
                comprimido: u32_em(dados, p + 20)? as usize,
                tamanho: u32_em(dados, p + 24)? as usize,
                local: u32_em(dados, p + 42)? as usize,
                nome: String::from_utf8_lossy(bytes(dados, p + 46, nome)?).into_owned(),
            };
            // O Android também recusa: qual das duas valeria dependeria de quem lê.
            if lugares
                .insert(entrada.nome.clone(), entradas.len())
                .is_some()
            {
                return Err("ZIP com dois arquivos de mesmo nome".into());
            }
            entradas.push(entrada);
            p += 46 + nome + extra + comentario;
        }
        Ok(Zip {
            dados,
            entradas,
            lugares,
            diretorio,
            fim,
        })
    }

    pub fn nomes(&self) -> impl Iterator<Item = &str> {
        self.entradas.iter().map(|e| e.nome.as_str())
    }

    /// O tamanho do arquivo.
    pub fn tamanho(&self) -> usize {
        self.dados.len()
    }

    fn entrada(&self, nome: &str) -> Option<&Entrada> {
        self.lugares.get(nome).map(|lugar| &self.entradas[*lugar])
    }

    /// O tamanho que a entrada diz ter, aberta.
    pub fn tamanho_de(&self, nome: &str) -> Option<usize> {
        self.entrada(nome).map(|e| e.tamanho)
    }

    /// O conteúdo da entrada, conferido pelo tamanho e pelo CRC; nulo se ela não existe, e erro se passa de
    /// `maior` bytes.
    pub fn conteudo(&self, nome: &str, maior: usize) -> Resultado<Option<Vec<u8>>> {
        let Some(e) = self.entrada(nome) else {
            return Ok(None);
        };
        if u32_em(self.dados, e.local)? != ENTRADA_LOCAL {
            return Err(format!("{nome}: cabeçalho inválido"));
        }
        let inicio = e.local
            + 30
            + usize::from(u16_em(self.dados, e.local + 26)?)
            + usize::from(u16_em(self.dados, e.local + 28)?);
        let guardado = bytes(self.dados, inicio, e.comprimido)?;
        if e.tamanho > maior {
            return Err(format!("{nome}: {} bytes é demais", e.tamanho));
        }
        let conteudo = match e.metodo {
            GUARDADA => guardado.to_vec(),
            DEFLATE => miniz_oxide::inflate::decompress_to_vec_with_limit(guardado, e.tamanho)
                .map_err(|_| format!("{nome}: compressão inválida"))?,
            outro => return Err(format!("{nome}: compressão {outro} não atendida")),
        };
        if conteudo.len() != e.tamanho || crc32(&conteudo) != e.crc {
            return Err(format!("{nome}: conteúdo corrompido"));
        }
        Ok(Some(conteudo))
    }
}

/// O CRC-32 do ZIP (polinômio 0xEDB88320).
pub fn crc32(dados: &[u8]) -> u32 {
    !dados.iter().fold(!0u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |c, _| {
            (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())
        })
    })
}

#[cfg(test)]
pub mod testes {
    use super::*;

    /// Um ZIP com as entradas dadas; as de nome terminado em `+` são comprimidas, sem o `+` no nome.
    pub fn zip(entradas: &[(&str, &[u8])]) -> Vec<u8> {
        let mut dados = Vec::new();
        let mut diretorio = Vec::new();
        for (nome, conteudo) in entradas {
            let (nome, metodo, guardado) = match nome.strip_suffix('+') {
                Some(nome) => (
                    nome,
                    DEFLATE,
                    miniz_oxide::deflate::compress_to_vec(conteudo, 6),
                ),
                None => (*nome, GUARDADA, conteudo.to_vec()),
            };
            let local = dados.len() as u32;
            let mut comum = Vec::new();
            comum.extend(20u16.to_le_bytes());
            comum.extend(0u16.to_le_bytes());
            comum.extend(metodo.to_le_bytes());
            comum.extend([0; 4]);
            comum.extend(crc32(conteudo).to_le_bytes());
            comum.extend((guardado.len() as u32).to_le_bytes());
            comum.extend((conteudo.len() as u32).to_le_bytes());
            comum.extend((nome.len() as u16).to_le_bytes());
            comum.extend(0u16.to_le_bytes());
            dados.extend(ENTRADA_LOCAL.to_le_bytes());
            dados.extend(&comum);
            dados.extend(nome.as_bytes());
            dados.extend(&guardado);
            diretorio.extend(ENTRADA_DO_DIRETORIO.to_le_bytes());
            diretorio.extend(20u16.to_le_bytes());
            diretorio.extend(&comum);
            diretorio.extend([0; 10]);
            diretorio.extend(local.to_le_bytes());
            diretorio.extend(nome.as_bytes());
        }
        let inicio = dados.len() as u32;
        dados.extend(&diretorio);
        dados.extend(FIM_DO_DIRETORIO.to_le_bytes());
        dados.extend([0; 4]);
        dados.extend((entradas.len() as u16).to_le_bytes());
        dados.extend((entradas.len() as u16).to_le_bytes());
        dados.extend((diretorio.len() as u32).to_le_bytes());
        dados.extend(inicio.to_le_bytes());
        dados.extend(0u16.to_le_bytes());
        dados
    }

    #[test]
    fn crc_do_padrao() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn entradas_guardadas_e_comprimidas() {
        let longo = b"abc".repeat(1000);
        let dados = zip(&[("um", b"1"), ("pasta/dois+", &longo)]);
        let lido = Zip::ler(&dados).unwrap();
        assert_eq!(lido.nomes().collect::<Vec<_>>(), ["um", "pasta/dois"]);
        assert_eq!(lido.conteudo("um", usize::MAX).unwrap().unwrap(), b"1");
        assert_eq!(
            lido.conteudo("pasta/dois", usize::MAX).unwrap().unwrap(),
            longo
        );
        assert_eq!(lido.conteudo("três", usize::MAX).unwrap(), None);
        assert_eq!(u32_em(&dados, lido.diretorio), Ok(ENTRADA_DO_DIRETORIO));
        assert_eq!(u32_em(&dados, lido.fim), Ok(FIM_DO_DIRETORIO));
    }

    #[test]
    fn o_tamanho_do_conteudo_tem_limite() {
        let dados = zip(&[("um+", &[0; 100_000])]);
        assert!(dados.len() < 1000);
        let lido = Zip::ler(&dados).unwrap();
        assert_eq!(lido.tamanho_de("um"), Some(100_000));
        assert!(lido.conteudo("um", 100_000).unwrap().is_some());
        let erro = lido.conteudo("um", 99_999).unwrap_err();
        assert!(erro.contains("100000 bytes é demais"), "{erro}");
        // O que o conteúdo passa do tamanho dito também não sai.
        let mut mentira = dados.clone();
        for p in 0..mentira.len() - 4 {
            if mentira[p..p + 4] == 100_000u32.to_le_bytes() {
                mentira[p..p + 4].copy_from_slice(&10u32.to_le_bytes());
            }
        }
        assert!(Zip::ler(&mentira).unwrap().conteudo("um", 10).is_err());
    }

    #[test]
    fn dois_arquivos_de_mesmo_nome_nao_passam() {
        let erro = Zip::ler(&zip(&[("um", b"1"), ("dois", b""), ("um", b"2")])).unwrap_err();
        assert!(erro.contains("mesmo nome"), "{erro}");
    }

    #[test]
    fn arquivo_que_nao_e_zip_truncado_ou_corrompido_da_erro() {
        assert!(Zip::ler(b"").is_err());
        assert!(Zip::ler(&[0; 100]).is_err());
        let dados = zip(&[("um+", &b"abc".repeat(100))]);
        for tamanho in 0..dados.len() {
            assert!(Zip::ler(&dados[..tamanho]).is_err(), "{tamanho} bytes");
        }
        let mut corrompido = dados.clone();
        corrompido[34] ^= 0xff;
        let lido = Zip::ler(&corrompido).unwrap();
        assert!(lido.conteudo("um", usize::MAX).is_err());
    }
}
