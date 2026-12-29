// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela do processo do app (Degrau 1; ADR 0014): a tela que o app vê, a janela nativa com o
//! título e o ícone do app, a superfície em que o `libhwui` desenha, a entrega de cada quadro à
//! janela e a fila do que a janela recebe do sistema (`eventos`). Duas implementações: a do macOS (`macos`), com o AppKit na thread principal e os buffers
//! em `IOSurface` mostrados como conteúdo da camada da janela, sem cópia; e a sem janela
//! (`sem_janela`), com os buffers em memória comum, para os testes. Nada aqui cita tipo do sistema:
//! a implementação recebe e devolve só o que está neste arquivo.
//!
//! O processo tem no máximo um hospedeiro, iniciado pelo executável do processo do app antes da VM;
//! sem ele (o `dalvikvm` dos Degraus 0 e B), `do_processo` é nulo, e a janela do app fica sem
//! superfície, como na B.6.

pub mod eventos;
pub mod fechamento;
pub mod janelas;
pub mod paginas;
pub mod sem_janela;
pub mod teclas_do_macos;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(test)]
mod testes;

use std::any::Any;
use std::collections::HashSet;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering, fence};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use self::eventos::{AcaoDoBotao, Evento, FilaDeEventos};
use self::janelas::{Entrega, JanelaDoApp};
use self::paginas::LugarDaPagina;
use self::teclas_do_macos::{tecla_do_caractere, tecla_sem_texto};
use crate::fachada;
use crate::fontes;
use crate::mapa_de_teclas::{
    AMETA_ALT_LEFT_ON, AMETA_ALT_ON, AMETA_CAPS_LOCK_ON, AMETA_CTRL_LEFT_ON, AMETA_CTRL_ON,
    AMETA_META_LEFT_ON, AMETA_META_ON, AMETA_SHIFT_LEFT_ON, AMETA_SHIFT_ON,
};
use crate::navegador::{self, PRAZO_DA_ACAO, Recusa};
use crate::quadros::agora_ns;

/// A tela que o app vê: a área de conteúdo da janela, em pixels, a densidade, o período do quadro do
/// display e a aparência.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tela {
    pub largura_px: u32,
    pub altura_px: u32,
    pub densidade_dpi: u32,
    pub periodo_ns: i64,
    /// Se a aparência do sistema é a escura, que para o app é o modo noturno.
    pub escura: bool,
}

/// A densidade do Android em que um pixel é um ponto da tela do hospedeiro: a de referência, de
/// modo que 1 dp é 1 ponto.
pub const DENSIDADE_DE_UM_PONTO: u32 = 160;

/// A densidade do Android para uma escala de pixels por ponto do sistema.
pub fn densidade_para_escala(escala: f64) -> u32 {
    (f64::from(DENSIDADE_DE_UM_PONTO) * escala).round() as u32
}

/// O tamanho da área de conteúdo da janela, em pontos da tela do hospedeiro (dp para o app), na
/// abertura e no mínimo que o arrasto da borda aceita.
pub const LARGURA_PT: u32 = 360;
pub const ALTURA_PT: u32 = 640;
pub const LARGURA_MINIMA_PT: u32 = 240;
pub const ALTURA_MINIMA_PT: u32 = 320;

impl Tela {
    /// A tela de uma área de conteúdo de `largura_pt × altura_pt` pontos.
    pub fn da_janela(
        largura_pt: f64,
        altura_pt: f64,
        escala: f64,
        periodo_ns: i64,
        escura: bool,
    ) -> Tela {
        Tela {
            largura_px: (largura_pt * escala).round() as u32,
            altura_px: (altura_pt * escala).round() as u32,
            densidade_dpi: densidade_para_escala(escala),
            periodo_ns,
            escura,
        }
    }
}

/// Uma janela do app por cima da de baixo, que ocupa a área de conteúdo: a camada em que ela
/// desenha, onde fica o canto dela e o tamanho, em pixels, e quanto o que está abaixo dela escurece,
/// de 0 a 1.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct CamadaFilha {
    pub camada: u64,
    pub x: i32,
    pub y: i32,
    pub largura: u32,
    pub altura: u32,
    pub escurecer: f32,
}

