// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A fila sobre a kqueue.

use std::collections::HashMap;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

use super::{ENTRADA, ERRO, SAIDA};

const ACORDAR: usize = 0;
const QUADRO: usize = 0;

pub struct Fila {
    kqueue: OwnedFd,
    observados: HashMap<i32, i32>,
}

// A fila usa só `kevent64`: o kernel recusa misturá-lo com `kevent` na mesma kqueue, e só ele tem a
// consulta imediata.
fn evento(identificador: usize, filtro: i16, acoes: u16, extra: u32) -> libc::kevent64_s {
    libc::kevent64_s {
        ident: identificador as u64,
        filter: filtro,
        flags: acoes,
        fflags: extra,
        data: 0,
        udata: 0,
        ext: [0; 2],
    }
}

impl Fila {
    pub fn nova() -> io::Result<Fila> {
        // SAFETY: kqueue não recebe argumentos e devolve um descritor novo ou -1.
        let descritor = unsafe { libc::kqueue() };
        if descritor < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: o descritor acabou de ser criado e não tem outro dono.
        let kqueue = unsafe { OwnedFd::from_raw_fd(descritor) };
        let fila = Fila {
            kqueue,
            observados: HashMap::new(),
        };
        fila.mudar(&[evento(
            ACORDAR,
            libc::EVFILT_USER,
            libc::EV_ADD | libc::EV_CLEAR,
            0,
        )])?;
        Ok(fila)
    }

