// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A lista dos arquivos de uma versão publicada do Runtime, assinada pelo projeto (ADR 0049, DI.8).
//!
//! A lista diz o número da versão, o sistema e, de cada arquivo do Runtime, o nome, o tamanho e o SHA-256. Os
//! arquivos vêm em poucas partes, pelo que muda junto: o Chromium é mais da metade do Runtime e quase nunca
//! muda. Quem atualiza baixa só as partes que não tem no disco, arquivo por arquivo, e copia as outras. Uma
//! parte são os arquivos dela comprimidos (deflate), um depois do outro, na ordem da lista, que também diz
//! onde cada um termina e o SHA-256 da parte.
//!
//! A primeira linha da lista é a assinatura do resto, em ECDSA P-256. Nada do que ela diz é lido antes de a
//! assinatura conferir com uma das chaves do Runtime em vigor, e nada de uma parte baixada é aberto antes de
//! o SHA-256 dela conferir com a lista. Mesmo assim, o que ela diz tem limite: quem a assina também erra.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use host::permissoes::{executavel, permitir};
use instalacao::json::{self, Valor};
use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

use super::{NUMERO, arquivos, nao_gravado, numero_do, resumo_do};
use crate::origem::DESISTIU;
use crate::{Resultado, em};

const FORMATO: &str = "apk-runtime versao 1";
/// O maior tamanho da lista, em bytes. A de hoje tem uns 20 mil.
pub const MAIOR_LISTA: u64 = 1 << 20;
/// O maior Runtime, em bytes, dentro e fora do arquivo.
const MAIOR_RUNTIME: u64 = 2 << 30;
const MAIOR_NOME: usize = 300;
const MAIOR_NOME_DE_PARTE: usize = 30;
const PEDACO: usize = 1 << 16;
/// O nível do deflate. No Runtime de hoje, o maior tiraria 0,3 MB de 225 e levaria o dobro do tempo.
const COMPRESSAO: u8 = 6;

/// O nome de cada arquivo do pacote, como a lista o escreve.
fn nomes(pacote: &Path) -> Resultado<Vec<String>> {
    let relativos = arquivos(pacote)?;
    let nomes = relativos.iter().map(|r| r.to_string_lossy());
    Ok(nomes.map(|nome| nome.replace('\\', "/")).collect())
}

/// O que não pode mudar num arquivo depois de gerado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retrato {
    resumo: [u8; 32],
    executavel: bool,
}

impl Retrato {
    /// O SHA-256, com `+x` depois dele se o arquivo tem a marca de executável.
    pub fn escrever(&self) -> String {
        let marca = if self.executavel { "+x" } else { "" };
        format!("{}{marca}", hexadecimal(&self.resumo))
    }
}

/// O nome e o retrato de cada arquivo do pacote, lido agora.
pub fn retratos_do_pacote(pacote: &Path) -> Resultado<BTreeMap<String, Retrato>> {
    let nomes = nomes(pacote)?.into_iter();
    nomes
        .map(|nome| {
            let arquivo = pacote.join(&nome);
            let retrato = Retrato {
                resumo: resumo_do(&arquivo, &mut |_| Ok(()))?,
                executavel: executavel(&arquivo).map_err(em(&arquivo))?,
            };
            Ok((nome, retrato))
        })
        .collect()
}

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

/// Os arquivos do Runtime que mudam juntos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parte {
    pub nome: String,
    /// O tamanho e o SHA-256 dos arquivos comprimidos.
    pub tamanho: u64,
    pub resumo: [u8; 32],
    arquivos: Vec<Item>,
}

