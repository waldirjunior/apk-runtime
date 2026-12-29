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

#[cfg_attr(target_os = "macos", path = "navegador/macos.rs")]
#[cfg_attr(target_os = "linux", path = "navegador/linux.rs")]
#[cfg_attr(target_os = "windows", path = "navegador/windows.rs")]
mod do_sistema;
#[cfg(test)]
#[path = "navegador/linux.rs"]
mod no_linux;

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

/// O pedido, no pipe dos endereços, de abrir o app de novo.
pub const REABRIR: &str = "reabrir";

static NAVEGADOR: OnceLock<Mutex<File>> = OnceLock::new();

/// Os endereços deste app passam a ir pelo pipe dado.
pub fn ligar(entrada: File) -> io::Result<()> {
    do_sistema::sem_sinal(&entrada)?;
    NAVEGADOR
        .set(Mutex::new(entrada))
        .map_err(|_| io::ErrorKind::AlreadyExists.into())
}

/// Se este processo tem quem abra os endereços.
pub fn existe() -> bool {
    NAVEGADOR.get().is_some()
}

/// Manda o endereço, já conferido, a quem abre.
pub fn mandar(endereco: &str) -> Result<(), Recusa> {
    escrever(endereco).map_err(|_| Recusa::SemNavegador)
}

/// Pede ao acompanhante que abra outro processo deste app, que está fechando.
pub fn pedir_para_reabrir() -> io::Result<()> {
    escrever(REABRIR)
}

fn escrever(linha: &str) -> io::Result<()> {
    let entrada = NAVEGADOR.get().ok_or(io::ErrorKind::NotConnected)?;
    let mut entrada = entrada.lock().unwrap_or_else(|e| e.into_inner());
    entrada.write_all(format!("{linha}\n").as_bytes())
}

#[cfg(test)]
mod testes {
    use super::no_linux;

    #[test]
    fn sem_a_protecao_do_sigpipe_a_falta_dela_tem_nome() {
        let (_, escrita) = std::io::pipe().unwrap();
        let escrita = std::fs::File::from(std::os::fd::OwnedFd::from(escrita));
        let erro = no_linux::sem_sinal(&escrita).unwrap_err().to_string();
        assert!(
            erro.starts_with("navegador::sem_sinal: não existe"),
            "{erro}"
        );
    }
}
