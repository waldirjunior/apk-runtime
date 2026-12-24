// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As páginas dos WebViews do app dentro da janela do hospedeiro (Degrau 4; ADR 0023): cada página é
//! uma camada própria, atrás da camada da janela do app em que o WebView está. O WebView abre nela um
//! recorte transparente no lugar dele, e o que o app desenha por cima do WebView continua por cima da
//! página.
//!
//! O motor da página entrega cada quadro numa textura que só vale durante a entrega: ele a reescreve
//! logo depois. Por isso o quadro é copiado para um buffer da superfície da página, igual à das
//! janelas, e só a parte que mudou desde a última vez em que aquele buffer foi para a tela. Na cópia,
//! os canais passam da ordem do motor (BGRA) para a dos buffers (RGBA).

use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::janelas::Retangulo;
use super::{BufferTirado, Hospedeiro, Superficie};

/// Quanto a entrega de um quadro espera o sistema soltar um buffer.
const PRAZO_DO_BUFFER: Duration = Duration::from_millis(50);

/// Quantas entregas uma página lembra. O buffer que ficou de fora por mais do que isso é copiado
/// inteiro.
const MUDANCAS_GUARDADAS: usize = 32;

/// A textura do motor da página durante a entrega de um quadro: BGRA de 8 bits por canal, com alfa
/// pré-multiplicado.
pub trait Textura {
    fn largura(&self) -> u32;
    fn altura(&self) -> u32;
    fn linha_bytes(&self) -> usize;
    /// O endereço da primeira linha, que vale enquanto a textura existe.
    fn pixels(&self) -> *const u8;
}

/// A página na janela do hospedeiro: a superfície em que os quadros dela entram, do tamanho do último.
pub struct Pagina {
    hospedeiro: &'static Hospedeiro,
    identificador: u64,
    superficie: Option<(Superficie, u32)>,
    /// O que mudou em cada entrega, da última para trás.
    mudancas: VecDeque<Retangulo>,
}

impl Drop for Pagina {
    fn drop(&mut self) {
        self.hospedeiro.arrumar_pagina(self.identificador, None);
    }
}

impl Pagina {
    pub fn nova(hospedeiro: &'static Hospedeiro) -> Pagina {
        let identificador = novo_identificador();
        hospedeiro.arrumar_pagina(identificador, Some(LugarDaPagina::ESCONDIDA));
        Pagina {
            hospedeiro,
            identificador,
            superficie: None,
            mudancas: VecDeque::new(),
        }
    }

    pub fn identificador(&self) -> u64 {
        self.identificador
    }

    /// Mostra o quadro da textura, em que mudou o retângulo dado desde o quadro anterior.
    pub fn entregar(
        &mut self,
        textura: &dyn Textura,
        mudou: Retangulo,
        densidade_dpi: u32,
    ) -> io::Result<()> {
        let (largura, altura) = (textura.largura(), textura.altura());
        let inteira = Retangulo {
            esquerda: 0,
            topo: 0,
            direita: largura as i32,
            fundo: altura as i32,
        };
        let serve = self.superficie.as_ref().is_some_and(|(s, densidade)| {
            (s.largura(), s.altura(), *densidade) == (largura, altura, densidade_dpi)
        });
        if !serve {
            self.superficie = None;
            self.mudancas.clear();
            let nova = self.hospedeiro.criar_superficie(
                self.identificador,
                largura,
                altura,
                densidade_dpi,
            )?;
            self.superficie = Some((nova, densidade_dpi));
        }
        let (superficie, _) = self.superficie.as_mut().expect("superfície criada acima");
        self.mudancas.push_front(mudou.intersecao(inteira));
        let buffer = match superficie.tirar(PRAZO_DO_BUFFER) {
            Ok(buffer) => buffer,
            Err(erro) => {
                // O que mudou neste quadro, que não foi para a tela, conta no próximo.
                let perdida = self.mudancas.pop_front().expect("mudança posta acima");
                match self.mudancas.front_mut() {
                    Some(anterior) => *anterior = anterior.uniao(perdida),
                    None => self.superficie = None,
                }
                return Err(erro);
            }
        };
        let idade = buffer.idade as usize;
        if idade == 0 || idade > self.mudancas.len() {
            copiar(textura, &buffer, inteira);
        } else {
            for parte in separadas(self.mudancas.iter().take(idade).copied()) {
                copiar(textura, &buffer, parte);
            }
        }
        self.mudancas.truncate(MUDANCAS_GUARDADAS);
        superficie.entregar(buffer.indice)
    }
}

