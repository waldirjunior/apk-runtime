// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A lista dos arquivos de uma versão publicada do Runtime, assinada pelo projeto (ADR 0049, DI.8).
//!
//! Uma versão são dois arquivos. A lista diz o número da versão, o sistema e, de cada arquivo do Runtime, o
//! nome, o tamanho e o SHA-256. O outro tem esses arquivos comprimidos (deflate), um depois do outro, na
//! ordem da lista, que também diz onde cada um termina e o SHA-256 do todo.
//!
//! A primeira linha da lista é a assinatura do resto, em ECDSA P-256. Nada do que ela diz é lido antes de a
//! assinatura conferir com uma das chaves do Runtime em vigor, e nada do outro arquivo é aberto antes de o
//! SHA-256 dele conferir com a lista. Mesmo assim, o que ela diz tem limite: quem a assina também erra.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

use host::permissoes::{executavel, permitir};
use instalacao::json::{self, Valor};
use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

use super::{NUMERO, arquivos, numero_do};
use crate::{Resultado, em};

const FORMATO: &str = "apk-runtime versao 1";
/// O maior tamanho da lista, em bytes. A de hoje tem uns 20 mil.
pub const MAIOR_LISTA: u64 = 1 << 20;
/// O maior Runtime, em bytes, dentro e fora do arquivo.
const MAIOR_RUNTIME: u64 = 2 << 30;
const MAIOR_NOME: usize = 300;
const PEDACO: usize = 1 << 16;
/// O nível do deflate. No Runtime de hoje, o maior tiraria 0,3 MB de 225 e levaria o dobro do tempo.
const COMPRESSAO: u8 = 6;

/// O sistema e o processador deste Runtime: a lista de outro não serve, nem bem assinada.
pub fn sistema() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Uma das chaves públicas que assinam as versões.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChavePublica(VerifyingKey);

impl ChavePublica {
    /// A chave de um arquivo de chaves: o ponto comprimido, em hexadecimal.
    fn ler(texto: &str) -> Option<ChavePublica> {
        VerifyingKey::from_sec1_bytes(&de_hexadecimal(texto)?)
            .ok()
            .map(ChavePublica)
    }

    pub fn escrever(&self) -> String {
        hexadecimal(self.0.to_sec1_point(true).as_bytes())
    }

    /// A pública da chave privada, que são 32 bytes.
    pub fn da_privada(privada: &[u8; 32]) -> Resultado<ChavePublica> {
        Ok(ChavePublica(*assinante(privada)?.verifying_key()))
    }
}

/// As chaves de um arquivo: uma por linha, com o que vem depois de `#` só para quem lê.
pub fn chaves(texto: &str) -> Resultado<Vec<ChavePublica>> {
    texto
        .lines()
        .map(|linha| linha.split('#').next().unwrap_or_default().trim())
        .filter(|linha| !linha.is_empty())
        .map(|linha| ChavePublica::ler(linha).ok_or_else(|| "tem uma chave que não se lê".into()))
        .collect()
}

fn assinante(privada: &[u8; 32]) -> Resultado<SigningKey> {
    SigningKey::from_slice(privada).map_err(|_| "a chave privada não serve".into())
}

/// Um arquivo do Runtime na lista.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    /// A partir da pasta do Runtime, com `/`.
    nome: String,
    tamanho: u64,
    resumo: [u8; 32],
    /// O tamanho dele comprimido.
    guardado: u64,
    executavel: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lista {
    pub numero: String,
    /// O tamanho e o SHA-256 do arquivo com os outros dentro.
    pub tamanho: u64,
    pub resumo: [u8; 32],
    arquivos: Vec<Item>,
}