/// Como o processo mostra a janela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// Sem janela: buffers em memória comum, para os testes.
    SemJanela,
    /// Janela nativa, que vem para a frente e toma o foco ao mostrar o primeiro quadro.
    Janela,
    /// Janela nativa de teste: aberta atrás das outras, sem tomar o foco nem ícone no Dock.
    JanelaDeTeste,
}

impl Modo {
    pub fn de_numero(numero: i32) -> Option<Modo> {
        match numero {
            0 => Some(Modo::SemJanela),
            1 => Some(Modo::Janela),
            2 => Some(Modo::JanelaDeTeste),
            _ => None,
        }
    }
}

/// A memória de um buffer de superfície: RGBA de 8 bits por canal, alfa pré-multiplicado, linhas
/// de `linha_bytes`.
pub trait Memoria: Any + Send + Sync {
    /// Abre a memória para a CPU escrever; o endereço vale até `fechar_escrita`.
    fn abrir_escrita(&self) -> *mut u8;
    fn fechar_escrita(&self);
    fn linha_bytes(&self) -> usize;
    /// Se o sistema ainda está lendo o buffer para mostrá-lo.
    fn em_uso(&self) -> bool;
    /// Copia as linhas de `largura × 4` bytes para `destino`, contíguas.
    fn copiar(&self, largura: u32, altura: u32, destino: &mut [u8]);
}

/// As teclas modificadoras apertadas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modificadoras {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub comando: bool,
    pub caps_lock: bool,
}

impl Modificadoras {
    /// O estado delas com os bits de `KeyEvent.META_*`.
    pub fn do_android(self) -> i32 {
        [
            (self.shift, AMETA_SHIFT_ON | AMETA_SHIFT_LEFT_ON),
            (self.ctrl, AMETA_CTRL_ON | AMETA_CTRL_LEFT_ON),
            (self.alt, AMETA_ALT_ON | AMETA_ALT_LEFT_ON),
            (self.comando, AMETA_META_ON | AMETA_META_LEFT_ON),
            (self.caps_lock, AMETA_CAPS_LOCK_ON),
        ]
        .into_iter()
        .filter_map(|(apertada, bits)| apertada.then_some(bits))
        .fold(0, |soma, bits| soma | bits)
    }
}

/// O que uma tecla apertada é para o app: tecla, se ela não produz texto ou faz parte de um atalho
/// (com Ctrl ou Comando), ou texto, que quem compõe é o sistema. `caractere` é o que a tecla dá no
/// layout em uso, sem contar as modificadoras.
pub fn tecla_do_app(
    codigo_do_macos: u16,
    caractere: Option<char>,
    modificadoras: Modificadoras,
) -> Option<i32> {
    tecla_sem_texto(codigo_do_macos).or_else(|| {
        (modificadoras.ctrl || modificadoras.comando)
            .then(|| caractere.and_then(tecla_do_caractere))
            .flatten()
    })
}

/// Quanto o conteúdo anda, em pontos, por linha da roda de um mouse. O sistema já acelera a roda: um
/// giro lento dá uma fração de linha, e um rápido, várias.
pub const PONTOS_POR_LINHA: f64 = 40.0;

