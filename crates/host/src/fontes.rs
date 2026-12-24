// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As fontes de reserva do sistema (Degrau 1): o Runtime traz só a Roboto, e as outras escritas, os
//! símbolos e o emoji vêm das fontes do sistema hospedeiro, lidas do lugar delas, sem cópia. Para
//! cada escrita, na ordem do mapa de fontes do Android, o sistema diz que fonte usa; a lista vira as
//! famílias de reserva de `/system/etc/font_fallback.xml`, que o framework lê ao montar o mapa de
//! fontes do processo, e cada arquivo aparece em `/system/fonts/reserva`, só para leitura.
//!
//! Perguntar ao sistema leva dezenas de milissegundos. Isso corre numa thread desde o início do
//! processo, junto com a partida da VM, e só quem lê o mapa ou uma das fontes espera por ela.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use crate::fachada::{Fachada, Modo, Raiz, Recusa};

#[cfg(target_os = "macos")]
mod macos;

/// O mapa de fontes do sistema do Android.
pub const MAPA: &str = "/system/etc/font_fallback.xml";
/// Onde os arquivos das fontes de reserva aparecem no Android.
pub const PASTA: &str = "/system/fonts/reserva";
/// Onde o mapa com as famílias de reserva é gravado: a pasta de cache da VM, que o lançador cria e
/// apaga com o processo.
const MAPA_COM_RESERVA: &str = "/data/dalvik-cache/font_fallback.xml";

/// Uma escrita: o `lang` da família no mapa do Android, o idioma pelo qual o sistema escolhe a fonte
/// (as formas do mesmo ideograma mudam com ele), uma amostra dela e os nomes PostScript das fontes
/// a usar se o FreeType não desenha a que o sistema escolheu.
struct Escrita {
    lang: &'static str,
    idioma: &'static str,
    amostra: &'static str,
    alternativas: &'static [&'static str],
}

const fn escrita(lang: &'static str, idioma: &'static str, amostra: &'static str) -> Escrita {
    Escrita {
        lang,
        idioma,
        amostra,
        alternativas: &[],
    }
}

impl Escrita {
    const fn ou(self, alternativas: &'static [&'static str]) -> Escrita {
        Escrita {
            alternativas,
            ..self
        }
    }

    /// A fonte da escrita: a que o sistema escolhe ou a primeira alternativa que o FreeType desenha.
    fn fonte(&self) -> io::Result<Option<Fonte>> {
        let do_sistema = fonte_do_sistema(self.amostra, self.idioma);
        let alternativas = self.alternativas.iter().filter_map(|n| fonte_de_nome(n));
        for (arquivo, nome) in do_sistema.into_iter().chain(alternativas) {
            if let Some(indice) = indice_da_fonte(&File::open(&arquivo)?, &nome)? {
                return Ok(Some(Fonte {
                    arquivo,
                    nome,
                    indice,
                }));
            }
        }
        Ok(None)
    }
}

/// As escritas que o mapa do AOSP cobre e o macOS também, na ordem dele.
const ESCRITAS: &[Escrita] = &[
    escrita("und-Arab", "ar", "ع"),
    escrita("und-Ethi", "am", "ከ"),
    escrita("und-Hebr", "he", "א"),
    escrita("und-Thai", "th", "ก"),
    escrita("und-Armn", "hy", "կ"),
    escrita("und-Geor,und-Geok", "ka", "კ"),
    escrita("und-Deva", "hi", "क"),
    escrita("und-Gujr", "gu", "ક"),
    escrita("und-Guru", "pa", "ਕ"),
    escrita("und-Taml", "ta", "க"),
    escrita("und-Mlym", "ml", "ക"),
    escrita("und-Beng", "bn", "ক"),
    escrita("und-Telu", "te", "క"),
    escrita("und-Knda", "kn", "ಕ"),
    escrita("und-Orya", "or", "କ"),
    escrita("und-Sinh", "si", "ක"),
    escrita("und-Khmr", "km", "ក"),
    escrita("und-Laoo", "lo", "ກ"),
    escrita("und-Mymr", "my", "က"),
    escrita("und-Cher", "chr", "Ꭰ"),
    escrita("und-Tibt", "bo", "ཀ"),
    // A PingFang do macOS tem os contornos num formato só da Apple (a tabela hvgl).
    escrita("zh-Hans", "zh-Hans", "汉").ou(&["HiraginoSansGB-W3", "STHeitiSC-Light"]),
    escrita("zh-Hant,zh-Bopo", "zh-Hant", "漢").ou(&["STHeitiTC-Light"]),
    escrita("ja", "ja", "あ"),
    escrita("ko", "ko", "한"),
    escrita("und-Zsye", "", "😀"),
    escrita("und-Zsym", "", "✓"),
];