impl Lista {
    /// Lê a lista, se uma das chaves a assinou e ela é para este sistema.
    pub fn conferir(assinada: &[u8], chaves: &[ChavePublica]) -> Resultado<Lista> {
        let fim = assinada.iter().position(|b| *b == b'\n');
        let (assinatura, resto) = assinada.split_at(fim.ok_or("não é uma lista assinada")?);
        let texto = &resto[1..];
        let assinatura = std::str::from_utf8(assinatura)
            .ok()
            .and_then(de_hexadecimal)
            .and_then(|a| Signature::from_slice(&a).ok())
            .ok_or("não é uma lista assinada")?;
        if !chaves
            .iter()
            .any(|c| c.0.verify(texto, &assinatura).is_ok())
        {
            return Err("não foi assinada por quem faz o APK Runtime, ou mudou depois".into());
        }
        let texto = std::str::from_utf8(texto).map_err(|_| "não é texto")?;
        Lista::ler(texto)
    }

    fn ler(texto: &str) -> Resultado<Lista> {
        let lida = json::valor(texto)?;
        let campo = |nome: &str| texto_de(&lida, nome);
        if campo("formato")? != FORMATO {
            return Err("é de um formato que este APK Runtime não conhece".into());
        }
        if campo("sistema")? != sistema() {
            return Err("é de outro sistema ou de outro processador".into());
        }
        let numero = campo("numero")?.to_owned();
        if !eh_numero(&numero) {
            return Err("não tem um número de versão certo".into());
        }
        let itens = lida.campo("arquivos").and_then(Valor::como_lista);
        let arquivos: Vec<Item> = itens
            .ok_or("sem arquivos")?
            .iter()
            .map(Item::ler)
            .collect::<Resultado<_>>()?;
        // Num disco que não distingue maiúsculas, dois nomes assim seriam o mesmo arquivo.
        let nomes: BTreeSet<String> = arquivos
            .iter()
            .map(|a| a.nome.to_ascii_lowercase())
            .collect();
        if nomes.len() != arquivos.len() {
            return Err("tem o mesmo arquivo duas vezes".into());
        }
        let lista = Lista {
            numero,
            tamanho: tamanho_de(&lida, "tamanho")?,
            resumo: resumo_de(&lida)?,
            arquivos,
        };
        let guardados = somar(lista.arquivos.iter().map(|a| a.guardado));
        if guardados != Some(lista.tamanho)
            || lista.tamanho == 0
            || lista.tamanho_instalado() > MAIOR_RUNTIME
        {
            return Err("tem tamanhos que não conferem".into());
        }
        Ok(lista)
    }

    fn escrever(&self) -> String {
        let arquivos: Vec<String> = self
            .arquivos
            .iter()
            .map(|a| {
                format!(
                    "    {{\"nome\": {}, \"tamanho\": {}, \"sha256\": \"{}\", \"guardado\": {}, \
                     \"executavel\": {}}}",
                    json::texto(&a.nome),
                    a.tamanho,
                    hexadecimal(&a.resumo),
                    a.guardado,
                    a.executavel
                )
            })
            .collect();
        format!(
            "{{\n  \"formato\": \"{FORMATO}\",\n  \"sistema\": \"{}\",\n  \"numero\": \"{}\",\n  \
             \"tamanho\": {},\n  \"sha256\": \"{}\",\n  \"arquivos\": [\n{}\n  ]\n}}\n",
            sistema(),
            self.numero,
            self.tamanho,
            hexadecimal(&self.resumo),
            arquivos.join(",\n")
        )
    }

    /// A lista com a assinatura da chave privada na primeira linha.
    pub fn assinar(&self, privada: &[u8; 32]) -> Resultado<Vec<u8>> {
        let texto = self.escrever();
        let assinatura: Signature = assinante(privada)?.sign(texto.as_bytes());
        Ok(format!("{}\n{texto}", hexadecimal(&assinatura.to_bytes())).into_bytes())
    }