/// Uma entrada feita pelo próprio processo, para os testes: segue o caminho da entrada do sistema
/// a partir da janela, sem passar pelo sistema. As posições são em pontos da tela do hospedeiro, a
/// partir do canto superior esquerdo da área de conteúdo.
#[derive(Clone, Debug, PartialEq)]
pub enum EntradaSintetica {
    Botao {
        acao: AcaoDoBotao,
        x_pt: f64,
        y_pt: f64,
    },
    /// A roda do mouse ou o trackpad na posição, com quanto o conteúdo anda para a direita e para
    /// baixo: em pontos, no trackpad, e em linhas, na roda.
    Rolagem {
        x_pt: f64,
        y_pt: f64,
        direita: f64,
        baixo: f64,
        trackpad: bool,
    },
    Foco(bool),
    /// A borda da janela arrastada até a área de conteúdo ter este tamanho.
    Tamanho {
        largura_pt: f64,
        altura_pt: f64,
    },
    /// A janela levada a uma tela com outra escala ou, antes de ela abrir, a tela anunciada ao app
    /// com outra escala que a da tela em que a janela vai abrir.
    Escala(f64),
    /// O monitor em que a janela vai abrir passado a outra escala: ela é anunciada e abre nela.
    EscalaDoMonitor(f64),
    /// O sistema passado à aparência escura ou à clara, ou a anunciada ao app antes de a janela abrir.
    /// Só vale para a janela de teste: a do usuário segue a do sistema.
    Escura(bool),
    /// Uma tecla do teclado apertada ou solta: o código virtual do macOS, o texto que ela dá com e
    /// sem as modificadoras, e as modificadoras. Sem texto, ele é o que o layout em uso dá, na
    /// implementação que tem layout.
    Tecla {
        apertada: bool,
        codigo_do_macos: u16,
        texto: String,
        sem_modificadoras: String,
        modificadoras: Modificadoras,
    },
    /// As teclas modificadoras que ficam apertadas depois de uma delas mudar.
    Modificadoras(Modificadoras),
    /// Texto pronto, como o que vem do painel de emoji ou do ditado do sistema.
    Texto(String),
    /// Um texto que outro app copiou, na área de transferência dos testes.
    Copiado(String),
    /// A janela toda coberta por outras, ou minimizada, ou de volta à vista.
    Coberta(bool),
    /// O botão de fechar da janela.
    FecharJanela,
    /// Sair do app (Cmd+Q).
    Sair,
    /// O sistema manda sair: o fim da sessão do usuário, o desligamento ou o Encerrar do Dock.
    FimDaSessao,
    /// O usuário abriu o app de novo, pelo Finder ou pelo Dock, com este processo ainda vivo.
    Reabrir,
    /// A thread principal para de vez, e com ela o motor das páginas.
    PrincipalParada,
}

/// O que roda uma vez na thread principal do processo.
pub type Tarefa = Box<dyn FnOnce() + Send>;

/// O que cada sistema implementa. A implementação recebe, ao ser criada, a fila em que põe os
/// eventos da janela.
pub trait Implementacao: Send + Sync {
    /// A tela do app na abertura; as mudanças vão para a fila de eventos.
    fn tela(&self) -> Tela;
    /// A cor, em ARGB, do que a área de conteúdo mostra onde ainda não há quadro.
    fn definir_fundo(&self, argb: u32);
    /// Abre a janela com o título e o ícone (PNG); ela aparece com o primeiro quadro.
    fn abrir_janela(&self, titulo: &str, icone_png: Option<&[u8]>);
    /// Título, ícone, tamanho e visibilidade da janela, lidos dela.
    fn descrever_janela(&self) -> String;
    /// O que a área de conteúdo mostra agora, com o fundo onde não há quadro.
    fn fotografar(&self) -> Imagem;
    fn nova_memoria(&self, largura: u32, altura: u32) -> io::Result<Arc<dyn Memoria>>;
    /// A camada da janela de baixo e as das janelas por cima dela, na ordem; uma que não está na
    /// lista sai da tela.
    fn arrumar(&self, base: Option<u64>, filhas: &[CamadaFilha]);
    /// Mostra o buffer na camada, no lugar do anterior, a partir do canto superior esquerdo e sem
    /// esticar, na densidade em que ele foi desenhado. O de uma camada que saiu da tela se perde.
    /// A implementação segura `memoria` até outro buffer tomar o lugar dele na camada, ou a camada
    /// sair da tela: enquanto alguém a segura, ela não é reescrita.
    fn mostrar(
        &self,
        camada: u64,
        memoria: Arc<dyn Memoria>,
        tamanho: (u32, u32),
        densidade_dpi: u32,
    );
    /// A área de transferência em que o app copia e de onde ele cola. A dos testes nunca é a do
    /// usuário.
    fn area_de_transferencia(&self) -> &dyn AreaDeTransferencia;
    /// Põe a página no lugar, atrás da janela dona dela; sem lugar, ela deixa de existir. O quadro dela
    /// vem por `mostrar`, com o identificador da página, e fica guardado enquanto ela existe.
    fn arrumar_pagina(&self, pagina: u64, lugar: Option<LugarDaPagina>);
    /// Roda a tarefa na thread principal do processo, sem esperar.
    fn na_principal(&self, tarefa: Tarefa) -> io::Result<()>;
    /// Passa o laço da thread principal a quem precisa dele: o laço em curso para, `laco` roda no
    /// lugar, na thread principal, e quando volta o do hospedeiro continua.
    fn trocar_laco(&self, laco: Tarefa) -> io::Result<()>;
    /// Tira da vista a janela e o app, sem esperar. Nada mais aparece.
    fn sumir(&self);
    /// Atende o que o sistema já mandou ao processo, por pouco tempo: a thread principal pode não
    /// responder.
    fn atender_o_que_chegou(&self);
    /// Entrega à janela uma entrada feita pelo processo, sem esperar o efeito.
    fn sintetizar(&self, entrada: EntradaSintetica);
    /// O laço da thread principal do processo; não volta.
    fn executar(&self) -> !;
}

