// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A biblioteca dinâmica do Runtime em Rust, a `libhost` do pacote: a camada de hospedeiro (`host`),
//! o loader das bibliotecas do APK (`loader`) e os shims que ele liga (`shims`), num arquivo só. Os
//! três dividem um estado que precisa ser único no processo: a fachada de sistema de arquivos, com
//! o diretório de trabalho do Android, e o carregador.
//!
//! O que ela exporta é a interface em C do `host` e a `NativeBridgeItf` do `loader`.
#![forbid(unsafe_code)]

pub use host;
pub use loader;
