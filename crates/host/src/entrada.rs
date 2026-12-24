// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os canais de entrada (Degrau B, B.6): o par de sockets que o InputChannel do Android liga entre
//! o sistema e a janela do app, pelo qual chegam os eventos de toque e de tecla. Aqui um par de
//! sockets locais de datagrama (o Android usa SOCK_SEQPACKET, que o macOS não tem para sockets
//! locais), com o nome do canal. Neste Degrau o lado do sistema não manda evento.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::descritores::{self, Descritor};

#[cfg_attr(unix, path = "entrada/posix.rs")]
#[cfg_attr(windows, path = "entrada/windows.rs")]
mod do_sistema;

#[derive(Debug)]
pub struct CanalDeEntrada {
    identificador: u64,
    descritor: Descritor,
    nome: String,
}

impl CanalDeEntrada {
    /// O par de canais ligados: o do sistema e o da janela.
    pub fn par(nome: &str) -> io::Result<(CanalDeEntrada, CanalDeEntrada)> {
        let descritores = do_sistema::par()?;
        static PROXIMO: AtomicU64 = AtomicU64::new(1);
        let identificador = PROXIMO.fetch_add(1, Ordering::Relaxed);
        let canais = descritores.map(|descritor| CanalDeEntrada {
            identificador,
            descritor,
            nome: nome.to_owned(),
        });
        let [sistema, janela] = canais;
        Ok((sistema, janela))
    }

    /// Outro canal sobre o mesmo socket, como o `dup` do InputChannel.
    pub fn duplicar(&self) -> io::Result<CanalDeEntrada> {
        Ok(CanalDeEntrada {
            identificador: self.identificador,
            descritor: self.descritor.try_clone()?,
            nome: self.nome.clone(),
        })
    }

    /// O número do par no processo, igual nos dois lados e nas cópias deles.
    pub fn identificador(&self) -> u64 {
        self.identificador
    }

    pub fn descritor(&self) -> i32 {
        descritores::numero(&self.descritor)
    }

    pub fn nome(&self) -> &str {
        &self.nome
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn enviar(canal: &CanalDeEntrada, dados: &[u8]) {
        // SAFETY: `dados` vive durante a chamada.
        let enviados =
            unsafe { libc::send(canal.descritor(), dados.as_ptr().cast(), dados.len(), 0) };
        assert_eq!(enviados, dados.len() as isize);
    }

    fn receber(canal: &CanalDeEntrada) -> Vec<u8> {
        let mut dados = [0u8; 64];
        // SAFETY: `dados` é gravável por 64 bytes.
        let recebidos = unsafe {
            libc::recv(
                canal.descritor(),
                dados.as_mut_ptr().cast(),
                dados.len(),
                libc::MSG_DONTWAIT,
            )
        };
        assert!(recebidos >= 0, "{}", io::Error::last_os_error());
        dados[..recebidos as usize].to_vec()
    }

    #[test]
    fn o_par_liga_os_dois_lados_e_preserva_as_mensagens() {
        let (sistema, janela) = CanalDeEntrada::par("janela de teste").unwrap();
        assert_eq!(janela.nome(), "janela de teste");
        enviar(&sistema, b"um");
        enviar(&sistema, b"dois");
        assert_eq!(receber(&janela), b"um");
        assert_eq!(receber(&janela), b"dois");
        let copia = janela.duplicar().unwrap();
        assert_ne!(copia.descritor(), janela.descritor());
        assert_eq!(copia.identificador(), sistema.identificador());
        let (outro, _) = CanalDeEntrada::par("outra").unwrap();
        assert_ne!(outro.identificador(), sistema.identificador());
        enviar(&sistema, b"tres");
        assert_eq!(receber(&copia), b"tres");
    }
}