    fn mudar(&self, mudancas: &[libc::kevent64_s]) -> io::Result<()> {
        // SAFETY: `mudancas` é um vetor válido de `mudancas.len()` eventos e não há saída.
        let resultado = unsafe {
            libc::kevent64(
                self.kqueue.as_raw_fd(),
                mudancas.as_ptr(),
                mudancas.len() as i32,
                std::ptr::null_mut(),
                0,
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

    /// O descritor da própria fila, pronto para leitura enquanto ela tem evento por entregar.
    pub fn descritor(&self) -> i32 {
        self.kqueue.as_raw_fd()
    }

    /// Acorda a espera em curso, ou a próxima, de qualquer thread.
    pub fn acordar(&self) -> io::Result<()> {
        self.mudar(&[evento(ACORDAR, libc::EVFILT_USER, 0, libc::NOTE_TRIGGER)])
    }

    /// Passa a acordar a espera quando o sinal chega ao processo, mesmo ignorado por ele.
    pub fn observar_sinal(&self, sinal: i32) -> io::Result<()> {
        self.mudar(&[evento(
            sinal as usize,
            libc::EVFILT_SIGNAL,
            libc::EV_ADD | libc::EV_CLEAR,
            0,
        )])
    }

    /// Passa a acordar a espera quando o processo termina; erro se ele já terminou.
    pub fn observar_fim(&self, processo: u32) -> io::Result<()> {
        self.mudar(&[evento(
            processo as usize,
            libc::EVFILT_PROC,
            libc::EV_ADD,
            libc::NOTE_EXIT,
        )])
    }

    /// Passa a acordar a espera quando a pasta aberta em `descritor` é apagada, muda de nome ou perde o
    /// disco e, com `o_conteudo`, quando um item entra nela ou sai dela.
    pub fn observar_pasta(&self, descritor: i32, o_conteudo: bool) -> io::Result<()> {
        let da_pasta = libc::NOTE_DELETE | libc::NOTE_RENAME | libc::NOTE_REVOKE;
        let extra = if o_conteudo { libc::NOTE_WRITE } else { 0 };
        self.mudar(&[evento(
            descritor as usize,
            libc::EVFILT_VNODE,
            libc::EV_ADD | libc::EV_CLEAR,
            da_pasta | extra,
        )])
    }

    /// Passa a observar `eventos` (ENTRADA, SAIDA) em `descritor`; 0 deixa de observar.
    pub fn observar(&mut self, descritor: i32, eventos: i32) -> io::Result<()> {
        let anterior = self.observados.get(&descritor).copied().unwrap_or(0);
        let mut mudancas = Vec::new();
        for (bit, filtro) in [(ENTRADA, libc::EVFILT_READ), (SAIDA, libc::EVFILT_WRITE)] {
            let acao = match (anterior & bit != 0, eventos & bit != 0) {
                (false, true) => libc::EV_ADD,
                (true, false) => libc::EV_DELETE,
                _ => continue,
            };
            mudancas.push(evento(descritor as usize, filtro, acao, 0));
        }
        self.mudar(&mudancas)?;
        if eventos & (ENTRADA | SAIDA) == 0 {
            self.observados.remove(&descritor);
        } else {
            self.observados
                .insert(descritor, eventos & (ENTRADA | SAIDA));
        }
        Ok(())
    }

    /// Espera por `espera_ns` (negativo: sem prazo) ou até ser acordada, com um temporizador que o sistema não adia: é para
    /// quem espera um quadro. Os prazos comuns do macOS têm folga, de até meio quadro.
    pub fn esperar_o_quadro(&self, espera_ns: i64) -> io::Result<()> {
        if espera_ns < 0 {
            return self.esperar(-1).map(drop);
        }
        let mut prazo = evento(
            QUADRO,
            libc::EVFILT_TIMER,
            libc::EV_ADD | libc::EV_ONESHOT,
            libc::NOTE_NSECONDS | libc::NOTE_CRITICAL,
        );
        prazo.data = espera_ns.max(1);
        self.mudar(&[prazo])?;
        self.esperar(-1)?;
        // Acordada antes da hora, a fila não pode ser acordada de novo pelo prazo que não vale mais.
        match self.mudar(&[evento(QUADRO, libc::EVFILT_TIMER, libc::EV_DELETE, 0)]) {
            Err(e) if e.raw_os_error() == Some(libc::ENOENT) => Ok(()),
            resultado => resultado,
        }
    }

    /// Espera até `prazo_ms` (negativo: sem prazo), até ser acordada ou até um descritor ficar
    /// pronto. Devolve os descritores prontos com os eventos de cada um.
    ///
    /// Com prazo zero, que a `MessageQueue` pede a cada mensagem, a consulta é imediata: o mesmo zero
    /// como prazo faz o kernel preparar uma espera e custa seis vezes mais instruções.
    pub fn esperar(&self, prazo_ms: i32) -> io::Result<Vec<(i32, i32)>> {
        let prazo = (prazo_ms > 0).then(|| libc::timespec {
            tv_sec: libc::time_t::from(prazo_ms / 1000),
            tv_nsec: libc::c_long::from(prazo_ms % 1000) * 1_000_000,
        });
        let sinalizadores = if prazo_ms == 0 {
            libc::KEVENT_FLAG_IMMEDIATE
        } else {
            0
        };
        let capacidade = 1 + 2 * self.observados.len();
        let mut recebidos: Vec<libc::kevent64_s> = Vec::with_capacity(capacidade);
        // SAFETY: `recebidos` tem espaço para `capacidade` eventos, e o prazo, se houver, vive até
        // o fim da chamada.
        let quantos = unsafe {
            libc::kevent64(
                self.kqueue.as_raw_fd(),
                std::ptr::null(),
                0,
                recebidos.as_mut_ptr(),
                capacidade as i32,
                sinalizadores,
                prazo.as_ref().map_or(std::ptr::null(), std::ptr::from_ref),
            )
        };
        if quantos < 0 {
            let erro = io::Error::last_os_error();
            return if erro.kind() == io::ErrorKind::Interrupted {
                Ok(Vec::new())
            } else {
                Err(erro)
            };
        }
        // SAFETY: o kernel preencheu os primeiros `quantos` eventos.
        unsafe { recebidos.set_len(quantos as usize) };
        let mut prontos: Vec<(i32, i32)> = Vec::new();
        for recebido in recebidos.iter().filter(|r| {
            !matches!(
                r.filter,
                libc::EVFILT_USER | libc::EVFILT_SIGNAL | libc::EVFILT_TIMER
            )
        }) {
            let descritor = recebido.ident as i32;
            let mut eventos = match recebido.filter {
                libc::EVFILT_READ => ENTRADA,
                _ => SAIDA,
            };
            // Como a MessageQueue do Android, que junta erro e desligamento do outro lado em
            // EVENT_ERROR.
            if recebido.flags & (libc::EV_ERROR | libc::EV_EOF) != 0 {
                eventos |= ERRO;
            }
            match prontos.iter_mut().find(|(d, _)| *d == descritor) {
                Some((_, acumulado)) => *acumulado |= eventos,
                None => prontos.push((descritor, eventos)),
            }
        }
        Ok(prontos)
    }
}
