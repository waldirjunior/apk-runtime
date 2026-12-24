// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que os testes das funções que tocam o sistema de arquivos usam: uma fachada com uma pasta
//! temporária do hospedeiro como `/data/local/tmp`.

use std::ffi::CString;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

pub const UID: u32 = 10123;

/// A pasta do hospedeiro que o app vê como `/data/local/tmp`. A primeira chamada configura a fachada
/// do processo de teste.
pub fn raiz() -> &'static PathBuf {
    static RAIZ: OnceLock<PathBuf> = OnceLock::new();
    RAIZ.get_or_init(|| {
        let raiz = std::env::temp_dir().join(format!("shims-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let configuracao = format!(
            "raiz\tescrita\t/data/local/tmp\t{}\nuid\t{UID}\n",
            raiz.display()
        );
        // SAFETY: a variável é posta uma vez, antes do primeiro uso da fachada, e nenhum teste deste
        // crate muda o ambiente.
        unsafe { std::env::set_var(host::fachada::VARIAVEL_DA_CONFIGURACAO, configuracao) };
        raiz
    })
}

/// O fuso do processo é um só: quem o muda e quem conta com ele parado prendem esta trava.
pub fn fuso() -> MutexGuard<'static, ()> {
    static FUSO: Mutex<()> = Mutex::new(());
    raiz();
    FUSO.lock().unwrap_or_else(|e| e.into_inner())
}

/// Uma pasta vazia de um teste, com o caminho no hospedeiro e no Android. Some no fim do teste.
pub struct Pasta {
    pub hospedeiro: PathBuf,
    pub android: String,
}

impl Pasta {
    pub fn nova(nome: &str) -> Pasta {
        let hospedeiro = raiz().join(nome);
        std::fs::create_dir(&hospedeiro).unwrap();
        Pasta {
            hospedeiro,
            android: format!("/data/local/tmp/{nome}"),
        }
    }

    /// O caminho do Android de um arquivo da pasta, como string C.
    pub fn caminho(&self, nome: &str) -> CString {
        CString::new(format!("{}/{nome}", self.android)).unwrap()
    }
}

impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.hospedeiro);
    }
}
