// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O relógio de quadros do display (Degrau B, B.6): o que o SurfaceFlinger entrega ao
//! `DisplayEventReceiver` do framework a cada vsync. Sem display físico neste Degrau, o vsync é um
//! temporizador do sistema na taxa do display do Runtime, alinhado a múltiplos do período no
//! relógio monotônico. O relógio só bate quando agendado, como o vsync que o app pede
//! (`scheduleVsync`): um quadro por pedido. O descritor do relógio fica pronto para leitura quando
//! o quadro chega, e a fila de mensagens o observa.
//!
//! Com a janela toda coberta ou minimizada, os relógios batem devagar ([`INTERVALO_COBERTA_NS`]), ainda
//! nos múltiplos do período do display: para o app, são quadros pulados, e o ciclo de vida dele não
//! muda (ADR 0032). Descoberta a janela, o quadro pedido vem no múltiplo seguinte.

use std::io;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use crate::sistema::tempo;

#[cfg_attr(target_os = "macos", path = "quadros/macos.rs")]
#[cfg_attr(target_os = "linux", path = "quadros/linux.rs")]
#[cfg_attr(target_os = "windows", path = "quadros/windows.rs")]
mod do_sistema;
use do_sistema::Temporizador;

/// O menor intervalo entre dois quadros com a janela coberta: o que um temporizador do app que anda
/// com os quadros pode atrasar, contra o que cada um custa de CPU (medidos no ADR 0032).
pub const INTERVALO_COBERTA_NS: i64 = 250_000_000;

/// Um quadro entregue: o instante do vsync no relógio monotônico, em nanossegundos, e o número dele.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quadro {
    pub instante_ns: i64,
    pub numero: u32,
}

/// O ritmo dos relógios do processo, que é o da janela: um só, com os relógios vivos.
pub struct Ritmo {
    estado: Mutex<EstadoDoRitmo>,
}

/// Quem, fora dos relógios, também anda devagar com a janela coberta: roda com o ritmo travado.
pub type AoCobrir = extern "C" fn(bool);

struct EstadoDoRitmo {
    coberta: bool,
    observador: Option<AoCobrir>,
    relogios: Vec<Weak<Relogio>>,
}

/// O ritmo do processo.
pub static RITMO: Ritmo = Ritmo::novo();

impl Ritmo {
    pub const fn novo() -> Ritmo {
        Ritmo {
            estado: Mutex::new(EstadoDoRitmo {
                coberta: false,
                observador: None,
                relogios: Vec::new(),
            }),
        }
    }

    fn estado(&self) -> MutexGuard<'_, EstadoDoRitmo> {
        self.estado.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Se a janela está toda coberta ou minimizada. Descoberta, os quadros já pedidos são adiantados
    /// para a próxima batida do display.
    pub fn cobrir(&self, coberta: bool) -> io::Result<()> {
        let mut estado = self.estado();
        if std::mem::replace(&mut estado.coberta, coberta) == coberta {
            return Ok(());
        }
        if let Some(observador) = estado.observador {
            observador(coberta);
        }
        if coberta {
            return Ok(());
        }
        estado.relogios.retain(|r| r.strong_count() > 0);
        for relogio in estado.relogios.iter().filter_map(Weak::upgrade) {
            relogio.adiantar()?;
        }
        Ok(())
    }

    /// Conta ao observador o estado de agora e cada mudança dele.
    pub fn observar(&self, observador: AoCobrir) {
        let mut estado = self.estado();
        estado.observador = Some(observador);
        observador(estado.coberta);
    }

    /// A batida seguinte a `agora_ns` num display com o período dado, para quem bateu por último em
    /// `ultima_ns`: um múltiplo do período.
    pub fn proxima_batida_ns(&self, agora_ns: i64, ultima_ns: i64, periodo_ns: i64) -> i64 {
        proxima_batida(self.estado().coberta, agora_ns, ultima_ns, periodo_ns)
    }
}

fn proxima_batida(coberta: bool, agora_ns: i64, ultima_ns: i64, periodo_ns: i64) -> i64 {
    let seguinte = (agora_ns / periodo_ns + 1) * periodo_ns;
    if !coberta {
        return seguinte;
    }
    let lenta = ultima_ns + INTERVALO_COBERTA_NS;
    seguinte.max((lenta + periodo_ns - 1) / periodo_ns * periodo_ns)
}

