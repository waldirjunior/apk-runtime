// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A fila de eventos da janela (Degrau 1, D1.6; ADR 0014): o que a janela do hospedeiro recebe do
//! sistema, na ordem em que chegou, para a thread de interface do Android. Quem produz é a thread
//! da janela; quem consome observa o descritor da fila na fila de mensagens dela, como observaria o
//! canal de entrada do Android. O botão esquerdo do mouse vira toque aqui: o gesto começa no
//! aperto, acaba na soltura, e a perda do foco no meio o cancela, como cancela as teclas apertadas.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use super::Tela;
use super::janelas::{Entrega, JanelaDoApp, Roteador};
use super::teclas_do_macos::tecla_do_caractere;
use crate::fila::Fila;
use crate::mapa_de_teclas::{
    AMETA_ALT_ON, AMETA_CTRL_LEFT_ON, AMETA_CTRL_ON, AMETA_META_LEFT_ON, AMETA_META_ON,
    AMETA_SHIFT_LEFT_ON, AMETA_SHIFT_ON,
};
use crate::navegador::Recusa;
use crate::quadros::agora_ns;

/// O que o botão esquerdo do mouse fez.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcaoDoBotao {
    Aperta,
    Arrasta,
    Solta,
}

/// A ação do toque, com os valores de `MotionEvent.ACTION_*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcaoDoToque {
    Desce = 0,
    Sobe = 1,
    Move = 2,
    Cancela = 3,
    /// Um gesto que começou fora da janela do app avisada dele, e que é de outra.
    Fora = 4,
}

/// Um toque na área de conteúdo da janela: a posição em pixels, a partir do canto superior
/// esquerdo, o canto da janela do app que o recebe e os instantes do evento e do começo do gesto no
/// relógio monotônico.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Toque {
    pub acao: AcaoDoToque,
    pub x: f32,
    pub y: f32,
    pub origem_x: f32,
    pub origem_y: f32,
    pub instante_ns: i64,
    pub desceu_em_ns: i64,
}

/// Uma tecla que não produz texto: o código e as modificadoras do Android (`KEYCODE_*` e `META_*`),
/// quantas vezes ela já repetiu por continuar apertada, e os instantes no relógio monotônico. A
/// soltura cancelada é a da tecla que estava apertada quando a janela perdeu o foco.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tecla {
    pub desce: bool,
    pub cancelada: bool,
    pub codigo: i32,
    pub modificadoras: i32,
    /// Um atalho de edição com o Comando, que nas modificadoras aparece com o Ctrl.
    pub do_comando: bool,
    pub repeticao: i32,
    pub instante_ns: i64,
    pub desceu_em_ns: i64,
}

/// O deslocamento do conteúdo pedido por uma roda de mouse ou por um trackpad, em pixels. A inércia
/// do trackpad é do sistema, que continua a mandar rolagens depois de os dedos saírem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rolagem {
    pub x: f32,
    pub y: f32,
    pub origem_x: f32,
    pub origem_y: f32,
    pub direita_px: i32,
    pub baixo_px: i32,
    /// As modificadoras do Android, sem o Shift: o sistema já trocou o eixo da roda por ele.
    pub modificadoras: i32,
    pub instante_ns: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Evento {
    Toque(Toque),
    Rolagem(Rolagem),
    /// A janela ganhou ou perdeu o foco do teclado.
    Foco(bool),
    /// A área de conteúdo mudou de tamanho ou de escala, ou a aparência do sistema mudou: a tela que o
    /// app passa a ver.
    Tamanho(Tela),
    Tecla(Tecla),
    /// O texto que o teclado produziu, já composto (a letra com o acento).
    Texto(String),
    /// O sistema ou o usuário pediu o fim do app.
    Fechar,
}

#[derive(Default)]
struct Estado {
    eventos: VecDeque<Evento>,
    /// O que já saiu dos eventos com a janela do app a que vai.
    entregas: VecDeque<Entrega>,
    roteador: Roteador,
    /// O último toque do gesto em curso; nulo com o botão solto ou com o gesto cancelado.
    gesto: Option<Toque>,
    /// As teclas que o app recebeu apertadas, pela posição no teclado, com o último evento de cada
    /// uma. A soltura é da posição: o que a tecla é para o app depende das modificadoras, que podem
    /// ter mudado desde a descida.
    apertadas: HashMap<u16, Apertada>,
    /// Se o Comando está apertado.
    comando: bool,
    foco: bool,
    /// Quando o usuário clicou ou digitou pela última vez, se isso ainda não abriu o navegador.
    acao_do_usuario_ns: Option<i64>,
    /// O que falta das rolagens para um pixel inteiro, para a direita e para baixo.
    resto_da_rolagem: (f64, f64),
    fechamento: Fechamento,
}