/// As mudanças sem pixels em comum: as que se tocam viram o retângulo que as envolve. Um só para todas
/// seria, com duas distantes, quase todo de pixels que não mudaram.
fn separadas(mudancas: impl Iterator<Item = Retangulo>) -> Vec<Retangulo> {
    let mut partes: Vec<Retangulo> = Vec::new();
    for mut nova in mudancas {
        while let Some(i) = partes.iter().position(|p| !p.intersecao(nova).vazio()) {
            nova = nova.uniao(partes.swap_remove(i));
        }
        partes.push(nova);
    }
    partes
}

/// Copia para o buffer o retângulo da textura, que está dentro dos dois.
fn copiar(textura: &dyn Textura, buffer: &BufferTirado, parte: Retangulo) {
    let pixels = (parte.direita - parte.esquerda).max(0) as usize;
    let coluna = parte.esquerda.max(0) as usize * 4;
    for y in parte.topo.max(0) as usize..parte.fundo.max(0) as usize {
        // SAFETY: a parte está dentro da textura e do buffer, que têm o mesmo tamanho, e cada linha y
        // tem `pixels` a partir da coluna; os dois valem até o fim da entrega, e só ela toca o buffer.
        let (origem, destino) = unsafe {
            (
                std::slice::from_raw_parts(
                    textura
                        .pixels()
                        .add(y * textura.linha_bytes() + coluna)
                        .cast::<[u8; 4]>(),
                    pixels,
                ),
                std::slice::from_raw_parts_mut(
                    buffer
                        .pixels
                        .add(y * buffer.linha_bytes + coluna)
                        .cast::<[u8; 4]>(),
                    pixels,
                ),
            )
        };
        for (rgba, [b, g, r, a]) in destino.iter_mut().zip(origem) {
            *rgba = [*r, *g, *b, *a];
        }
    }
}

/// Onde a página fica: a camada da janela do app dona do WebView, a área da página inteira e a parte
/// dela que aparece, as duas em pixels a partir do canto da janela dona, e a cor atrás dela, em ARGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct LugarDaPagina {
    pub dona: u64,
    pub area: Retangulo,
    pub recorte: Retangulo,
    pub fundo: u32,
}

impl LugarDaPagina {
    /// Fora da tela, com o quadro guardado para quando ela voltar.
    pub const ESCONDIDA: LugarDaPagina = {
        let nada = Retangulo {
            esquerda: 0,
            topo: 0,
            direita: 0,
            fundo: 0,
        };
        LugarDaPagina {
            dona: 0,
            area: nada,
            recorte: nada,
            fundo: 0,
        }
    };

    /// A parte da página que aparece: o recorte dentro da área. Nula se nada aparece.
    pub fn visivel(&self) -> Option<Retangulo> {
        let parte = self.area.intersecao(self.recorte);
        (!parte.vazio()).then_some(parte)
    }
}

/// Um retângulo em pontos, com o Y a partir de baixo, como o Core Animation conta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quadro {
    pub x: f64,
    pub y: f64,
    pub largura: f64,
    pub altura: f64,
}

/// As duas camadas de uma página: a que recorta, na área de conteúdo da janela do hospedeiro, e a do
/// conteúdo, dentro dela.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometria {
    pub recorte: Quadro,
    pub conteudo: Quadro,
}

/// A geometria de uma página visível, com o canto da janela dona na área de conteúdo, em pixels, a
/// altura da área em pontos e a escala.
pub fn geometria(
    lugar: &LugarDaPagina,
    canto_da_dona: (i32, i32),
    altura_pt: f64,
    escala: f64,
) -> Option<Geometria> {
    let visivel = lugar.visivel()?;
    let pontos = |pixels: i32| f64::from(pixels) / escala;
    let altura_visivel = pontos(visivel.fundo - visivel.topo);
    let altura_da_pagina = pontos(lugar.area.fundo - lugar.area.topo);
    Some(Geometria {
        recorte: Quadro {
            x: pontos(canto_da_dona.0 + visivel.esquerda),
            y: altura_pt - pontos(canto_da_dona.1 + visivel.topo) - altura_visivel,
            largura: pontos(visivel.direita - visivel.esquerda),
            altura: altura_visivel,
        },
        conteudo: Quadro {
            x: pontos(lugar.area.esquerda - visivel.esquerda),
            y: altura_visivel - pontos(lugar.area.topo - visivel.topo) - altura_da_pagina,
            largura: pontos(lugar.area.direita - lugar.area.esquerda),
            altura: altura_da_pagina,
        },
    })
}

/// Um identificador novo de página. É ímpar: o de uma camada de janela é o endereço dela, que é par.
fn novo_identificador() -> u64 {
    static PROXIMO: AtomicU64 = AtomicU64::new(1);
    PROXIMO.fetch_add(2, Ordering::Relaxed)
}

#[cfg(test)]
pub mod testes {
    use super::super::sem_janela::hospedeiro_de_teste;
    use super::*;