/// A área de transferência do sistema, só com texto. O macOS avisa o usuário quando um app lê o
/// conteúdo sem ele pedir: só `ler` lê, e só o chama quem cola.
pub trait AreaDeTransferencia {
    /// Um número que muda a cada conteúdo novo, posto por este processo ou por outro.
    fn geracao(&self) -> i64;
    /// Se o conteúdo tem texto, sem lê-lo.
    fn tem_texto(&self) -> bool;
    fn ler(&self) -> Option<String>;
    /// Troca o conteúdo, ou o apaga, e devolve a geração do novo.
    fn escrever(&self, texto: Option<&str>) -> i64;
}

/// Uma cor ARGB do Android como um pixel dos buffers e das imagens daqui.
fn em_rgba(argb: u32) -> [u8; 4] {
    argb.rotate_left(8).to_be_bytes()
}

/// Uma imagem em RGBA de 8 bits por canal, com linhas contíguas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imagem {
    pub largura: u32,
    pub altura: u32,
    pub pixels: Vec<u8>,
}

struct QuadroEntregue {
    memoria: Arc<dyn Memoria>,
    largura: u32,
    altura: u32,
}

pub struct Hospedeiro {
    implementacao: Box<dyn Implementacao>,
    eventos: Arc<FilaDeEventos>,
    /// A tela que o app vê: muda quando a thread de interface lê o evento de tamanho.
    tela: Mutex<Tela>,
    aberta: AtomicBool,
    quadros: AtomicU64,
    /// O último quadro da janela de baixo.
    ultimo: Mutex<Option<QuadroEntregue>>,
    base: Mutex<Option<u64>>,
    /// As camadas com superfície: cada uma tem uma por vez.
    com_superficie: Mutex<HashSet<u64>>,
    /// O último endereço mandado ao navegador; num teste sem navegador, ele não sai daqui.
    ultimo_endereco: Mutex<Option<String>>,
    /// O usuário não abriu esta janela: é a de um teste.
    de_teste: bool,
}

static HOSPEDEIRO: OnceLock<Hospedeiro> = OnceLock::new();

/// Inicia o hospedeiro do processo, na thread principal, antes da VM.
///
/// # Safety
/// Uma vez, antes da segunda thread do processo: com janela, troca a zona de alocação dele.
pub unsafe fn iniciar(modo: Modo) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    if modo != Modo::SemJanela {
        // SAFETY: pelo contrato da função.
        unsafe { crate::zona_de_alocacao::instalar() };
    }
    let eventos = Arc::new(FilaDeEventos::nova()?);
    let implementacao: Box<dyn Implementacao> = match modo {
        Modo::SemJanela => Box::new(sem_janela::SemJanela::nova(Arc::clone(&eventos))),
        #[cfg(target_os = "macos")]
        Modo::Janela | Modo::JanelaDeTeste => Box::new(macos::Macos::nova(
            modo == Modo::JanelaDeTeste,
            Arc::clone(&eventos),
        )?),
        #[cfg(not(target_os = "macos"))]
        Modo::Janela | Modo::JanelaDeTeste => {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "janela nativa só no macOS nesta versão do Runtime",
            ));
        }
    };
    fechamento::ouvir_sinais(Arc::clone(&eventos))?;
    fontes::comecar(fachada::do_processo())?;
    HOSPEDEIRO
        .set(Hospedeiro::novo(
            implementacao,
            eventos,
            modo != Modo::Janela,
        ))
        .map_err(|_| io::Error::new(io::ErrorKind::AlreadyExists, "hospedeiro já iniciado"))
}

