// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O Runtime de um app aberto, vigiado: a pasta dele pode ser apagada, mudar de lugar ou dar lugar a outra
//! (ADR 0047). O que já está na memória do app continua, mas a próxima biblioteca, classe ou fonte que ele
//! pedir não é achada.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use instalacao::runtime::conferir;

use crate::fila::Fila;

pub struct Vigia {
    runtime: PathBuf,
    /// O número da pasta do Runtime no disco: outra no mesmo lugar não serve ao app.
    pasta: (u64, u64),
    fila: Fila,
    _abertas: Vec<File>,
}

impl Vigia {
    /// Começa a vigiar o Runtime, cujo caminho é o real, sem link, e o fim do processo do app.
    pub fn novo(runtime: &Path, app: u32) -> io::Result<Vigia> {
        let fila = Fila::nova()?;
        fila.observar_fim(app)?;
        let mut abertas = Vec::new();
        let dentro = pastas_de(runtime)?.into_iter().map(|p| (p, true));
        let acima = runtime.ancestors().skip(1).map(|p| (p.to_owned(), false));
        for (pasta, o_conteudo) in dentro.chain(acima) {
            let aberta = OpenOptions::new()
                .read(true)
                .custom_flags(SO_AVISOS)
                .open(&pasta)?;
            fila.observar_pasta(aberta.as_raw_fd(), o_conteudo)?;
            abertas.push(aberta);
        }
        Ok(Vigia {
            pasta: numero(runtime)?,
            runtime: runtime.to_owned(),
            fila,
            _abertas: abertas,
        })
    }

    pub fn runtime(&self) -> &Path {
        &self.runtime
    }

    /// Se o Runtime do app continua no lugar.
    pub fn inteiro(&self) -> bool {
        conferir(&self.runtime).is_ok() && numero(&self.runtime).is_ok_and(|n| n == self.pasta)
    }

    /// Espera algo mudar numa das pastas ou o app terminar.
    pub fn esperar(&self) -> io::Result<()> {
        self.fila.esperar(-1).map(|_| ())
    }
}

/// Abrir a pasta só para receber avisos dela não impede o disco de ser ejetado.
#[cfg(target_os = "macos")]
const SO_AVISOS: i32 = libc::O_EVTONLY;
#[cfg(not(target_os = "macos"))]
const SO_AVISOS: i32 = 0;

fn numero(pasta: &Path) -> io::Result<(u64, u64)> {
    fs::metadata(pasta).map(|m| (m.dev(), m.ino()))
}

/// A pasta e todas as que há dentro dela.
fn pastas_de(pasta: &Path) -> io::Result<Vec<PathBuf>> {
    let mut achadas = vec![pasta.to_owned()];
    let mut vistas = 0;
    while let Some(pasta) = achadas.get(vistas).cloned() {
        vistas += 1;
        for item in fs::read_dir(pasta)? {
            let item = item?;
            if item.file_type()?.is_dir() {
                achadas.push(item.path());
            }
        }
    }
    Ok(achadas)
}

#[cfg(test)]
mod testes {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::Duration;

    use super::*;

    /// Um Runtime com um arquivo vazio no lugar de cada item, em `<pasta>/acima/runtime`.
    fn runtime(nome: &str) -> (PathBuf, PathBuf) {
        let pasta = std::env::temp_dir().join(format!("vigia-{}-{nome}", std::process::id()));
        fs::create_dir(&pasta).unwrap();
        let pasta = pasta.canonicalize().unwrap();
        let runtime = pasta.join("acima/runtime");
        montar(&runtime);
        (pasta, runtime)
    }

    fn montar(runtime: &Path) {
        for item in instalacao::runtime::ESSENCIAIS {
            let arquivo = runtime.join(item);
            fs::create_dir_all(arquivo.parent().unwrap()).unwrap();
            fs::write(arquivo, "").unwrap();
        }
    }

    #[test]
    fn avisa_quando_o_runtime_e_apagado_movido_ou_trocado() {
        type Sumir = fn(&Path, &Path);
        let casos: [(&str, Sumir); 5] = [
            ("apagado", |_, runtime| {
                fs::remove_dir_all(runtime).unwrap();
            }),
            ("movido", |_, runtime| {
                fs::rename(runtime, runtime.with_extension("outro")).unwrap();
            }),
            ("movido-acima", |pasta, _| {
                fs::rename(pasta.join("acima"), pasta.join("outro")).unwrap();
            }),
            ("trocado", |_, runtime| {
                fs::rename(runtime, runtime.with_extension("outro")).unwrap();
                montar(runtime);
            }),
            ("pela-metade", |_, runtime| {
                fs::remove_file(runtime.join("system/framework/framework.jar")).unwrap();
            }),
        ];
        for (nome, sumir) in casos {
            let (pasta, runtime) = runtime(nome);
            let vigia = Vigia::novo(&runtime, std::process::id()).unwrap();
            let (avisar, aviso) = channel();
            let espera = std::thread::spawn(move || {
                while vigia.inteiro() {
                    vigia.esperar().unwrap();
                }
                avisar.send(()).unwrap();
            });
            // O que não tira nada do lugar não é aviso.
            fs::write(runtime.join("system/lib64/.DS_Store"), "").unwrap();
            fs::write(pasta.join("acima/vizinho"), "").unwrap();
            let cedo = aviso.recv_timeout(Duration::from_millis(100));
            assert_eq!(cedo, Err(RecvTimeoutError::Timeout), "{nome}");
            sumir(&pasta, &runtime);
            aviso.recv_timeout(Duration::from_secs(30)).expect(nome);
            espera.join().unwrap();
            fs::remove_dir_all(pasta).unwrap();
        }
    }
}