struct Relogio {
    temporizador: Temporizador,
    batidas: Mutex<Batidas>,
}

struct Batidas {
    periodo_ns: i64,
    agendado: Option<i64>,
    ultima_ns: i64,
    quadros: u32,
}

pub struct RelogioDeQuadros {
    ritmo: &'static Ritmo,
    relogio: Arc<Relogio>,
}

/// O instante atual no relógio monotônico, em nanossegundos (o de `System.nanoTime`): para com o Mac
/// dormindo, como o `CLOCK_MONOTONIC` do Android e como o temporizador dos quadros.
pub fn agora_ns() -> i64 {
    tempo::monotonico_ns()
}

impl Relogio {
    fn batidas(&self) -> MutexGuard<'_, Batidas> {
        self.batidas.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Traz o quadro pedido, se há um, para a próxima batida do display.
    fn adiantar(&self) -> io::Result<()> {
        let mut batidas = self.batidas();
        let agora = agora_ns();
        let seguinte = proxima_batida(false, agora, 0, batidas.periodo_ns);
        if batidas.agendado.is_some_and(|quando| quando > seguinte) {
            self.temporizador.armar(seguinte - agora, true)?;
            batidas.agendado = Some(seguinte);
        }
        Ok(())
    }
}

impl RelogioDeQuadros {
    /// Um relógio no ritmo da janela do processo.
    pub fn novo(periodo_ns: i64) -> io::Result<RelogioDeQuadros> {
        RelogioDeQuadros::no_ritmo(&RITMO, periodo_ns)
    }

    fn no_ritmo(ritmo: &'static Ritmo, periodo_ns: i64) -> io::Result<RelogioDeQuadros> {
        assert!(periodo_ns > 0, "período do quadro positivo");
        let relogio = Arc::new(Relogio {
            temporizador: Temporizador::novo()?,
            batidas: Mutex::new(Batidas {
                periodo_ns,
                agendado: None,
                ultima_ns: 0,
                quadros: 0,
            }),
        });
        ritmo.estado().relogios.push(Arc::downgrade(&relogio));
        Ok(RelogioDeQuadros { ritmo, relogio })
    }

    /// Passa a bater em outro período, a partir do próximo quadro agendado: a janela foi para uma
    /// tela com outra taxa de quadros.
    pub fn definir_periodo(&self, periodo_ns: i64) {
        assert!(periodo_ns > 0, "período do quadro positivo");
        self.relogio.batidas().periodo_ns = periodo_ns;
    }

    /// O descritor que fica pronto para leitura quando o quadro agendado chega.
    pub fn descritor(&self) -> i32 {
        self.relogio.temporizador.descritor()
    }

    pub fn periodo_ns(&self) -> i64 {
        self.relogio.batidas().periodo_ns
    }

    /// O instante do último vsync do display, o múltiplo do período mais recente até agora, com
    /// ou sem quadro pedido.
    pub fn ultimo_vsync_ns(&self) -> i64 {
        let periodo_ns = self.periodo_ns();
        agora_ns() / periodo_ns * periodo_ns
    }

    /// Agenda o próximo quadro, num múltiplo do período; pedir de novo antes de ele chegar não
    /// agenda outro.
    pub fn agendar(&self) -> io::Result<()> {
        // A trava do ritmo por fora: descobrir a janela no meio do pedido espera, e o adianta.
        let ritmo = self.ritmo.estado();
        let mut batidas = self.relogio.batidas();
        if batidas.agendado.is_some() {
            return Ok(());
        }
        let agora = agora_ns();
        let proximo = proxima_batida(ritmo.coberta, agora, batidas.ultima_ns, batidas.periodo_ns);
        // Com a janela à vista o temporizador é preciso: a folga atrasaria até meio período da tela, e a
        // rolagem perderia quadros. Coberta, ela poupa energia.
        self.relogio
            .temporizador
            .armar(proximo - agora, !ritmo.coberta)?;
        batidas.agendado = Some(proximo);
        Ok(())
    }

