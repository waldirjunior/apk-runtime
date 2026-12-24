// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As autoridades certificadoras que o app reconhece são as do macOS ([ADR 0043]). Quem abre o app lê a
//! confiança do sistema antes do sandbox e a escreve na Instalação, no formato do Android, numa pasta
//! que o app só lê:
//!
//! - `sistema/`: as raízes da Apple e as que o administrador do Mac instalou, no lugar do conjunto que
//!   vem com o Android (`/apex/com.android.conscrypt/cacerts`);
//! - `usuario/`: as que só o usuário aceitou, no lugar das que ele instala no Android, que valem para o
//!   app que as pede na `networkSecurityConfig` (`/data/misc/user/0/cacerts-added`);
//! - `recusados/`: a lista das chaves dos certificados recusados no Mac, que o Conscrypt não aceita em
//!   ponto nenhum da cadeia (`/data/misc/keychain`).
//!
//! Só entra quem pode assinar outros certificados. O de um servidor, aceito no Mac com "Sempre Confiar",
//! vale lá só para ele mesmo. No Android tudo o que está nessas pastas é autoridade para qualquer nome, e
//! quem tem a chave desse servidor passaria por qualquer site.
//!
//! [ADR 0043]: ../../../docs/adr/0043-autoridades-certificadoras-do-macos.md

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

#[cfg_attr(target_os = "macos", path = "certificados/macos.rs")]
#[cfg_attr(target_os = "linux", path = "certificados/linux.rs")]
#[cfg_attr(target_os = "windows", path = "certificados/windows.rs")]
mod do_sistema;
#[cfg(test)]
mod testes;

/// A pasta dos certificados na Instalação.
pub const PASTA: &str = "certificados";
/// Cada pasta dela e onde o Android a procura.
pub const RAIZES: [(&str, &str); 3] = [
    ("sistema", "/apex/com.android.conscrypt/cacerts"),
    ("usuario", "/data/misc/user/0/cacerts-added"),
    ("recusados", "/data/misc/keychain"),
];
/// A lista de chaves recusadas que o `CertBlocklistImpl` do Conscrypt lê: o SHA-256 de cada uma.
const CHAVES_RECUSADAS: &str = "pubkey_sha256_blocklist.txt";

/// Quem fez um ajuste de confiança. O de uma linha vale sobre os das que vêm depois, como no macOS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dominio {
    Usuario,
    Administrador,
    Sistema,
}

/// Uma linha do ajuste de confiança de um certificado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ajuste {
    Confiar,
    /// Confiar só em parte dos casos: para um endereço, um app, um uso da chave ou apesar de um erro. O
    /// Android não tem como dizer isso, e a autoridade não entra.
    ConfiarEmParte,
    /// Em qualquer caso, mesmo que só em parte deles.
    Recusar,
    /// Para outra coisa que não TLS, ou sem decisão.
    NaoDiz,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confianca {
    DoSistema,
    DoUsuario,
    Recusado,
}

/// A confiança num certificado, dos ajustes de cada domínio que tem algum, na ordem de `Dominio`. Um
/// domínio sem nenhuma linha confia sempre: é como o macOS guarda isso. O que o usuário aceita e o
/// sistema também é do sistema.
pub fn decidir(ajustes: &[(Dominio, Vec<Ajuste>)]) -> Option<Confianca> {
    let ((dominio, linhas), outros) = ajustes.split_first()?;
    if linhas.contains(&Ajuste::Recusar) {
        return Some(Confianca::Recusado);
    }
    let dos_outros = decidir(outros);
    let confia = linhas.is_empty() || linhas.contains(&Ajuste::Confiar);
    match (confia, dominio) {
        (false, _) => dos_outros,
        (true, Dominio::Usuario) if dos_outros != Some(Confianca::DoSistema) => {
            Some(Confianca::DoUsuario)
        }
        (true, _) => Some(Confianca::DoSistema),
    }
}

/// Um certificado e o que o Mac diz dele.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certificado {
    pub der: Vec<u8>,
    pub ajustes: Vec<(Dominio, Vec<Ajuste>)>,
}

