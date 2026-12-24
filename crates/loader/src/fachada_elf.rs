// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os arquivos ELF das bibliotecas de sistema em `/system/lib64` ([ADR 0004]).
//!
//! O código do app procura essas bibliotecas como arquivos: o SoLoader confere se o arquivo existe e
//! lê as dependências dele antes de carregar. O loader não as lê: ele usa a tabela de símbolos que
//! está no processo. O arquivo é gerado da mesma tabela, no build, e diz a verdade a quem o
//! inspeciona: o nome, as dependências e cada símbolo exportado. Todos apontam para uma instrução de
//! parada, porque o código não está ali.
//!
//! [ADR 0004]: ../../../docs/adr/0004-shims-de-host-em-vez-de-bionic-real.md

use crate::elf::PAGINA;
use crate::sistema::DEPENDENCIAS;

const CABECALHO: usize = 64;
const PROGRAMA: usize = 56;
const SIMBOLO: usize = 24;
/// `brk #1`.
const PARADA: u32 = 0xd420_0020;

/// Uma tabela de textos terminados em zero, que começa com o vazio.
struct Textos(Vec<u8>);

impl Textos {
    fn novo() -> Self {
        Textos(vec![0])
    }

    fn por(&mut self, texto: &[u8]) -> u32 {
        let posicao = self.0.len() as u32;
        self.0.extend(texto);
        self.0.push(0);
        posicao
    }
}

fn hash_sysv(nome: &[u8]) -> u32 {
    nome.iter().fold(0u32, |h, b| {
        let h = (h << 4).wrapping_add(u32::from(*b));
        let alto = h & 0xf000_0000;
        (h ^ alto >> 24) & !alto
    })
}

/// A tabela `DT_HASH` dos símbolos 1 a N, com os nomes dados.
fn tabela_de_hash(nomes: &[&[u8]]) -> Vec<u8> {
    let baldes = nomes.len().max(1);
    let mut primeiro = vec![0u32; baldes];
    let mut proximo = vec![0u32; nomes.len() + 1];
    for (i, nome) in nomes.iter().enumerate() {
        let balde = hash_sysv(nome) as usize % baldes;
        proximo[i + 1] = primeiro[balde];
        primeiro[balde] = i as u32 + 1;
    }
    [baldes as u32, proximo.len() as u32]
        .into_iter()
        .chain(primeiro)
        .chain(proximo)
        .flat_map(u32::to_le_bytes)
        .collect()
}

struct Secao {
    nome: &'static str,
    tipo: u32,
    marcas: u64,
    endereco: u64,
    deslocamento: usize,
    tamanho: usize,
    ligada: u32,
    informacao: u32,
    alinhamento: u64,
    elemento: u64,
}

