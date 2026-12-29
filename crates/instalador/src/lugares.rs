// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Onde o Instalador mexe: os lugares do usuário, ou os que as opções dizem.

use std::env;
use std::path::PathBuf;

use crate::credenciais::Chaveiro;
use crate::origem::{ESPERA, GitHub, RedeDoSistema};
use crate::runtimes::Runtimes;
use crate::{Instalador, Lancadores, Resultado};

/// Onde ficam os apps que o usuário vê no Mac, além da pasta dele. Os do sistema estão em mais de uma: o
/// Safari vem com a segunda, e o Finder está na última.
const APPS_DO_MAC: [&str; 4] = [
    "/Applications",
    "/System/Applications",
    "/System/Cryptexes/App/System/Applications",
    "/System/Library/CoreServices",
];

/// As opções que dizem um lugar. As que faltam ficam com o do usuário.
#[derive(Default)]
pub struct Opcoes {
    raiz: Option<PathBuf>,
    lancadores: Option<PathBuf>,
    chaveiro: Option<PathBuf>,
    runtimes: Option<PathBuf>,
    github: Option<String>,
}

impl Opcoes {
    /// As do começo dos argumentos; elas saem deles. O erro é de quem escreveu o comando.
    pub fn tirar_de(argumentos: &mut Vec<String>) -> Resultado<Opcoes> {
        let mut opcoes = Opcoes::default();
        loop {
            if argumentos.len() > 1 && argumentos[0] == "--github" {
                opcoes.github = argumentos.drain(..2).nth(1);
                continue;
            }
            let destino = match argumentos.first().map(String::as_str) {
                Some("--raiz") => &mut opcoes.raiz,
                Some("--lancadores") => &mut opcoes.lancadores,
                Some("--chaveiro") => &mut opcoes.chaveiro,
                Some("--runtimes") => &mut opcoes.runtimes,
                Some("--github") => return Err("--github pede o endereço".into()),
                _ => return Ok(opcoes),
            };
            if argumentos.len() < 2 {
                return Err(format!("{} pede o caminho", argumentos[0]));
            }
            *destino = argumentos.drain(..2).nth(1).map(PathBuf::from);
        }
    }

    pub fn lugares(self) -> Resultado<Lugares> {
        // Uma raiz dada à mão não mexe em nada do usuário fora dela, a não ser que se diga onde.
        let padrao = self.raiz.is_none();
        let casa = env::home_dir().ok_or("sem a pasta pessoal do usuário (HOME)")?;
        let do_runtime = casa.join("Library/Application Support/APK Runtime");
        let pasta_de_apps = casa.join("Applications");
        Ok(Lugares {
            raiz: self.raiz.unwrap_or_else(|| do_runtime.join("Instalacoes")),
            lancadores: self
                .lancadores
                .or_else(|| padrao.then(|| pasta_de_apps.clone()))
                .map(|pasta| {
                    let vizinhas = APPS_DO_MAC.map(PathBuf::from).into_iter();
                    let vizinhas = vizinhas.chain([pasta_de_apps]).filter(|_| padrao);
                    (pasta, vizinhas.collect())
                }),
            chaveiro: self
                .chaveiro
                .map(Chaveiro::Arquivo)
                .or_else(|| padrao.then_some(Chaveiro::DoUsuario)),
            runtimes: self
                .runtimes
                .or_else(|| padrao.then(|| do_runtime.join("Runtime")))
                .map(Runtimes::novo),
            github: self.github,
        })
    }
}

pub struct Lugares {
    raiz: PathBuf,
    /// A pasta dos Lançadores e as outras de apps.
    lancadores: Option<(PathBuf, Vec<PathBuf>)>,
    chaveiro: Option<Chaveiro>,
    pub runtimes: Option<Runtimes>,
    /// O servidor de teste no lugar do GitHub.
    github: Option<String>,
}

impl Lugares {
    /// O GitHub, com uma espera só para os apps desta raiz e para o Runtime.
    pub fn github(&self) -> Resultado<GitHub<RedeDoSistema>> {
        GitHub::do_sistema(self.github.as_deref(), self.raiz.join(ESPERA))
    }

    /// O Instalador, com os Lançadores abrindo o Runtime dado.
    pub fn instalador(self, runtime: PathBuf) -> Instalador {
        let mut instalador = Instalador::novo(self.raiz);
        if let Some((pasta, vizinhas)) = self.lancadores {
            instalador = instalador.com_lancadores(Lancadores {
                pasta,
                vizinhas,
                runtime,
            });
        }
        if let Some(chaveiro) = self.chaveiro {
            instalador = instalador.com_chaveiro(chaveiro);
        }
        instalador
    }
}
