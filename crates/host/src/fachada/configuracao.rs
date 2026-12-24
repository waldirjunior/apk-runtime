// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A configuração da fachada que o lançador entrega ao processo, na variável
//! `APKRUNTIME_FACHADA`: uma linha por item, campos separados por tabulação (`⇥` abaixo).
//!
//! ```text
//! raiz⇥leitura⇥/system⇥<pasta do hospedeiro>
//! raiz⇥escrita⇥/data/local/tmp⇥<pasta do hospedeiro>
//! instalacao⇥<pasta da Instalação>
//! uid⇥2000
//! rede⇥mac
//! fuso⇥mac
//! ```
//!
//! `instalacao` dá as raízes e o uid do app da Instalação (de `instalacao.json`); sem Instalação,
//! `uid` diz o uid do Android do processo (o de um programa rodado do shell do Android é 2000).
//! `rede` diz a que o processo tem: `nenhuma`, a de quem não a diz, `teste` ou `mac` (`rede::Modo`).
//! `fuso` diz de onde vem o fuso horário: `teste`, o de quem não o diz, ou `mac` (`fuso::Modo`).

use std::path::Path;

use instalacao::{
    App, PASTA_DE_BIBLIOTECAS, PASTA_DE_DADOS, PASTA_DE_DADOS_DE_APARELHO, PASTA_DO_COFRE,
};

use crate::{fuso, rede};

use super::{Fachada, Raiz};

#[cfg_attr(unix, path = "configuracao/posix.rs")]
#[cfg_attr(windows, path = "configuracao/windows.rs")]
mod do_sistema;

pub const VARIAVEL_DA_CONFIGURACAO: &str = "APKRUNTIME_FACHADA";
/// Variáveis do hospedeiro, que o código que veio do Android não vê (ADR 0012): a configuração da
/// fachada e o `DYLD_LIBRARY_PATH`, com caminho do hospedeiro, e a `__CF_USER_TEXT_ENCODING`, que
/// o CoreFoundation põe no ambiente ao carregar, com o uid do hospedeiro. Ficam no ambiente do
/// processo, que os processos filhos herdam (o executor isolado dos gtests roda o próprio programa
/// de novo); o `LD_LIBRARY_PATH`, de onde o libcore tira `java.library.path`, vem do lançador com
/// o caminho do Android.
pub const VARIAVEIS_DO_HOSPEDEIRO: [&str; 3] = [
    VARIAVEL_DA_CONFIGURACAO,
    "DYLD_LIBRARY_PATH",
    "__CF_USER_TEXT_ENCODING",
];

#[derive(Debug, PartialEq, Eq)]
pub struct ErroDeConfiguracao(pub String);

/// A fachada descrita pelo texto da configuração.
pub fn ler_configuracao(texto: &str) -> Result<Fachada, ErroDeConfiguracao> {
    let mut raizes = Vec::new();
    let mut uid = None;
    let mut app = None;
    let mut rede = None;
    let mut fuso = None;
    for linha in texto.lines().filter(|l| !l.is_empty()) {
        let campos: Vec<&str> = linha.split('\t').collect();
        match campos.as_slice() {
            ["raiz", acesso, prefixo, pasta] => {
                let escrita = match *acesso {
                    "leitura" => false,
                    "escrita" => true,
                    _ => return Err(ErroDeConfiguracao(format!("acesso desconhecido: {acesso}"))),
                };
                raizes.push(Raiz::nova(prefixo, Path::new(pasta), escrita)?);
            }
            ["instalacao", pasta] if app.is_none() => {
                let (lido, raizes_do_app) = ler_instalacao(Path::new(pasta))?;
                app = Some(lido);
                raizes.extend(raizes_do_app.into_iter().map(Raiz::do_app));
            }
            ["uid", numero] if uid.is_none() => {
                uid = Some(
                    numero
                        .parse()
                        .map_err(|_| ErroDeConfiguracao(format!("uid inválido: {numero}")))?,
                );
            }
            ["rede", nome] if rede.is_none() => {
                rede = Some(
                    rede::Modo::de_nome(nome)
                        .ok_or_else(|| ErroDeConfiguracao(format!("rede desconhecida: {nome}")))?,
                );
            }
            ["fuso", nome] if fuso.is_none() => {
                fuso = Some(
                    fuso::Modo::de_nome(nome)
                        .ok_or_else(|| ErroDeConfiguracao(format!("fuso desconhecido: {nome}")))?,
                );
            }
            _ => return Err(ErroDeConfiguracao(format!("linha inválida: {linha:?}"))),
        }
    }
    let bibliotecas = app
        .as_ref()
        .map(|app| caminho_das_bibliotecas(&app.pacote))
        .filter(|pasta| {
            raizes
                .iter()
                .any(|r| r.prefixo == super::normalizar(&[], pasta))
        });
    let uid = match (app, uid) {
        (Some(app), None) => app.uid,
        (None, Some(uid)) => uid,
        (Some(_), Some(_)) => {
            return Err(ErroDeConfiguracao(
                "uid dado junto com a Instalação, que tem o dela".into(),
            ));
        }
        (None, None) => return Err(ErroDeConfiguracao("sem Instalação nem uid".into())),
    };
    Ok(Fachada {
        pasta_de_bibliotecas: bibliotecas,
        rede: rede.unwrap_or_default(),
        fuso: fuso.unwrap_or_default(),
        ..Fachada::nova(raizes, uid)?
    })
}

