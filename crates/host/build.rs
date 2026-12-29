// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Gera, dos cabeçalhos do NDK em frameworks/native (Apache-2.0), as tabelas que o leitor de
//! mapas de caracteres de teclado (src/mapa_de_teclas.rs) usa: os códigos de tecla (AKEYCODE_*, pelo
//! nome sem o prefixo, como os arquivos .kcm os escrevem) e os bits de estado meta (AMETA_*).

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

fn constantes(cabecalho: &Path, prefixo: &str) -> Vec<(String, i64)> {
    let texto = fs::read_to_string(cabecalho)
        .unwrap_or_else(|erro| panic!("{}: {erro}; rode scripts/baixar-aosp", cabecalho.display()));
    let mut encontradas = Vec::new();
    for linha in texto.lines() {
        let Some(resto) = linha.trim_start().strip_prefix(prefixo) else {
            continue;
        };
        let Some((nome, valor)) = resto.split_once('=') else {
            continue;
        };
        let valor = valor.trim().trim_end_matches(',').trim();
        let valor = match valor.strip_prefix("0x") {
            Some(hexadecimal) => i64::from_str_radix(hexadecimal, 16),
            None => valor.parse(),
        }
        .unwrap_or_else(|_| {
            panic!(
                "{}: valor de {prefixo}{nome} não numérico",
                cabecalho.display()
            )
        });
        encontradas.push((nome.trim().to_owned(), valor));
    }
    assert!(
        !encontradas.is_empty(),
        "{}: nenhuma constante {prefixo}",
        cabecalho.display()
    );
    encontradas
}

fn main() {
    // Sem o resto do crate, não há mapa de teclado para gerar, nem fontes do AOSP para ler.
    if env::var_os("CARGO_FEATURE_APP").is_none() {
        println!("cargo:rerun-if-changed=build.rs");
        return;
    }
    // Os fontes do AOSP: FONTES, que scripts/lib/ambiente.sh exporta, ou fontes/ na raiz do
    // repositório, para o cargo chamado fora dos scripts.
    println!("cargo:rerun-if-env-changed=FONTES");
    let fontes = env::var_os("FONTES").map_or_else(
        || {
            PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
                .join("../../fontes")
        },
        PathBuf::from,
    );
    let ndk = fontes.join("aosp/frameworks/native/include/android");
    let teclas = ndk.join("keycodes.h");
    let entrada = ndk.join("input.h");
    println!("cargo:rerun-if-changed={}", teclas.display());
    println!("cargo:rerun-if-changed={}", entrada.display());

    let mut gerado = String::from("pub(crate) const CODIGOS_DE_TECLA: &[(&str, i32)] = &[\n");
    for (nome, valor) in constantes(&teclas, "AKEYCODE_") {
        writeln!(gerado, "    (\"{nome}\", {valor}),").expect("escrita em String");
    }
    gerado.push_str("];\n");
    for (nome, valor) in constantes(&entrada, "AMETA_") {
        writeln!(gerado, "pub(crate) const AMETA_{nome}: i32 = {valor:#x};")
            .expect("escrita em String");
    }
    let destino = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("teclas.rs");
    fs::write(&destino, gerado).unwrap_or_else(|erro| panic!("{}: {erro}", destino.display()));
}