/// De onde saem os arquivos de uma parte.
pub enum Fonte {
    /// Da que foi baixada, já conferida.
    Baixada(File),
    /// Da pasta de um Runtime deste computador.
    Pasta(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lista {
    pub numero: String,
    pub partes: Vec<Parte>,
}

/// As partes, com o começo do nome dos arquivos de cada uma. Um arquivo é da primeira que serve, e o que não
/// está em nenhuma é da `DO_PROJETO`. Só quem publica usa isto: quem recebe segue a lista.
const PARTES: [(&str, &[&str]); 3] = [
    ("chromium", &["system/bin/cef/"]),
    // O que vem do Android já pronto.
    (
        "android",
        &[
            "system/framework/framework",
            "system/fonts/",
            "system/usr/",
            "apex/com.android.i18n/etc/",
            "apex/com.android.tzdata/",
        ],
    ),
    // O que se compila aqui e é só do AOSP. A libart e a libandroid_runtime levam código nosso dentro.
    (
        "art",
        &[
            "apex/",
            "system/bin/dalvikvm",
            "system/lib64/libartbase.",
            "system/lib64/libartpalette.",
            "system/lib64/libbase.",
            "system/lib64/libcrypto.",
            "system/lib64/libdexfile.",
            "system/lib64/libexpat.",
            "system/lib64/libicu",
            "system/lib64/libjavacore.",
            "system/lib64/libjavacrypto.",
            "system/lib64/liblz",
            "system/lib64/libnativehelper.",
            "system/lib64/libopenjdk",
            "system/lib64/libprofile.",
            "system/lib64/libssl.",
            "system/lib64/libutils.",
            "system/lib64/libz",
        ],
    ),
];
const DO_PROJETO: &str = "apk-runtime";
/// Os que estão na pasta do CEF e são nossos: uma mudança neles não leva o Chromium junto.
const NOSSOS: [&str; 2] = [
    "system/bin/cef/auxiliar-do-cef",
    "system/bin/cef/Info.plist",
];

fn parte_de(nome: &str) -> &'static str {
    let comeca = |comecos: &[&str]| comecos.iter().any(|c| nome.starts_with(c));
    let achada = PARTES.iter().find(|(_, comecos)| comeca(comecos));
    achada
        .filter(|_| !NOSSOS.contains(&nome))
        .map_or(DO_PROJETO, |(parte, _)| parte)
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
            return Err(
                "não foi assinada por uma chave que o APK Runtime reconhece, ou mudou depois"
                    .into(),
            );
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
        let partes = lida.campo("partes").and_then(Valor::como_lista);
        let lista = Lista {
            numero,
            partes: partes
                .ok_or("sem partes")?
                .iter()
                .map(Parte::ler)
                .collect::<Resultado<_>>()?,
        };
        if !unicos(lista.partes.iter().map(|p| &p.nome)) {
            return Err("tem a mesma parte duas vezes".into());
        }
        if !unicos(lista.arquivos().map(|a| &a.nome)) {
            return Err("tem o mesmo arquivo duas vezes".into());
        }
        if lista.tamanho_instalado() > MAIOR_RUNTIME {
            return Err("tem tamanhos que não conferem".into());
        }
        Ok(lista)
    }

    fn arquivos(&self) -> impl Iterator<Item = &Item> {
        self.partes.iter().flat_map(|parte| &parte.arquivos)
    }

    fn escrever(&self) -> String {
        let partes: Vec<String> = self.partes.iter().map(Parte::escrever).collect();
        format!(
            "{{\n  \"formato\": \"{FORMATO}\",\n  \"sistema\": \"{}\",\n  \"numero\": \"{}\",\n  \
             \"partes\": [\n{}\n  ]\n}}\n",
            sistema(),
            self.numero,
            partes.join(",\n")
        )
    }

    /// A lista com a assinatura da chave privada na primeira linha.
    pub fn assinar(&self, privada: &[u8; 32]) -> Resultado<Vec<u8>> {
        let texto = self.escrever();
        let assinatura: Signature = assinante(privada)?.sign(texto.as_bytes());
        Ok(format!("{}\n{texto}", hexadecimal(&assinatura.to_bytes())).into_bytes())
    }

    /// Comprime os arquivos de um pacote do Runtime, cada parte no que `saida` dá para o nome dela, na ordem da
    /// lista que devolve.
    pub fn empacotar(
        pacote: &Path,
        saida: &mut dyn FnMut(&str) -> Resultado<Box<dyn Write>>,
    ) -> Resultado<Lista> {
        let numero = numero_do(pacote).filter(|n| eh_numero(n));
        let numero = numero.ok_or_else(|| {
            let arquivo = pacote.join(NUMERO);
            format!("{}: não é um número como 0.1.0", arquivo.display())
        })?;
        let nomes = nomes(pacote)?;
        let mut partes = Vec::new();
        for nome in PARTES.iter().map(|(nome, _)| *nome).chain([DO_PROJETO]) {
            let da_parte: Vec<&String> = nomes.iter().filter(|n| parte_de(n) == nome).collect();
            if !da_parte.is_empty() {
                partes.push(Parte::empacotar(
                    pacote,
                    nome,
                    &da_parte,
                    &mut *saida(nome)?,
                )?);
            }
        }
        // O que não se leria do outro lado não sai daqui.
        Lista::ler(&Lista { numero, partes }.escrever())
    }

