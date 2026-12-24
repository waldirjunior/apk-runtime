// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os endereços da web que o app manda abrir vão ao navegador do Mac (ADR 0031).
//!
//! O perfil de sandbox não deixa o app abrir nada: a permissão do macOS para isso não distingue um
//! endereço da web de um arquivo ou de um programa. Quem abre é o processo que acompanha o app
//! (`acompanhante`), que recebe os endereços por um pipe, um por linha, e nada responde. Ele não confia no
//! app: confere o `endereco` e a `regra` com o que o macOS diz. O app confere o mesmo antes, com o que a
//! janela dele recebeu, para saber o que responder.

pub(crate) mod endereco;
pub(crate) mod regra;

use std::fmt;
use std::fs::File;
use std::io::{self, Write};
use std::sync::{Mutex, OnceLock};

pub use endereco::conferir;
pub use regra::PRAZO_DA_ACAO;

/// Por que um endereço não vai ao navegador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recusa {
    /// Não é http nem https, leva credencial, é deste Mac ou da rede local, ou não é um endereço.
    Endereco = 1,
    /// O app não está em primeiro plano.
    ForaDaFrente = 2,
    /// O usuário não clicou nem digitou nada no app há pouco, ou o que ele fez já abriu um endereço.
    SemAcaoDoUsuario = 3,
    /// Não há como abrir: o app não foi aberto pelo Lançador, ou o Mac não tem navegador.
    SemNavegador = 4,
}

impl fmt::Display for Recusa {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Recusa::Endereco => "não é um endereço público http ou https sem credencial",
            Recusa::ForaDaFrente => "o app não está em primeiro plano",
            Recusa::SemAcaoDoUsuario => "não foi uma ação do usuário no app",
            Recusa::SemNavegador => "não há navegador",
        })
    }
}

static NAVEGADOR: OnceLock<Mutex<File>> = OnceLock::new();

/// Os endereços deste app passam a ir pelo pipe dado.
pub fn ligar(entrada: File) -> io::Result<()> {
    sem_sinal(&entrada)?;
    NAVEGADOR
        .set(Mutex::new(entrada))
        .map_err(|_| io::ErrorKind::AlreadyExists.into())
}

/// Escrever para um processo que terminou devolve erro, em vez de encerrar o app com SIGPIPE.
#[cfg(target_os = "macos")]
fn sem_sinal(entrada: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: o descritor é válido, e o comando recebe um inteiro.
    match unsafe { libc::fcntl(entrada.as_raw_fd(), libc::F_SETNOSIGPIPE, 1) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

#[cfg(not(target_os = "macos"))]
fn sem_sinal(_entrada: &File) -> io::Result<()> {
    Ok(())
}

/// Se este processo tem quem abra os endereços.
pub fn existe() -> bool {
    NAVEGADOR.get().is_some()
}

/// Manda o endereço, já conferido, a quem abre.
pub fn mandar(endereco: &str) -> Result<(), Recusa> {
    let entrada = NAVEGADOR.get().ok_or(Recusa::SemNavegador)?;
    let mut entrada = entrada.lock().unwrap_or_else(|e| e.into_inner());
    entrada
        .write_all(format!("{endereco}\n").as_bytes())
        .map_err(|_| Recusa::SemNavegador)
}