#[derive(Clone, Copy)]
struct Apertada {
    /// O último evento dela.
    tecla: Tecla,
    /// Se ela desceu ou repetiu com o Comando, que nem sempre está nas modificadoras do evento.
    com_comando: bool,
}

impl Estado {
    /// Tira das teclas apertadas as das posições escolhidas, na ordem em que desceram.
    fn tirar_apertadas(&mut self, escolher: impl Fn(u16) -> bool) -> Vec<Apertada> {
        let mut apertadas: Vec<Apertada> = self
            .apertadas
            .extract_if(|posicao, _| escolher(*posicao))
            .map(|(_, apertada)| apertada)
            .collect();
        apertadas.sort_by_key(|a| a.tecla.desceu_em_ns);
        apertadas
    }
}

/// O pedido de fim do app, que vale um só.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Fechamento {
    #[default]
    NaoPedido,
    Pedido,
    Lido,
}

pub struct FilaDeEventos {
    estado: Mutex<Estado>,
    /// Pronta enquanto a fila tem evento.
    aviso: Fila,
}

/// As teclas modificadoras que o app recebe: a posição no teclado (o código virtual do macOS), o bit
/// `META_*_ON` e o código do Android, o da esquerda.
const TECLAS_MODIFICADORAS: [(u16, i32, i32); 3] = [
    (0x38, AMETA_SHIFT_ON, KEYCODE_SHIFT_LEFT),
    (0x3b, AMETA_CTRL_ON, KEYCODE_CTRL_LEFT),
    (0x3a, AMETA_ALT_ON, KEYCODE_ALT_LEFT),
];
const KEYCODE_ALT_LEFT: i32 = 57;
const KEYCODE_SHIFT_LEFT: i32 = 59;
const KEYCODE_CTRL_LEFT: i32 = 113;

/// Copiar, recortar, colar e selecionar tudo, que no macOS são com o Comando e no Android com o
/// Ctrl: o app recebe os do Android. Devolve as modificadoras e se houve troca, que quem precisa
/// distinguir os dois, como uma página, também recebe.
fn atalho_de_edicao(codigo: i32, modificadoras: i32) -> (i32, bool) {
    const COMANDO: i32 = AMETA_META_ON | AMETA_META_LEFT_ON;
    if modificadoras & AMETA_META_ON == 0
        || modificadoras & AMETA_CTRL_ON != 0
        || !['a', 'c', 'v', 'x']
            .iter()
            .any(|letra| tecla_do_caractere(*letra) == Some(codigo))
    {
        return (modificadoras, false);
    }
    (
        modificadoras & !COMANDO | AMETA_CTRL_ON | AMETA_CTRL_LEFT_ON,
        true,
    )
}

impl FilaDeEventos {
    pub fn nova() -> io::Result<FilaDeEventos> {
        Ok(FilaDeEventos {
            estado: Mutex::new(Estado::default()),
            aviso: Fila::nova()?,
        })
    }

    /// O descritor que fica pronto para leitura enquanto a fila tem evento.
    pub fn descritor(&self) -> i32 {
        self.aviso.descritor()
    }

    fn estado(&self) -> MutexGuard<'_, Estado> {
        self.estado.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn por(&self, estado: &mut Estado, evento: Evento) {
        estado.eventos.push_back(evento);
        self.aviso.acordar().expect("aviso da fila de eventos");
    }

    /// O botão esquerdo do mouse na posição, em pixels da área de conteúdo. O arrasto e a soltura
    /// sem gesto em curso (o aperto foi fora da área, ou o gesto foi cancelado) não são toque.
    pub fn botao(&self, acao: AcaoDoBotao, x: f32, y: f32, instante_ns: i64) {
        let mut estado = self.estado();
        let (acao, desceu_em_ns) = match (acao, estado.gesto) {
            (AcaoDoBotao::Aperta, None) => (AcaoDoToque::Desce, instante_ns),
            (AcaoDoBotao::Arrasta, Some(gesto)) => (AcaoDoToque::Move, gesto.desceu_em_ns),
            (AcaoDoBotao::Solta, Some(gesto)) => (AcaoDoToque::Sobe, gesto.desceu_em_ns),
            (AcaoDoBotao::Aperta, Some(_)) | (_, None) => return,
        };
        let toque = Toque {
            acao,
            x,
            y,
            origem_x: 0.0,
            origem_y: 0.0,
            instante_ns,
            desceu_em_ns,
        };
        estado.gesto = (acao != AcaoDoToque::Sobe).then_some(toque);
        if acao == AcaoDoToque::Desce {
            estado.acao_do_usuario_ns = Some(instante_ns);
        }
        self.por(&mut estado, Evento::Toque(toque));
    }