/// O hospedeiro do processo, se o executável do processo do app o iniciou.
pub fn do_processo() -> Option<&'static Hospedeiro> {
    HOSPEDEIRO.get()
}

impl Hospedeiro {
    fn novo(
        implementacao: Box<dyn Implementacao>,
        eventos: Arc<FilaDeEventos>,
        de_teste: bool,
    ) -> Hospedeiro {
        Hospedeiro {
            tela: Mutex::new(implementacao.tela()),
            implementacao,
            eventos,
            aberta: AtomicBool::new(false),
            quadros: AtomicU64::new(0),
            ultimo: Mutex::new(None),
            base: Mutex::new(None),
            com_superficie: Mutex::new(HashSet::new()),
            ultimo_endereco: Mutex::new(None),
            de_teste,
        }
    }

    pub fn tela(&self) -> Tela {
        *self.tela.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn definir_fundo(&self, argb: u32) {
        self.implementacao.definir_fundo(argb);
    }

    pub fn abrir_janela(&self, titulo: &str, icone_png: Option<&[u8]>) {
        self.aberta.store(true, Ordering::Release);
        self.implementacao.abrir_janela(titulo, icone_png);
    }

    pub fn descrever_janela(&self) -> String {
        self.implementacao.descrever_janela()
    }

    /// O descritor pronto para leitura enquanto há evento da janela.
    pub fn descritor_dos_eventos(&self) -> i32 {
        self.eventos.descritor()
    }

    /// O que a janela recebeu do sistema, do mais antigo ao mais novo, para a thread de interface
    /// do app. Lido um tamanho, a tela do app passa a ser a dele.
    pub fn tirar_evento(&self) -> Option<Entrega> {
        let entrega = self.eventos.tirar();
        if let Some(Evento::Tamanho(tela)) = entrega.as_ref().map(|e| &e.evento) {
            *self.tela.lock().unwrap_or_else(|e| e.into_inner()) = *tela;
        }
        entrega
    }

    /// As janelas do app mudaram: a camada da de baixo, as das outras por cima dela e quem recebe a
    /// entrada, sempre da de baixo à de cima.
    pub fn arrumar(&self, base: Option<u64>, filhas: &[CamadaFilha], janelas: Vec<JanelaDoApp>) {
        *self.base.lock().unwrap_or_else(|e| e.into_inner()) = base;
        self.implementacao.arrumar(base, filhas);
        self.eventos.arrumar(janelas);
    }

    pub fn arrumar_pagina(&self, pagina: u64, lugar: Option<LugarDaPagina>) {
        self.implementacao.arrumar_pagina(pagina, lugar);
    }

    pub fn na_principal(&self, tarefa: Tarefa) -> io::Result<()> {
        self.implementacao.na_principal(tarefa)
    }

    pub fn trocar_laco(&self, laco: Tarefa) -> io::Result<()> {
        self.implementacao.trocar_laco(laco)
    }

    pub fn sumir(&self) {
        self.implementacao.sumir();
    }

    pub fn atender_o_que_chegou(&self) {
        self.implementacao.atender_o_que_chegou();
    }

    pub fn sintetizar(&self, entrada: EntradaSintetica) {
        let anunciada = matches!(
            entrada,
            EntradaSintetica::Escala(_)
                | EntradaSintetica::EscalaDoMonitor(_)
                | EntradaSintetica::Escura(_)
        ) && !self.aberta.load(Ordering::Acquire);
        self.implementacao.sintetizar(entrada);
        if anunciada {
            *self.tela.lock().unwrap_or_else(|e| e.into_inner()) = self.implementacao.tela();
        }
    }

    pub fn area_de_transferencia(&self) -> &dyn AreaDeTransferencia {
        self.implementacao.area_de_transferencia()
    }

    /// Abre o endereço no navegador do Mac, se ele é da web e o pedido vem de uma ação do usuário nesta
    /// janela. Num teste, só o guarda, a não ser que o teste tenha posto outro programa no lugar.
    pub fn abrir_endereco(&self, endereco: &str) -> Result<(), Recusa> {
        let conferido = navegador::conferir(endereco)?;
        self.eventos
            .usar_acao_do_usuario(PRAZO_DA_ACAO, agora_ns())?;
        if navegador::existe() || !self.de_teste {
            navegador::mandar(&conferido)?;
        }
        *self.endereco() = Some(conferido);
        Ok(())
    }

    pub fn ultimo_endereco(&self) -> Option<String> {
        self.endereco().clone()
    }

    fn endereco(&self) -> MutexGuard<'_, Option<String>> {
        self.ultimo_endereco
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn executar(&self) -> ! {
        self.implementacao.executar()
    }

    /// Quantos quadros foram entregues às janelas do app desde o início do processo.
    pub fn quadros_entregues(&self) -> u64 {
        self.quadros.load(Ordering::Acquire)
    }

    pub fn fotografar(&self) -> Imagem {
        self.implementacao.fotografar()
    }

    /// O último quadro entregue à janela de baixo; nulo se nenhum foi entregue.
    pub fn copiar_ultimo_quadro(&self) -> Option<Imagem> {
        loop {
            let antes = self.quadros_entregues();
            let (memoria, largura, altura) = {
                let ultimo = self.ultimo.lock().unwrap_or_else(|e| e.into_inner());
                let quadro = ultimo.as_ref()?;
                (Arc::clone(&quadro.memoria), quadro.largura, quadro.altura)
            };
            let mut pixels = vec![0; largura as usize * altura as usize * 4];
            memoria.copiar(largura, altura, &mut pixels);
            // O buffer não é reescrito enquanto esta cópia o segura; mas, se outro quadro foi
            // entregue enquanto isso, o último já não é ele.
            if self.quadros_entregues() == antes {
                return Some(Imagem {
                    largura,
                    altura,
                    pixels,
                });
            }
        }
    }

    /// A superfície de uma camada, com buffers de `largura × altura` pixels desenhados na densidade
    /// dada. A camada tem uma superfície por vez.
    pub fn criar_superficie(
        &'static self,
        camada: u64,
        largura: u32,
        altura: u32,
        densidade_dpi: u32,
    ) -> io::Result<Superficie> {
        if largura == 0 || altura == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("superfície de {largura}x{altura}"),
            ));
        }
        if !self.com_superficie().insert(camada) {
            return Err(io::Error::new(
                io::ErrorKind::ResourceBusy,
                "a camada já tem uma superfície",
            ));
        }
        Ok(Superficie {
            hospedeiro: self,
            camada,
            largura,
            altura,
            densidade_dpi,
            buffers: Vec::new(),
            entregas: 0,
            frente: None,
            tirado: None,
        })
    }

    fn com_superficie(&self) -> MutexGuard<'_, HashSet<u64>> {
        self.com_superficie
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    fn entregar(&self, superficie: &Superficie, memoria: Arc<dyn Memoria>) {
        let (largura, altura) = (superficie.largura, superficie.altura);
        if *self.base.lock().unwrap_or_else(|e| e.into_inner()) == Some(superficie.camada) {
            *self.ultimo.lock().unwrap_or_else(|e| e.into_inner()) = Some(QuadroEntregue {
                memoria: Arc::clone(&memoria),
                largura,
                altura,
            });
        }
        self.quadros.fetch_add(1, Ordering::AcqRel);
        self.implementacao.mostrar(
            superficie.camada,
            memoria,
            (largura, altura),
            superficie.densidade_dpi,
        );
    }
}