/// O arquivo ELF da biblioteca de sistema `nome`, com os símbolos dados. No primeiro segmento, só
/// de leitura e execução, ficam as tabelas e a instrução de parada, com endereço igual ao
/// deslocamento; no segundo, a `.dynamic`, uma página adiante.
pub fn gerar(nome: &str, simbolos: &[&[u8]]) -> Vec<u8> {
    let mut textos = Textos::novo();
    let nomes: Vec<u32> = simbolos.iter().map(|s| textos.por(s)).collect();
    let soname = textos.por(nome.as_bytes());
    let dependencias: Vec<u32> = DEPENDENCIAS
        .iter()
        .filter(|d| **d != nome && nome != "libdl.so")
        .map(|d| textos.por(d.as_bytes()))
        .collect();

    let simbolos_em = CABECALHO + 3 * PROGRAMA;
    let hash_em = simbolos_em + (simbolos.len() + 1) * SIMBOLO;
    let hash = tabela_de_hash(simbolos);
    let codigo_em = hash_em + hash.len();
    let textos_em = codigo_em + 4;
    let dinamica_em = (textos_em + textos.0.len()).next_multiple_of(8);
    let dinamica_na_memoria = dinamica_em as u64 + PAGINA;

    const NEEDED: u64 = 1;
    let mut dinamica: Vec<(u64, u64)> = dependencias
        .iter()
        .map(|d| (NEEDED, u64::from(*d)))
        .collect();
    dinamica.extend([
        (14, u64::from(soname)),     // DT_SONAME
        (4, hash_em as u64),         // DT_HASH
        (5, textos_em as u64),       // DT_STRTAB
        (6, simbolos_em as u64),     // DT_SYMTAB
        (10, textos.0.len() as u64), // DT_STRSZ
        (11, SIMBOLO as u64),        // DT_SYMENT
        (0, 0),                      // DT_NULL
    ]);
    let tamanho_da_dinamica = dinamica.len() * 16;
    let fim = dinamica_em + tamanho_da_dinamica;

    let mut arquivo = Vec::new();
    let p32 = |a: &mut Vec<u8>, v: u32| a.extend(v.to_le_bytes());
    let p64 = |a: &mut Vec<u8>, v: u64| a.extend(v.to_le_bytes());

    let secoes = [
        Secao {
            nome: ".dynsym",
            tipo: 11,
            marcas: 2,
            endereco: simbolos_em as u64,
            deslocamento: simbolos_em,
            tamanho: hash_em - simbolos_em,
            ligada: 4,
            informacao: 1,
            alinhamento: 8,
            elemento: SIMBOLO as u64,
        },
        Secao {
            nome: ".hash",
            tipo: 5,
            marcas: 2,
            endereco: hash_em as u64,
            deslocamento: hash_em,
            tamanho: hash.len(),
            ligada: 1,
            informacao: 0,
            alinhamento: 4,
            elemento: 4,
        },
        Secao {
            nome: ".text",
            tipo: 1,
            marcas: 6,
            endereco: codigo_em as u64,
            deslocamento: codigo_em,
            tamanho: 4,
            ligada: 0,
            informacao: 0,
            alinhamento: 4,
            elemento: 0,
        },
        Secao {
            nome: ".dynstr",
            tipo: 3,
            marcas: 2,
            endereco: textos_em as u64,
            deslocamento: textos_em,
            tamanho: textos.0.len(),
            ligada: 0,
            informacao: 0,
            alinhamento: 1,
            elemento: 0,
        },
        Secao {
            nome: ".dynamic",
            tipo: 6,
            marcas: 3,
            endereco: dinamica_na_memoria,
            deslocamento: dinamica_em,
            tamanho: tamanho_da_dinamica,
            ligada: 4,
            informacao: 0,
            alinhamento: 8,
            elemento: 16,
        },
    ];
    let mut nomes_das_secoes = Textos::novo();
    let posicoes: Vec<u32> = secoes
        .iter()
        .map(|s| nomes_das_secoes.por(s.nome.as_bytes()))
        .collect();
    let nome_da_ultima = nomes_das_secoes.por(b".shstrtab");
    let secoes_em = (fim + nomes_das_secoes.0.len()).next_multiple_of(8);
    let quantas = secoes.len() as u16 + 2;

    arquivo.extend(b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0");
    p32(&mut arquivo, 3 | 183 << 16); // ET_DYN, EM_AARCH64
    p32(&mut arquivo, 1);
    p64(&mut arquivo, 0);
    p64(&mut arquivo, CABECALHO as u64);
    p64(&mut arquivo, secoes_em as u64);
    p32(&mut arquivo, 0);
    for campo in [
        CABECALHO as u16,
        PROGRAMA as u16,
        3,
        64,
        quantas,
        quantas - 1,
    ] {
        arquivo.extend(campo.to_le_bytes());
    }
    for (tipo, permissoes, deslocamento, endereco, tamanho, alinhamento) in [
        (1u32, 5u32, 0, 0, dinamica_em, PAGINA),
        (
            1,
            6,
            dinamica_em,
            dinamica_na_memoria,
            tamanho_da_dinamica,
            PAGINA,
        ),
        (
            2,
            6,
            dinamica_em,
            dinamica_na_memoria,
            tamanho_da_dinamica,
            8,
        ),
    ] {
        p32(&mut arquivo, tipo);
        p32(&mut arquivo, permissoes);
        p64(&mut arquivo, deslocamento as u64);
        for valor in [
            endereco,
            endereco,
            tamanho as u64,
            tamanho as u64,
            alinhamento,
        ] {
            p64(&mut arquivo, valor);
        }
    }
    arquivo.extend([0; SIMBOLO]);
    for nome in nomes {
        p32(&mut arquivo, nome);
        // STB_GLOBAL sem tipo, visível, na seção .text (a terceira).
        p32(&mut arquivo, 0x10 | 3 << 16);
        p64(&mut arquivo, codigo_em as u64);
        p64(&mut arquivo, 0);
    }
    arquivo.extend(&hash);
    p32(&mut arquivo, PARADA);
    arquivo.extend(&textos.0);
    arquivo.resize(dinamica_em, 0);
    for (marca, valor) in dinamica {
        p64(&mut arquivo, marca);
        p64(&mut arquivo, valor);
    }
    arquivo.extend(&nomes_das_secoes.0);
    arquivo.resize(secoes_em, 0);
    arquivo.extend([0; 64]);
    let ultima = Secao {
        nome: ".shstrtab",
        tipo: 3,
        marcas: 0,
        endereco: 0,
        deslocamento: fim,
        tamanho: nomes_das_secoes.0.len(),
        ligada: 0,
        informacao: 0,
        alinhamento: 1,
        elemento: 0,
    };
    let posicoes = posicoes.into_iter().chain([nome_da_ultima]);
    for (secao, nome) in secoes.iter().chain([&ultima]).zip(posicoes) {
        p32(&mut arquivo, nome);
        p32(&mut arquivo, secao.tipo);
        p64(&mut arquivo, secao.marcas);
        p64(&mut arquivo, secao.endereco);
        p64(&mut arquivo, secao.deslocamento as u64);
        p64(&mut arquivo, secao.tamanho as u64);
        p32(&mut arquivo, secao.ligada);
        p32(&mut arquivo, secao.informacao);
        p64(&mut arquivo, secao.alinhamento);
        p64(&mut arquivo, secao.elemento);
    }
    arquivo
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::elf::{Elf, NomeDeSimbolo};

    #[test]
    fn o_arquivo_gerado_diz_o_nome_as_dependencias_e_cada_simbolo() {
        let nomes: Vec<String> = (0..300).map(|i| format!("funcao_{i}")).collect();
        let simbolos: Vec<&[u8]> = nomes.iter().map(|n| n.as_bytes()).collect();
        for (nome, dependencias) in [
            ("libc.so", &["libdl.so"][..]),
            ("libdl.so", &[]),
            ("liblog.so", &["libc.so", "libdl.so"]),
        ] {
            let arquivo = gerar(nome, &simbolos);
            let elf = Elf::ler(&arquivo).unwrap();
            assert_eq!(elf.soname.as_deref(), Some(nome));
            assert_eq!(elf.dependencias, dependencias, "{nome}");
            let s = elf.segmento_das_tabelas();
            let tabelas = &arquivo[..s.no_arquivo as usize];
            for simbolo in &simbolos {
                let achado = elf
                    .procurar(tabelas, &NomeDeSimbolo::novo(simbolo))
                    .unwrap();
                let em = achado.valor as usize;
                assert_eq!(arquivo[em..em + 4], PARADA.to_le_bytes());
            }
            assert!(
                elf.procurar(tabelas, &NomeDeSimbolo::novo(b"outra"))
                    .is_none()
            );
            assert_eq!(elf.quantos_simbolos(), 301);
        }
    }

    #[test]
    fn biblioteca_sem_simbolo_nenhum() {
        let arquivo = gerar("libz.so", &[]);
        let elf = Elf::ler(&arquivo).unwrap();
        assert_eq!(elf.quantos_simbolos(), 1);
        assert_eq!(elf.dependencias, ["libc.so", "libdl.so"]);
    }
}