/// Uma fonte do sistema: o arquivo, o nome PostScript e a posição dela num arquivo com várias.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Fonte {
    arquivo: PathBuf,
    nome: String,
    indice: u32,
}

#[cfg(target_os = "macos")]
use macos::{fonte_de_nome, fonte_do_sistema};

/// Sem fontes de reserva enumeradas nos outros sistemas, só a Roboto do Runtime.
#[cfg(not(target_os = "macos"))]
fn fonte_do_sistema(_amostra: &str, _idioma: &str) -> Option<(PathBuf, String)> {
    None
}

#[cfg(not(target_os = "macos"))]
fn fonte_de_nome(_nome: &str) -> Option<(PathBuf, String)> {
    None
}

/// O nome com que o arquivo aparece no Android: o da primeira fonte dele que o mapa usa.
fn arquivo_no_android(fonte: &Fonte) -> String {
    let extensao = fonte.arquivo.extension().and_then(|e| e.to_str());
    format!("{}.{}", fonte.nome, extensao.unwrap_or("ttf"))
}

/// Começa a perguntar ao sistema, numa thread, e deixa na fachada o mapa e a pasta das fontes, que
/// esperam por ela. Um erro vai para a saída de erro, e o mapa fica só com a Roboto.
pub fn comecar(fachada: &Fachada) -> io::Result<()> {
    let recusa = |r: Recusa| io::Error::from_raw_os_error(r.errno());
    let base = fachada
        .para_hospedeiro(MAPA, Modo::LEITURA)
        .map_err(recusa)?;
    let destino = fachada
        .para_hospedeiro(MAPA_COM_RESERVA, Modo::ESCRITA)
        .map_err(recusa)?;
    let tarefa = std::thread::Builder::new()
        .name("fontes".to_owned())
        .spawn(move || {
            preparar(&base, &destino).unwrap_or_else(|e| {
                eprintln!("APK Runtime: fontes de reserva: {e}");
                Vec::new()
            })
        })?;
    fachada.esperar_raizes(&[MAPA, PASTA], tarefa);
    Ok(())
}

/// Pergunta ao sistema a fonte de cada escrita, grava em `destino` o mapa de `base` com elas e
/// devolve as raízes da fachada que as mostram. A escrita que o sistema não tem fica de fora.
fn preparar(base: &Path, destino: &Path) -> io::Result<Vec<Raiz>> {
    let erro = |e: String| io::Error::other(e);
    let mut familias = Vec::new();
    for e in ESCRITAS {
        familias.extend(e.fonte()?.map(|fonte| (e.lang, fonte)));
    }
    fs::write(destino, mapa_com(&fs::read_to_string(base)?, &familias)?)?;
    let mut raizes = vec![Raiz::nova(MAPA, destino, false).map_err(|e| erro(e.0))?];
    let mut vistos = BTreeSet::new();
    for (_, fonte) in &familias {
        let nome = arquivo_no_android(fonte);
        if vistos.insert(nome.clone()) {
            let prefixo = format!("{PASTA}/{nome}");
            raizes.push(Raiz::nova(&prefixo, &fonte.arquivo, false).map_err(|e| erro(e.0))?);
        }
    }
    Ok(raizes)
}