/// Quantos buffers uma superfície tem no máximo: um na janela, um sendo desenhado e um que o
/// sistema ainda pode estar lendo do quadro anterior.
pub const MAXIMO_DE_BUFFERS: usize = 3;

struct BufferDaSuperficie {
    memoria: Arc<dyn Memoria>,
    /// O número da entrega em que o buffer foi para a janela pela última vez; 0 se nunca foi.
    entregue_em: u64,
}

impl BufferDaSuperficie {
    fn livre(&self) -> bool {
        let so_da_superficie = Arc::strong_count(&self.memoria) == 1;
        // O que quem a segurava leu dela acontece antes de ela ser reescrita.
        fence(Ordering::Acquire);
        so_da_superficie && !self.memoria.em_uso()
    }
}

/// Um buffer tirado para desenho: a memória aberta para escrita, a idade do conteúdo (quantas
/// entregas atrás ele foi para a janela, 1 sendo a última; 0 se o conteúdo não vale nada) e quanto
/// tempo a superfície esperou o sistema soltar um buffer.
#[derive(Debug)]
pub struct BufferTirado {
    pub indice: usize,
    pub pixels: *mut u8,
    pub linha_bytes: usize,
    pub largura: u32,
    pub altura: u32,
    pub idade: u32,
    pub espera: Duration,
}

