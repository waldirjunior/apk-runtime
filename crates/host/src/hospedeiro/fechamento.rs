// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O fim do processo do app (Degrau 1, D1.10; ADRs 0014 e 0046). Fechar a janela, sair do app
//! (Cmd+Q), encerrar a sessão do macOS e os sinais SIGTERM e SIGINT (o Ctrl+C do terminal) são o
//! mesmo pedido. O app o recebe como evento da janela e termina pelo ciclo de vida da Activity; se
//! não terminar no prazo, o Runtime encerra o processo e diz por quê. O prazo corre numa thread
//! própria, porque a de interface pode ser a que parou.
//!
//! Para o usuário, o app fechou no pedido: a janela some na hora. O processo continua até o motor
//! das páginas gravar o que elas guardaram e desligar, num prazo que conta desde o pedido e vale
//! para todo fim, também o que o app decide sozinho (System.exit). Enquanto isso, a Instalação
//! continua presa a ele, e quem quer abri-la de novo espera (`instalacao::uso`).

use std::fs::File;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::eventos::FilaDeEventos;
use crate::fila::Fila;
use crate::navegador;
use crate::sistema::processo;

/// O que o app tem para terminar o ciclo de vida depois do pedido.
pub const PRAZO: Duration = Duration::from_secs(3);

/// Do pedido, ou do fim que o app decidiu, até o processo sair com o que estiver feito. A meta do
/// projeto é nenhum processo 5 s depois de fechar, e com o Mac ocupado o macOS leva mais de meio
/// segundo para desfazer o processo e os auxiliares do motor.
pub const PRAZO_DO_FIM: Duration = Duration::from_millis(3300);

/// O código de saída do processo que o Runtime encerrou no fim do prazo.
pub const CODIGO_DO_PRAZO: i32 = 3;

/// O que termina antes de o processo sair. Recebe quantos milissegundos tem, e volta neles.
pub type AoSair = extern "C" fn(i32);

static AO_SAIR: OnceLock<AoSair> = OnceLock::new();
static TRAVA: OnceLock<File> = OnceLock::new();
static COMECO: OnceLock<Instant> = OnceLock::new();
static REABRIR: AtomicBool = AtomicBool::new(false);
/// Presa por quem está terminando o processo, até ele sair.
static SAINDO: Mutex<()> = Mutex::new(());

/// Registra, uma vez no processo, o que termina antes de ele sair.
pub fn ao_sair(funcao: AoSair) {
    AO_SAIR
        .set(funcao)
        .expect("só o motor das páginas termina antes do processo");
}

/// A trava que diz, a quem quer a Instalação, que o app dela já está fechando.
pub fn com_a_trava(trava: File) {
    TRAVA.set(trava).expect("uma Instalação por processo");
}

/// O app fechou para o usuário: a janela some, e o prazo do processo começa a contar.
fn comecar() -> Instant {
    *COMECO.get_or_init(|| {
        if let Some(hospedeiro) = super::do_processo() {
            hospedeiro.sumir();
        }
        if let Some(Err(motivo)) = TRAVA.get().map(File::lock) {
            eprintln!("APK Runtime: a trava do fechamento: {motivo}");
        }
        Instant::now()
    })
}

/// Pede ao app para terminar; um pedido repetido não conta outro prazo.
pub fn pedir(eventos: &Arc<FilaDeEventos>) {
    comecar();
    pedir_com(eventos, PRAZO, |motivo| {
        // O app terminou, e quem ainda não acabou é o motor das páginas.
        if SAINDO.try_lock().is_err() {
            return;
        }
        eprintln!("APK Runtime: {motivo}; o Runtime encerrou o processo");
        sair(CODIGO_DO_PRAZO);
    });
}

/// Termina o processo, sem rodar o que depende da VM, depois do que se registrou em `ao_sair`. De
/// qualquer thread, menos a principal, que é a do motor das páginas. Só a primeira chamada vale; as
/// outras esperam o fim com ela.
pub fn sair(codigo: i32) -> ! {
    let _so_uma = SAINDO.lock().unwrap_or_else(PoisonError::into_inner);
    let resta = PRAZO_DO_FIM.saturating_sub(comecar().elapsed());
    if let Some(ao_sair) = AO_SAIR.get() {
        ao_sair(resta.as_millis() as i32);
    }
    if let Some(hospedeiro) = super::do_processo() {
        hospedeiro.atender_o_que_chegou();
    }
    processo::terminar_ja(codigo)
}

/// O usuário abriu o app de novo; falso se ele não está fechando. O macOS entrega o pedido a este
/// processo enquanto ele viver, em vez de criar outro: quem abre é o acompanhante, na hora, e o
/// processo novo espera a Instalação.
pub fn reabrir() -> bool {
    if COMECO.get().is_none() {
        return false;
    }
    if !REABRIR.swap(true, Ordering::Relaxed)
        && let Err(motivo) = navegador::pedir_para_reabrir()
    {
        eprintln!("APK Runtime: o app não vai abrir de novo sozinho: {motivo}");
    }
    true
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
