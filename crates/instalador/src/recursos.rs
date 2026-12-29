// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os formatos binários de recursos do Android (`ResourceTypes.h`), só o que o Instalador lê: os
//! elementos e atributos de um XML compilado (o manifesto) e o texto de um recurso da tabela
//! `resources.arsc`, na configuração padrão.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::leitura::{Folego, Resultado, bytes, u8_em, u16_em, u32_em};

const TEXTOS: u16 = 0x0001;
const TABELA: u16 = 0x0002;
const XML: u16 = 0x0003;
const COMECO_DE_ELEMENTO: u16 = 0x0102;
const FIM_DE_ELEMENTO: u16 = 0x0103;
const IDS_DOS_ATRIBUTOS: u16 = 0x0180;
const PACOTE: u16 = 0x0200;
const TIPO: u16 = 0x0201;

const NENHUM: u32 = 0xffff_ffff;

/// O tamanho de um atributo (`ResXMLTree_attribute`), o menor que o Android aceita.
const ATRIBUTO: usize = 20;
/// O que há num começo de elemento antes dos atributos (`ResXMLTree_attrExt`).
const ELEMENTO: usize = 20;
/// Quantos elementos cabem um dentro do outro. Um manifesto usa cinco.
const MAIOR_PROFUNDIDADE: usize = 16;
/// Quantos bytes de texto se leem por byte do arquivo. Cada texto é lido uma vez, e o UTF-16 vira no máximo
/// uma vez e meia o tamanho dele: passar disto é ter textos uns por cima dos outros.
const TEXTO_POR_BYTE: usize = 4;
/// Quantos blocos e entradas da tabela de recursos se olham por APK. A tabela dos maiores apps tem uns dez mil
/// blocos, vistos uma vez por recurso que o manifesto cita.
const PASSOS_NA_TABELA: usize = 20_000_000;

/// Um bloco: o tipo, a posição, o tamanho do cabeçalho e o tamanho inteiro.
#[derive(Clone, Copy)]
struct Bloco {
    tipo: u16,
    inicio: usize,
    cabecalho: usize,
    tamanho: usize,
}

fn bloco(dados: &[u8], inicio: usize) -> Resultado<Bloco> {
    let b = Bloco {
        tipo: u16_em(dados, inicio)?,
        inicio,
        cabecalho: usize::from(u16_em(dados, inicio + 2)?),
        tamanho: u32_em(dados, inicio + 4)? as usize,
    };
    if b.cabecalho < 8 || b.tamanho < b.cabecalho {
        return Err(format!("bloco de recursos inválido na posição {inicio}"));
    }
    bytes(dados, inicio, b.tamanho)?;
    Ok(b)
}

/// Os blocos dentro de outro, a partir do fim do cabeçalho dele. Depois de um erro não vem mais nenhum.
fn blocos(dados: &[u8], pai: Bloco) -> impl Iterator<Item = Resultado<Bloco>> {
    let fim = pai.inicio + pai.tamanho;
    let mut posicao = pai.inicio + pai.cabecalho;
    std::iter::from_fn(move || {
        if posicao >= fim {
            return None;
        }
        let filho = bloco(dados, posicao);
        posicao = filho.as_ref().map_or(fim, |f| posicao + f.tamanho);
        Some(filho)
    })
}

/// O primeiro bloco deste tipo dentro de outro.
fn primeiro(dados: &[u8], pai: Bloco, tipo: u16) -> Resultado<Option<Bloco>> {
    blocos(dados, pai)
        .find(|b| b.as_ref().map_or(true, |b| b.tipo == tipo))
        .transpose()
}

/// O conjunto de textos de um bloco `TEXTOS`, em UTF-8 ou UTF-16.
struct Textos<'a> {
    dados: &'a [u8],
    b: Bloco,
    quantos: usize,
    utf8: bool,
    comeco: usize,
    /// Os já lidos. Um nome se repete em milhares de elementos, e é um só na memória.
    lidos: RefCell<HashMap<u32, Rc<str>>>,
    folego: Folego,
}

