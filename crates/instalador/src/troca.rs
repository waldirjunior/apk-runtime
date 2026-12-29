// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A troca do APK de uma Instalação, inteira ou nada, sem tocar nos dados do app.
//!
//! Tudo o que muda é montado numa pasta dentro da Instalação. A troca acontece quando essa pasta é
//! renomeada para `troca`: antes disso vale a versão antiga, e depois, a nova. O resto é de
//! `instalacao::uso`, que conclui a troca, também para quem abre o app depois de uma interrupção.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use instalacao::uso::{TROCA, concluir_troca};
use instalacao::{APK, APK_ANTERIOR, PASTA_DE_BIBLIOTECAS, Registro};

use crate::{Resultado, em, gravar_app};

const INCOMPLETA: &str = ".troca-incompleta";

/// O APK que fica como o anterior depois da troca.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Guardar {
    /// O que estava em uso.
    OQueSai,
    /// O que já era o anterior.
    OQueJaEsta,
}

/// Põe na Instalação o APK e o registro dados.
pub fn trocar(pasta: &Path, apk: &[u8], registro: &Registro, guardar: Guardar) -> Resultado<()> {
    preparar(pasta, apk, registro, guardar)?;
    concluir_troca(pasta)
}

/// Monta a troca e a faz valer, sem levar os itens para o lugar.
fn preparar(pasta: &Path, apk: &[u8], registro: &Registro, guardar: Guardar) -> Resultado<()> {
    let incompleta = pasta.join(INCOMPLETA);
    apagar(&incompleta)?;
    fs::create_dir(&incompleta).map_err(em(&incompleta))?;
    let anterior = incompleta.join(APK_ANTERIOR);
    let bibliotecas = incompleta.join(PASTA_DE_BIBLIOTECAS);
    let montada = gravar_app(&incompleta, apk, registro).and_then(|()| {
        // Mesmo vazia, a pasta entra na troca: é ela que tira do lugar as bibliotecas do APK que sai.
        fs::create_dir_all(&bibliotecas).map_err(em(&bibliotecas))?;
        if guardar == Guardar::OQueSai {
            fs::copy(pasta.join(APK), &anterior).map_err(em(&anterior))?;
            File::open(&anterior)
                .and_then(|a| a.sync_all())
                .map_err(em(&anterior))?;
        }
        for caminho in [&bibliotecas, &incompleta] {
            let arquivo = File::open(caminho).map_err(em(caminho))?;
            arquivo.sync_all().map_err(em(caminho))?;
        }
        let troca = pasta.join(TROCA);
        fs::rename(&incompleta, &troca).map_err(em(&troca))
    });
    if montada.is_err() {
        // O que importa é por que não montou; o resto sai na próxima troca.
        let _ = fs::remove_dir_all(&incompleta);
    }
    montada
}

fn apagar(pasta: &Path) -> Resultado<()> {
    match fs::remove_dir_all(pasta) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(em(pasta)(e)),
        _ => Ok(()),
    }
}

#[cfg(test)]
pub mod testes {
    use super::*;

    /// Uma troca que parou depois de valer, com os itens dados já levados para o lugar.
    pub fn interrompida(pasta: &Path, apk: &[u8], registro: &Registro, levados: &[&str]) {
        preparar(pasta, apk, registro, Guardar::OQueSai).unwrap();
        for item in levados {
            fs::rename(pasta.join(TROCA).join(item), pasta.join(item)).unwrap();
        }
    }

    /// Uma troca que parou antes de valer.
    pub fn incompleta(pasta: &Path) {
        fs::create_dir(pasta.join(INCOMPLETA)).unwrap();
        fs::write(pasta.join(INCOMPLETA).join(APK), b"metade").unwrap();
    }
}
