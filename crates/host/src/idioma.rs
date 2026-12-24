// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os idiomas que a pessoa prefere e o formato de hora que ela escolheu: os do Mac no app que o usuário
//! abre, que mudam com ele aberto, e fixos nos testes. O sandbox do app (ADR 0029) não alcança as
//! preferências do Mac, que têm dados pessoais: quem as lê é outro processo, o `preferencias-do-mac`,
//! que só manda para cá o que está em [`Preferencias`].

use std::io::{BufRead, BufReader, Read};
use std::os::fd::IntoRawFd;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Mutex, OnceLock};

use crate::vigia::Vigia;

#[cfg(test)]
mod testes;

const PROGRAMA: &str = "system/bin/preferencias-do-mac";
/// O de um aparelho em que ninguém escolheu idioma, e o dos testes.
const IDIOMA_PADRAO: &str = "en-US";

/// O formato de hora que a pessoa escolheu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum Hora {
    /// Nenhum: vale o costume do idioma.
    #[default]
    DoIdioma = 0,
    De12 = 12,
    De24 = 24,
}

impl Hora {
    pub fn de_numero(numero: i32) -> Option<Hora> {
        [Hora::DoIdioma, Hora::De12, Hora::De24]
            .into_iter()
            .find(|h| *h as i32 == numero)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferencias {
    /// Na ordem, com a região, separados por vírgula, como `pt-BR,en-US`.
    pub idiomas: String,
    pub hora: Hora,
}

impl Preferencias {
    fn dos_testes() -> Preferencias {
        Preferencias {
            idiomas: IDIOMA_PADRAO.to_owned(),
            hora: Hora::default(),
        }
    }

    /// Uma linha do `preferencias-do-mac`.
    fn ler(linha: &str) -> Option<Preferencias> {
        let (idiomas, hora) = linha.split_once('\t')?;
        let idiomas = match idiomas {
            "" => IDIOMA_PADRAO,
            _ => idiomas,
        };
        Some(Preferencias {
            idiomas: idiomas.to_owned(),
            hora: Hora::de_numero(hora.parse().ok()?)?,
        })
    }
}

static VIGIA: Vigia<Preferencias> = Vigia::novo();
/// Definido quando as preferências são as dos testes.
static DE_TESTE: OnceLock<()> = OnceLock::new();
static DO_MAC: Mutex<Option<ChildStdout>> = Mutex::new(None);

/// Inicia quem lê as preferências do Mac, antes de o processo se fechar no sandbox. Sem isto, elas são
/// as dos testes.
pub fn seguir_o_mac(runtime: &Path) -> Result<(), String> {
    let mut filho = iniciar(runtime)?;
    // O outro lado fecha quando este processo termina, seja como for, e é assim que ele também termina.
    if let Some(entrada) = filho.stdin.take() {
        let _ = entrada.into_raw_fd();
    }
    *DO_MAC.lock().unwrap_or_else(|e| e.into_inner()) = filho.stdout.take();
    Ok(())
}

fn iniciar(runtime: &Path) -> Result<Child, String> {
    let programa = runtime.join(PROGRAMA);
    let pasta = std::env::home_dir()
        .ok_or("este usuário não tem pasta pessoal")?
        .join("Library/Preferences");
    Command::new(&programa)
        .arg(pasta)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", programa.display()))
}

/// Guarda no vigia cada mudança que o outro processo manda, até ele terminar; a última continua valendo.
fn acompanhar(saida: impl Read, vigia: &Vigia<Preferencias>) {
    let recebidas = BufReader::new(saida)
        .lines()
        .map_while(Result::ok)
        .filter_map(|linha| Preferencias::ler(&linha));
    let mut quantas = 0;
    for preferencias in recebidas {
        vigia.definir(preferencias);
        quantas += 1;
    }
    if quantas == 0 {
        eprintln!("apk-runtime: o idioma do Mac não chegou; o app abre em {IDIOMA_PADRAO}");
        vigia.definir(Preferencias::dos_testes());
    }
}

fn vigia() -> &'static Vigia<Preferencias> {
    static INICIO: OnceLock<()> = OnceLock::new();
    INICIO.get_or_init(
        || match DO_MAC.lock().unwrap_or_else(|e| e.into_inner()).take() {
            Some(saida) => drop(std::thread::spawn(move || acompanhar(saida, &VIGIA))),
            None => {
                DE_TESTE.get_or_init(|| ());
                VIGIA.definir(Preferencias::dos_testes());
            }
        },
    );
    &VIGIA
}

/// Espera, sem gastar CPU, as preferências serem outras que as da `versao`; com zero, as de agora.
pub fn esperar_mudanca(versao: u64) -> (u64, Preferencias) {
    vigia().esperar(versao, Preferencias::clone)
}

/// As preferências que o teste põe no lugar das que há; falso nas do Mac.
pub fn sintetizar(preferencias: Preferencias) -> bool {
    let vigia = vigia();
    let de_teste = DE_TESTE.get().is_some();
    if de_teste {
        vigia.definir(preferencias);
    }
    de_teste
}