    /// O nome e o retrato de cada arquivo.
    pub fn retratos(&self) -> BTreeMap<String, Retrato> {
        let retrato = |item: &Item| Retrato {
            resumo: item.resumo,
            executavel: item.executavel,
        };
        let itens = self.arquivos();
        itens
            .map(|item| (item.nome.clone(), retrato(item)))
            .collect()
    }

    pub fn tamanho_instalado(&self) -> u64 {
        somar(self.arquivos().map(|a| a.tamanho)).unwrap_or(u64::MAX)
    }

    /// Põe na pasta `destino`, que ainda não existe, os arquivos de cada parte, da fonte dela, até o disco. Cada
    /// um é conferido com o tamanho e o SHA-256 da lista, também o que já estava no computador. `andar` recebe
    /// quantos bytes foram escritos, e um erro dele para tudo.
    pub fn montar(
        &self,
        fontes: Vec<Fonte>,
        destino: &Path,
        andar: &mut dyn FnMut(u64) -> Resultado<()>,
    ) -> Resultado<()> {
        fs::create_dir(destino).map_err(|e| nao_gravado(destino, e))?;
        let mut pastas = BTreeSet::from([destino.to_owned()]);
        // O que já está no computador é copiado sem ocupar mais nada, no APFS.
        let baixados = self.partes.iter().zip(&fontes);
        let baixados = baixados.filter(|(_, fonte)| matches!(fonte, Fonte::Baixada(_)));
        let megas = baixados
            .flat_map(|(parte, _)| &parte.arquivos)
            .map(|item| item.tamanho)
            .sum::<u64>()
            .div_ceil(1_000_000);
        for (parte, mut fonte) in self.partes.iter().zip(fontes) {
            for item in &parte.arquivos {
                let caminho = destino.join(&item.nome);
                let em = |e: io::Error| match e.kind() {
                    io::ErrorKind::StorageFull => {
                        format!(
                            "falta espaço no disco: a versão nova ocupa mais {megas} MB; libere espaço e tente \
                             de novo"
                        )
                    }
                    _ => em(&caminho)(e),
                };
                for pasta in caminho.ancestors().skip(1) {
                    if !pastas.insert(pasta.to_owned()) {
                        break;
                    }
                }
                fs::create_dir_all(caminho.parent().unwrap_or(destino)).map_err(em)?;
                let arquivo = match &mut fonte {
                    Fonte::Baixada(guardados) => {
                        let mut arquivo = File::create_new(&caminho).map_err(em)?;
                        item.extrair(guardados, &mut |pedaco| {
                            arquivo.write_all(pedaco).map_err(em)?;
                            andar(pedaco.len() as u64)
                        })?;
                        arquivo
                    }
                    Fonte::Pasta(pasta) => {
                        // No APFS, um clone, que não ocupa mais nada. O que se confere é a cópia.
                        fs::copy(pasta.join(&item.nome), &caminho).map_err(em)?;
                        if !item.esta_em(destino, &|| false) {
                            return Err(item.errado());
                        }
                        andar(item.tamanho)?;
                        File::open(&caminho).map_err(em)?
                    }
                };
                permitir(&arquivo, item.executavel).map_err(em)?;
                arquivo.sync_all().map_err(em)?;
            }
        }
        for pasta in pastas {
            File::open(&pasta)
                .and_then(|p| p.sync_all())
                .map_err(|e| nao_gravado(&pasta, e))?;
        }
        Ok(())
    }
}

impl Parte {
    fn ler(lida: &Valor) -> Resultado<Parte> {
        let nome = texto_de(lida, "nome")?.to_owned();
        let letra = |b: u8| b.is_ascii_lowercase() || b == b'-';
        if !(1..=MAIOR_NOME_DE_PARTE).contains(&nome.len()) || !nome.bytes().all(letra) {
            return Err("tem uma parte com um nome que não serve".into());
        }
        let arquivos = lida.campo("arquivos").and_then(Valor::como_lista);
        let parte = Parte {
            nome,
            tamanho: tamanho_de(lida, "tamanho")?,
            resumo: resumo_de(lida)?,
            arquivos: arquivos
                .ok_or("sem arquivos")?
                .iter()
                .map(Item::ler)
                .collect::<Resultado<_>>()?,
        };
        let guardados = somar(parte.arquivos.iter().map(|a| a.guardado));
        if guardados != Some(parte.tamanho) || parte.tamanho == 0 {
            return Err("tem tamanhos que não conferem".into());
        }
        Ok(parte)
    }

