// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O temporizador dos quadros sobre a kqueue.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

const QUADRO: usize = 1;

/// Um prazo só, que o descritor avisa.
pub struct Temporizador {
    kqueue: OwnedFd,
}

impl Temporizador {
    pub fn novo() -> io::Result<Temporizador> {
        // SAFETY: kqueue não recebe argumentos e devolve um descritor novo ou -1.
        let descritor = unsafe { libc::kqueue() };
        if descritor < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Temporizador {
            // SAFETY: o descritor acabou de ser criado e não tem outro dono.
            kqueue: unsafe { OwnedFd::from_raw_fd(descritor) },
        })
    }

    /// O descritor que fica pronto para leitura quando o prazo chega.
    pub fn descritor(&self) -> i32 {
        self.kqueue.as_raw_fd()
    }

    /// Troca o prazo. Sem o `NOTE_CRITICAL`, que o `preciso` pede, o macOS junta o temporizador a outros
    /// e o atrasa até meio período da tela.
    pub fn armar(&self, espera_ns: i64, preciso: bool) -> io::Result<()> {
        let precisao = if preciso { libc::NOTE_CRITICAL } else { 0 };
        let mudanca = libc::kevent {
            ident: QUADRO,
            filter: libc::EVFILT_TIMER,
            flags: libc::EV_ADD | libc::EV_ONESHOT,
            fflags: libc::NOTE_NSECONDS | precisao,
            data: espera_ns as isize,
            udata: std::ptr::null_mut(),
        };
        // SAFETY: uma mudança válida, sem saída.
        let resultado = unsafe {
            libc::kevent(
                self.kqueue.as_raw_fd(),
                &mudanca,
                1,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            )
        };
        if resultado < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// Se o prazo chegou; o descritor deixa de estar pronto.
    pub fn consumir(&self) -> io::Result<bool> {
        let mut recebido = libc::kevent {
            ident: 0,
            filter: 0,
            flags: 0,
            fflags: 0,
            data: 0,
            udata: std::ptr::null_mut(),
        };
        let nada = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: espaço para um evento e prazo zero.
        let quantos = unsafe {
            libc::kevent(
                self.kqueue.as_raw_fd(),
                std::ptr::null(),
                0,
                &mut recebido,
                1,
                &nada,
            )
        };
        if quantos < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(quantos > 0)
    }
}
