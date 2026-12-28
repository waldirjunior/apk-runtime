// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As bibliotecas nativas do APK, extraídas para a pasta da Instalação que o app vê como
//! `nativeLibraryDir`. O Runtime sempre extrai, mesmo que o manifesto diga que o app as lê de dentro
//! do APK (`extractNativeLibs="false"`): o carregador do app procura primeiro na pasta.

use std::fs;
use std::path::Path;

use instalacao::PASTA_DE_BIBLIOTECAS;

use crate::leitura::Resultado;
use crate::zip::Zip;
use crate::{em, gravar};

/// A arquitetura das bibliotecas que o Runtime carrega.
const ABI: &str = "arm64-v8a";

/// A ABI e o nome do arquivo de uma entrada `lib/<abi>/<nome>.so`, pela regra do Android
/// (`NativeLibraryHelper` e `isFilenameSafe`): sem subpasta, começa com `lib`, termina com `.so`, só
/// com letras, dígitos e `+`, `,`, `-`, `.`, `=` e `_`. As outras entradas de `lib/` não são bibliotecas do app.
fn biblioteca(entrada: &str) -> Option<(&str, &str)> {
    let (abi, nome) = entrada.strip_prefix("lib/")?.split_once('/')?;
    let valido = nome.starts_with("lib")
        && nome.ends_with(".so")
        && nome
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+,-.=_".contains(c));
    valido.then_some((abi, nome))
}

/// Cada biblioteca do APK: a entrada, a ABI e o nome do arquivo.
fn todas<'a>(apk: &'a Zip) -> Vec<(&'a str, &'a str, &'a str)> {
    apk.nomes()
        .filter_map(|entrada| biblioteca(entrada).map(|(abi, nome)| (entrada, abi, nome)))
        .collect()
}

/// Por que as bibliotecas do APK não servem aqui: ele só tem as de outra arquitetura, o que o Android
/// também recusa. APK sem nenhuma serve.
pub fn impedimento(apk: &Zip) -> Option<String> {
    let mut abis: Vec<&str> = todas(apk).into_iter().map(|(_, abi, _)| abi).collect();
    if abis.is_empty() || abis.contains(&ABI) {
        return None;
    }
    abis.sort_unstable();
    abis.dedup();
    Some(format!(
        "as bibliotecas nativas dele são para {}, e neste computador só rodam as de {ABI}: procure o APK \
         para {ABI} ou o universal",
        abis.join(", ")
    ))
}

/// Extrai as bibliotecas do APK para a pasta delas em `instalacao`, que só nasce se houver alguma.
pub fn extrair(apk: &Zip, instalacao: &Path) -> Resultado<()> {
    if let Some(motivo) = impedimento(apk) {
        return Err(motivo);
    }
    let todas = todas(apk);
    if todas.is_empty() {
        return Ok(());
    }
    let pasta = instalacao.join(PASTA_DE_BIBLIOTECAS);
    fs::create_dir_all(&pasta).map_err(em(&pasta))?;
    for (entrada, _, nome) in todas.iter().filter(|(_, abi, _)| *abi == ABI) {
        let conteudo = apk
            .conteudo(entrada)?
            .ok_or_else(|| format!("{entrada}: entrada ausente"))?;
        gravar(&pasta.join(nome), &conteudo)?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::zip::testes::zip;

    #[test]
    fn so_entradas_de_biblioteca_contam() {
        for nome in ["libc++_shared.so", "liba-1.2_b.so"] {
            assert_eq!(
                biblioteca(&format!("lib/arm64-v8a/{nome}")),
                Some(("arm64-v8a", nome))
            );
        }
        for outra in [
            "lib/arm64-v8a/a.so",
            "lib/arm64-v8a/liba.txt",
            "lib/arm64-v8a/sub/liba.so",
            "lib/arm64-v8a/lib../../../a.so",
            "lib/arm64-v8a/lib a.so",
            "lib/liba.so",
            "assets/lib/arm64-v8a/liba.so",
        ] {
            assert_eq!(biblioteca(outra), None, "{outra}");
        }
    }

    #[test]
    fn apk_so_de_outra_arquitetura_e_recusado() {
        let pasta = std::env::temp_dir();
        let dados = zip(&[
            ("lib/x86_64/liba.so", b"x"),
            ("lib/armeabi-v7a/liba.so", b"y"),
        ]);
        let erro = extrair(&Zip::ler(&dados).unwrap(), &pasta).unwrap_err();
        assert!(erro.contains("armeabi-v7a, x86_64"), "{erro}");
    }
}
