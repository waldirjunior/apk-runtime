// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A abertura dos endereços e a do próprio app outra vez, com o laço de eventos do AppKit: por ele o macOS
//! diz quem passou para a frente e onde o usuário clicou. A escuta de cliques não pede permissão ao
//! usuário; a de teclas pediria, e delas só se sabe há quanto tempo foi a última.

use std::cell::RefCell;
use std::convert::Infallible;
use std::io::{self, BufRead, BufReader, Read};
use std::net::UdpSocket;
use std::os::unix::process::parent_id;
use std::ptr;
use std::sync::Arc;
use std::time::Duration;

use block2::RcBlock;
use objc2::encode::{Encoding, RefEncode};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventMask, NSWorkspace,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceOpenConfiguration,
};
use objc2_foundation::{
    NSArray, NSDictionary, NSNotification, NSNumber, NSString, NSURL, ns_string,
};

use super::{Acompanhado, dizer};
use crate::hospedeiro::macos::na_principal_e_esperar;
use crate::navegador::endereco::{MAIOR_ENDERECO, conferir, numero};
use crate::navegador::regra::Regra;
use crate::navegador::{REABRIR, Recusa};
use crate::quadros::agora_ns;

/// Quanto um pedido recusado atrasa o próximo: um app que os mande sem parar só enche o próprio pipe.
const ESPERA_DA_RECUSA: Duration = Duration::from_millis(100);

/// `kCGEventSourceStateCombinedSessionState`: o que chega à sessão do usuário, inclusive por
/// acessibilidade ou por compartilhamento de tela.
const SESSAO: i32 = 0;
/// `kCGEventKeyDown`.
const TECLA: u32 = 10;
/// `kCGMouseEventWindowUnderMousePointer`.
const JANELA_DO_CLIQUE: u32 = 91;
/// `kCGWindowListOptionIncludingWindow`.
const SO_A_JANELA: u32 = 1 << 3;

#[repr(C)]
struct CgEvent {
    _privado: [u8; 0],
}

// SAFETY: é o tipo opaco com que `-[NSEvent CGEvent]` é declarado.
unsafe impl RefEncode for CgEvent {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(fonte: i32, tipo: u32) -> f64;
    fn CGEventGetIntegerValueField(evento: *const CgEvent, campo: u32) -> i64;
    fn CGWindowListCopyWindowInfo(
        opcoes: u32,
        janela: u32,
    ) -> *mut NSArray<NSDictionary<NSString, NSNumber>>;
}

thread_local! {
    /// Só na thread principal.
    static REGRA: RefCell<Regra> = RefCell::default();
}

/// Atende os pedidos do app; só volta se não pode começar.
pub fn atender(app: Arc<Acompanhado>) -> io::Error {
    let Err(erro) = comecar(app);
    erro
}

fn comecar(acompanhado: Arc<Acompanhado>) -> io::Result<Infallible> {
    let app = acompanhado.pid;
    let mtm = MainThreadMarker::new().ok_or(io::ErrorKind::Unsupported)?;
    let aplicacao = NSApplication::sharedApplication(mtm);
    aplicacao.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);

    let mudou = RcBlock::new(move |_: ptr::NonNull<NSNotification>| conferir_a_frente(app));
    let clicou = RcBlock::new(move |evento: ptr::NonNull<NSEvent>| {
        // SAFETY: o AppKit passa um evento vivo durante a chamada.
        let evento = unsafe { evento.as_ref() };
        if dono_da_janela(janela_do_clique(evento)) == Some(i64::from(app)) {
            let quando_ns = (evento.timestamp() * 1e9) as i64;
            REGRA.with(|r| r.borrow_mut().clicou_no_app(quando_ns));
        }
    });
    // SAFETY: o nome é uma constante do AppKit, e o bloco só é chamado na thread principal, que é a que o
    // registra e a que publica os avisos.
    let _aviso = unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidActivateApplicationNotification),
                None,
                None,
                &mudou,
            )
    };
    let _escuta =
        NSEvent::addGlobalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseDown, &clicou);
    conferir_a_frente(app);

    std::thread::spawn(move || {
        let fim = ler_pedidos(&acompanhado);
        if let Err(motivo) = &fim {
            dizer(motivo);
        }
        acompanhado.terminou(i32::from(fim.is_err()))
    });
    aplicacao.run();
    Err(io::ErrorKind::Interrupted.into())
}

