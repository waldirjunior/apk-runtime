// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O fim do processo do app pedido pelo sistema (Degrau 1, D1.10; ADR 0014): fechar a janela, sair
//! do app (Cmd+Q), encerrar a sessão do macOS e os sinais SIGTERM e SIGINT (o Ctrl+C do terminal)
//! são o mesmo pedido. O app o recebe como evento da janela e termina pelo ciclo de vida da
//! Activity; se não terminar no prazo, o Runtime encerra o processo e diz por quê. O prazo corre
//! numa thread própria, porque a de interface pode ser a que parou.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use super::eventos::FilaDeEventos;
use crate::fila::Fila;

pub const PRAZO: Duration = Duration::from_secs(3);

/// O código de saída do processo que o Runtime encerrou no fim do prazo.
pub const CODIGO_DO_PRAZO: i32 = 3;

/// Pede ao app para terminar; um pedido repetido não conta outro prazo.
pub fn pedir(eventos: &Arc<FilaDeEventos>) {
    pedir_com(eventos, PRAZO, |motivo| {
        eprintln!("APK Runtime: {motivo}; o Runtime encerrou o processo");
        // SAFETY: encerra sem rodar o que ainda depende da VM, que não respondeu.
        unsafe { libc::_exit(CODIGO_DO_PRAZO) };
    });
}

/// Passa a tratar SIGTERM e SIGINT como pedido de fim do app, numa thread que espera por eles.
pub fn ouvir_sinais(eventos: Arc<FilaDeEventos>) -> io::Result<()> {
    let sinais = [libc::SIGTERM, libc::SIGINT];
    let chegada = Fila::nova()?;
    for sinal in sinais {
        chegada.observar_sinal(sinal)?;
        // SAFETY: só troca o tratamento do sinal: ignorado, ele não encerra o processo, e a fila o
        // conta do mesmo jeito.
        unsafe { libc::signal(sinal, libc::SIG_IGN) };
    }
    std::thread::Builder::new()
        .name("sinais".to_owned())
        .spawn(move || {
            while chegada.esperar(-1).is_ok() {
                pedir(&eventos);
            }
        })?;
    Ok(())
}

fn pedir_com(
    eventos: &Arc<FilaDeEventos>,
    prazo: Duration,
    encerrar: impl FnOnce(String) + Send + 'static,
) {
    if !eventos.fechar() {
        return;
    }
    let eventos = Arc::clone(eventos);
    std::thread::Builder::new()
        .name("fechamento".to_owned())
        .spawn(move || {
            std::thread::sleep(prazo);
            let onde = if eventos.fechamento_lido() {
                "o app recebeu o pedido de fechar e não terminou o ciclo de vida"
            } else {
                "a thread de interface do app não leu o pedido de fechar"
            };
            encerrar(format!("{onde} em {} s", prazo.as_secs_f32()));
        })
        .expect("thread do prazo do fechamento");
}

#[cfg(test)]
mod testes {
    use std::sync::mpsc;

    use super::super::eventos::Evento;
    use super::*;

    const CURTO: Duration = Duration::from_millis(30);

    fn motivo_do_fim(ler: bool) -> String {
        let eventos = Arc::new(FilaDeEventos::nova().unwrap());
        let (avisar, aviso) = mpsc::channel();
        let outro = avisar.clone();
        pedir_com(&eventos, CURTO, move |motivo| avisar.send(motivo).unwrap());
        pedir_com(&eventos, CURTO, move |_| outro.send(String::new()).unwrap());
        if ler {
            let entrega = eventos.tirar().map(|e| e.evento);
            assert_eq!(entrega, Some(Evento::Fechar));
            assert_eq!(
                eventos.tirar(),
                None,
                "o pedido repetido não é outro evento"
            );
        }
        let motivo = aviso.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(aviso.recv_timeout(3 * CURTO).is_err(), "um prazo só");
        motivo
    }

    #[test]
    fn no_fim_do_prazo_diz_se_o_app_leu_o_pedido() {
        assert_eq!(
            motivo_do_fim(false),
            "a thread de interface do app não leu o pedido de fechar em 0.03 s"
        );
        assert_eq!(
            motivo_do_fim(true),
            "o app recebeu o pedido de fechar e não terminou o ciclo de vida em 0.03 s"
        );
    }
}
