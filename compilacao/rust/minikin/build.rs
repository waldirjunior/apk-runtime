// SPDX-License-Identifier: Apache-2.0
// Adapted from the Android Open Source Project (frameworks/minikin)
// and modified by the APK Runtime project; see NOTICE.

//! Gera a ponte em C++ do crate do minikin, como as regras `libminikin_cxx_bridge_header`,
//! `libminikin_cxx_bridge_code` e `cxx-bridge-header` do AOSP fazem com o cxxbridge: o cabeçalho
//! `minikin_cxx_bridge.rs.h`, o fonte `minikin_cxx_bridge_generated.cpp` e o `rust/cxx.h`, na pasta
//! de `PONTE_DO_MINIKIN`, que o build em C++ compila.

use std::path::PathBuf;
use std::{env, fs};

fn main() {
    let fonte = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../../../saida/art/aosp/frameworks/minikin/rust/minikin.rs");
    println!("cargo:rerun-if-changed={}", fonte.display());
    println!("cargo:rerun-if-env-changed=PONTE_DO_MINIKIN");
    let saida = PathBuf::from(env::var("PONTE_DO_MINIKIN").expect("PONTE_DO_MINIKIN não definida"));
    // A pasta da ponte é do build em C++, que pode ser apagado sem o cargo saber: arquivo gerado
    // que falta faz o build.rs rodar de novo.
    for gerado in [
        "minikin_cxx_bridge.rs.h",
        "minikin_cxx_bridge_generated.cpp",
        "rust/cxx.h",
    ] {
        println!("cargo:rerun-if-changed={}", saida.join(gerado).display());
    }
    let codigo = fs::read_to_string(&fonte).expect("minikin.rs");
    let arvore = codigo.parse().expect("minikin.rs não é Rust");
    let gerado = cxx_gen::generate_header_and_cc(arvore, &cxx_gen::Opt::default())
        .expect("ponte do minikin");
    fs::create_dir_all(saida.join("rust")).unwrap();
    escrever(&saida.join("minikin_cxx_bridge.rs.h"), &gerado.header);
    escrever(
        &saida.join("minikin_cxx_bridge_generated.cpp"),
        &gerado.implementation,
    );
    let cxx_h =
        fs::read(env::var("DEP_CXXBRIDGE1_HEADER").expect("cxx sem o cabeçalho rust/cxx.h"))
            .expect("rust/cxx.h");
    escrever(&saida.join("rust/cxx.h"), &cxx_h);
}

/// Grava só se mudou, para não recompilar o C++ à toa.
fn escrever(caminho: &PathBuf, conteudo: &[u8]) {
    if fs::read(caminho).ok().as_deref() != Some(conteudo) {
        fs::write(caminho, conteudo).unwrap();
    }
}
