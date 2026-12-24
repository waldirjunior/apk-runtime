// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Espera da fila de mensagens (`android.os.MessageQueue`, ADR 0010): o que o `Looper` do
//! `libutils` faz com epoll e eventfd no Linux, aqui sobre o que o sistema tem. A fila dorme até o prazo, até ser
//! acordada ou até um descritor observado ficar pronto, e devolve os eventos dos descritores.

#[cfg_attr(target_os = "macos", path = "fila/macos.rs")]
#[cfg_attr(target_os = "linux", path = "fila/linux.rs")]
#[cfg_attr(target_os = "windows", path = "fila/windows.rs")]
mod do_sistema;

pub use do_sistema::Fila;

/// Eventos de descritor, com os valores de `MessageQueue.OnFileDescriptorEventListener`.
pub const ENTRADA: i32 = 1;
pub const SAIDA: i32 = 2;
pub const ERRO: i32 = 4;

#[cfg(test)]
mod testes {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn sem_eventos_volta_no_prazo() {
        let fila = Fila::nova().unwrap();
        let inicio = Instant::now();
        assert_eq!(fila.esperar(50).unwrap(), Vec::new());
        assert!(inicio.elapsed() >= Duration::from_millis(45));
    }

    #[test]
    fn com_prazo_zero_nao_espera_e_entrega_o_que_esta_pronto() {
        let (mut a, b) = UnixStream::pair().unwrap();
        let mut fila = Fila::nova().unwrap();
        fila.observar(b.as_raw_fd(), ENTRADA).unwrap();
        let inicio = Instant::now();
        assert_eq!(fila.esperar(0).unwrap(), Vec::new());
        assert!(inicio.elapsed() < Duration::from_millis(500));
        a.write_all(b"x").unwrap();
        assert_eq!(fila.esperar(0).unwrap(), vec![(b.as_raw_fd(), ENTRADA)]);
    }

    #[test]
    fn a_espera_do_quadro_acaba_no_instante_dela() {
        let fila = Fila::nova().unwrap();
        let mut atrasos: Vec<Duration> = (0..40)
            .map(|_| {
                let inicio = Instant::now();
                fila.esperar_o_quadro(12_000_000).unwrap();
                inicio
                    .elapsed()
                    .checked_sub(Duration::from_millis(12))
                    .unwrap()
            })
            .collect();
        atrasos.sort_unstable();
        // O primeiro quarto, porque a máquina carregada atrasa a thread. Com a folga do sistema, ele
        // passa de 2 ms.
        assert!(atrasos[10] < Duration::from_millis(1), "{atrasos:?}");
    }

    #[test]
    fn acordada_antes_do_quadro_a_fila_esquece_o_prazo() {
        let fila = Fila::nova().unwrap();
        fila.acordar().unwrap();
        let inicio = Instant::now();
        fila.esperar_o_quadro(100_000_000).unwrap();
        assert!(inicio.elapsed() < Duration::from_millis(90));
        fila.esperar(200).unwrap();
        assert!(inicio.elapsed() >= Duration::from_millis(190));
    }

    #[test]
    fn acordar_de_outra_thread_interrompe_a_espera() {
        let fila = Arc::new(Fila::nova().unwrap());
        let outra = Arc::clone(&fila);
        let acordador = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            outra.acordar().unwrap();
        });
        let inicio = Instant::now();
        assert_eq!(fila.esperar(-1).unwrap(), Vec::new());
        assert!(inicio.elapsed() < Duration::from_secs(5));
        acordador.join().unwrap();
    }

    #[test]
    fn acordar_antes_da_espera_nao_se_perde() {
        let fila = Fila::nova().unwrap();
        fila.acordar().unwrap();
        let inicio = Instant::now();
        fila.esperar(5000).unwrap();
        assert!(inicio.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn um_sinal_ignorado_acorda_a_espera() {
        let fila = Fila::nova().unwrap();
        fila.observar_sinal(libc::SIGWINCH).unwrap();
        // SAFETY: SIGWINCH é ignorado por padrão, e o teste o manda ao próprio processo.
        unsafe { libc::kill(libc::getpid(), libc::SIGWINCH) };
        let inicio = Instant::now();
        assert_eq!(fila.esperar(5000).unwrap(), Vec::new());
        assert!(inicio.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn descritor_pronto_para_leitura_e_escrita() {
        let (mut a, b) = UnixStream::pair().unwrap();
        let mut fila = Fila::nova().unwrap();
        fila.observar(b.as_raw_fd(), ENTRADA | SAIDA).unwrap();
        assert_eq!(fila.esperar(1000).unwrap(), vec![(b.as_raw_fd(), SAIDA)]);
        a.write_all(b"x").unwrap();
        assert_eq!(
            fila.esperar(1000).unwrap(),
            vec![(b.as_raw_fd(), ENTRADA | SAIDA)]
        );
        fila.observar(b.as_raw_fd(), ENTRADA).unwrap();
        assert_eq!(fila.esperar(1000).unwrap(), vec![(b.as_raw_fd(), ENTRADA)]);
        fila.observar(b.as_raw_fd(), 0).unwrap();
        assert_eq!(fila.esperar(10).unwrap(), Vec::new());
    }
}