fn conferir_a_frente(app: u32) {
    let da_frente = NSWorkspace::sharedWorkspace().frontmostApplication();
    let o_app = da_frente.is_some_and(|a| i64::from(a.processIdentifier()) == i64::from(app));
    REGRA.with(|r| r.borrow_mut().na_frente(o_app, agora_ns()));
}

fn janela_do_clique(evento: &NSEvent) -> u32 {
    // SAFETY: o método devolve o evento do CoreGraphics, que vive enquanto `evento` viver, ou nulo.
    let janela = unsafe {
        let evento: *const CgEvent = msg_send![evento, CGEvent];
        if evento.is_null() {
            return 0;
        }
        CGEventGetIntegerValueField(evento, JANELA_DO_CLIQUE)
    };
    u32::try_from(janela).unwrap_or(0)
}

fn dono_da_janela(janela: u32) -> Option<i64> {
    // SAFETY: a função devolve uma lista nova, de quem chama, ou nulo; os dicionários têm texto na chave,
    // e o valor lido aqui é um número.
    let janelas = unsafe { Retained::from_raw(CGWindowListCopyWindowInfo(SO_A_JANELA, janela)) }?;
    let dono = janelas
        .firstObject()?
        .objectForKey(ns_string!("kCGWindowOwnerPID"))?;
    Some(dono.as_i64())
}

fn ler_pedidos(acompanhado: &Acompanhado) -> Result<(), String> {
    let (app, so_no_log) = (acompanhado.pid, acompanhado.so_no_log);
    let mut reabriu = false;
    let mut entrada = BufReader::new(io::stdin());
    loop {
        let mut linha = String::new();
        let lidos = entrada
            .by_ref()
            .take(MAIOR_ENDERECO as u64 + 1)
            .read_line(&mut linha)
            .map_err(|e| e.to_string())?;
        if lidos == 0 {
            return Ok(());
        }
        let endereco = linha
            .strip_suffix('\n')
            .ok_or("um pedido grande demais ou pela metade")?;
        if endereco == REABRIR {
            // Uma vez por processo: um app que o peça sem parar não enche a tela de aberturas.
            if !std::mem::replace(&mut reabriu, true) {
                reabrir(acompanhado);
            }
            continue;
        }
        let aberto = conferir(endereco)
            .and_then(fora_deste_mac)
            .and_then(|endereco| na_principal_e_esperar(move |_| abrir(app, &endereco, so_no_log)));
        if let Err(recusa) = aberto {
            dizer(recusa);
            std::thread::sleep(ESPERA_DA_RECUSA);
        }
    }
}

/// Um endereço público pode ser o deste Mac, e só o dele se deixa ligar a um soquete.
fn fora_deste_mac(endereco: String) -> Result<String, Recusa> {
    let servidor = NSURL::URLWithString(&NSString::from_str(&endereco)).and_then(|u| u.host());
    let deste_mac = servidor
        .and_then(|s| numero(&s.to_string()))
        .is_some_and(|ip| UdpSocket::bind((ip, 0)).is_ok());
    if deste_mac {
        Err(Recusa::Endereco)
    } else {
        Ok(endereco)
    }
}