    /// A roda ou o trackpad na posição, com o deslocamento em pixels. O app rola pixels inteiros: a
    /// fração espera a próxima rolagem, e nada se perde num movimento lento. Uma rolagem que a thread
    /// de interface ainda não leu acumula a nova.
    pub fn rolagem(
        &self,
        (x, y): (f32, f32),
        (direita, baixo): (f64, f64),
        modificadoras: i32,
        instante_ns: i64,
    ) {
        let mut estado = self.estado();
        let (resto_direita, resto_baixo) = estado.resto_da_rolagem;
        let (direita, baixo) = (resto_direita + direita, resto_baixo + baixo);
        estado.resto_da_rolagem = (direita.fract(), baixo.fract());
        let (direita_px, baixo_px) = (direita.trunc() as i32, baixo.trunc() as i32);
        if (direita_px, baixo_px) == (0, 0) {
            return;
        }
        let nova = Rolagem {
            x,
            y,
            origem_x: 0.0,
            origem_y: 0.0,
            direita_px,
            baixo_px,
            modificadoras: modificadoras & !(AMETA_SHIFT_ON | AMETA_SHIFT_LEFT_ON),
            instante_ns,
        };
        match estado.eventos.back_mut() {
            Some(Evento::Rolagem(ultima)) if ultima.modificadoras == nova.modificadoras => {
                *ultima = Rolagem {
                    direita_px: ultima.direita_px + direita_px,
                    baixo_px: ultima.baixo_px + baixo_px,
                    ..nova
                };
            }
            _ => self.por(&mut estado, Evento::Rolagem(nova)),
        }
    }

    /// Uma tecla que não produz texto apertada, ou que continua apertada e repete: a posição dela no
    /// teclado (o código virtual do macOS) e o código e as modificadoras do Android.
    pub fn tecla_apertada(&self, posicao: u16, codigo: i32, modificadoras: i32, instante_ns: i64) {
        let mut estado = self.estado();
        let com_comando = modificadoras & AMETA_META_ON != 0;
        estado.comando = com_comando;
        estado.acao_do_usuario_ns = Some(instante_ns);
        let (modificadoras, do_comando) = atalho_de_edicao(codigo, modificadoras);
        let anterior = estado.apertadas.get(&posicao).map(|a| a.tecla);
        let tecla = Tecla {
            desce: true,
            cancelada: false,
            codigo,
            modificadoras,
            do_comando,
            repeticao: anterior.map_or(0, |t| t.repeticao + 1),
            instante_ns,
            desceu_em_ns: anterior.map_or(instante_ns, |t| t.desceu_em_ns),
        };
        estado
            .apertadas
            .insert(posicao, Apertada { tecla, com_comando });
        self.por(&mut estado, Evento::Tecla(tecla));
    }

    /// Uma tecla solta. A que produziu texto, ou que já foi cancelada, não chegou apertada ao app, e
    /// a soltura dela não é evento.
    pub fn tecla_solta(&self, posicao: u16, modificadoras: i32, instante_ns: i64) {
        let mut estado = self.estado();
        if let Some(apertada) = estado.apertadas.remove(&posicao) {
            self.soltar(&mut estado, apertada.tecla, modificadoras, instante_ns);
        }
    }

    fn soltar(&self, estado: &mut Estado, apertada: Tecla, modificadoras: i32, instante_ns: i64) {
        let (modificadoras, do_comando) = atalho_de_edicao(apertada.codigo, modificadoras);
        self.por(
            estado,
            Evento::Tecla(Tecla {
                desce: false,
                modificadoras,
                do_comando,
                repeticao: 0,
                instante_ns,
                ..apertada
            }),
        );
    }

    /// As modificadoras mudaram, e estas são as que ficaram apertadas. O Shift, o Ctrl e o Alt chegam ao
    /// app também como teclas: é pela do Shift que um campo de texto do Android sabe que as setas
    /// selecionam. O Comando é do sistema. O macOS não avisa a soltura das outras teclas com o Comando
    /// apertado: quando ele sobe, nenhuma delas fica apertada para o app. A que desceu ou repetiu com
    /// ele é solta; a que desceu sem ele pode continuar apertada, e a soltura dela vai cancelada, para
    /// o app não a tomar por um clique. A que continuar apertada volta a descer na próxima repetição.
    pub fn modificadoras(&self, modificadoras: i32, instante_ns: i64) {
        let mut estado = self.estado();
        let comando = modificadoras & AMETA_META_ON != 0;
        if std::mem::replace(&mut estado.comando, comando) && !comando {
            let modificadora = |posicao| TECLAS_MODIFICADORAS.iter().any(|(p, ..)| *p == posicao);
            for apertada in estado.tirar_apertadas(|posicao| !modificadora(posicao)) {
                let solta = Tecla {
                    cancelada: !apertada.com_comando,
                    ..apertada.tecla
                };
                self.soltar(&mut estado, solta, modificadoras, instante_ns);
            }
        }
        for (posicao, bit, codigo) in TECLAS_MODIFICADORAS {
            let apertada = modificadoras & bit != 0;
            if !apertada && let Some(solta) = estado.apertadas.remove(&posicao) {
                self.soltar(&mut estado, solta.tecla, modificadoras, instante_ns);
            } else if apertada && !estado.apertadas.contains_key(&posicao) {
                let tecla = Tecla {
                    desce: true,
                    cancelada: false,
                    codigo,
                    modificadoras,
                    do_comando: false,
                    repeticao: 0,
                    instante_ns,
                    desceu_em_ns: instante_ns,
                };
                estado.apertadas.insert(
                    posicao,
                    Apertada {
                        tecla,
                        com_comando: comando,
                    },
                );
                self.por(&mut estado, Evento::Tecla(tecla));
            }
        }
    }

