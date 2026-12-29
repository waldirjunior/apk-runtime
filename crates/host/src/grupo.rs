// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Um programa e os que ele abrir, tratados como um só: quanta memória usam juntos, e o fim de todos. É para
//! o que trabalha com dado de um estranho e pode não terminar.

use std::io;
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

#[cfg_attr(target_os = "macos", path = "grupo/macos.rs")]
#[cfg_attr(target_os = "linux", path = "grupo/linux.rs")]
#[cfg_attr(target_os = "windows", path = "grupo/windows.rs")]
mod do_sistema;

/// Quanto se espera pela saída pedida, em que o programa apaga o que é dele, antes de encerrá-lo à força.
const SAIDA: Duration = Duration::from_secs(3);
const PASSO: Duration = Duration::from_millis(10);

/// O grupo termina, inteiro, quando este valor some.
pub struct Grupo {
    pub primeiro: Child,
}

impl Grupo {
    pub fn abrir(comando: &mut Command) -> io::Result<Grupo> {
        let primeiro = do_sistema::a_parte(comando)?.spawn()?;
        Ok(Grupo { primeiro })
    }

    /// Os bytes de memória que só o grupo usa.
    pub fn memoria(&self) -> Result<u64, String> {
        do_sistema::memoria(self.primeiro.id())
    }
}

impl Drop for Grupo {
    fn drop(&mut self) {
        let grupo = self.primeiro.id();
        do_sistema::pedir_o_fim(grupo);
        let inicio = Instant::now();
        // O primeiro pode sair antes dos outros. Enquanto não se colhe a saída dele, o grupo ainda existe.
        while self.primeiro.try_wait().is_ok_and(|fim| fim.is_none()) || do_sistema::existe(grupo) {
            if inicio.elapsed() > SAIDA {
                do_sistema::encerrar(grupo);
                let _ = self.primeiro.wait();
                return;
            }
            thread::sleep(PASSO);
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod testes {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;

    use super::*;

    /// Um shell que abre outro programa, com o número dele na saída.
    fn abrir(antes: &str) -> (Grupo, u32) {
        let mut grupo = Grupo::abrir(
            Command::new("/bin/bash")
                .arg("-c")
                .arg(format!("{antes}\n/bin/sleep 60 & echo $!; wait"))
                .stdout(Stdio::piped()),
        )
        .unwrap();
        let mut linha = String::new();
        let saida = grupo.primeiro.stdout.take().unwrap();
        BufReader::new(saida).read_line(&mut linha).unwrap();
        (grupo, linha.trim().parse().unwrap())
    }

    fn vive(processo: u32) -> bool {
        let ps = Command::new("/bin/ps")
            .args(["-o", "stat=", "-p", &processo.to_string()])
            .output();
        let estado = ps.unwrap().stdout;
        !estado.is_empty() && !estado.starts_with(b"Z")
    }

    #[test]
    fn o_grupo_inteiro_termina_junto() {
        let (grupo, outro) = abrir("");
        let primeiro = grupo.primeiro.id();
        assert!(vive(primeiro) && vive(outro));
        assert!(grupo.memoria().unwrap() > 100_000);
        let inicio = Instant::now();
        drop(grupo);
        assert!(!vive(primeiro) && !vive(outro));
        assert!(inicio.elapsed() < SAIDA, "saiu a pedido");
    }

    #[test]
    fn quem_nao_atende_ao_pedido_termina_a_forca() {
        let (grupo, outro) = abrir("trap '' TERM");
        let primeiro = grupo.primeiro.id();
        drop(grupo);
        assert!(!vive(primeiro) && !vive(outro));
    }

    #[test]
    fn quem_ja_saiu_nao_e_incomodado() {
        let mut grupo = Grupo::abrir(&mut Command::new("/usr/bin/true")).unwrap();
        assert!(grupo.primeiro.wait().unwrap().success());
        assert_eq!(grupo.memoria(), Ok(0));
        drop(grupo);
    }
}
