// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os apps que o usuário vê no Mac e os nomes que eles mostram.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::Resultado;
use instalacao::de_fora::so_o_visivel;

/// Até quantas pastas abaixo das dadas um app é procurado.
const NIVEIS: usize = 3;

/// Os `.app` das pastas e das subpastas delas, sem os que estão dentro de outro.
pub fn achar<'a>(pastas: impl IntoIterator<Item = &'a PathBuf>) -> Vec<PathBuf> {
    let mut apps = Vec::new();
    let mut a_ver: Vec<(PathBuf, usize)> = pastas.into_iter().map(|p| (p.clone(), 0)).collect();
    while let Some((pasta, nivel)) = a_ver.pop() {
        for item in fs::read_dir(&pasta).into_iter().flatten().flatten() {
            let caminho = item.path();
            if caminho.extension().is_some_and(|e| e == "app") {
                apps.push(caminho);
            } else if nivel < NIVEIS && item.file_type().is_ok_and(|t| t.is_dir()) {
                a_ver.push((caminho, nivel + 1));
            }
        }
    }
    apps.sort();
    apps.dedup();
    apps
}

/// Para cada nome, se um dos apps já o tem: o do arquivo, o que o sistema mostra, no idioma do usuário, ou
/// um dos que o app diz ter. Não distingue maiúsculas, acentos, largura nem o que não se vê.
pub fn nomes_em_uso(nomes: &[String], apps: &[&Path]) -> Resultado<Vec<bool>> {
    let mut em_uso = HashSet::new();
    for app in apps {
        let do_arquivo = app.file_name().unwrap_or_default().to_string_lossy();
        em_uso.insert(dobrar(&do_arquivo)?);
        for nome in host::apps::nomes(app)? {
            em_uso.insert(dobrar(&nome)?);
        }
    }
    let dobrados = nomes.iter().map(|nome| dobrar(nome));
    dobrados.map(|nome| Ok(em_uso.contains(&nome?))).collect()
}

fn dobrar(nome: &str) -> Resultado<String> {
    let dobrado = so_o_visivel(&host::apps::dobrar(nome)?);
    Ok(dobrado.strip_suffix(".app").unwrap_or(&dobrado).to_owned())
}
