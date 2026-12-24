// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os apps que o usuário vê no Mac e os nomes que eles mostram.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::Resultado;

/// Até quantas pastas abaixo das dadas um app é procurado.
const NIVEIS: usize = 3;

/// Diz quais dos nomes dados, que vêm antes de um argumento vazio, algum dos apps, que vêm depois, já
/// mostra: o do arquivo, o que o Finder exibe, no idioma do usuário, e os do `Info.plist`. Não distingue
/// maiúsculas, acentos nem largura, e responde uma linha por nome.
const NOMES_EM_USO: &str = r"
ObjC.import('Foundation');
function run(argumentos) {
  const meio = argumentos.indexOf(''), apps = argumentos.slice(meio + 1), emUso = new Set();
  const CAIXA = 1, ACENTO = 128, LARGURA = 256;
  const texto = (v) => (v.isNil() ? '' : ObjC.unwrap(v.description));
  const dobrar = (nome) =>
    ObjC.unwrap($(nome).stringByFoldingWithOptionsLocale(CAIXA | ACENTO | LARGURA, $()))
      .replace(/\p{Default_Ignorable_Code_Point}|\p{Cf}/gu, '')
      .replace(/\s+/g, ' ')
      .trim()
      .replace(/\.app$/, '');
  for (const app of apps) {
    emUso.add(dobrar(app.split('/').pop()));
    emUso.add(dobrar(texto($.NSFileManager.defaultManager.displayNameAtPath(app))));
    const pacote = $.NSBundle.bundleWithPath(app);
    if (pacote.isNil()) continue;
    for (const chave of ['CFBundleDisplayName', 'CFBundleName']) {
      emUso.add(dobrar(texto(pacote.objectForInfoDictionaryKey(chave))));
    }
  }
  return argumentos.slice(0, meio).map((nome) => emUso.has(dobrar(nome))).join('\n');
}
";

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

/// Para cada nome, se um dos apps já o tem.
pub fn nomes_em_uso(nomes: &[String], apps: &[&Path]) -> Resultado<Vec<bool>> {
    let saida = Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", NOMES_EM_USO])
        .args(nomes)
        .arg("")
        .args(apps)
        .output()
        .map_err(|e| format!("osascript: {e}"))?;
    let texto = String::from_utf8_lossy(&saida.stdout);
    let em_uso: Vec<bool> = texto.lines().map(|linha| linha == "true").collect();
    if saida.status.success() && em_uso.len() == nomes.len() {
        Ok(em_uso)
    } else {
        Err(format!(
            "os nomes dos apps do Mac: {}",
            String::from_utf8_lossy(&saida.stderr).trim()
        ))
    }
}
