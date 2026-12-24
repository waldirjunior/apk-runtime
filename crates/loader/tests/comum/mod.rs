// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O cenário dos testes do carregador: bibliotecas compiladas com o NDK numa Instalação de teste.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use host::fachada::ler_configuracao;
use loader::arquivos::ArquivosDaInstalacao;
use loader::carregador::{Aberta, Carregador, Modo};
use loader::sistema::BibliotecaDeSistema;

pub const PACOTE: &str = "br.com.teste";

pub struct Instalacao {
    pub base: PathBuf,
}

/// A pasta do compilador do NDK: o de `ANDROID_NDK`, que scripts/lib/ambiente.sh dá, ou o instalado.
pub fn ndk() -> PathBuf {
    if let Some(ndk) = std::env::var_os("ANDROID_NDK") {
        return PathBuf::from(ndk).join("toolchains/llvm/prebuilt/darwin-x86_64");
    }
    let sdk = std::env::var("ANDROID_HOME").unwrap_or_else(|_| {
        format!(
            "{}/Library/Android/sdk",
            std::env::var("HOME").expect("HOME")
        )
    });
    let ndk = std::fs::read_dir(Path::new(&sdk).join("ndk"))
        .expect("NDK instalado")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .max()
        .expect("NDK instalado");
    ndk.join("toolchains/llvm/prebuilt/darwin-x86_64")
}

impl Instalacao {
    pub fn nova() -> Self {
        static PROXIMA: AtomicU32 = AtomicU32::new(0);
        let base = std::env::temp_dir().join(format!(
            "loader-{}-{}",
            std::process::id(),
            PROXIMA.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(base.join("app/lib/arm64")).unwrap();
        std::fs::write(base.join("app/base.apk"), "PK").unwrap();
        std::fs::write(
            base.join("app/instalacao.json"),
            format!("{{\"pacote\": \"{PACOTE}\", \"uid\": 10001}}"),
        )
        .unwrap();
        Self {
            base: base.canonicalize().unwrap(),
        }
    }

    pub fn bibliotecas(&self) -> PathBuf {
        self.base.join("app/lib/arm64")
    }

    /// Compila uma biblioteca com o NDK. `fonte` é um arquivo de `tests/nativas`; as opções vão
    /// depois dele.
    pub fn compilar(&self, nome: &str, fonte: &str, opcoes: &[&str]) -> &Self {
        self.compilar_com("clang", nome, fonte, &[&["-nostdlib"], opcoes].concat())
    }

    /// O mesmo, com o programa do NDK dado e as bibliotecas padrão dele.
    pub fn compilar_com(
        &self,
        compilador: &str,
        nome: &str,
        fonte: &str,
        opcoes: &[&str],
    ) -> &Self {
        let fontes = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/nativas");
        let saida = Command::new(ndk().join("bin").join(compilador))
            .args([
                "--target=aarch64-linux-android24",
                "-shared",
                "-fPIC",
                "-O2",
            ])
            .args(["-Wall", "-Werror"])
            .arg(format!("-Wl,-soname,{nome}"))
            .arg("-o")
            .arg(self.bibliotecas().join(nome))
            .arg(fontes.join(fonte))
            .arg("-L")
            .arg(self.bibliotecas())
            .args(opcoes)
            .output()
            .expect("clang do NDK");
        assert!(
            saida.status.success(),
            "{nome}: {}",
            String::from_utf8_lossy(&saida.stderr)
        );
        self
    }

    /// A pasta da Instalação.
    pub fn app(&self) -> PathBuf {
        self.base.join("app")
    }
}

impl Drop for Instalacao {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// Um carregador das bibliotecas da Instalação.
pub fn carregador(instalacao: &Path, sistema: Vec<BibliotecaDeSistema>) -> Carregador {
    let fachada = ler_configuracao(&format!("instalacao\t{}", instalacao.display())).unwrap();
    Carregador::novo(Box::new(ArquivosDaInstalacao(fachada)), sistema)
}

/// Abre pelo nome, com o modo padrão.
pub fn abrir(carregador: &Carregador, nome: &str) -> Aberta {
    carregador
        .abrir(nome, Modo::default())
        .unwrap_or_else(|e| panic!("{e}"))
}

/// Chama uma função da biblioteca que recebe e devolve inteiros.
pub fn chamar(carregador: &Carregador, aberta: &Aberta, nome: &str, argumento: i64) -> i64 {
    let endereco = carregador
        .procurar(aberta, nome)
        .unwrap_or_else(|| panic!("{nome} ausente"));
    // SAFETY: as funções de tests/nativas chamadas por aqui têm esta assinatura.
    let funcao: extern "C" fn(i64) -> i64 = unsafe { std::mem::transmute(endereco) };
    funcao(argumento)
}