    pub fn texto(&self, texto: String, instante_ns: i64) {
        let mut estado = self.estado();
        estado.acao_do_usuario_ns = Some(instante_ns);
        self.por(&mut estado, Evento::Texto(texto));
    }

    /// Gasta a última ação do usuário para abrir um endereço: a janela tem o foco, e ele clicou ou
    /// digitou nela há menos de `prazo`, sem que isso já tenha aberto outro.
    pub fn usar_acao_do_usuario(&self, prazo: Duration, agora_ns: i64) -> Result<(), Recusa> {
        let mut estado = self.estado();
        if !estado.foco {
            return Err(Recusa::ForaDaFrente);
        }
        match estado.acao_do_usuario_ns.take() {
            Some(quando) if i128::from(agora_ns - quando) < prazo.as_nanos() as i128 => Ok(()),
            _ => Err(Recusa::SemAcaoDoUsuario),
        }
    }

    /// O foco do teclado mudou. Perder o foco com o botão apertado cancela o gesto, onde ele estava,
    /// e com teclas apertadas, as teclas.
    pub fn foco(&self, foco: bool, instante_ns: i64) {
        let mut estado = self.estado();
        if estado.foco == foco {
            return;
        }
        estado.foco = foco;
        if !foco && let Some(gesto) = estado.gesto.take() {
            self.por(
                &mut estado,
                Evento::Toque(Toque {
                    acao: AcaoDoToque::Cancela,
                    instante_ns,
                    ..gesto
                }),
            );
        }
        if !foco {
            for apertada in estado.tirar_apertadas(|_| true) {
                self.por(
                    &mut estado,
                    Evento::Tecla(Tecla {
                        desce: false,
                        cancelada: true,
                        repeticao: 0,
                        instante_ns,
                        ..apertada.tecla
                    }),
                );
            }
        }
        self.por(&mut estado, Evento::Foco(foco));
    }

    /// A área de conteúdo mudou. Um tamanho que a thread de interface ainda não leu dá lugar ao
    /// novo: num arrasto da borda, o app só vê os tamanhos que consegue acompanhar, e sempre o
    /// último.
    pub fn tamanho(&self, tela: Tela) {
        let mut estado = self.estado();
        match estado.eventos.back_mut() {
            Some(Evento::Tamanho(ultimo)) => *ultimo = tela,
            _ => self.por(&mut estado, Evento::Tamanho(tela)),
        }
    }

    /// O pedido de fim do app; falso se ele já foi pedido.
    pub fn fechar(&self) -> bool {
        let mut estado = self.estado();
        if estado.fechamento != Fechamento::NaoPedido {
            return false;
        }
        estado.fechamento = Fechamento::Pedido;
        self.por(&mut estado, Evento::Fechar);
        true
    }

    /// Se a thread de interface já leu o pedido de fim do app.
    pub fn fechamento_lido(&self) -> bool {
        self.estado().fechamento == Fechamento::Lido
    }

    /// As janelas do app mudaram; o que muda com elas (o foco, o gesto da que saiu) vai na frente dos
    /// eventos ainda não lidos.
    pub fn arrumar(&self, janelas: Vec<JanelaDoApp>) {
        let mut estado = self.estado();
        let entregas = estado.roteador.arrumar(janelas, agora_ns());
        if !entregas.is_empty() {
            estado.entregas.extend(entregas);
            self.aviso.acordar().expect("aviso da fila de eventos");
        }
    }