/// O mapa de fontes com as famílias de reserva depois das do Runtime.
fn mapa_com(mapa: &str, familias: &[(&str, Fonte)]) -> io::Result<String> {
    const FIM: &str = "</familyset>";
    let (antes, depois) = mapa
        .rsplit_once(FIM)
        .ok_or_else(|| io::Error::other(format!("{MAPA} sem {FIM}")))?;
    let pasta = Path::new(PASTA).file_name().and_then(|n| n.to_str());
    let mut completo = antes.to_owned();
    for (lang, fonte) in familias {
        completo.push_str(&format!(
            "  <family lang=\"{}\">\n    <font weight=\"400\" style=\"normal\" index=\"{}\" \
             postScriptName=\"{}\">{}/{}</font>\n  </family>\n",
            lang.replace(',', " "),
            fonte.indice,
            fonte.nome,
            pasta.unwrap_or_default(),
            arquivo_no_android(fonte)
        ));
    }
    Ok(completo + FIM + depois)
}

fn ler<const N: usize>(arquivo: &File, posicao: u64) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    arquivo.read_exact_at(&mut bytes, posicao)?;
    Ok(bytes)
}

fn u16_em(arquivo: &File, posicao: u64) -> io::Result<u64> {
    ler(arquivo, posicao).map(|b| u64::from(u16::from_be_bytes(b)))
}

fn u32_em(arquivo: &File, posicao: u64) -> io::Result<u64> {
    ler(arquivo, posicao).map(|b| u64::from(u32::from_be_bytes(b)))
}

/// Os contornos e as imagens de glifo que o FreeType do Runtime desenha.
const DESENHAVEIS: [&[u8; 4]; 4] = [b"glyf", b"CFF ", b"CFF2", b"sbix"];

/// A posição da fonte de nome PostScript dado num arquivo OpenType, que pode ter várias (TTC); nula
/// se ela não está nele ou não tem glifo que o FreeType desenhe. Lê só os cabeçalhos e as tabelas de
/// nomes.
fn indice_da_fonte(arquivo: &File, nome: &str) -> io::Result<Option<u32>> {
    let varias = &ler::<4>(arquivo, 0)? == b"ttcf";
    let quantas = if varias { u32_em(arquivo, 8)? } else { 1 };
    for i in 0..quantas {
        let inicio = if varias {
            u32_em(arquivo, 12 + 4 * i)?
        } else {
            0
        };
        if !varias || tem_nome(arquivo, inicio, nome)? {
            return Ok(desenhavel(arquivo, inicio)?.then_some(i as u32));
        }
    }
    Ok(None)
}

fn desenhavel(arquivo: &File, inicio: u64) -> io::Result<bool> {
    for t in 0..u16_em(arquivo, inicio + 4)? {
        if DESENHAVEIS.contains(&&ler::<4>(arquivo, inicio + 12 + 16 * t)?) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Se a fonte que começa em `inicio` tem o nome PostScript dado (o nome 6 da tabela `name`).
fn tem_nome(arquivo: &File, inicio: u64, nome: &str) -> io::Result<bool> {
    const POSTSCRIPT: u64 = 6;
    let tabelas = u16_em(arquivo, inicio + 4)?;
    for t in 0..tabelas {
        let registro = inicio + 12 + 16 * t;
        if &ler::<4>(arquivo, registro)? != b"name" {
            continue;
        }
        let tabela = u32_em(arquivo, registro + 8)?;
        let quantos = u16_em(arquivo, tabela + 2)?;
        let textos = tabela + u16_em(arquivo, tabela + 4)?;
        for n in 0..quantos {
            let r = tabela + 6 + 12 * n;
            if u16_em(arquivo, r + 6)? != POSTSCRIPT {
                continue;
            }
            let mut bytes = vec![0; u16_em(arquivo, r + 8)? as usize];
            arquivo.read_exact_at(&mut bytes, textos + u16_em(arquivo, r + 10)?)?;
            // Em UTF-16 nas plataformas Unicode e Windows, em um byte por letra na do Macintosh; o
            // nome PostScript é ASCII nas duas.
            bytes.retain(|b| *b != 0);
            if bytes == nome.as_bytes() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
mod testes;
