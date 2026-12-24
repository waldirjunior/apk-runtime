// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As janelas do app dentro da janela do hospedeiro (Degrau 1; ADR 0015): a da Activity, que ocupa a
//! área de conteúdo, e as que ela abre por cima (a alça do cursor, um menu, um diálogo). A sessão de
//! janelas do Runtime diz quais são, da de baixo à de cima, e onde estão; aqui se decide de quem é
//! cada toque e quem tem o foco do teclado, pelas regras do InputDispatcher do Android.

use super::eventos::{AcaoDoToque, Evento, Rolagem, Toque};

/// Um retângulo em pixels da área de conteúdo, com a direita e o fundo de fora.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Retangulo {
    pub esquerda: i32,
    pub topo: i32,
    pub direita: i32,
    pub fundo: i32,
}

impl Retangulo {
    pub fn contem(self, x: f32, y: f32) -> bool {
        x >= self.esquerda as f32
            && x < self.direita as f32
            && y >= self.topo as f32
            && y < self.fundo as f32
    }

    pub fn vazio(self) -> bool {
        self.esquerda >= self.direita || self.topo >= self.fundo
    }

    pub fn intersecao(self, outro: Retangulo) -> Retangulo {
        Retangulo {
            esquerda: self.esquerda.max(outro.esquerda),
            topo: self.topo.max(outro.topo),
            direita: self.direita.min(outro.direita),
            fundo: self.fundo.min(outro.fundo),
        }
    }

    /// O menor retângulo com os dois dentro; um vazio não conta.
    pub fn uniao(self, outro: Retangulo) -> Retangulo {
        if self.vazio() {
            return outro;
        }
        if outro.vazio() {
            return self;
        }
        Retangulo {
            esquerda: self.esquerda.min(outro.esquerda),
            topo: self.topo.min(outro.topo),
            direita: self.direita.max(outro.direita),
            fundo: self.fundo.max(outro.fundo),
        }
    }
}

/// Uma janela do app, como a entrada a vê.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JanelaDoApp {
    /// O canal de entrada dela.
    pub canal: u64,
    /// Onde ela está; o canto é a origem das coordenadas que ela recebe.
    pub area: Retangulo,
    /// Onde ela recebe toque.
    pub tocaveis: Vec<Retangulo>,
    /// Se ela toma também o toque fora dela, que não chega às de baixo.
    pub modal: bool,
    /// Se ela é avisada do toque que vai para outra janela, fora dela.
    pub avisada_de_fora: bool,
    pub focavel: bool,
}

impl JanelaDoApp {
    /// Se o que o ponteiro faz no ponto é dela, sem outra por cima.
    fn recebe(&self, x: f32, y: f32) -> bool {
        self.modal || self.tocaveis.iter().any(|r| r.contem(x, y))
    }
}

#[cfg(test)]
impl JanelaDoApp {
    /// A janela de uma Activity, do canto da área de conteúdo ao tamanho dado.
    pub fn da_tela(canal: u64, largura: i32, altura: i32) -> JanelaDoApp {
        let area = Retangulo {
            esquerda: 0,
            topo: 0,
            direita: largura,
            fundo: altura,
        };
        JanelaDoApp {
            canal,
            area,
            tocaveis: vec![area],
            modal: true,
            avisada_de_fora: false,
            focavel: true,
        }
    }
}

/// Um evento com a janela do app a que ele vai; nula no que não é de uma janela.
#[derive(Clone, Debug, PartialEq)]
pub struct Entrega {
    pub canal: Option<u64>,
    pub evento: Evento,
}

#[derive(Default)]
pub struct Roteador {
    /// Da de baixo à de cima.
    janelas: Vec<JanelaDoApp>,
    /// A janela que recebeu o começo do gesto em curso, e o último toque dele, com o canto dela.
    gesto: Option<(u64, Toque)>,
    com_foco: Option<u64>,
    hospedeiro_com_foco: bool,
}

impl Roteador {
    /// As janelas mudaram. A que saiu da tela, que pode só ter ficado invisível, tem o gesto em curso
    /// cancelado e perde o foco, que vai para a mais alta que o aceita.
    pub fn arrumar(&mut self, janelas: Vec<JanelaDoApp>, instante_ns: i64) -> Vec<Entrega> {
        self.janelas = janelas;
        let mut entregas = Vec::new();
        if let Some((canal, toque)) = self.gesto
            && self.janela(canal).is_none()
        {
            self.gesto = None;
            entregas.push(Entrega {
                canal: Some(canal),
                evento: Evento::Toque(Toque {
                    acao: AcaoDoToque::Cancela,
                    instante_ns,
                    ..toque
                }),
            });
        }
        entregas.extend(self.mudar_foco());
        entregas
    }