    /// Comprime em `saida` os arquivos de um pacote do Runtime, na ordem da lista que devolve.
    pub fn empacotar(pacote: &Path, saida: &mut dyn Write) -> Resultado<Lista> {
        let numero = numero_do(pacote).filter(|n| eh_numero(n));
        let numero = numero.ok_or_else(|| {
            let arquivo = pacote.join(NUMERO);
            format!("{}: não é um número como 0.1.0", arquivo.display())
        })?;
        let (mut todo, mut itens) = (Sha256::new(), Vec::new());
        for relativo in arquivos(pacote)? {
            let caminho = pacote.join(&relativo);
            let conteudo = fs::read(&caminho).map_err(em(&caminho))?;
            let guardado = compress_to_vec(&conteudo, COMPRESSAO);
            todo.update(&guardado);
            saida
                .write_all(&guardado)
                .map_err(|e| format!("o arquivo da versão: {e}"))?;
            itens.push(Item {
                nome: relativo.to_string_lossy().replace('\\', "/"),
                tamanho: conteudo.len() as u64,
                resumo: Sha256::digest(&conteudo).into(),
                guardado: guardado.len() as u64,
                executavel: executavel(&caminho).map_err(em(&caminho))?,
            });
        }
        let lista = Lista {
            numero,
            tamanho: itens.iter().map(|i| i.guardado).sum(),
            resumo: todo.finalize().into(),
            arquivos: itens,
        };
        // O que não se leria do outro lado não sai daqui.
        Lista::ler(&lista.escrever())
    }

    pub fn tamanho_instalado(&self) -> u64 {
        somar(self.arquivos.iter().map(|a| a.tamanho)).unwrap_or(u64::MAX)
    }

    /// Escreve na pasta `destino`, que ainda não existe, os arquivos que vêm em `guardados`, até o disco. Cada
    /// um é conferido com o tamanho e o SHA-256 da lista. `andar` recebe quantos bytes foram escritos, e um
    /// erro dele para tudo.
    pub fn extrair(
        &self,
        guardados: &mut dyn Read,
        destino: &Path,
        andar: &mut dyn FnMut(u64) -> Resultado<()>,
    ) -> Resultado<()> {
        fs::create_dir(destino).map_err(em(destino))?;
        let mut pastas = BTreeSet::from([destino.to_owned()]);
        for item in &self.arquivos {
            let caminho = destino.join(&item.nome);
            let em = |e: io::Error| self.sem_espaco(&e).unwrap_or_else(|| em(&caminho)(e));
            for pasta in caminho.ancestors().skip(1) {
                if !pastas.insert(pasta.to_owned()) {
                    break;
                }
            }
            fs::create_dir_all(caminho.parent().unwrap_or(destino)).map_err(em)?;
            let mut arquivo = File::create_new(&caminho).map_err(em)?;
            let mut parte = guardados.take(item.guardado);
            let (mut resumo, mut escritos) = (Sha256::new(), 0);
            descomprimir(&mut parte, &mut |pedaco| {
                escritos += pedaco.len() as u64;
                if escritos > item.tamanho {
                    return Err(item.errado());
                }
                resumo.update(pedaco);
                arquivo.write_all(pedaco).map_err(em)?;
                andar(pedaco.len() as u64)
            })?;
            if escritos != item.tamanho || *resumo.finalize() != item.resumo || parte.limit() != 0 {
                return Err(item.errado());
            }
            permitir(&arquivo, item.executavel).map_err(em)?;
            arquivo.sync_all().map_err(em)?;
        }
        for pasta in pastas {
            File::open(&pasta)
                .and_then(|p| p.sync_all())
                .map_err(em(&pasta))?;
        }
        Ok(())
    }

    fn sem_espaco(&self, erro: &io::Error) -> Option<String> {
        (erro.kind() == io::ErrorKind::StorageFull)
            .then(|| super::sem_espaco(self.tamanho_instalado()))
    }
}

impl Item {
    fn ler(lido: &Valor) -> Resultado<Item> {
        let nome = texto_de(lido, "nome")?.to_owned();
        if !eh_nome(&nome) {
            return Err("tem um arquivo com um nome que não serve".into());
        }
        Ok(Item {
            nome,
            tamanho: tamanho_de(lido, "tamanho")?,
            resumo: resumo_de(lido)?,
            guardado: tamanho_de(lido, "guardado")?,
            executavel: lido.campo("executavel") == Some(&Valor::Logico(true)),
        })
    }

    fn errado(&self) -> String {
        format!("o arquivo \u{201c}{}\u{201d} não é o da lista", self.nome)
    }
}