    /// O evento mais antigo da fila, com a janela do app a que vai, ou nulo sem nenhum.
    pub fn tirar(&self) -> Option<Entrega> {
        let mut estado = self.estado();
        while estado.entregas.is_empty() {
            let Some(evento) = estado.eventos.pop_front() else {
                break;
            };
            if evento == Evento::Fechar {
                estado.fechamento = Fechamento::Lido;
            }
            let entregas = estado.roteador.entregar(evento);
            estado.entregas.extend(entregas);
        }
        let entrega = estado.entregas.pop_front();
        if estado.entregas.is_empty() && estado.eventos.is_empty() {
            self.aviso.esperar(0).expect("aviso da fila de eventos");
        }
        entrega
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::fila::ENTRADA;

    /// Uma fila com a janela da Activity, que ocupa a tela toda.
    fn fila_com_janela() -> FilaDeEventos {
        let fila = FilaDeEventos::nova().unwrap();
        fila.arrumar(vec![JanelaDoApp::da_tela(1, 720, 1280)]);
        fila
    }

    fn todos(fila: &FilaDeEventos) -> Vec<Evento> {
        std::iter::from_fn(|| fila.tirar())
            .map(|entrega| entrega.evento)
            .collect()
    }

    fn toque(acao: AcaoDoToque, x: f32, y: f32, instante_ns: i64, desceu_em_ns: i64) -> Evento {
        Evento::Toque(Toque {
            acao,
            x,
            y,
            origem_x: 0.0,
            origem_y: 0.0,
            instante_ns,
            desceu_em_ns,
        })
    }

    #[test]
    fn uma_acao_do_usuario_vale_uma_vez_com_a_janela_em_foco_e_no_prazo() {
        let fila = fila_com_janela();
        let prazo = Duration::from_nanos(100);
        let usar = |agora| fila.usar_acao_do_usuario(prazo, agora);
        fila.botao(AcaoDoBotao::Aperta, 1.0, 1.0, 1000);
        assert_eq!(usar(1001), Err(Recusa::ForaDaFrente));
        fila.foco(true, 1002);
        assert_eq!(usar(1099), Ok(()));
        assert_eq!(usar(1099), Err(Recusa::SemAcaoDoUsuario));
        // A soltura do botão não é outra ação.
        fila.botao(AcaoDoBotao::Solta, 1.0, 1.0, 1100);
        assert_eq!(usar(1101), Err(Recusa::SemAcaoDoUsuario));
        fila.tecla_apertada(0x24, 66, 0, 2000);
        assert_eq!(usar(2099), Ok(()));
        fila.texto("a".to_owned(), 3000);
        assert_eq!(usar(3100), Err(Recusa::SemAcaoDoUsuario));
        fila.rolagem((1.0, 1.0), (0.0, 9.0), 0, 4000);
        assert_eq!(usar(4001), Err(Recusa::SemAcaoDoUsuario));
    }

    #[test]
    fn o_clique_com_arrasto_vira_um_gesto_com_o_mesmo_comeco() {
        let fila = fila_com_janela();
        fila.botao(AcaoDoBotao::Aperta, 10.0, 20.0, 100);
        fila.botao(AcaoDoBotao::Arrasta, 11.0, 21.0, 200);
        fila.botao(AcaoDoBotao::Solta, 12.0, 22.0, 300);
        assert_eq!(
            todos(&fila),
            [
                toque(AcaoDoToque::Desce, 10.0, 20.0, 100, 100),
                toque(AcaoDoToque::Move, 11.0, 21.0, 200, 100),
                toque(AcaoDoToque::Sobe, 12.0, 22.0, 300, 100),
            ]
        );
    }

    #[test]
    fn perder_o_foco_cancela_o_gesto_e_o_resto_dele_nao_e_toque() {
        let fila = fila_com_janela();
        fila.foco(true, 50);
        fila.botao(AcaoDoBotao::Aperta, 10.0, 20.0, 100);
        fila.botao(AcaoDoBotao::Arrasta, 11.0, 21.0, 200);
        fila.foco(false, 250);
        fila.botao(AcaoDoBotao::Arrasta, 12.0, 22.0, 300);
        fila.botao(AcaoDoBotao::Solta, 13.0, 23.0, 400);
        fila.botao(AcaoDoBotao::Aperta, 1.0, 2.0, 500);
        assert_eq!(
            todos(&fila),
            [
                Evento::Foco(true),
                toque(AcaoDoToque::Desce, 10.0, 20.0, 100, 100),
                toque(AcaoDoToque::Move, 11.0, 21.0, 200, 100),
                toque(AcaoDoToque::Cancela, 11.0, 21.0, 250, 100),
                Evento::Foco(false),
                toque(AcaoDoToque::Desce, 1.0, 2.0, 500, 500),
            ]
        );
    }

    #[test]
    fn soltura_e_arrasto_sem_aperto_nao_sao_toque_e_foco_repetido_nao_e_evento() {
        let fila = fila_com_janela();
        fila.botao(AcaoDoBotao::Arrasta, 1.0, 1.0, 1);
        fila.botao(AcaoDoBotao::Solta, 1.0, 1.0, 2);
        fila.foco(false, 3);
        assert_eq!(todos(&fila), []);
        fila.foco(true, 4);
        fila.foco(true, 5);
        assert_eq!(todos(&fila), [Evento::Foco(true)]);
    }

    fn rolagem(y: f32, direita_px: i32, baixo_px: i32, instante_ns: i64) -> Evento {
        Evento::Rolagem(Rolagem {
            x: 1.0,
            y,
            origem_x: 0.0,
            origem_y: 0.0,
            direita_px,
            baixo_px,
            modificadoras: 0,
            instante_ns,
        })
    }

    #[test]
    fn a_fracao_de_pixel_espera_a_proxima_rolagem() {
        let fila = fila_com_janela();
        for i in 1..=4 {
            fila.rolagem((1.0, 2.0), (0.0, 0.25), 0, i);
        }
        assert_eq!(todos(&fila), [rolagem(2.0, 0, 1, 4)]);
        for i in 5..=9 {
            fila.rolagem((1.0, 2.0), (-0.5, 0.0), 0, i);
        }
        assert_eq!(todos(&fila), [rolagem(2.0, -2, 0, 8)]);
    }

    #[test]
    fn a_rolagem_nao_lida_acumula_a_nova_ate_outro_evento() {
        let fila = fila_com_janela();
        fila.rolagem((1.0, 2.0), (3.0, -10.0), 0, 1);
        fila.rolagem((1.0, 3.0), (0.0, -5.0), 0, 2);
        fila.botao(AcaoDoBotao::Aperta, 1.0, 3.0, 3);
        fila.rolagem((1.0, 3.0), (0.0, 7.0), 0, 4);
        assert_eq!(
            todos(&fila),
            [
                rolagem(3.0, 3, -15, 2),
                toque(AcaoDoToque::Desce, 1.0, 3.0, 3, 3),
                rolagem(3.0, 0, 7, 4),
            ]
        );
    }

    #[test]
    fn o_shift_da_roda_ja_foi_usado_pelo_sistema() {
        let fila = fila_com_janela();
        fila.rolagem((1.0, 2.0), (4.0, 0.0), AMETA_SHIFT_ON | AMETA_META_ON, 1);
        let Some(Evento::Rolagem(r)) = fila.tirar().map(|e| e.evento) else {
            panic!("sem rolagem");
        };
        assert_eq!(r.modificadoras, AMETA_META_ON);
    }

    fn tecla(desce: bool, codigo: i32, repeticao: i32, instante_ns: i64, desceu: i64) -> Tecla {
        Tecla {
            desce,
            cancelada: false,
            codigo,
            modificadoras: 0,
            do_comando: false,
            repeticao,
            instante_ns,
            desceu_em_ns: desceu,
        }
    }

    /// Posições no teclado, os códigos virtuais do macOS.
    const LETRA_A: u16 = 0x00;
    const LETRA_B: u16 = 0x0b;
    const BACKSPACE: u16 = 0x33;
    const ESQUERDA: u16 = 0x7b;

    #[test]
    fn o_comando_dos_atalhos_de_edicao_chega_como_ctrl() {
        const CTRL: i32 = AMETA_CTRL_ON | AMETA_CTRL_LEFT_ON;
        let fila = fila_com_janela();
        fila.foco(true, 1);
        let tecla = |codigo, modificadoras| {
            fila.tecla_apertada(LETRA_A, codigo, modificadoras, 2);
            fila.modificadoras(modificadoras, 3);
            fila.modificadoras(0, 4);
            fila.tecla_solta(LETRA_A, 0, 5);
            todos(&fila)
                .into_iter()
                .filter_map(|e| match e {
                    Evento::Tecla(t) if t.codigo == codigo => {
                        Some((t.desce, t.modificadoras, t.do_comando))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let comando = AMETA_META_ON | AMETA_META_LEFT_ON;
        // KEYCODE_A, KEYCODE_C, KEYCODE_V e KEYCODE_X.
        for codigo in [29, 31, 50, 52] {
            assert_eq!(
                tecla(codigo, comando),
                [(true, CTRL, true), (false, 0, false)]
            );
        }
        assert_eq!(
            tecla(52, comando | AMETA_SHIFT_ON),
            [(true, CTRL | AMETA_SHIFT_ON, true), (false, 0, false)]
        );
        assert_eq!(
            tecla(30, comando),
            [(true, comando, false), (false, 0, false)],
            "outra"
        );
        assert_eq!(
            tecla(31, comando | CTRL),
            [(true, comando | CTRL, false), (false, 0, false)],
            "já com o Ctrl"
        );
    }

    fn com(modificadoras: i32, tecla: Tecla) -> Tecla {
        Tecla {
            modificadoras,
            ..tecla
        }
    }

    #[test]
    fn quando_o_comando_sobe_solta_a_tecla_que_desceu_ou_repetiu_com_ele() {
        let fila = fila_com_janela();
        fila.foco(true, 1);
        fila.tecla_apertada(BACKSPACE, 67, 0, 10);
        fila.modificadoras(AMETA_META_ON, 20);
        fila.tecla_apertada(LETRA_B, 30, AMETA_META_ON, 30);
        fila.tecla_apertada(LETRA_A, 29, AMETA_META_ON, 35);
        fila.tecla_apertada(BACKSPACE, 67, AMETA_META_ON, 40);
        fila.modificadoras(0, 60);
        assert_eq!(
            todos(&fila)[1..],
            [
                Evento::Tecla(tecla(true, 67, 0, 10, 10)),
                Evento::Tecla(com(AMETA_META_ON, tecla(true, 30, 0, 30, 30))),
                Evento::Tecla(Tecla {
                    do_comando: true,
                    ..com(
                        AMETA_CTRL_ON | AMETA_CTRL_LEFT_ON,
                        tecla(true, 29, 0, 35, 35)
                    )
                }),
                Evento::Tecla(com(AMETA_META_ON, tecla(true, 67, 1, 40, 10))),
                Evento::Tecla(tecla(false, 67, 0, 60, 10)),
                Evento::Tecla(tecla(false, 30, 0, 60, 30)),
                Evento::Tecla(tecla(false, 29, 0, 60, 35)),
            ],
            "o atalho de edição, que o app recebe com o Ctrl, também"
        );
    }

    #[test]
    fn quando_o_comando_sobe_cancela_a_tecla_que_desceu_sem_ele() {
        let fila = fila_com_janela();
        fila.foco(true, 1);
        fila.tecla_apertada(ESQUERDA, 21, 0, 10);
        fila.modificadoras(AMETA_META_ON, 20);
        fila.modificadoras(0, 30);
        let cancelada = Tecla {
            cancelada: true,
            ..tecla(false, 21, 0, 30, 10)
        };
        assert_eq!(
            todos(&fila)[1..],
            [
                Evento::Tecla(tecla(true, 21, 0, 10, 10)),
                Evento::Tecla(cancelada),
            ]
        );
    }

    #[test]
    fn depois_de_o_comando_subir_a_soltura_de_verdade_e_ignorada_e_a_repeticao_desce_de_novo() {
        let fila = fila_com_janela();
        fila.foco(true, 1);
        fila.tecla_apertada(ESQUERDA, 21, 0, 10);
        fila.tecla_apertada(BACKSPACE, 67, 0, 11);
        fila.modificadoras(AMETA_META_ON, 20);
        fila.modificadoras(0, 30);
        todos(&fila);
        fila.tecla_solta(ESQUERDA, 0, 40);
        assert_eq!(todos(&fila), []);
        fila.tecla_apertada(BACKSPACE, 67, 0, 50);
        fila.tecla_solta(BACKSPACE, 0, 60);
        assert_eq!(
            todos(&fila),
            [
                Evento::Tecla(tecla(true, 67, 0, 50, 50)),
                Evento::Tecla(tecla(false, 67, 0, 60, 50)),
            ]
        );
    }

    #[test]
    fn o_shift_segue_apertado_quando_o_comando_sobe() {
        const COM_OS_DOIS: i32 = AMETA_META_ON | AMETA_SHIFT_ON;
        let fila = fila_com_janela();
        fila.foco(true, 1);
        fila.modificadoras(AMETA_SHIFT_ON, 10);
        fila.modificadoras(COM_OS_DOIS, 20);
        fila.tecla_apertada(LETRA_B, 30, COM_OS_DOIS, 30);
        fila.modificadoras(AMETA_SHIFT_ON, 40);
        fila.modificadoras(0, 50);
        assert_eq!(
            todos(&fila)[1..],
            [
                Evento::Tecla(com(
                    AMETA_SHIFT_ON,
                    tecla(true, KEYCODE_SHIFT_LEFT, 0, 10, 10)
                )),
                Evento::Tecla(com(COM_OS_DOIS, tecla(true, 30, 0, 30, 30))),
                Evento::Tecla(com(AMETA_SHIFT_ON, tecla(false, 30, 0, 40, 30))),
                Evento::Tecla(tecla(false, KEYCODE_SHIFT_LEFT, 0, 50, 10)),
            ]
        );
    }

    #[test]
    fn shift_ctrl_e_alt_chegam_como_teclas() {
        let fila = fila_com_janela();
        fila.foco(true, 1);
        for (bit, codigo) in [
            (AMETA_SHIFT_ON, KEYCODE_SHIFT_LEFT),
            (AMETA_CTRL_ON, KEYCODE_CTRL_LEFT),
            (AMETA_ALT_ON, KEYCODE_ALT_LEFT),
        ] {
            todos(&fila);
            fila.modificadoras(bit, 10);
            fila.modificadoras(bit, 20);
            fila.modificadoras(0, 30);
            assert_eq!(
                todos(&fila),
                [
                    Evento::Tecla(Tecla {
                        modificadoras: bit,
                        ..tecla(true, codigo, 0, 10, 10)
                    }),
                    Evento::Tecla(tecla(false, codigo, 0, 30, 10)),
                ]
            );
        }
        fila.modificadoras(AMETA_META_ON, 40);
        fila.modificadoras(0, 50);
        assert_eq!(todos(&fila), [], "o Comando é do sistema");
    }

    #[test]
    fn perder_o_foco_cancela_o_shift_apertado() {
        let fila = fila_com_janela();
        fila.foco(true, 1);
        fila.modificadoras(AMETA_SHIFT_ON, 10);
        fila.foco(false, 20);
        fila.modificadoras(0, 30);
        let recebidos = todos(&fila);
        let Evento::Tecla(solta) = &recebidos[2] else {
            panic!("{recebidos:?}");
        };
        assert_eq!(
            (solta.codigo, solta.desce, solta.cancelada),
            (KEYCODE_SHIFT_LEFT, false, true)
        );
        assert_eq!(
            recebidos.len(),
            4,
            "o foco, a tecla, o cancelamento e o foco"
        );
    }

    #[test]
    fn a_tecla_repete_e_a_soltura_so_vem_da_que_chegou_apertada() {
        let fila = fila_com_janela();
        fila.foco(true, 1);
        fila.tecla_apertada(BACKSPACE, 67, 0, 10);
        fila.tecla_apertada(BACKSPACE, 67, 0, 20);
        fila.tecla_solta(BACKSPACE, 0, 30);
        fila.texto("á".to_owned(), 0);
        fila.tecla_solta(LETRA_A, 0, 40);
        fila.tecla_solta(BACKSPACE, 0, 50);
        assert_eq!(
            todos(&fila)[1..],
            [
                Evento::Tecla(tecla(true, 67, 0, 10, 10)),
                Evento::Tecla(tecla(true, 67, 1, 20, 10)),
                Evento::Tecla(tecla(false, 67, 0, 30, 10)),
                Evento::Texto("á".to_owned()),
            ]
        );
    }

    #[test]
    fn perder_o_foco_cancela_as_teclas_apertadas() {
        let fila = fila_com_janela();
        fila.foco(true, 1);
        fila.tecla_apertada(ESQUERDA, 21, 0, 10);
        fila.foco(false, 20);
        fila.tecla_solta(ESQUERDA, 0, 30);
        let cancelada = Tecla {
            cancelada: true,
            ..tecla(false, 21, 0, 20, 10)
        };
        assert_eq!(
            todos(&fila)[1..],
            [
                Evento::Tecla(tecla(true, 21, 0, 10, 10)),
                Evento::Tecla(cancelada),
                Evento::Foco(false),
            ]
        );
    }

    #[test]
    fn o_tamanho_nao_lido_da_lugar_ao_novo_sem_trocar_a_ordem() {
        let tela = |largura_px| Tela {
            largura_px,
            altura_px: 1280,
            densidade_dpi: 320,
            periodo_ns: 1,
            escura: false,
        };
        let fila = fila_com_janela();
        fila.tamanho(tela(700));
        fila.tamanho(tela(800));
        fila.foco(true, 1);
        fila.tamanho(tela(900));
        fila.tamanho(tela(1000));
        assert_eq!(
            todos(&fila),
            [
                Evento::Tamanho(tela(800)),
                Evento::Foco(true),
                Evento::Tamanho(tela(1000)),
            ]
        );
    }

    #[test]
    fn o_descritor_fica_pronto_enquanto_ha_evento() {
        let fila = fila_com_janela();
        let mut observadora = Fila::nova().unwrap();
        observadora.observar(fila.descritor(), ENTRADA).unwrap();
        assert_eq!(observadora.esperar(0).unwrap(), []);
        fila.botao(AcaoDoBotao::Aperta, 0.0, 0.0, 1);
        fila.botao(AcaoDoBotao::Solta, 0.0, 0.0, 2);
        let pronta = [(fila.descritor(), ENTRADA)];
        assert_eq!(observadora.esperar(1000).unwrap(), pronta);
        fila.tirar().unwrap();
        assert_eq!(observadora.esperar(1000).unwrap(), pronta, "ainda tem um");
        fila.tirar().unwrap();
        assert_eq!(observadora.esperar(0).unwrap(), []);
        fila.foco(true, 3);
        assert_eq!(observadora.esperar(1000).unwrap(), pronta);
    }
}