    fn janela(&self, canal: u64) -> Option<&JanelaDoApp> {
        self.janelas.iter().find(|j| j.canal == canal)
    }

    /// As entregas de um evento da janela do hospedeiro, na ordem.
    pub fn entregar(&mut self, evento: Evento) -> Vec<Entrega> {
        match evento {
            Evento::Toque(toque) => self.tocar(toque),
            Evento::Rolagem(rolagem) => self.rolar(rolagem),
            Evento::Foco(foco) => {
                self.hospedeiro_com_foco = foco;
                self.mudar_foco()
            }
            // A tecla de uma janela sem foco não é de ninguém.
            Evento::Tecla(_) => self
                .com_foco
                .map(|canal| Entrega {
                    canal: Some(canal),
                    evento,
                })
                .into_iter()
                .collect(),
            _ => vec![Entrega {
                canal: None,
                evento,
            }],
        }
    }

    fn mudar_foco(&mut self) -> Vec<Entrega> {
        let novo = self
            .hospedeiro_com_foco
            .then(|| self.janelas.iter().rev().find(|j| j.focavel))
            .flatten()
            .map(|j| j.canal);
        if novo == self.com_foco {
            return Vec::new();
        }
        let anterior = std::mem::replace(&mut self.com_foco, novo);
        [(anterior, false), (novo, true)]
            .into_iter()
            .filter_map(|(canal, foco)| {
                canal.map(|canal| Entrega {
                    canal: Some(canal),
                    evento: Evento::Foco(foco),
                })
            })
            .collect()
    }

    fn tocar(&mut self, toque: Toque) -> Vec<Entrega> {
        if toque.acao != AcaoDoToque::Desce {
            let Some((canal, _)) = self.gesto else {
                return Vec::new();
            };
            let acabou = matches!(toque.acao, AcaoDoToque::Sobe | AcaoDoToque::Cancela);
            let toque = self.na_janela(canal, toque);
            self.gesto = (!acabou).then_some((canal, toque));
            return vec![Entrega {
                canal: Some(canal),
                evento: Evento::Toque(toque),
            }];
        }
        let mut entregas = Vec::new();
        for janela in self.janelas.iter().rev() {
            if janela.recebe(toque.x, toque.y) {
                let toque = self.na_janela(janela.canal, toque);
                self.gesto = Some((janela.canal, toque));
                entregas.push(Entrega {
                    canal: Some(janela.canal),
                    evento: Evento::Toque(toque),
                });
                break;
            }
            if janela.avisada_de_fora {
                let fora = Toque {
                    acao: AcaoDoToque::Fora,
                    ..toque
                };
                entregas.push(Entrega {
                    canal: Some(janela.canal),
                    evento: Evento::Toque(self.na_janela(janela.canal, fora)),
                });
            }
        }
        entregas
    }

    /// A rolagem é da janela mais alta sob o ponteiro, com ou sem o foco, e não começa gesto.
    fn rolar(&self, rolagem: Rolagem) -> Vec<Entrega> {
        self.janelas
            .iter()
            .rev()
            .find(|j| j.recebe(rolagem.x, rolagem.y))
            .map(|janela| Entrega {
                canal: Some(janela.canal),
                evento: Evento::Rolagem(Rolagem {
                    origem_x: janela.area.esquerda as f32,
                    origem_y: janela.area.topo as f32,
                    ..rolagem
                }),
            })
            .into_iter()
            .collect()
    }