/// As funções de resumo do sistema.
pub trait Resumos {
    fn md5(dados: &[u8]) -> [u8; 16];
    fn sha256(dados: &[u8]) -> [u8; 32];
}

/// Lê a confiança do Mac e a deixa em `PASTA`, dentro da Instalação. Fora do sandbox e antes de
/// qualquer código do app.
pub fn preparar(instalacao: &Path) -> Result<(), String> {
    let arquivos = arrumar::<do_sistema::DoSistema>(&do_sistema::ler()?);
    escrever(&instalacao.join(PASTA), &arquivos)
}

/// Os arquivos de `PASTA`, pelo caminho dentro dela.
fn arrumar<R: Resumos>(certificados: &[Certificado]) -> BTreeMap<String, Vec<u8>> {
    let mut arquivos = BTreeMap::new();
    let mut recusadas = Vec::new();
    for certificado in certificados {
        // Um certificado que não se lê não é uma autoridade que o Conscrypt aceitaria.
        let (Some(confianca), Some(partes)) =
            (decidir(&certificado.ajustes), Partes::ler(&certificado.der))
        else {
            continue;
        };
        // As raízes da Apple são autoridades por definição, mesmo a que for do tempo em que o
        // certificado não dizia isso.
        let da_apple = certificado
            .ajustes
            .iter()
            .any(|(d, _)| *d == Dominio::Sistema);
        let pasta = match confianca {
            Confianca::Recusado => {
                recusadas.push(hexadecimal(&R::sha256(partes.chave)));
                continue;
            }
            _ if !da_apple && !partes.autoridade => continue,
            Confianca::DoSistema => RAIZES[0].0,
            Confianca::DoUsuario => RAIZES[1].0,
        };
        let nome = nome_do_arquivo(&R::md5(partes.nome));
        let livre = (0..)
            .map(|i| format!("{pasta}/{nome}.{i}"))
            .find(|n| !arquivos.contains_key(n));
        arquivos.extend(livre.map(|n| (n, certificado.der.clone())));
    }
    recusadas.sort();
    arquivos.insert(
        format!("{}/{CHAVES_RECUSADAS}", RAIZES[2].0),
        recusadas.join(",").into_bytes(),
    );
    arquivos
}

/// O nome com que o Android procura uma autoridade: o `X509_NAME_hash_old` do OpenSSL, os quatro
/// primeiros bytes do MD5 do nome dela, do último ao primeiro.
fn nome_do_arquivo(md5: &[u8; 16]) -> String {
    let [a, b, c, d, ..] = *md5;
    format!("{:08x}", u32::from_le_bytes([a, b, c, d]))
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// O nome de quem o certificado identifica e a chave pública dele, em DER, e se ele diz que é de uma
/// autoridade, que assina outros.
#[derive(Debug, PartialEq, Eq)]
struct Partes<'a> {
    nome: &'a [u8],
    chave: &'a [u8],
    autoridade: bool,
}