impl<'a> Textos<'a> {
    fn ler(dados: &'a [u8], b: Bloco) -> Resultado<Textos<'a>> {
        Ok(Textos {
            dados,
            b,
            quantos: u32_em(dados, b.inicio + 8)? as usize,
            utf8: u32_em(dados, b.inicio + 16)? & 0x100 != 0,
            comeco: b.inicio + u32_em(dados, b.inicio + 20)? as usize,
            lidos: RefCell::default(),
            folego: Folego::novo(TEXTO_POR_BYTE * dados.len()),
        })
    }

    fn texto(&self, indice: u32) -> Resultado<Rc<str>> {
        if let Some(lido) = self.lidos.borrow().get(&indice) {
            return Ok(Rc::clone(lido));
        }
        let lido: Rc<str> = self.ler_texto(indice as usize)?.into();
        self.lidos.borrow_mut().insert(indice, Rc::clone(&lido));
        Ok(lido)
    }

    fn ler_texto(&self, indice: usize) -> Resultado<String> {
        if indice >= self.quantos {
            return Err(format!("texto {indice} fora do conjunto"));
        }
        let desvio = u32_em(self.dados, self.b.inicio + self.b.cabecalho + 4 * indice)? as usize;
        let mut p = self.comeco + desvio;
        if self.utf8 {
            // O tamanho em UTF-16, que não interessa, e depois o em bytes, cada um em um ou dois
            // bytes.
            let mut tamanho = 0;
            for _ in 0..2 {
                let primeiro = usize::from(u8_em(self.dados, p)?);
                p += 1;
                tamanho = primeiro;
                if primeiro & 0x80 != 0 {
                    tamanho = (primeiro & 0x7f) << 8 | usize::from(u8_em(self.dados, p)?);
                    p += 1;
                }
            }
            self.folego.gastar(tamanho)?;
            return Ok(de_utf8_modificado(bytes(self.dados, p, tamanho)?));
        }
        let mut tamanho = usize::from(u16_em(self.dados, p)?);
        p += 2;
        if tamanho & 0x8000 != 0 {
            tamanho = (tamanho & 0x7fff) << 16 | usize::from(u16_em(self.dados, p)?);
            p += 2;
        }
        self.folego.gastar(2 * tamanho)?;
        let unidades: Vec<u16> = bytes(self.dados, p, 2 * tamanho)?
            .chunks_exact(2)
            .map(|u| u16::from_le_bytes([u[0], u[1]]))
            .collect();
        Ok(String::from_utf16_lossy(&unidades))
    }
}

/// O texto em UTF-8 modificado, a forma em que o aapt2 grava os conjuntos em UTF-8: um caractere fora
/// do plano básico vai como as duas metades do UTF-16, de três bytes cada. O UTF-8 comum também vale.
/// Sequência inválida vira o caractere de substituição.
fn de_utf8_modificado(dados: &[u8]) -> String {
    let mut unidades = Vec::with_capacity(dados.len());
    let mut p = 0;
    while let Some(&primeiro) = dados.get(p) {
        let (tamanho, inicial) = match primeiro {
            0x00..=0x7f => (1, primeiro),
            0xc0..=0xdf => (2, primeiro & 0x1f),
            0xe0..=0xef => (3, primeiro & 0x0f),
            0xf0..=0xf7 => (4, primeiro & 0x07),
            _ => (0, 0),
        };
        let seguintes = dados.get(p + 1..p + tamanho.max(1)).unwrap_or_default();
        let inteira = tamanho > 0
            && seguintes.len() + 1 == tamanho
            && seguintes.iter().all(|b| b & 0xc0 == 0x80);
        if !inteira {
            unidades.push(char::REPLACEMENT_CHARACTER as u16);
            p += 1;
            continue;
        }
        let codigo = seguintes
            .iter()
            .fold(u32::from(inicial), |c, b| c << 6 | u32::from(b & 0x3f));
        match (u16::try_from(codigo), char::from_u32(codigo)) {
            (Ok(unidade), _) => unidades.push(unidade),
            (_, Some(c)) => unidades.extend_from_slice(c.encode_utf16(&mut [0; 2])),
            _ => unidades.push(char::REPLACEMENT_CHARACTER as u16),
        }
        p += tamanho;
    }
    String::from_utf16_lossy(&unidades)
}

/// O valor de um atributo ou de um recurso.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Valor {
    Texto(Rc<str>),
    Referencia(u32),
    Inteiro(u32),
}

