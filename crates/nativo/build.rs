// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! No macOS, o nome de instalação da biblioteca é relativo ao rpath de quem a carrega, como o das
//! bibliotecas do ART, e não o caminho do build. O nome é `libhost`, o da interface em C que as
//! outras bibliotecas do Runtime ligam (`crates/host/include`).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libhost.dylib");
    }
}