    /// Uma textura com um número por pixel, repetido nos quatro bytes.
    pub struct TexturaDeTeste {
        pub largura: u32,
        pub pixels: Vec<[u8; 4]>,
    }

    impl TexturaDeTeste {
        pub fn nova(largura: u32, altura: u32, cor: impl Fn(u32, u32) -> [u8; 4]) -> Self {
            TexturaDeTeste {
                largura,
                pixels: (0..altura)
                    .flat_map(|y| (0..largura).map(move |x| (x, y)))
                    .map(|(x, y)| cor(x, y))
                    .collect(),
            }
        }
    }

    impl Textura for TexturaDeTeste {
        fn largura(&self) -> u32 {
            self.largura
        }
        fn altura(&self) -> u32 {
            self.pixels.len() as u32 / self.largura
        }
        fn linha_bytes(&self) -> usize {
            self.largura as usize * 4
        }
        fn pixels(&self) -> *const u8 {
            self.pixels.as_ptr().cast()
        }
    }

    fn mostrado(hospedeiro: &Hospedeiro, largura: usize, altura: usize) -> Vec<u8> {
        let foto = hospedeiro.fotografar();
        (0..altura)
            .flat_map(|y| (0..largura).map(move |x| (x, y)))
            .map(|(x, y)| foto.pixels[4 * (y * foto.largura as usize + x)])
            .collect()
    }

    /// Uma página de 3 x 1 no canto da janela, e o hospedeiro dela.
    fn pagina_no_canto() -> (&'static Hospedeiro, Pagina) {
        const DONA: u64 = 8;
        let hospedeiro = hospedeiro_de_teste(DONA);
        let pagina = Pagina::nova(hospedeiro);
        let area = retangulo(0, 0, 3, 2);
        hospedeiro.arrumar_pagina(
            pagina.identificador(),
            Some(LugarDaPagina {
                dona: DONA,
                area,
                recorte: area,
                fundo: 0,
            }),
        );
        (hospedeiro, pagina)
    }

    fn cinza(valor: u8) -> [u8; 4] {
        [valor, valor, valor, 255]
    }

    #[test]
    fn so_o_que_mudou_e_copiado_e_o_buffer_antigo_recebe_as_mudancas_que_perdeu() {
        let (hospedeiro, mut pagina) = pagina_no_canto();
        let tudo = retangulo(0, 0, 3, 1);
        let quadros: [([u8; 3], Retangulo); 4] = [
            ([1, 1, 1], tudo),
            ([2, 1, 1], retangulo(0, 0, 1, 1)),
            ([2, 3, 1], retangulo(1, 0, 2, 1)),
            ([2, 4, 1], retangulo(1, 0, 2, 1)),
        ];
        for (valores, mudou) in quadros {
            let textura = TexturaDeTeste::nova(3, 1, |x, _| cinza(valores[x as usize]));
            pagina.entregar(&textura, mudou, 320).unwrap();
            assert_eq!(mostrado(hospedeiro, 3, 1), valores);
        }
        // O buffer que volta perdeu a mudança da coluna 1; com a da 0, são as duas primeiras, e a
        // terceira não é lida da textura.
        let textura = TexturaDeTeste::nova(3, 1, |_, _| cinza(9));
        pagina
            .entregar(&textura, retangulo(0, 0, 1, 1), 320)
            .unwrap();
        assert_eq!(mostrado(hospedeiro, 3, 1), [9, 9, 1]);
    }

    #[test]
    fn duas_mudancas_distantes_nao_copiam_o_que_esta_entre_elas() {
        let (hospedeiro, mut pagina) = pagina_no_canto();
        let tudo = retangulo(0, 0, 3, 1);
        for (valores, mudou) in [
            ([1, 1, 1], tudo),
            ([1, 1, 1], tudo),
            ([2, 1, 1], retangulo(0, 0, 1, 1)),
        ] {
            let textura = TexturaDeTeste::nova(3, 1, |x, _| cinza(valores[x as usize]));
            pagina.entregar(&textura, mudou, 320).unwrap();
        }
        let textura = TexturaDeTeste::nova(3, 1, |x, _| cinza([2, 9, 3][x as usize]));
        pagina
            .entregar(&textura, retangulo(2, 0, 3, 1), 320)
            .unwrap();
        assert_eq!(mostrado(hospedeiro, 3, 1), [2, 1, 3]);
    }

    #[test]
    fn mudancas_que_se_tocam_viram_uma_so() {
        let [a, b, longe] = [
            retangulo(0, 0, 4, 4),
            retangulo(2, 2, 6, 6),
            retangulo(9, 9, 10, 10),
        ];
        // A que liga duas separadas junta as três.
        let ponte = retangulo(5, 5, 10, 10);
        assert_eq!(separadas([a, longe].into_iter()), [a, longe]);
        assert_eq!(
            separadas([a, longe, b].into_iter()),
            [longe, retangulo(0, 0, 6, 6)]
        );
        assert_eq!(
            separadas([a, longe, b, ponte].into_iter()),
            [retangulo(0, 0, 10, 10)]
        );
    }