impl<'a> Partes<'a> {
    fn ler(der: &'a [u8]) -> Option<Partes<'a>> {
        const VERSAO: u8 = 0xa0;
        let mut certificado = Der(Der(der).proximo()?.conteudo);
        let mut campos = Der(certificado.proximo()?.conteudo);
        // A versão só não aparece nos da primeira; depois vêm o número de série, o algoritmo, o emissor,
        // a validade, o nome e a chave.
        if campos.0.first() == Some(&VERSAO) {
            campos.proximo()?;
        }
        for _ in 0..4 {
            campos.proximo()?;
        }
        Some(Partes {
            nome: campos.proximo()?.inteiro,
            chave: campos.proximo()?.inteiro,
            autoridade: assina_outros(campos).unwrap_or(false),
        })
    }
}

/// Se as extensões, no fim dos campos do certificado, dizem que ele é de uma autoridade
/// (`basicConstraints`) e não limitam a chave a outros usos (`keyUsage`), como na RFC 5280, 4.2.1.
fn assina_outros(mut campos: Der) -> Option<bool> {
    const EXTENSOES: u8 = 0xa3;
    const BOOLEANO: u8 = 0x01;
    const USO_DA_CHAVE: &[u8] = &[0x55, 0x1d, 0x0f];
    const RESTRICOES_BASICAS: &[u8] = &[0x55, 0x1d, 0x13];
    const ASSINA_CERTIFICADOS: u8 = 0x04;
    let lista = loop {
        let campo = campos.proximo()?;
        if campo.marca() == EXTENSOES {
            break campo;
        }
    };
    let mut extensoes = Der(Der(lista.conteudo).proximo()?.conteudo);
    let (mut autoridade, mut chave_assina) = (false, true);
    while let Some(extensao) = extensoes.proximo() {
        let mut partes = Der(extensao.conteudo);
        let nome = partes.proximo()?.conteudo;
        let mut valor = partes.proximo()?;
        // Se é crítica, quando ela o diz.
        if valor.marca() == BOOLEANO {
            valor = partes.proximo()?;
        }
        let mut valor = Der(valor.conteudo);
        match nome {
            RESTRICOES_BASICAS => {
                let dito = Der(valor.proximo()?.conteudo).proximo();
                autoridade = dito.is_some_and(|d| d.marca() == BOOLEANO && d.conteudo != [0]);
            }
            // O primeiro byte diz quantos bits sobram no último.
            USO_DA_CHAVE => {
                let usos = valor.proximo()?.conteudo.get(1).copied().unwrap_or(0);
                chave_assina = usos & ASSINA_CERTIFICADOS != 0;
            }
            _ => {}
        }
    }
    Some(autoridade && chave_assina)
}

/// Uma sequência de itens DER, lida do começo.
struct Der<'a>(&'a [u8]);

struct Item<'a> {
    inteiro: &'a [u8],
    conteudo: &'a [u8],
}

impl Item<'_> {
    fn marca(&self) -> u8 {
        self.inteiro[0]
    }
}

impl<'a> Der<'a> {
    fn proximo(&mut self) -> Option<Item<'a>> {
        let (cabecalho, tamanho) = match *self.0.get(1)? {
            curto @ 0..=0x7f => (2, usize::from(curto)),
            longo => {
                let quantos = usize::from(longo & 0x7f);
                if !(1..=4).contains(&quantos) {
                    return None;
                }
                let bytes = self.0.get(2..2 + quantos)?;
                let tamanho = bytes.iter().fold(0, |t, b| t << 8 | usize::from(*b));
                (2 + quantos, tamanho)
            }
        };
        let (inteiro, resto) = self.0.split_at_checked(cabecalho + tamanho)?;
        self.0 = resto;
        Some(Item {
            inteiro,
            conteudo: &inteiro[cabecalho..],
        })
    }
}

/// Deixa a pasta com esses arquivos e nenhum outro. A mesma lista de novo não mexe no disco; outra é
/// montada ao lado e troca de lugar inteira.
fn escrever(pasta: &Path, arquivos: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    let em = |caminho: &Path| {
        let caminho = caminho.display().to_string();
        move |e: io::Error| format!("{caminho}: {e}")
    };
    if ler(pasta).is_ok_and(|atuais| atuais == *arquivos) {
        return Ok(());
    }
    let nova = pasta.with_extension("novos");
    for velha in [&nova, pasta] {
        match fs::remove_dir_all(velha) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(em(velha)(e)),
            _ => {}
        }
    }
    for (raiz, _) in RAIZES {
        let raiz = nova.join(raiz);
        fs::create_dir_all(&raiz).map_err(em(&raiz))?;
    }
    for (nome, conteudo) in arquivos {
        let arquivo = nova.join(nome);
        fs::write(&arquivo, conteudo).map_err(em(&arquivo))?;
    }
    fs::rename(&nova, pasta).map_err(em(pasta))
}

/// Os arquivos que a pasta tem.
fn ler(pasta: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut arquivos = BTreeMap::new();
    for (raiz, _) in RAIZES {
        for item in fs::read_dir(pasta.join(raiz))? {
            let item = item?;
            let nome = format!("{raiz}/{}", item.file_name().to_string_lossy());
            arquivos.insert(nome, fs::read(item.path())?);
        }
    }
    Ok(arquivos)
}
