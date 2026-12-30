// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Um Runtime no disco: o que ele precisa ter para abrir um app, e a trava de quem o está usando.
//!
//! A trava fica na própria pasta. Cada app aberto a segura junto com os outros, e só quem consegue
//! segurá-la sozinho pode apagar a pasta (ADR 0047).

use std::fs::{File, TryLockError};
use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::uso::insistir;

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
    travada(runtime, File::try_lock_shared, thread::sleep).map_err(|erro| match erro {
        TryLockError::WouldBlock => {
            format!("o APK Runtime em {} está sendo removido", runtime.display())
        }
        TryLockError::Error(e) => format!("{}: {e}", runtime.display()),
    })
}

/// A posse do Runtime, se nenhum processo o está usando.
pub fn tomar(runtime: &Path) -> Option<File> {
    tomar_esperando(runtime, thread::sleep)
}

/// `tomar`, com a espera entre as tentativas à mão do teste.
fn tomar_esperando(runtime: &Path, esperar: impl FnMut(Duration)) -> Option<File> {
    travada(runtime, File::try_lock, esperar).ok()
}

/// A pasta com a trava. É aberta a cada tentativa: a que estava presa pode já ter dado o lugar a outra.
fn travada(
    runtime: &Path,
    travar: impl Fn(&File) -> Result<(), TryLockError>,
    esperar: impl FnMut(Duration),
) -> Result<File, TryLockError> {
    let tentar = || {
        let pasta = File::open(runtime).map_err(TryLockError::Error)?;
        travar(&pasta).map(|()| pasta)
    };
    insistir(tentar, esperar)
}

#[cfg(test)]
mod testes {
    use std::fs;
    use std::process::{Child, Command, Stdio};

    use super::*;

    /// Um processo que nasce com a trava de quem o criou, que já a soltou.
    fn com_a_trava(runtime: &Path) -> Child {
        let posse = usar(runtime).unwrap();
        let mut comando = Command::new("/bin/sleep");
        comando.arg("60").stdin(Stdio::from(posse)).spawn().unwrap()
    }

    #[test]
    fn a_trava_que_um_processo_leva_por_um_instante_nao_e_a_de_um_app() {
        let runtime = std::env::temp_dir().join(format!("runtime-{}", std::process::id()));
        fs::create_dir(&runtime).unwrap();

        // Ele falha depois de a primeira tentativa ser recusada.
        let mut processo = com_a_trava(&runtime);
        let mut esperas = 0;
        let posse = tomar_esperando(&runtime, |_| {
            esperas += 1;
            processo.kill().unwrap();
            assert!(!processo.wait().unwrap().success());
        });
        assert!(posse.is_some());
        assert_eq!(esperas, 1);

        // Presa sozinha, quem quer usar o Runtime também tenta de novo.
        let mut posse = posse;
        let em_uso = travada(&runtime, File::try_lock_shared, |_| drop(posse.take()));
        assert!(em_uso.is_ok());
        drop(em_uso);

        // O app de verdade continua com ela.
        let mut app = com_a_trava(&runtime);
        let mut esperado = Duration::ZERO;
        assert!(tomar_esperando(&runtime, |quanto| esperado += quanto).is_none());
        assert_eq!(esperado, Duration::from_millis(50));
        app.kill().unwrap();
        app.wait().unwrap();
        fs::remove_dir(&runtime).unwrap();
    }
}