    #[test]
    fn outro_tamanho_troca_a_superficie_e_copia_tudo() {
        let (hospedeiro, mut pagina) = pagina_no_canto();
        let nada = retangulo(0, 0, 0, 0);
        pagina
            .entregar(&TexturaDeTeste::nova(3, 1, |_, _| cinza(5)), nada, 320)
            .unwrap();
        pagina
            .entregar(&TexturaDeTeste::nova(2, 2, |_, _| cinza(6)), nada, 320)
            .unwrap();
        assert_eq!(mostrado(hospedeiro, 3, 2), [6, 6, 0, 6, 6, 0]);
    }

    #[test]
    fn a_mudanca_alem_da_textura_e_cortada() {
        let (hospedeiro, mut pagina) = pagina_no_canto();
        for valor in [1, 2] {
            pagina
                .entregar(
                    &TexturaDeTeste::nova(3, 1, |_, _| cinza(valor)),
                    retangulo(-5, -5, 50, 50),
                    320,
                )
                .unwrap();
            assert_eq!(mostrado(hospedeiro, 3, 1), [valor; 3]);
        }
    }

    #[test]
    fn a_pagina_destruida_sai_da_tela() {
        let (hospedeiro, mut pagina) = pagina_no_canto();
        let textura = TexturaDeTeste::nova(3, 1, |_, _| cinza(7));
        pagina
            .entregar(&textura, retangulo(0, 0, 3, 1), 320)
            .unwrap();
        assert_eq!(mostrado(hospedeiro, 3, 1), [7; 3]);
        drop(pagina);
        assert_eq!(mostrado(hospedeiro, 3, 1), [0; 3]);
    }

    fn retangulo(esquerda: i32, topo: i32, direita: i32, fundo: i32) -> Retangulo {
        Retangulo {
            esquerda,
            topo,
            direita,
            fundo,
        }
    }

    fn lugar(area: Retangulo, recorte: Retangulo) -> LugarDaPagina {
        LugarDaPagina {
            dona: 8,
            area,
            recorte,
            fundo: 0,
        }
    }

    #[test]
    fn a_pagina_inteira_visivel_conta_o_y_de_baixo_e_em_pontos() {
        let area = retangulo(20, 100, 620, 1100);
        let g = geometria(&lugar(area, area), (0, 0), 640.0, 2.0).unwrap();
        assert_eq!(
            g.recorte,
            Quadro {
                x: 10.0,
                y: 640.0 - 50.0 - 500.0,
                largura: 300.0,
                altura: 500.0
            }
        );
        assert_eq!(
            g.conteudo,
            Quadro {
                x: 0.0,
                y: 0.0,
                largura: 300.0,
                altura: 500.0
            }
        );
    }

    #[test]
    fn a_pagina_rolada_para_fora_e_recortada_e_o_conteudo_fica_no_lugar() {
        // 200 pixels acima do topo da janela e 100 à esquerda, com a janela dona em (30, 40).
        let area = retangulo(-100, -200, 500, 600);
        let g = geometria(
            &lugar(area, retangulo(0, 0, 400, 300)),
            (30, 40),
            1000.0,
            1.0,
        )
        .unwrap();
        assert_eq!(
            g.recorte,
            Quadro {
                x: 30.0,
                y: 1000.0 - 40.0 - 300.0,
                largura: 400.0,
                altura: 300.0
            }
        );
        // O canto de cima da página fica 200 acima do canto de cima do recorte.
        assert_eq!(
            g.conteudo,
            Quadro {
                x: -100.0,
                y: 300.0 + 200.0 - 800.0,
                largura: 600.0,
                altura: 800.0
            }
        );
    }

    #[test]
    fn a_pagina_fora_do_recorte_nao_aparece() {
        let area = retangulo(0, 0, 100, 100);
        for recorte in [
            retangulo(100, 0, 200, 100),
            retangulo(0, 0, 0, 0),
            retangulo(50, 50, 40, 60),
        ] {
            assert_eq!(lugar(area, recorte).visivel(), None);
            assert_eq!(geometria(&lugar(area, recorte), (0, 0), 1.0, 1.0), None);
        }
    }

    #[test]
    fn o_identificador_de_pagina_e_impar_e_nao_se_repete() {
        let (a, b) = (novo_identificador(), novo_identificador());
        assert_ne!(a, b);
        assert_eq!((a % 2, b % 2), (1, 1));
    }
}