    fn escrever(&self) -> String {
        let arquivos: Vec<String> = self.arquivos.iter().map(Item::escrever).collect();
        format!(
            "    {{\n      \"nome\": \"{}\",\n      \"tamanho\": {},\n      \"sha256\": \"{}\",\n      \
             \"arquivos\": [\n{}\n      ]\n    }}",
            self.nome,
            self.tamanho,
            hexadecimal(&self.resumo),
            arquivos.join(",\n")
        )
    }

    fn empacotar(
        pacote: &Path,
        nome: &str,
        arquivos: &[&String],
        saida: &mut dyn Write,
    ) -> Resultado<Parte> {
        let escrever = |e: io::Error| format!("a parte {nome}: {e}");
        let (mut todo, mut itens) = (Sha256::new(), Vec::new());
        for arquivo in arquivos {
            let caminho = pacote.join(arquivo);
            let conteudo = fs::read(&caminho).map_err(em(&caminho))?;
            let guardado = compress_to_vec(&conteudo, COMPRESSAO);
            todo.update(&guardado);
            saida.write_all(&guardado).map_err(escrever)?;
            itens.push(Item {
                nome: (*arquivo).clone(),
                tamanho: conteudo.len() as u64,
                resumo: Sha256::digest(&conteudo).into(),
                guardado: guardado.len() as u64,
                executavel: executavel(&caminho).map_err(em(&caminho))?,
            });
        }
        saida.flush().map_err(escrever)?;
        Ok(Parte {
            nome: nome.to_owned(),
            tamanho: itens.iter().map(|i| i.guardado).sum(),
            resumo: todo.finalize().into(),
            arquivos: itens,
        })
    }

    /// Se a pasta de um Runtime tem todos os arquivos da parte, iguais. Um só que mudou, e ela não serve.
    pub fn esta_em(&self, pasta: &Path, cancelado: &dyn Fn() -> bool) -> bool {
        self.arquivos
            .iter()
            .all(|item| item.esta_em(pasta, cancelado))
    }
}

impl Item {
    fn escrever(&self) -> String {
        format!(
            "        {{\"nome\": {}, \"tamanho\": {}, \"sha256\": \"{}\", \"guardado\": {}, \
             \"executavel\": {}}}",
            json::texto(&self.nome),
            self.tamanho,
            hexadecimal(&self.resumo),
            self.guardado,
            self.executavel
        )
    }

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

    /// Descomprime o arquivo que está no começo de `guardados`, conferindo-o.
    fn extrair(
        &self,
        guardados: &mut dyn Read,
        receber: &mut dyn FnMut(&[u8]) -> Resultado<()>,
    ) -> Resultado<()> {
        let mut guardado = guardados.take(self.guardado);
        let (mut resumo, mut escritos) = (Sha256::new(), 0);
        descomprimir(&mut guardado, &mut |pedaco| {
            escritos += pedaco.len() as u64;
            if escritos > self.tamanho {
                return Err(self.errado());
            }
            resumo.update(pedaco);
            receber(pedaco)
        })?;
        if escritos != self.tamanho || *resumo.finalize() != self.resumo || guardado.limit() != 0 {
            return Err(self.errado());
        }
        Ok(())
    }

    /// Se a pasta tem este arquivo, igual. O que não se lê não está, nem o que se parou de ler.
    fn esta_em(&self, pasta: &Path, cancelado: &dyn Fn() -> bool) -> bool {
        let caminho = pasta.join(&self.nome);
        let mut lido = |_| match cancelado() {
            true => Err(DESISTIU.into()),
            false => Ok(()),
        };
        let mesmo_tamanho = |m: fs::Metadata| m.is_file() && m.len() == self.tamanho;
        caminho.symlink_metadata().is_ok_and(mesmo_tamanho)
            && resumo_do(&caminho, &mut lido).is_ok_and(|r| r == self.resumo)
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
    const ERRO: &str = "a versão baixada não se descomprime";
    let mut estado = InflateState::new_boxed(DataFormat::Raw);
    let (mut entrada, mut saida) = (vec![0; PEDACO], vec![0; PEDACO]);
    let (mut inicio, mut fim) = (0, 0);
    loop {
        if inicio == fim {
            inicio = 0;
            fim = de
                .read(&mut entrada)
                .map_err(|e| format!("a versão baixada: {e}"))?;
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

/// Num disco que não distingue maiúsculas, dois nomes que só mudam nelas seriam o mesmo arquivo.
fn unicos<'a>(mut nomes: impl Iterator<Item = &'a String>) -> bool {
    let mut vistos = BTreeSet::new();
    nomes.all(|nome| vistos.insert(nome.to_ascii_lowercase()))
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
pub(crate) mod testes;
