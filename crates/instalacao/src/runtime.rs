// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Um Runtime no disco: o que ele precisa ter para abrir um app, e a trava de quem o está usando.
//!
//! A trava fica na própria pasta. Cada app aberto a segura junto com os outros, e só quem consegue
//! segurá-la sozinho pode apagar a pasta (ADR 0047).

use std::fs::{File, TryLockError};
use std::path::Path;

/// A biblioteca que o Lançador carrega.
pub const BIBLIOTECA: &str = "system/lib64/libhost.dylib";

/// A biblioteca da janela do APK Runtime. Os apps abrem sem ela.
pub const JANELA: &str = "system/lib64/libjanela.dylib";

/// O que falta primeiro num Runtime apagado pela metade ou ainda por montar: um item de cada parte dele.
pub const ESSENCIAIS: [&str; 7] = [
    BIBLIOTECA,
    "system/lib64/libprocesso-do-app.dylib",
    "system/lib64/libart.dylib",
    "system/bin/lancador",
    "system/framework/framework.jar",
    "system/framework/servicos.jar",
    "apex/com.android.art/javalib/core-oj.jar",
];

/// Confere que o Runtime está inteiro, sem ler o conteúdo dele.
pub fn conferir(runtime: &Path) -> Result<(), String> {
    match ESSENCIAIS.iter().find(|item| !runtime.join(item).is_file()) {
        None => Ok(()),
        Some(falta) => Err(format!(
            "o APK Runtime em {} está incompleto: falta {falta}",
            runtime.display()
        )),
    }
}

/// Segura o Runtime enquanto o arquivo devolvido estiver aberto: ninguém o apaga.
pub fn usar(runtime: &Path) -> Result<File, String> {
    let em = |e| format!("{}: {e}", runtime.display());
    let pasta = File::open(runtime).map_err(em)?;
    match pasta.try_lock_shared() {
        Ok(()) => Ok(pasta),
        Err(TryLockError::WouldBlock) => Err(format!(
            "o APK Runtime em {} está sendo removido",
            runtime.display()
        )),
        Err(TryLockError::Error(e)) => Err(em(e)),
    }
}

/// A posse do Runtime, se nenhum processo o está usando.
pub fn tomar(runtime: &Path) -> Option<File> {
    let pasta = File::open(runtime).ok()?;
    pasta.try_lock().is_ok().then_some(pasta)
}