/// Abre outro processo do app, que espera o antigo soltar a Instalação. O usuário vê o app abrindo desde
/// já: enquanto o antigo vive, o macOS não criaria outro por conta própria.
fn reabrir(acompanhado: &Acompanhado) {
    let Some(lancador) = &acompanhado.lancador else {
        return dizer("o app não veio de um Lançador e não abre de novo sozinho");
    };
    if acompanhado.so_no_log {
        return dizer(format_args!("reabriria {}", lancador.display()));
    }
    let lancador = NSURL::fileURLWithPath(&NSString::from_str(&lancador.to_string_lossy()));
    na_principal_e_esperar(move |_| {
        let como = NSWorkspaceOpenConfiguration::configuration();
        como.setCreatesNewApplicationInstance(true);
        NSWorkspace::sharedWorkspace()
            .openApplicationAtURL_configuration_completionHandler(&lancador, &como, None);
    });
}

fn abrir(app: u32, endereco: &str, so_no_log: bool) -> Result<(), Recusa> {
    let area = NSWorkspace::sharedWorkspace();
    let url = |texto: &str| NSURL::URLWithString(&NSString::from_str(texto));
    // O navegador é o de um endereço qualquer, e não o do pedido, que pode ser de um app.
    let navegador = url("https://exemplo.invalid/")
        .and_then(|u| area.URLForApplicationToOpenURL(&u))
        .ok_or(Recusa::SemNavegador)?;
    let endereco = url(endereco).ok_or(Recusa::Endereco)?;
    conferir_a_frente(app);
    let agora = agora_ns();
    // SAFETY: a função só recebe dois números de enumeração e devolve outro.
    let ha_quanto_s = unsafe { CGEventSourceSecondsSinceLastEventType(SESSAO, TECLA) };
    let tecla_ns = agora.saturating_sub((ha_quanto_s * 1e9) as i64);
    REGRA.with(|r| r.borrow_mut().abrir(tecla_ns, agora))?;
    if parent_id() != app {
        return Err(Recusa::ForaDaFrente);
    }
    if so_no_log {
        dizer(format_args!(
            "abriria {}",
            endereco.absoluteString().unwrap_or_default()
        ));
        return Ok(());
    }
    area.openURLs_withApplicationAtURL_configuration_completionHandler(
        &NSArray::from_retained_slice(&[endereco]),
        &navegador,
        &NSWorkspaceOpenConfiguration::configuration(),
        None,
    );
    Ok(())
}

#[cfg(test)]
mod testes {
    use objc2_app_kit::{NSEventModifierFlags, NSEventType};
    use objc2_foundation::NSPoint;

    use super::*;

    #[test]
    fn a_janela_de_um_clique_e_o_dono_dela() {
        let clique = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDown,
            NSPoint::new(1.0, 1.0),
            NSEventModifierFlags::empty(),
            1.5,
            0,
            None,
            0,
            1,
            1.0,
        )
        .unwrap();
        assert_eq!(janela_do_clique(&clique), 0);
        assert_eq!(dono_da_janela(0), None);

        // As janelas abertas no Mac: uma pode fechar entre a lista e a pergunta, mas não mudar de dono.
        // SAFETY: como em `dono_da_janela`.
        let todas = unsafe { Retained::from_raw(CGWindowListCopyWindowInfo(0, 0)) }.unwrap();
        let mut achadas = 0;
        for uma in todas.to_vec() {
            let numero = |chave| uma.objectForKey(chave).unwrap().as_i64();
            let janela = u32::try_from(numero(ns_string!("kCGWindowNumber"))).unwrap();
            if let Some(dono) = dono_da_janela(janela) {
                assert_eq!(dono, numero(ns_string!("kCGWindowOwnerPID")));
                achadas += 1;
            }
        }
        assert!(achadas > 0);
    }

    #[test]
    fn um_endereco_que_e_o_deste_mac() {
        for deste_mac in ["http://127.0.0.1/", "http://[::1]/"] {
            assert_eq!(fora_deste_mac(deste_mac.to_owned()), Err(Recusa::Endereco));
        }
        for outro in ["http://192.0.2.1/", "https://exemplo.invalid/"] {
            assert!(fora_deste_mac(outro.to_owned()).is_ok());
        }
    }
}
