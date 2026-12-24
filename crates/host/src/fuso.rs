// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O fuso horário do processo: o do Mac no app que o usuário abre, que muda com ele aberto, e um fixo
//! nos testes. O Java, por `persist.sys.timezone`, e a libc das bibliotecas do app perguntam aqui, e por
//! isso dizem a mesma hora. O fuso da libc do macOS, em que o Runtime escreve o log, não muda.

use std::sync::OnceLock;

use crate::fachada;
use crate::vigia::Vigia;

mod zona;

#[cfg(test)]
mod testes;

pub use zona::Calendario;
use zona::Zona;

/// De onde vem o fuso que o lançamento dá ao processo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modo {
    /// O dos testes: GMT, o de um Android sem fuso definido, até o teste pôr outro. É o padrão.
    #[default]
    DeTeste,
    /// O do Mac.
    DoMac,
}

impl Modo {
    pub fn de_nome(nome: &str) -> Option<Modo> {
        match nome {
            "teste" => Some(Modo::DeTeste),
            "mac" => Some(Modo::DoMac),
            _ => None,
        }
    }
}

static VIGIA: Vigia<Zona> = Vigia::novo();

/// O vigia do fuso do processo, que começa a acompanhar o Mac na primeira pergunta.
fn vigia() -> &'static Vigia<Zona> {
    static INICIO: OnceLock<()> = OnceLock::new();
    INICIO.get_or_init(|| match fachada::do_processo().fuso() {
        Modo::DeTeste => VIGIA.definir(Zona::gmt()),
        Modo::DoMac => zona::acompanhar(|zona| VIGIA.definir(zona)),
    });
    &VIGIA
}

/// Espera, sem gastar CPU, o fuso ser outro que o da `versao`; com zero, o de agora. Devolve a versão e
/// o nome dele na base da IANA, como `America/Sao_Paulo`.
pub fn esperar_mudanca(versao: u64) -> (u64, String) {
    vigia().esperar(versao, |zona| zona.nome().to_owned())
}

/// O fuso que o teste põe no lugar do que há; falso no do Mac e num nome que não existe.
pub fn sintetizar(nome: &str) -> bool {
    if fachada::do_processo().fuso() != Modo::DeTeste {
        return false;
    }
    let zona = Zona::de_nome(nome);
    let existe = zona.is_some();
    if let Some(zona) = zona {
        vigia().definir(zona);
    }
    existe
}

/// O instante, em segundos desde 1970, no calendário do fuso do processo; `None` se o ano não couber.
pub fn no_calendario_local(segundos: i64) -> Option<Calendario> {
    vigia().ler(|zona| zona.no_calendario(segundos))
}

/// Os segundos desde 1970 de uma data no fuso do processo, com os campos de [`Calendario`]; -1 se ela
/// não couber.
pub fn do_calendario_local(campos: [i32; 9]) -> i64 {
    vigia().ler(|zona| zona.do_calendario(campos)).unwrap_or(-1)
}