fn valor(dados: &[u8], posicao: usize, textos: &Textos) -> Resultado<Option<Valor>> {
    let dado = u32_em(dados, posicao + 4)?;
    Ok(match u8_em(dados, posicao + 3)? {
        0x01 => Some(Valor::Referencia(dado)),
        0x03 => Some(Valor::Texto(textos.texto(dado)?)),
        0x10..=0x1f => Some(Valor::Inteiro(dado)),
        _ => None,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Atributo {
    /// O id do atributo do Android (`android:label`), ou 0 se ele não é do Android.
    pub id: u32,
    pub nome: Rc<str>,
    pub valor: Option<Valor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Elemento {
    /// Os nomes dos elementos da raiz até este.
    pub caminho: Vec<Rc<str>>,
    pub atributos: Vec<Atributo>,
}

impl Elemento {
    pub fn esta_em(&self, caminho: &[&str]) -> bool {
        self.caminho
            .iter()
            .map(|nome| &**nome)
            .eq(caminho.iter().copied())
    }
}

/// Os elementos de um XML compilado, na ordem em que começam.
pub fn ler_xml(dados: &[u8]) -> Resultado<Vec<Elemento>> {
    let raiz = bloco(dados, 0)?;
    if raiz.tipo != XML {
        return Err("não é um XML compilado do Android".into());
    }
    let textos = primeiro(dados, raiz, TEXTOS)?.ok_or("XML compilado sem textos")?;
    let textos = Textos::ler(dados, textos)?;
    let ids = primeiro(dados, raiz, IDS_DOS_ATRIBUTOS)?;
    let id_do_nome = |indice: u32| match ids {
        Some(b) if b.cabecalho + 4 * indice as usize + 4 <= b.tamanho => {
            u32_em(dados, b.inicio + b.cabecalho + 4 * indice as usize)
        }
        _ => Ok(0),
    };
    let mut caminho = Vec::new();
    let mut elementos = Vec::new();
    for b in blocos(dados, raiz) {
        let b = b?;
        let corpo = b.inicio + b.cabecalho;
        match b.tipo {
            COMECO_DE_ELEMENTO => {
                if caminho.len() == MAIOR_PROFUNDIDADE {
                    return Err(format!(
                        "mais de {MAIOR_PROFUNDIDADE} elementos um dentro do outro"
                    ));
                }
                caminho.push(textos.texto(u32_em(dados, corpo + 4)?)?);
                let primeiro = corpo + usize::from(u16_em(dados, corpo + 8)?);
                let tamanho = usize::from(u16_em(dados, corpo + 10)?);
                let quantos = usize::from(u16_em(dados, corpo + 12)?);
                // Como no Android: os atributos têm um tamanho mínimo e ficam dentro do elemento.
                let cabem = b.tamanho >= b.cabecalho + ELEMENTO
                    && (quantos == 0
                        || tamanho >= ATRIBUTO
                            && primeiro + quantos * tamanho <= b.inicio + b.tamanho);
                if !cabem {
                    return Err(format!(
                        "elemento com atributos fora dele na posição {}",
                        b.inicio
                    ));
                }
                let mut atributos = Vec::with_capacity(quantos);
                for i in 0..quantos {
                    let p = primeiro + i * tamanho;
                    let nome = u32_em(dados, p + 4)?;
                    let cru = u32_em(dados, p + 8)?;
                    atributos.push(Atributo {
                        id: id_do_nome(nome)?,
                        nome: textos.texto(nome)?,
                        // Como no Android, vale o valor com tipo; o texto cru, que algumas ferramentas
                        // gravam ao lado de um número, só serve onde não há outro.
                        valor: match valor(dados, p + 12, &textos)? {
                            None if cru != NENHUM => Some(Valor::Texto(textos.texto(cru)?)),
                            lido => lido,
                        },
                    });
                }
                elementos.push(Elemento {
                    caminho: caminho.clone(),
                    atributos,
                });
            }
            FIM_DE_ELEMENTO => {
                caminho.pop();
            }
            _ => {}
        }
    }
    Ok(elementos)
}

/// A tabela `resources.arsc` de um APK.
pub struct Tabela<'a> {
    dados: &'a [u8],
    raiz: Bloco,
    textos: Textos<'a>,
    folego: Folego,
}

impl<'a> Tabela<'a> {
    pub fn ler(dados: &'a [u8]) -> Resultado<Tabela<'a>> {
        let raiz = bloco(dados, 0)?;
        if raiz.tipo != TABELA {
            return Err("resources.arsc não é uma tabela de recursos".into());
        }
        let textos = primeiro(dados, raiz, TEXTOS)?.ok_or("tabela de recursos sem textos")?;
        Ok(Tabela {
            dados,
            raiz,
            textos: Textos::ler(dados, textos)?,
            folego: Folego::novo(PASSOS_NA_TABELA),
        })
    }

    /// O valor do recurso na configuração padrão do app ou, sem ela, na primeira que o tiver; segue as
    /// referências dentro da tabela. Nulo se a tabela não tem o recurso (os do sistema, `0x01`).
    pub fn valor(&self, recurso: u32) -> Resultado<Option<Valor>> {
        let mut recurso = recurso;
        for _ in 0..10 {
            match self.valor_direto(recurso)? {
                Some(Valor::Referencia(outro)) => recurso = outro,
                achado => return Ok(achado),
            }
        }
        Err(format!(
            "referências demais a partir do recurso {recurso:#x}"
        ))
    }

    /// Os blocos dentro de outro, cada um contado.
    fn blocos(&self, pai: Bloco) -> impl Iterator<Item = Resultado<Bloco>> {
        blocos(self.dados, pai).map(|b| {
            self.folego.gastar(1)?;
            b
        })
    }

    fn valor_direto(&self, recurso: u32) -> Resultado<Option<Valor>> {
        let mut achado = None;
        for pacote in self.blocos(self.raiz) {
            let pacote = pacote?;
            if pacote.tipo != PACOTE || u32_em(self.dados, pacote.inicio + 8)? != recurso >> 24 {
                continue;
            }
            for tipo in self.blocos(pacote) {
                let tipo = tipo?;
                if tipo.tipo != TIPO
                    || u32::from(u8_em(self.dados, tipo.inicio + 8)?) != (recurso >> 16) & 0xff
                {
                    continue;
                }
                let Some(p) = self.entrada_do_tipo(tipo, recurso & 0xffff)? else {
                    continue;
                };
                let Some(lido) = valor_da_entrada(self.dados, p, &self.textos)? else {
                    continue;
                };
                if self.configuracao_padrao(tipo)? {
                    return Ok(Some(lido));
                }
                achado.get_or_insert(lido);
            }
        }
        Ok(achado)
    }

    /// A posição da entrada no bloco de um tipo numa configuração; nula se ela não tem valor ali.
    fn entrada_do_tipo(&self, tipo: Bloco, entrada: u32) -> Resultado<Option<usize>> {
        const ESPARSA: u8 = 1;
        const DE_16_BITS: u8 = 2;
        let tabela = self.dados;
        let sinais = u8_em(tabela, tipo.inicio + 9)?;
        let quantas = u32_em(tabela, tipo.inicio + 12)?;
        let entradas = tipo.inicio + u32_em(tabela, tipo.inicio + 16)? as usize;
        let indice = tipo.inicio + tipo.cabecalho;
        let desvio = if sinais & ESPARSA != 0 {
            let mut achado = None;
            for i in 0..quantas as usize {
                self.folego.gastar(1)?;
                if u32::from(u16_em(tabela, indice + 4 * i)?) == entrada {
                    achado = Some(4 * usize::from(u16_em(tabela, indice + 4 * i + 2)?));
                    break;
                }
            }
            achado
        } else if entrada >= quantas {
            None
        } else if sinais & DE_16_BITS != 0 {
            let desvio = u16_em(tabela, indice + 2 * entrada as usize)?;
            (desvio != 0xffff).then_some(4 * usize::from(desvio))
        } else {
            let desvio = u32_em(tabela, indice + 4 * entrada as usize)?;
            (desvio != NENHUM).then_some(desvio as usize)
        };
        Ok(desvio.map(|d| entradas + d))
    }

    /// Se a configuração do bloco do tipo é a padrão: sem idioma, tamanho nem outro qualificador.
    fn configuracao_padrao(&self, tipo: Bloco) -> Resultado<bool> {
        let inicio = tipo.inicio + 20;
        let tamanho = u32_em(self.dados, inicio)? as usize;
        if 20 + tamanho > tipo.cabecalho {
            return Err(format!(
                "configuração fora do cabeçalho na posição {}",
                tipo.inicio
            ));
        }
        self.folego.gastar(tamanho)?;
        let resto = bytes(self.dados, inicio + 4, tamanho.saturating_sub(4))?;
        Ok(resto.iter().all(|&b| b == 0))
    }
}

fn valor_da_entrada(tabela: &[u8], p: usize, textos: &Textos) -> Resultado<Option<Valor>> {
    const COMPLEXA: u16 = 1;
    const COMPACTA: u16 = 8;
    let sinais = u16_em(tabela, p + 2)?;
    if sinais & COMPACTA != 0 {
        // Na entrada compacta o tipo do valor vai nos 8 bits altos dos sinais, e o valor, no lugar
        // da chave.
        let dado = u32_em(tabela, p + 4)?;
        return Ok(match sinais >> 8 {
            0x01 => Some(Valor::Referencia(dado)),
            0x03 => Some(Valor::Texto(textos.texto(dado)?)),
            _ => None,
        });
    }
    if sinais & COMPLEXA != 0 {
        return Ok(None);
    }
    valor(tabela, p + usize::from(u16_em(tabela, p)?), textos)
}

#[cfg(test)]
pub mod testes {
    use super::*;

    fn com_cabecalho(tipo: u16, cabecalho: &[u8], corpo: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(tipo.to_le_bytes());
        b.extend((8 + cabecalho.len() as u16).to_le_bytes());
        b.extend((8 + (cabecalho.len() + corpo.len()) as u32).to_le_bytes());
        b.extend(cabecalho);
        b.extend(corpo);
        b
    }

    fn valor_do_recurso(tabela: &[u8], recurso: u32) -> Resultado<Option<Valor>> {
        Tabela::ler(tabela)?.valor(recurso)
    }

    fn u32s(valores: &[u32]) -> Vec<u8> {
        valores.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    /// Como o aapt2: cada unidade do UTF-16 por si.
    fn em_utf8_modificado(unidades: &[u16]) -> Vec<u8> {
        let seguinte = |u: u16| 0x80 | (u & 0x3f) as u8;
        unidades
            .iter()
            .flat_map(|&u| match u {
                1..=0x7f => vec![u as u8],
                0 | 0x80..=0x7ff => vec![0xc0 | (u >> 6) as u8, seguinte(u)],
                _ => vec![0xe0 | (u >> 12) as u8, seguinte(u >> 6), seguinte(u)],
            })
            .collect()
    }

    fn textos(lista: &[&str], utf8: bool) -> Vec<u8> {
        let mut indice = Vec::new();
        let mut corpo = Vec::new();
        for texto in lista {
            indice.push(corpo.len() as u32);
            let unidades: Vec<u16> = texto.encode_utf16().collect();
            if utf8 {
                let guardado = em_utf8_modificado(&unidades);
                for tamanho in [unidades.len(), guardado.len()] {
                    if tamanho > 0x7f {
                        corpo.push(0x80 | (tamanho >> 8) as u8);
                    }
                    corpo.push(tamanho as u8);
                }
                corpo.extend(guardado);
                corpo.push(0);
            } else {
                corpo.extend((unidades.len() as u16).to_le_bytes());
                corpo.extend(unidades.iter().flat_map(|u| u.to_le_bytes()));
                corpo.extend([0; 2]);
            }
        }
        corpo.resize(corpo.len().next_multiple_of(4), 0);
        let comeco = 28 + 4 * lista.len() as u32;
        let cabecalho = u32s(&[
            lista.len() as u32,
            0,
            if utf8 { 0x100 } else { 0 },
            comeco,
            0,
        ]);
        com_cabecalho(TEXTOS, &cabecalho, &[u32s(&indice), corpo].concat())
    }

    #[derive(Clone, Copy)]
    pub enum Dado<'a> {
        Texto(&'a str),
        Referencia(u32),
        Inteiro(u32),
        /// Um número com o texto dele ao lado, como algumas ferramentas gravam.
        InteiroEscrito(u32, &'a str),
    }

    /// Um elemento de teste: o nome, os atributos (id, nome, valor) e os filhos.
    pub struct No<'a>(
        pub &'a str,
        pub &'a [(u32, &'a str, Dado<'a>)],
        pub &'a [No<'a>],
    );

    /// O XML compilado dos nós. Os atributos com id vêm primeiro no conjunto de textos, como o aapt2
    /// os põe.
    pub fn xml(raiz: &No) -> Vec<u8> {
        fn juntar<'a>(no: &No<'a>, ids: &mut Vec<(u32, &'a str)>, nomes: &mut Vec<&'a str>) {
            nomes.push(no.0);
            for (id, nome, dado) in no.1 {
                if *id == 0 {
                    nomes.push(nome);
                } else if !ids.contains(&(*id, nome)) {
                    ids.push((*id, nome));
                }
                if let Dado::Texto(t) | Dado::InteiroEscrito(_, t) = dado {
                    nomes.push(t);
                }
            }
            for filho in no.2 {
                juntar(filho, ids, nomes);
            }
        }
        fn escrever(no: &No, lista: &[&str], com_id: usize, saida: &mut Vec<u8>) {
            let indice = |t: &str| lista.iter().position(|x| *x == t).unwrap() as u32;
            let sem_id =
                |t: &str| (com_id + lista[com_id..].iter().position(|x| *x == t).unwrap()) as u32;
            let mut corpo = u32s(&[NENHUM, sem_id(no.0)]);
            for v in [20u16, 20, no.1.len() as u16, 0, 0, 0] {
                corpo.extend(v.to_le_bytes());
            }
            for (id, nome, dado) in no.1 {
                let nome = if *id == 0 { sem_id(nome) } else { indice(nome) };
                let (cru, tipo, valor) = match dado {
                    Dado::Texto(t) => (sem_id(t), 0x03, sem_id(t)),
                    Dado::Referencia(r) => (NENHUM, 0x01, *r),
                    Dado::Inteiro(i) => (NENHUM, 0x10, *i),
                    Dado::InteiroEscrito(i, t) => (sem_id(t), 0x10, *i),
                };
                corpo.extend(u32s(&[NENHUM, nome, cru, 8 | tipo << 24, valor]));
            }
            saida.extend(com_cabecalho(COMECO_DE_ELEMENTO, &[0; 8], &corpo));
            for filho in no.2 {
                escrever(filho, lista, com_id, saida);
            }
            let fim = u32s(&[NENHUM, sem_id(no.0)]);
            saida.extend(com_cabecalho(FIM_DE_ELEMENTO, &[0; 8], &fim));
        }
        let (mut ids, mut nomes) = (Vec::new(), Vec::new());
        juntar(raiz, &mut ids, &mut nomes);
        let lista: Vec<&str> = ids.iter().map(|(_, n)| *n).chain(nomes).collect();
        let mapa = u32s(&ids.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        let mut corpo = textos(&lista, false);
        corpo.extend(com_cabecalho(IDS_DOS_ATRIBUTOS, &[], &mapa));
        escrever(raiz, &lista, ids.len(), &mut corpo);
        com_cabecalho(XML, &[], &corpo)
    }

    /// Uma tabela com o pacote 0x7f e o tipo 1; cada configuração tem o idioma e os valores.
    pub fn tabela(configuracoes: &[(&str, &[Option<Dado>])]) -> Vec<u8> {
        let mut lista: Vec<&str> = Vec::new();
        let mut tipos = Vec::new();
        for (idioma, valores) in configuracoes {
            let mut indice = Vec::new();
            let mut entradas = Vec::new();
            for dado in *valores {
                let (tipo, dado) = match dado {
                    None => {
                        indice.push(NENHUM);
                        continue;
                    }
                    Some(Dado::Texto(t)) => {
                        lista.push(t);
                        (0x03, lista.len() as u32 - 1)
                    }
                    Some(Dado::Referencia(r)) => (0x01, *r),
                    Some(Dado::Inteiro(i) | Dado::InteiroEscrito(i, _)) => (0x10, *i),
                };
                indice.push(entradas.len() as u32);
                entradas.extend(u32s(&[8, 0, 8 | tipo << 24, dado]));
            }
            let mut configuracao = [0u8; 64];
            configuracao[..4].copy_from_slice(&64u32.to_le_bytes());
            configuracao[8..8 + idioma.len()].copy_from_slice(idioma.as_bytes());
            let comeco = (20 + 64 + 4 * indice.len()) as u32;
            let mut cabecalho = u32s(&[1, valores.len() as u32, comeco]);
            cabecalho.extend(configuracao);
            tipos.extend(com_cabecalho(
                TIPO,
                &cabecalho,
                &[u32s(&indice), entradas].concat(),
            ));
        }
        let mut cabecalho = u32s(&[0x7f]);
        cabecalho.extend([0; 256 + 20]);
        let pacote = com_cabecalho(PACOTE, &cabecalho, &tipos);
        com_cabecalho(
            TABELA,
            &u32s(&[1]),
            &[textos(&lista, true), pacote].concat(),
        )
    }

    #[test]
    fn elementos_e_atributos_do_xml() {
        let dados = xml(&No(
            "manifest",
            &[(0, "package", Dado::Texto("a.b"))],
            &[No(
                "application",
                &[
                    (0x0101_0001, "label", Dado::Referencia(0x7f01_0000)),
                    (0x0101_0003, "name", Dado::Inteiro(7)),
                    (0x0101_020c, "minSdkVersion", Dado::InteiroEscrito(37, "37")),
                ],
                &[],
            )],
        ));
        let elementos = ler_xml(&dados).unwrap();
        assert_eq!(elementos.len(), 2);
        assert!(elementos[0].esta_em(&["manifest"]));
        assert_eq!(
            elementos[0].atributos,
            [Atributo {
                id: 0,
                nome: "package".into(),
                valor: Some(Valor::Texto("a.b".into())),
            }]
        );
        assert!(elementos[1].esta_em(&["manifest", "application"]));
        assert_eq!(elementos[1].atributos[0].id, 0x0101_0001);
        assert_eq!(
            elementos[1].atributos[0].valor,
            Some(Valor::Referencia(0x7f01_0000))
        );
        assert_eq!(elementos[1].atributos[1].valor, Some(Valor::Inteiro(7)));
        assert_eq!(elementos[1].atributos[2].valor, Some(Valor::Inteiro(37)));
        for tamanho in 0..dados.len() {
            assert!(ler_xml(&dados[..tamanho]).is_err(), "{tamanho} bytes");
        }
    }

    #[test]
    fn texto_em_utf8_modificado_comum_e_invalido() {
        let texto = "ação 😀\0日本";
        let modificado = em_utf8_modificado(&texto.encode_utf16().collect::<Vec<_>>());
        assert_ne!(modificado, texto.as_bytes());
        assert_eq!(de_utf8_modificado(&modificado), texto);
        assert_eq!(de_utf8_modificado(texto.as_bytes()), texto, "UTF-8 comum");
        for (invalido, esperado) in [
            (&b"a\xffb"[..], "a\u{fffd}b"),
            (b"\xe0\xa0", "\u{fffd}\u{fffd}"),
            (b"\xed\xa0\xbdx", "\u{fffd}x"),
            (b"\xf7\xbf\xbf\xbf", "\u{fffd}"),
        ] {
            assert_eq!(de_utf8_modificado(invalido), esperado, "{invalido:x?}");
        }
        let dados = tabela(&[("", &[Some(Dado::Texto("Olá 😀"))])]);
        let lido = valor_do_recurso(&dados, 0x7f01_0000);
        assert_eq!(lido, Ok(Some(Valor::Texto("Olá 😀".into()))));
    }

    #[test]
    fn valor_de_recurso_na_configuracao_padrao_com_referencia() {
        let longo = "ação ".repeat(50);
        let dados = tabela(&[
            ("pt", &[Some(Dado::Texto("Olá")), None, None]),
            (
                "",
                &[
                    Some(Dado::Texto(&longo)),
                    Some(Dado::Referencia(0x7f01_0000)),
                    None,
                ],
            ),
            ("en", &[None, None, Some(Dado::Texto("só inglês"))]),
        ]);
        let valor = |id| valor_do_recurso(&dados, id).unwrap();
        let texto = |t: &str| Some(Valor::Texto(t.into()));
        assert_eq!(valor(0x7f01_0000), texto(&longo));
        assert_eq!(valor(0x7f01_0001), texto(&longo));
        assert_eq!(valor(0x7f01_0002), texto("só inglês"));
        assert_eq!(valor(0x7f01_0003), None);
        assert_eq!(valor(0x0104_0000), None, "recurso do sistema");
        let circular = tabela(&[("", &[Some(Dado::Referencia(0x7f01_0000))])]);
        assert!(valor_do_recurso(&circular, 0x7f01_0000).is_err());
        let logico = tabela(&[("", &[Some(Dado::Inteiro(1))])]);
        assert_eq!(
            valor_do_recurso(&logico, 0x7f01_0000),
            Ok(Some(Valor::Inteiro(1)))
        );
    }

    /// Um elemento com o nome 0 e tantos atributos quantos ele diz, do tamanho que ele diz, com os bytes
    /// dados.
    fn elemento(quantos: u16, tamanho: u16, atributos: &[u8]) -> Vec<u8> {
        let mut corpo = u32s(&[NENHUM, 0]);
        for v in [20, tamanho, quantos, 0, 0, 0] {
            corpo.extend(v.to_le_bytes());
        }
        com_cabecalho(
            COMECO_DE_ELEMENTO,
            &[0; 8],
            &[corpo, atributos.to_vec()].concat(),
        )
    }

    fn atributo(texto: u32) -> Vec<u8> {
        u32s(&[NENHUM, 0, texto, 0x0300_0008, texto])
    }

    fn xml_cru(textos: Vec<u8>, elementos: &[Vec<u8>]) -> Vec<u8> {
        com_cabecalho(XML, &[], &[textos, elementos.concat()].concat())
    }

    #[test]
    fn o_xml_nao_diz_ter_mais_atributos_do_que_cabem_nele() {
        let com = |quantos, tamanho, bytes: &[u8]| {
            let dados = xml_cru(textos(&["a"], true), &[elemento(quantos, tamanho, bytes)]);
            ler_xml(&dados).map(|e| e[0].atributos.len())
        };
        let dois = [atributo(0), atributo(0)].concat();
        assert_eq!(com(0, 0, &[]), Ok(0));
        assert_eq!(com(2, 20, &dois), Ok(2));
        assert_eq!(com(1, 40, &dois), Ok(1));
        // Todos no mesmo lugar, uns por cima dos outros e para fora do elemento.
        for (quantos, tamanho) in [
            (u16::MAX, 0),
            (2, 19),
            (3, 20),
            (2, 40),
            (u16::MAX, u16::MAX),
        ] {
            let erro = com(quantos, tamanho, &dois).unwrap_err();
            assert!(erro.contains("atributos fora dele"), "{erro}");
        }
        let curto = com_cabecalho(COMECO_DE_ELEMENTO, &[], &[]);
        assert!(ler_xml(&xml_cru(textos(&["a"], true), &[curto, atributo(0)])).is_err());
    }

    #[test]
    fn um_texto_repetido_e_um_so_na_memoria() {
        let longo = "a".repeat(30_000);
        let repetidos = elemento(1000, 20, &atributo(1).repeat(1000));
        let dados = xml_cru(textos(&["a", &longo], true), &[repetidos]);
        let elementos = ler_xml(&dados).unwrap();
        let valores = elementos[0].atributos.iter().map(|a| match &a.valor {
            Some(Valor::Texto(texto)) => texto,
            outro => panic!("{outro:?}"),
        });
        let valores: Vec<_> = valores.collect();
        assert_eq!(valores[0].len(), longo.len());
        assert!(valores.iter().all(|v| Rc::ptr_eq(v, valores[0])));
    }

    #[test]
    fn textos_uns_por_cima_dos_outros_nao_crescem_mais_que_o_arquivo() {
        // Mil índices para o mesmo texto de trinta mil letras: trinta megabytes, num arquivo de quarenta mil.
        for utf8 in [true, false] {
            let longo = "a".repeat(30_000);
            let mut conjunto = textos(&[&["a", &longo], &["b"; 1000][..]].concat(), utf8);
            let mesmo = conjunto[32..36].to_vec();
            for i in 2..1002 {
                conjunto[28 + 4 * i..32 + 4 * i].copy_from_slice(&mesmo);
            }
            let atributos: Vec<u8> = (2..1002).flat_map(atributo).collect();
            let erro = ler_xml(&xml_cru(conjunto, &[elemento(1000, 20, &atributos)])).unwrap_err();
            assert!(erro.contains("mais trabalho"), "{erro}");
        }
    }

    #[test]
    fn elementos_um_dentro_do_outro_tem_limite() {
        let de = |quantos: usize| {
            ler_xml(&xml_cru(
                textos(&["a"], true),
                &vec![elemento(0, 0, &[]); quantos],
            ))
        };
        assert_eq!(de(MAIOR_PROFUNDIDADE).unwrap().len(), MAIOR_PROFUNDIDADE);
        assert!(
            de(MAIOR_PROFUNDIDADE + 1)
                .unwrap_err()
                .contains("um dentro do outro")
        );
    }

    #[test]
    fn a_tabela_nao_e_varrida_sem_fim() {
        // Um pacote com muitos blocos do tipo do recurso, nenhum com ele, e muitas perguntas.
        let vazio = com_cabecalho(TIPO, &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], &[]);
        let pacote = com_cabecalho(PACOTE, &u32s(&[0x7f]), &vazio.repeat(100_000));
        let dados = com_cabecalho(
            TABELA,
            &u32s(&[1]),
            &[textos(&["a"], true), pacote].concat(),
        );
        let tabela = Tabela::ler(&dados).unwrap();
        assert_eq!(tabela.valor(0x7f01_0000), Ok(None));
        let erro = (0..1000).find_map(|_| tabela.valor(0x7f01_0000).err());
        assert!(erro.unwrap().contains("mais trabalho"));

        // A configuração que se diz maior que o cabeçalho leria o resto do arquivo a cada bloco.
        let mut dados = super::testes::tabela(&[("", &[Some(Dado::Inteiro(1))])]);
        let tamanho = 64u32.to_le_bytes();
        let configuracao = dados.windows(4).rposition(|w| w == tamanho).unwrap();
        dados[configuracao..configuracao + 4].copy_from_slice(&1_000u32.to_le_bytes());
        let erro = valor_do_recurso(&dados, 0x7f01_0000).unwrap_err();
        assert!(erro.contains("fora do cabeçalho"), "{erro}");
    }
}
