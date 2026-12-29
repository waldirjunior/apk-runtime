// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O processo que acompanha um app aberto, fora do sandbox dele, e faz o que o app não pode fazer: abrir
//! no navegador os endereços que ele pede (ADR 0031), abrir outro processo do app que o usuário abriu de
//! novo enquanto fechava (ADR 0046) e dizer ao usuário por que ele fechou, se o Runtime sumiu (ADR 0047).
//! O app não tem como dar esse aviso: sem o Runtime, ele quebra na próxima classe ou biblioteca que pedir.
//!
//! O Lançador o cria antes de o perfil valer, e ele termina com o app.

#[cfg_attr(target_os = "macos", path = "acompanhante/macos.rs")]
#[cfg_attr(target_os = "linux", path = "acompanhante/linux.rs")]
#[cfg_attr(target_os = "windows", path = "acompanhante/windows.rs")]
mod do_sistema;
#[cfg(target_os = "macos")]
mod navegador;
#[cfg(unix)]
mod posix;
mod vigia;

use std::fmt::Display;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio, exit};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use self::vigia::Vigia;
use instalacao::de_fora::citado;

use crate::aviso;

/// O programa do Runtime que acompanha o app.
pub const PROGRAMA: &str = "system/bin/acompanhante";

/// Nos testes, o que ele abriria ou mostraria só vai para a saída de erro.
pub const SO_NO_LOG: &str = "--so-no-log";

/// O Lançador do app, para abri-lo de novo.
const LANCADOR: &str = "--lancador";

/// Quem apaga o Runtime pode ainda estar no meio quando o app quebra por causa disso.
const ESPERA_DO_FIM: Duration = Duration::from_millis(500);

/// Cria o processo que acompanha este, com o ambiente do usuário, e devolve o pipe por onde vão os
/// pedidos. O `lancador` é o de que este processo saiu, se saiu de um.
pub fn criar(
    programa: &Path,
    runtime: &Path,
    nome: &str,
    lancador: Option<&Path>,
    so_no_log: bool,
) -> io::Result<File> {
    let mut comando = Command::new(programa);
    comando.arg(runtime).arg(nome);
    if let Some(lancador) = lancador {
        comando.arg(LANCADOR).arg(lancador);
    }
    let filho = comando
        .args(so_no_log.then_some(SO_NO_LOG))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    let entrada = filho.stdin.ok_or(io::ErrorKind::BrokenPipe)?;
    do_sistema::em_arquivo(entrada)
}

/// O app que este processo acompanha: o pai dele.
struct Acompanhado {
    pid: u32,
    /// Já entre aspas.
    nome: String,
    lancador: Option<PathBuf>,
    vigia: Vigia,
    so_no_log: bool,
    /// Quem dá o aviso e encerra este processo, que é um só.
    encerrando: Mutex<()>,
}

/// Escreve no log, que é também o do app. A linha sai numa escrita só: em partes, uma do app podia entrar no
/// meio dela.
fn dizer(o_que: impl Display) {
    let linha = format!("acompanhante: {o_que}\n");
    // Sem o log não há a quem dizer.
    let _ = io::stderr().write_all(linha.as_bytes());
}

/// O programa `acompanhante RUNTIME NOME [--lancador PASTA] [--so-no-log]`.
pub fn executar(argumentos: Vec<String>) -> ExitCode {
    let (so_no_log, argumentos) = match argumentos.as_slice() {
        [antes @ .., opcao] if opcao == SO_NO_LOG => (true, antes),
        todos => (false, todos),
    };
    let motivo = match argumentos {
        [runtime, nome] => acompanhar(runtime, nome, None, so_no_log),
        [runtime, nome, opcao, lancador] if opcao == LANCADOR => {
            acompanhar(runtime, nome, Some(PathBuf::from(lancador)), so_no_log)
        }
        _ => io::Error::other("uso: acompanhante RUNTIME NOME [--lancador PASTA]"),
    };
    dizer(motivo);
    ExitCode::FAILURE
}

/// Acompanha o app até ele terminar; só volta se não pode começar.
fn acompanhar(runtime: &str, nome: &str, lancador: Option<PathBuf>, so_no_log: bool) -> io::Error {
    let pid = do_sistema::pai();
    let vigia = match Vigia::novo(&PathBuf::from(runtime), pid) {
        Ok(vigia) => vigia,
        Err(motivo) => return motivo,
    };
    // O número do app não passa para outro processo enquanto ele for o pai deste, e o aviso do fim dele já
    // está pedido.
    if pid == 1 || do_sistema::pai() != pid {
        return io::Error::other("o app já terminou");
    }
    let app = Arc::new(Acompanhado {
        pid,
        nome: citado(nome),
        lancador,
        vigia,
        so_no_log,
        encerrando: Mutex::new(()),
    });
    let vigiado = Arc::clone(&app);
    std::thread::spawn(move || vigiado.vigiar());
    do_sistema::atender(app)
}

impl Acompanhado {
    /// Espera o app terminar ou o Runtime sumir. Sem ele o app vai quebrar: é fechado antes, pelo ciclo de
    /// vida dele, para gravar o que tiver a gravar.
    fn vigiar(&self) {
        while do_sistema::pai() == self.pid {
            if !self.vigia.inteiro() {
                let _um_so = self.encerrar();
                if do_sistema::pai() == self.pid {
                    // O número ainda é o do app, que é o pai deste processo.
                    do_sistema::pedir_o_fim(self.pid);
                }
                self.avisar();
                exit(0);
            }
            if self.vigia.esperar().is_err() {
                return;
            }
        }
        self.terminou(0)
    }

    /// O app terminou, ou não vai mais pedir nada: se foi porque o Runtime sumiu, diz.
    fn terminou(&self, codigo: i32) -> ! {
        let _um_so = self.encerrar();
        if self.vigia.inteiro() {
            std::thread::sleep(ESPERA_DO_FIM);
        }
        if !self.vigia.inteiro() {
            self.avisar();
        }
        exit(codigo)
    }

    fn encerrar(&self) -> std::sync::MutexGuard<'_, ()> {
        self.encerrando
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn avisar(&self) {
        let titulo = format!("{} fechou porque o APK Runtime sumiu", self.nome);
        let texto = format!(
            "O app não funciona sem o APK Runtime, que foi apagado ou mudou de lugar. Os dados do app \
             continuam guardados. Para abrir de novo, instale o APK Runtime. Ele estava em {}.",
            self.vigia.runtime().display()
        );
        dizer(format_args!("{titulo}. {texto}"));
        if !self.so_no_log {
            aviso::mostrar_e_esperar(&titulo, &texto);
        }
    }
}