pub struct Superficie {
    hospedeiro: &'static Hospedeiro,
    camada: u64,
    largura: u32,
    altura: u32,
    densidade_dpi: u32,
    buffers: Vec<BufferDaSuperficie>,
    entregas: u64,
    frente: Option<usize>,
    tirado: Option<usize>,
}

impl Drop for Superficie {
    fn drop(&mut self) {
        if let Some(indice) = self.tirado {
            self.buffers[indice].memoria.fechar_escrita();
        }
        self.hospedeiro.com_superficie().remove(&self.camada);
    }
}

impl Superficie {
    pub fn largura(&self) -> u32 {
        self.largura
    }

    pub fn altura(&self) -> u32 {
        self.altura
    }

    /// Um buffer livre para desenhar: nem o último entregue, nem um que alguém ainda segura (a
    /// caminho da janela, ou na camada dela), nem um que o sistema ainda lê. Entre os livres, o de
    /// conteúdo mais recente, que pede menos redesenho. Sem nenhum livre e com menos de
    /// `MAXIMO_DE_BUFFERS`, um novo; com todos ocupados, espera até `prazo`.
    pub fn tirar(&mut self, prazo: Duration) -> io::Result<BufferTirado> {
        if self.tirado.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::ResourceBusy,
                "a superfície já tem um buffer tirado",
            ));
        }
        let inicio = Instant::now();
        let limite = inicio + prazo;
        let mut esperou = false;
        let indice = loop {
            let livre = (0..self.buffers.len())
                .filter(|&i| Some(i) != self.frente && self.buffers[i].livre())
                .max_by_key(|&i| self.buffers[i].entregue_em);
            if let Some(indice) = livre {
                break indice;
            }
            if self.buffers.len() < MAXIMO_DE_BUFFERS {
                let memoria = self
                    .hospedeiro
                    .implementacao
                    .nova_memoria(self.largura, self.altura)?;
                self.buffers.push(BufferDaSuperficie {
                    memoria,
                    entregue_em: 0,
                });
                break self.buffers.len() - 1;
            }
            if Instant::now() >= limite {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "nenhum buffer livre no prazo",
                ));
            }
            esperou = true;
            std::thread::sleep(Duration::from_millis(1));
        };
        let buffer = &self.buffers[indice];
        let idade = match buffer.entregue_em {
            0 => 0,
            entregue_em => (self.entregas - entregue_em + 1) as u32,
        };
        let pixels = buffer.memoria.abrir_escrita();
        self.tirado = Some(indice);
        Ok(BufferTirado {
            indice,
            pixels,
            linha_bytes: buffer.memoria.linha_bytes(),
            largura: self.largura,
            altura: self.altura,
            idade,
            espera: if esperou {
                inicio.elapsed()
            } else {
                Duration::ZERO
            },
        })
    }

    fn fechar_tirado(&mut self, indice: usize) -> io::Result<&BufferDaSuperficie> {
        if self.tirado != Some(indice) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("o buffer {indice} não está tirado"),
            ));
        }
        self.tirado = None;
        let buffer = &self.buffers[indice];
        buffer.memoria.fechar_escrita();
        Ok(buffer)
    }

    /// Entrega o buffer desenhado à janela, no lugar do anterior.
    pub fn entregar(&mut self, indice: usize) -> io::Result<()> {
        let memoria = Arc::clone(&self.fechar_tirado(indice)?.memoria);
        self.entregas += 1;
        self.buffers[indice].entregue_em = self.entregas;
        self.frente = Some(indice);
        self.hospedeiro.entregar(self, memoria);
        Ok(())
    }

    /// Devolve o buffer sem entregar. O que foi escrito nele fica, e a idade do conteúdo passa a 0.
    pub fn devolver(&mut self, indice: usize) -> io::Result<()> {
        self.fechar_tirado(indice)?;
        self.buffers[indice].entregue_em = 0;
        Ok(())
    }
}