    /// Faz o descritor ficar pronto já, sem quadro, para quem precisa acordar a fila que o observa
    /// (o fim do receptor); o quadro agendado, se houver, deixa de vir.
    pub fn sinalizar(&self) -> io::Result<()> {
        self.relogio.temporizador.armar(0, true)
    }

    /// O quadro que chegou, se chegou; consome o evento do descritor.
    pub fn ler(&self) -> io::Result<Option<Quadro>> {
        let mut batidas = self.relogio.batidas();
        if !self.relogio.temporizador.consumir()?
            || agora_ns() < batidas.agendado.unwrap_or(i64::MAX)
        {
            return Ok(None);
        }
        let instante_ns = batidas.agendado.take().expect("quadro agendado");
        batidas.ultima_ns = instante_ns;
        batidas.quadros = batidas.quadros.wrapping_add(1);
        Ok(Some(Quadro {
            instante_ns,
            numero: batidas.quadros,
        }))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn esperar_pronto(descritor: i32) {
        let mut pronto = libc::pollfd {
            fd: descritor,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: um pollfd válido; prazo de 1 s.
        assert_eq!(unsafe { libc::poll(&mut pronto, 1, 1000) }, 1);
    }

    #[test]
    fn um_quadro_por_pedido_no_multiplo_do_periodo() {
        let periodo = 16_666_667;
        let relogio = RelogioDeQuadros::novo(periodo).unwrap();
        assert_eq!(relogio.ler().unwrap(), None, "sem pedido, sem quadro");
        let antes = agora_ns();
        relogio.agendar().unwrap();
        relogio.agendar().unwrap();
        esperar_pronto(relogio.descritor());
        let quadro = relogio.ler().unwrap().expect("quadro pedido");
        assert_eq!(quadro.numero, 1);
        assert_eq!(quadro.instante_ns % periodo, 0);
        assert!(quadro.instante_ns > antes && quadro.instante_ns <= antes + periodo);
        assert!(agora_ns() >= quadro.instante_ns);
        assert_eq!(
            relogio.ler().unwrap(),
            None,
            "o segundo pedido não agendou outro"
        );
        relogio.agendar().unwrap();
        esperar_pronto(relogio.descritor());
        let segundo = relogio.ler().unwrap().expect("segundo quadro");
        assert_eq!(segundo.numero, 2);
        assert!(segundo.instante_ns > quadro.instante_ns);
    }

    #[test]
    fn o_periodo_novo_vale_no_proximo_quadro() {
        const NOVO: i64 = 7_000_003;
        let relogio = RelogioDeQuadros::novo(16_666_667).unwrap();
        relogio.definir_periodo(NOVO);
        assert_eq!(relogio.periodo_ns(), NOVO);
        assert_eq!(relogio.ultimo_vsync_ns() % NOVO, 0);
        relogio.agendar().unwrap();
        esperar_pronto(relogio.descritor());
        let quadro = relogio.ler().unwrap().expect("quadro pedido");
        assert_eq!(quadro.instante_ns % NOVO, 0);
    }

    #[test]
    fn a_batida_chega_no_instante_dela() {
        static RITMO_DESTE_TESTE: Ritmo = Ritmo::novo();
        let relogio = RelogioDeQuadros::no_ritmo(&RITMO_DESTE_TESTE, PERIODO).unwrap();
        let mut atrasos: Vec<i64> = (0..40)
            .map(|_| {
                relogio.agendar().unwrap();
                esperar_pronto(relogio.descritor());
                agora_ns() - relogio.ler().unwrap().unwrap().instante_ns
            })
            .collect();
        atrasos.sort_unstable();
        // O primeiro quarto, porque a máquina carregada atrasa a thread. Com a folga do sistema, os
        // atrasos se espalham por meio período, e ele passa de 2 ms.
        assert!(atrasos[10] < 1_000_000, "{atrasos:?}");
    }

    #[test]
    fn o_ultimo_vsync_e_o_multiplo_do_periodo_ate_agora() {
        let periodo = 16_666_667;
        let relogio = RelogioDeQuadros::novo(periodo).unwrap();
        let antes = agora_ns();
        let ultimo = relogio.ultimo_vsync_ns();
        let depois = agora_ns();
        assert_eq!(ultimo % periodo, 0);
        assert!(ultimo <= depois);
        assert!(ultimo > antes - periodo);
    }

    #[test]
    fn sinalizar_acorda_sem_quadro() {
        let relogio = RelogioDeQuadros::novo(16_666_667).unwrap();
        relogio.sinalizar().unwrap();
        esperar_pronto(relogio.descritor());
        assert_eq!(relogio.ler().unwrap(), None);
    }

    const PERIODO: i64 = 16_666_667;

    /// Um relógio num ritmo só dele: os testes rodam ao mesmo tempo.
    fn relogio_com_ritmo() -> (&'static Ritmo, RelogioDeQuadros) {
        let ritmo: &'static Ritmo = Box::leak(Box::new(Ritmo::novo()));
        (ritmo, RelogioDeQuadros::no_ritmo(ritmo, PERIODO).unwrap())
    }

    #[test]
    fn coberta_as_batidas_se_afastam_na_mesma_grade() {
        let lenta = proxima_batida(true, 10 * PERIODO + 5, 10 * PERIODO, PERIODO);
        assert_eq!(lenta % PERIODO, 0);
        let espera = lenta - 10 * PERIODO;
        assert!((INTERVALO_COBERTA_NS..INTERVALO_COBERTA_NS + PERIODO).contains(&espera));
        let atrasada = proxima_batida(true, 100 * PERIODO + 5, 10 * PERIODO, PERIODO);
        assert_eq!(atrasada, 101 * PERIODO, "o intervalo já passou");
        assert_eq!(
            proxima_batida(false, 10 * PERIODO, 10 * PERIODO, PERIODO),
            11 * PERIODO
        );
    }

    #[test]
    fn descoberta_o_quadro_pedido_vem_na_proxima_batida() {
        let (ritmo, relogio) = relogio_com_ritmo();
        relogio.agendar().unwrap();
        esperar_pronto(relogio.descritor());
        let primeiro = relogio.ler().unwrap().expect("quadro pedido");
        ritmo.cobrir(true).unwrap();
        relogio.agendar().unwrap();
        let antes = agora_ns();
        ritmo.cobrir(false).unwrap();
        esperar_pronto(relogio.descritor());
        let segundo = relogio.ler().unwrap().expect("quadro adiantado");
        assert!(segundo.instante_ns <= antes + 2 * PERIODO, "{segundo:?}");
        assert!(segundo.instante_ns > primeiro.instante_ns);
        assert_eq!(segundo.instante_ns % PERIODO, 0);
    }

    #[test]
    fn coberta_o_quadro_chega_no_intervalo_lento() {
        let (ritmo, relogio) = relogio_com_ritmo();
        relogio.agendar().unwrap();
        esperar_pronto(relogio.descritor());
        let primeiro = relogio.ler().unwrap().expect("quadro pedido");
        ritmo.cobrir(true).unwrap();
        relogio.agendar().unwrap();
        esperar_pronto(relogio.descritor());
        let segundo = relogio.ler().unwrap().expect("quadro lento");
        let intervalo = segundo.instante_ns - primeiro.instante_ns;
        assert!((INTERVALO_COBERTA_NS..INTERVALO_COBERTA_NS + PERIODO).contains(&intervalo));
    }

    #[test]
    fn o_observador_ouve_o_estado_e_cada_mudanca() {
        static OUVIDAS: Mutex<Vec<bool>> = Mutex::new(Vec::new());
        extern "C" fn ouvir(coberta: bool) {
            OUVIDAS.lock().unwrap().push(coberta);
        }
        let ritmo = Ritmo::novo();
        ritmo.cobrir(true).unwrap();
        ritmo.observar(ouvir);
        ritmo.cobrir(true).unwrap();
        ritmo.cobrir(false).unwrap();
        assert_eq!(*OUVIDAS.lock().unwrap(), [true, false]);
    }

    #[test]
    fn descobrir_sem_pedido_nao_da_quadro() {
        let (ritmo, relogio) = relogio_com_ritmo();
        ritmo.cobrir(true).unwrap();
        ritmo.cobrir(false).unwrap();
        assert_eq!(relogio.ler().unwrap(), None);
    }
}
