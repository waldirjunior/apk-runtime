// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Um fuso e as contas dele. As regras são da base do sistema, em qualquer fuso, sem mexer no do
//! processo.

use std::ffi::{CStr, CString, c_char};

#[cfg_attr(target_os = "macos", path = "zona/macos.rs")]
#[cfg_attr(target_os = "linux", path = "zona/linux.rs")]
#[cfg_attr(target_os = "windows", path = "zona/windows.rs")]
mod do_sistema;
#[cfg(unix)]
mod posix;

use do_sistema::Regras;

const UM_DIA: i64 = 86_400;

/// Um instante no calendário de um fuso. Os campos são os de `struct tm`.
#[derive(Clone, Copy, Debug)]
pub struct Calendario {
    /// Segundo, minuto, hora, dia do mês, mês, ano desde 1900, dia da semana, dia do ano e horário
    /// de verão.
    pub campos: [i32; 9],
    pub diferenca_do_utc: i64,
    /// A sigla do fuso, um texto que vive até o fim do processo.
    pub sigla: *const c_char,
}

pub struct Zona {
    regras: Regras,
    nome: String,
    /// As siglas do horário padrão e do de verão. Quem recebe uma data guarda o ponteiro, e por isso
    /// elas nunca são soltas: são duas por fuso que o processo teve.
    siglas: [&'static CStr; 2],
}

impl PartialEq for Zona {
    fn eq(&self, outra: &Zona) -> bool {
        self.nome == outra.nome
    }
}

impl Zona {
    fn nova(regras: Regras) -> Zona {
        Zona {
            siglas: regras.siglas().map(|texto| {
                &*Box::leak(CString::new(texto).unwrap_or_default().into_boxed_c_str())
            }),
            nome: regras.nome(),
            regras,
        }
    }

    /// O fuso com o nome da base da IANA.
    pub fn de_nome(nome: &str) -> Option<Zona> {
        Regras::de_nome(nome).map(Zona::nova)
    }

    pub fn gmt() -> Zona {
        Zona::de_nome("GMT").expect("todo sistema tem o GMT")
    }

    pub fn nome(&self) -> &str {
        &self.nome
    }

    pub fn no_calendario(&self, segundos: i64) -> Option<Calendario> {
        // Fora destes anos, o de `struct tm` não cabe nos 32 bits.
        let limite = 366 * UM_DIA * i64::from(i32::MAX);
        if !(-limite..=limite).contains(&segundos) {
            return None;
        }
        let diferenca_do_utc = self.regras.diferenca_do_utc(segundos);
        let [segundo, minuto, hora, dia, mes, ano, da_semana, do_ano] =
            do_sistema::campos_do_utc(segundos + diferenca_do_utc)?;
        let de_verao = self.regras.de_verao(segundos);
        Some(Calendario {
            campos: [
                segundo,
                minuto,
                hora,
                dia,
                mes,
                ano,
                da_semana,
                do_ano,
                i32::from(de_verao),
            ],
            diferenca_do_utc,
            sigla: self.siglas[usize::from(de_verao)].as_ptr(),
        })
    }

    /// A hora que acontece duas vezes, no fim do horário de verão, é a do horário que o último campo
    /// diz, ou a primeira; a que não existe, no começo dele, anda para a frente.
    pub fn do_calendario(&self, campos: [i32; 9]) -> Option<i64> {
        let [segundo, minuto, hora, dia, mes, ano, _, _, de_verao] = campos;
        let como_utc = do_sistema::utc_dos_campos([segundo, minuto, hora, dia, mes, ano])?;
        let antes = como_utc - self.regras.diferenca_do_utc(como_utc - UM_DIA);
        let depois = como_utc - self.regras.diferenca_do_utc(como_utc + UM_DIA);
        let existe = |&s: &i64| s + self.regras.diferenca_do_utc(s) == como_utc;
        let candidatos = [antes, depois].into_iter().filter(existe);
        candidatos
            .clone()
            .find(|&s| i32::from(self.regras.de_verao(s)) == de_verao.signum())
            .or_else(|| candidatos.min())
            .or(Some(antes))
    }
}

/// Chama `mudou` com o fuso do sistema, antes de voltar, e a cada mudança, até o fim do processo.
pub fn acompanhar(mudou: impl Fn(Zona) + Clone + 'static) {
    do_sistema::acompanhar(move |regras| mudou(Zona::nova(regras)));
}