/// A pasta das bibliotecas nativas do app no Android, a do `nativeLibraryDir` que o serviço de
/// pacotes informa.
fn caminho_das_bibliotecas(pacote: &str) -> String {
    format!("/data/app/{pacote}/{PASTA_DE_BIBLIOTECAS}")
}

/// O app e as raízes de uma Instalação. As pastas de dados nascem com a primeira execução, com o
/// grupo do processo: no Linux, o arquivo novo leva o gid de quem o cria, e no macOS, o da pasta onde
/// nasce; com as pastas de dados no grupo do processo, tudo o que o app cria nelas fica com o gid do
/// app, como no Android.
fn ler_instalacao(pasta: &Path) -> Result<(App, Vec<Raiz>), ErroDeConfiguracao> {
    let arquivo = pasta.join(instalacao::REGISTRO);
    let texto = std::fs::read_to_string(&arquivo)
        .map_err(|e| ErroDeConfiguracao(format!("{}: {e}", arquivo.display())))?;
    let app =
        App::ler(&texto).map_err(|e| ErroDeConfiguracao(format!("{}: {e}", arquivo.display())))?;
    for nome in [PASTA_DE_DADOS, PASTA_DE_DADOS_DE_APARELHO, PASTA_DO_COFRE] {
        let dados = pasta.join(nome);
        std::fs::create_dir_all(&dados)
            .and_then(|()| do_sistema::dar_ao_grupo_do_processo(&dados))
            .map_err(|e| ErroDeConfiguracao(format!("{}: {e}", dados.display())))?;
    }
    let pacote = &app.pacote;
    let mut raizes = vec![
        Raiz::nova(
            &format!("/data/user/0/{pacote}"),
            &pasta.join(PASTA_DE_DADOS),
            true,
        )?,
        Raiz::nova(
            &format!("/data/data/{pacote}"),
            &pasta.join(PASTA_DE_DADOS),
            true,
        )?,
        Raiz::nova(
            &format!("/data/user_de/0/{pacote}"),
            &pasta.join(PASTA_DE_DADOS_DE_APARELHO),
            true,
        )?,
        Raiz::nova("/data/misc/keystore", &pasta.join(PASTA_DO_COFRE), true)?,
        Raiz::nova(
            &format!("/data/app/{pacote}/{}", instalacao::APK),
            &pasta.join(instalacao::APK),
            false,
        )?,
    ];
    // Só a Instalação de um APK com bibliotecas nativas tem a pasta delas.
    let bibliotecas = pasta.join(PASTA_DE_BIBLIOTECAS);
    if bibliotecas.is_dir() {
        raizes.push(Raiz::nova(
            &caminho_das_bibliotecas(pacote),
            &bibliotecas,
            false,
        )?);
    }
    Ok((app, raizes))
}

/// A fachada da configuração no ambiente do processo.
pub(super) fn do_ambiente() -> Result<Fachada, ErroDeConfiguracao> {
    let texto = std::env::var(VARIAVEL_DA_CONFIGURACAO)
        .map_err(|_| ErroDeConfiguracao(format!("{VARIAVEL_DA_CONFIGURACAO} não definida")))?;
    ler_configuracao(&texto)
}