/// Descomprime um deflate inteiro, em pedaços.
fn descomprimir(
    de: &mut dyn Read,
    receber: &mut dyn FnMut(&[u8]) -> Resultado<()>,
) -> Resultado<()> {
    const ERRO: &str = "o arquivo da versão não se descomprime";
    let mut estado = InflateState::new_boxed(DataFormat::Raw);
    let (mut entrada, mut saida) = (vec![0; PEDACO], vec![0; PEDACO]);
    let (mut inicio, mut fim) = (0, 0);
    loop {
        if inicio == fim {
            inicio = 0;
            fim = de
                .read(&mut entrada)
                .map_err(|e| format!("o arquivo da versão: {e}"))?;
        }
        let passo = inflate(
            &mut estado,
            &entrada[inicio..fim],
            &mut saida,
            MZFlush::None,
        );
        inicio += passo.bytes_consumed;
        receber(&saida[..passo.bytes_written])?;
        match passo.status {
            Ok(MZStatus::StreamEnd) if inicio == fim => return Ok(()),
            Ok(MZStatus::Ok) if passo.bytes_consumed + passo.bytes_written > 0 => {}
            // Falta entrada, e a volta a lê; sem mais nenhuma, o arquivo foi cortado.
            Err(MZError::Buf) if fim > 0 && inicio == fim => {}
            _ => return Err(ERRO.into()),
        }
    }
}

/// Três números, como `0.1.0`, e cada um escrito de um jeito só.
pub fn eh_numero(texto: &str) -> bool {
    let certo = |parte: &str| {
        (1..=6).contains(&parte.len())
            && parte.bytes().all(|b| b.is_ascii_digit())
            && (parte == "0" || !parte.starts_with('0'))
    };
    texto.split('.').count() == 3 && texto.split('.').all(certo)
}

/// Um caminho que fica dentro da pasta em qualquer sistema e que se escreve num erro sem surpresa.
fn eh_nome(nome: &str) -> bool {
    let letra = |b: u8| b.is_ascii_alphanumeric() || b" ._-+@()".contains(&b);
    // "." e ".." também terminam em ponto.
    let certa = |p: &str| !p.is_empty() && !p.starts_with(' ') && !p.ends_with([' ', '.']);
    nome.len() <= MAIOR_NOME
        && nome.split('/').all(certa)
        && nome.bytes().all(|b| b == b'/' || letra(b))
}

fn texto_de<'a>(lido: &'a Valor, nome: &str) -> Resultado<&'a str> {
    let texto = lido.campo(nome).and_then(Valor::como_texto);
    texto.ok_or_else(|| format!("sem {nome}"))
}

fn tamanho_de(lido: &Valor, nome: &str) -> Resultado<u64> {
    let tamanho = lido.campo(nome).and_then(Valor::como_inteiro);
    tamanho
        .and_then(|t| u64::try_from(t).ok())
        .filter(|t| *t <= MAIOR_RUNTIME)
        .ok_or_else(|| format!("sem {nome}, ou com um que não serve"))
}

fn resumo_de(lido: &Valor) -> Resultado<[u8; 32]> {
    let resumo = de_hexadecimal(texto_de(lido, "sha256")?);
    let resumo = resumo.and_then(|r| <[u8; 32]>::try_from(r).ok());
    resumo.ok_or_else(|| "sem um SHA-256 certo".into())
}

fn somar(mut tamanhos: impl Iterator<Item = u64>) -> Option<u64> {
    tamanhos.try_fold(0, u64::checked_add)
}

pub fn hexadecimal(dados: &[u8]) -> String {
    dados.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn de_hexadecimal(texto: &str) -> Option<Vec<u8>> {
    let digitos = texto.as_bytes();
    if !digitos.len().is_multiple_of(2) {
        return None;
    }
    let digito = |b: u8| (b as char).to_digit(16);
    digitos
        .chunks(2)
        .map(|par| Some((digito(par[0])? << 4 | digito(par[1])?) as u8))
        .collect()
}

#[cfg(test)]
#[path = "lista_testes.rs"]
mod testes;
