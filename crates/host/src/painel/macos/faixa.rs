// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A faixa do que está sendo feito e de como terminou: embaixo da lista ou, com uma folha aberta, nela.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSButton, NSColor, NSControlSize, NSFont, NSImageView, NSLayoutAttribute,
    NSLayoutConstraintOrientation, NSProgressIndicator, NSProgressIndicatorStyle, NSStackView,
    NSStackViewDistribution, NSTextField, NSView,
};
use objc2_foundation::{NSArray, NSString};

use super::{Controle, pecas};
use crate::painel::{Acao, Andamento, Aviso, Botao, Comando, TipoDeAviso};

const LARGURA_DA_BARRA: f64 = 120.0;

pub struct Faixa {
    vista: Retained<NSStackView>,
    girando: Retained<NSProgressIndicator>,
    simbolos: [(TipoDeAviso, Retained<NSImageView>); 3],
    texto: Retained<NSTextField>,
    barra: Retained<NSProgressIndicator>,
    /// Fecha o aviso ou cancela o trabalho.
    botao: Retained<NSButton>,
}

impl Faixa {
    pub fn nova(mtm: MainThreadMarker, controle: &Controle) -> Faixa {
        let girando = NSProgressIndicator::new(mtm);
        girando.setStyle(NSProgressIndicatorStyle::Spinning);
        girando.setControlSize(NSControlSize::Small);
        girando.setDisplayedWhenStopped(false);
        girando.setTranslatesAutoresizingMaskIntoConstraints(false);
        let simbolos = [
            (
                TipoDeAviso::Feito,
                "checkmark.circle.fill",
                "Pronto",
                NSColor::systemGreenColor(),
            ),
            (
                TipoDeAviso::Falha,
                "exclamationmark.triangle.fill",
                "Erro",
                NSColor::systemOrangeColor(),
            ),
            (
                TipoDeAviso::Recado,
                "info.circle.fill",
                "Aviso",
                NSColor::systemBlueColor(),
            ),
        ]
        .map(|(tipo, simbolo, nome, cor)| {
            (tipo, pecas::vista_do_simbolo(mtm, simbolo, nome, &cor))
        });
        let texto =
            pecas::texto_corrido(mtm, "", &NSFont::systemFontOfSize(NSFont::systemFontSize()));
        let barra = NSProgressIndicator::new(mtm);
        barra.setStyle(NSProgressIndicatorStyle::Bar);
        barra.setIndeterminate(false);
        barra.setMaxValue(1.0);
        barra.setTranslatesAutoresizingMaskIntoConstraints(false);
        pecas::ativar(&[barra
            .widthAnchor()
            .constraintEqualToConstant(LARGURA_DA_BARRA)]);
        let botao = pecas::botao(
            mtm,
            controle,
            &Botao {
                texto: "Fechar".into(),
                comando: Comando::Fazer(Acao::FecharAviso),
                ligado: true,
                motivo: None,
                destrutivo: false,
            },
        );
        let [(_, feito), (_, falha), (_, recado)] = &simbolos;
        let itens: [&NSView; 7] = [&girando, feito, falha, recado, &texto, &barra, &botao];
        let vista = NSStackView::stackViewWithViews(&NSArray::from_slice(&itens), mtm);
        vista.setSpacing(8.0);
        // O texto ocupa o que sobra, e o botão fica na ponta.
        vista.setDistribution(NSStackViewDistribution::Fill);
        texto.setContentHuggingPriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        vista.setAlignment(NSLayoutAttribute::CenterY);
        vista.setTranslatesAutoresizingMaskIntoConstraints(false);
        vista.setHidden(true);
        Faixa {
            vista,
            girando,
            simbolos,
            texto,
            barra,
            botao,
        }
    }

    pub fn vista(&self) -> &NSStackView {
        &self.vista
    }

    /// Mostra o trabalho ou, sem ele, o aviso. Sem nenhum dos dois, a faixa some.
    pub fn mostrar(&self, trabalho: Option<&Andamento>, aviso: Option<&Aviso>) {
        let aviso = aviso.filter(|_| trabalho.is_none());
        let texto = match trabalho {
            Some(trabalho) => Some(com_quanto(trabalho)),
            None => aviso.map(|a| a.texto.clone()),
        };
        self.vista.setHidden(texto.is_none());
        let fracao = trabalho.and_then(|t| t.fracao);
        self.girando
            .setHidden(trabalho.is_none() || fracao.is_some());
        self.barra.setHidden(fracao.is_none());
        self.barra.setDoubleValue(fracao.unwrap_or_default());
        if let Some(trabalho) = trabalho {
            let nome = NSString::from_str(&trabalho.texto);
            self.barra.setAccessibilityLabel(Some(&nome));
        }
        // SAFETY: o indicador é da thread principal, e quem pede não é usado.
        unsafe {
            if trabalho.is_some() {
                self.girando.startAnimation(None);
            } else {
                self.girando.stopAnimation(None);
            }
        }
        for (tipo, simbolo) in &self.simbolos {
            simbolo.setHidden(aviso.is_none_or(|a| a.tipo != *tipo));
        }
        let botao = match trabalho {
            Some(trabalho) => trabalho.cancelar.as_ref(),
            None => aviso.map(|a| &a.fechar),
        };
        self.botao.setHidden(botao.is_none());
        if let Some(botao) = botao {
            pecas::mudar_botao_e_texto(&self.botao, botao);
        }
        pecas::por_texto(&self.texto, &texto.unwrap_or_default());
    }
}

fn com_quanto(trabalho: &Andamento) -> String {
    match &trabalho.quanto {
        Some(quanto) => format!("{}\n{quanto}", trabalho.texto),
        None => trabalho.texto.clone(),
    }
}