    /// O toque com a origem da janela, que ela soma para ter as coordenadas dela.
    fn na_janela(&self, canal: u64, toque: Toque) -> Toque {
        let area = self.janela(canal).map_or(Retangulo::default(), |j| j.area);
        Toque {
            origem_x: area.esquerda as f32,
            origem_y: area.topo as f32,
            ..toque
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const ATIVIDADE: u64 = 1;
    const POPUP: u64 = 2;

    fn retangulo(esquerda: i32, topo: i32, direita: i32, fundo: i32) -> Retangulo {
        Retangulo {
            esquerda,
            topo,
            direita,
            fundo,
        }
    }

    fn janela(canal: u64, area: Retangulo) -> JanelaDoApp {
        JanelaDoApp {
            canal,
            area,
            tocaveis: vec![area],
            modal: false,
            avisada_de_fora: false,
            focavel: true,
        }
    }

    fn atividade() -> JanelaDoApp {
        JanelaDoApp::da_tela(ATIVIDADE, 720, 1280)
    }

    fn popup() -> JanelaDoApp {
        JanelaDoApp {
            focavel: false,
            avisada_de_fora: true,
            ..janela(POPUP, retangulo(100, 200, 300, 400))
        }
    }

    fn toque(acao: AcaoDoToque, x: f32, y: f32) -> Evento {
        Evento::Toque(Toque {
            acao,
            x,
            y,
            origem_x: 0.0,
            origem_y: 0.0,
            instante_ns: 1,
            desceu_em_ns: 1,
        })
    }

    /// O canal, a ação e a origem de cada toque entregue.
    fn toques(entregas: Vec<Entrega>) -> Vec<(u64, AcaoDoToque, f32, f32)> {
        entregas
            .into_iter()
            .map(|e| match e.evento {
                Evento::Toque(t) => (e.canal.unwrap(), t.acao, t.origem_x, t.origem_y),
                outro => panic!("{outro:?}"),
            })
            .collect()
    }

    fn focos(entregas: Vec<Entrega>) -> Vec<(u64, bool)> {
        entregas
            .into_iter()
            .map(|e| match e.evento {
                Evento::Foco(foco) => (e.canal.unwrap(), foco),
                outro => panic!("{outro:?}"),
            })
            .collect()
    }

    #[test]
    fn o_gesto_e_da_janela_mais_alta_sob_o_comeco_dele() {
        let mut roteador = Roteador::default();
        roteador.arrumar(vec![atividade(), popup()], 1);
        let mut entregar = |acao, x, y| toques(roteador.entregar(toque(acao, x, y)));
        assert_eq!(
            entregar(AcaoDoToque::Desce, 150.0, 250.0),
            [(POPUP, AcaoDoToque::Desce, 100.0, 200.0)]
        );
        assert_eq!(
            entregar(AcaoDoToque::Move, 700.0, 1000.0),
            [(POPUP, AcaoDoToque::Move, 100.0, 200.0)],
            "o arrasto para fora continua dela"
        );
        assert_eq!(
            entregar(AcaoDoToque::Sobe, 700.0, 1000.0),
            [(POPUP, AcaoDoToque::Sobe, 100.0, 200.0)]
        );
        assert_eq!(entregar(AcaoDoToque::Move, 1.0, 1.0), [], "sem gesto");
    }

    #[test]
    fn o_toque_fora_avisa_a_de_cima_e_vai_para_a_de_baixo() {
        let mut roteador = Roteador::default();
        roteador.arrumar(vec![atividade(), popup()], 1);
        assert_eq!(
            toques(roteador.entregar(toque(AcaoDoToque::Desce, 300.0, 250.0))),
            [
                (POPUP, AcaoDoToque::Fora, 100.0, 200.0),
                (ATIVIDADE, AcaoDoToque::Desce, 0.0, 0.0),
            ]
        );
    }

    #[test]
    fn a_janela_modal_toma_o_toque_fora_dela() {
        let dialogo = JanelaDoApp {
            modal: true,
            ..janela(POPUP, retangulo(100, 200, 300, 400))
        };
        let mut roteador = Roteador::default();
        roteador.arrumar(vec![atividade(), dialogo], 1);
        assert_eq!(
            toques(roteador.entregar(toque(AcaoDoToque::Desce, 1.0, 1.0))),
            [(POPUP, AcaoDoToque::Desce, 100.0, 200.0)]
        );
    }

    #[test]
    fn a_rolagem_e_da_janela_mais_alta_sob_o_ponteiro_mesmo_no_meio_de_um_gesto() {
        let mut roteador = Roteador::default();
        roteador.arrumar(vec![atividade(), popup()], 1);
        roteador.entregar(toque(AcaoDoToque::Desce, 1.0, 1.0));
        let mut alvo = |x, y| {
            let rolagem = Rolagem {
                x,
                y,
                origem_x: 0.0,
                origem_y: 0.0,
                direita_px: 0,
                baixo_px: -30,
                modificadoras: 0,
                instante_ns: 2,
            };
            match roteador.entregar(Evento::Rolagem(rolagem)).as_slice() {
                [
                    Entrega {
                        canal: Some(canal),
                        evento: Evento::Rolagem(r),
                    },
                ] => (*canal, r.origem_x, r.origem_y, r.baixo_px),
                outro => panic!("{outro:?}"),
            }
        };
        assert_eq!(alvo(150.0, 250.0), (POPUP, 100.0, 200.0, -30));
        assert_eq!(alvo(150.0, 500.0), (ATIVIDADE, 0.0, 0.0, -30));
    }

    #[test]
    fn so_a_area_tocavel_recebe() {
        let barra = JanelaDoApp {
            tocaveis: vec![retangulo(100, 200, 300, 250)],
            ..popup()
        };
        let intocavel = JanelaDoApp {
            canal: 3,
            tocaveis: Vec::new(),
            avisada_de_fora: false,
            ..popup()
        };
        let mut roteador = Roteador::default();
        roteador.arrumar(vec![atividade(), barra, intocavel], 1);
        let alvo = |r: &mut Roteador, y| {
            let entregas = toques(r.entregar(toque(AcaoDoToque::Desce, 150.0, y)));
            entregas.last().unwrap().0
        };
        assert_eq!(alvo(&mut roteador, 220.0), POPUP);
        assert_eq!(alvo(&mut roteador, 300.0), ATIVIDADE);
    }

    #[test]
    fn a_janela_que_sai_perde_o_resto_do_gesto() {
        let mut roteador = Roteador::default();
        roteador.arrumar(vec![atividade(), popup()], 1);
        roteador.entregar(toque(AcaoDoToque::Desce, 150.0, 250.0));
        roteador.arrumar(vec![atividade()], 1);
        assert_eq!(
            roteador.entregar(toque(AcaoDoToque::Sobe, 150.0, 250.0)),
            []
        );
    }

    #[test]
    fn a_janela_escondida_no_meio_do_gesto_recebe_o_cancelamento_e_a_perda_do_foco() {
        let dialogo = janela(3, retangulo(100, 200, 300, 400));
        let mut roteador = Roteador::default();
        roteador.arrumar(vec![atividade(), dialogo], 1);
        roteador.entregar(Evento::Foco(true));
        roteador.entregar(toque(AcaoDoToque::Desce, 150.0, 250.0));
        let mut entregas = roteador.arrumar(vec![atividade()], 9);
        let focos_mudados = focos(entregas.split_off(1));
        let Evento::Toque(cancelamento) = &entregas[0].evento else {
            panic!("{entregas:?}");
        };
        assert_eq!(
            (cancelamento.instante_ns, cancelamento.desceu_em_ns),
            (9, 1)
        );
        assert_eq!(
            toques(entregas),
            [(3, AcaoDoToque::Cancela, 100.0, 200.0)],
            "com o canto da janela que saiu"
        );
        assert_eq!(focos_mudados, [(3, false), (ATIVIDADE, true)]);
    }

    #[test]
    fn o_foco_e_da_mais_alta_que_o_aceita() {
        let dialogo = janela(3, retangulo(100, 200, 300, 400));
        let mut roteador = Roteador::default();
        assert_eq!(
            roteador.arrumar(vec![atividade()], 1),
            [],
            "sem o foco do sistema"
        );
        assert_eq!(
            focos(roteador.entregar(Evento::Foco(true))),
            [(ATIVIDADE, true)]
        );
        assert_eq!(roteador.arrumar(vec![atividade(), popup()], 1), []);
        assert_eq!(
            focos(roteador.arrumar(vec![atividade(), popup(), dialogo.clone()], 1)),
            [(ATIVIDADE, false), (3, true)]
        );
        assert_eq!(
            focos(roteador.arrumar(vec![atividade(), popup()], 1)),
            [(3, false), (ATIVIDADE, true)],
            "a que saiu também é avisada: pode só ter ficado invisível"
        );
        roteador.arrumar(vec![atividade(), dialogo], 1);
        assert_eq!(focos(roteador.entregar(Evento::Foco(false))), [(3, false)]);
    }

    #[test]
    fn a_tecla_vai_para_a_janela_com_o_foco_e_o_resto_para_nenhuma() {
        let tecla = Evento::Tecla(super::super::eventos::Tecla {
            desce: true,
            cancelada: false,
            codigo: 66,
            modificadoras: 0,
            do_comando: false,
            repeticao: 0,
            instante_ns: 1,
            desceu_em_ns: 1,
        });
        let mut roteador = Roteador::default();
        roteador.arrumar(vec![atividade()], 1);
        assert_eq!(roteador.entregar(tecla.clone()), [], "sem foco");
        roteador.entregar(Evento::Foco(true));
        let entregas = roteador.entregar(tecla.clone());
        assert_eq!(
            entregas,
            [Entrega {
                canal: Some(ATIVIDADE),
                evento: tecla,
            }]
        );
        assert_eq!(
            roteador.entregar(Evento::Fechar),
            [Entrega {
                canal: None,
                evento: Evento::Fechar,
            }]
        );
    }
}
