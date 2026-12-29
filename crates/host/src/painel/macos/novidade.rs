// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A faixa acima da lista que diz que saiu uma versão nova do próprio APK Runtime.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSButton, NSColor, NSFont, NSLayoutAttribute, NSLayoutConstraintOrientation, NSStackView,
    NSStackViewDistribution, NSTextField, NSView,
};
use objc2_foundation::NSArray;

use super::{Controle, pecas};
use crate::painel::{Novidade, Tela};

pub struct FaixaDaNovidade {
    vista: Retained<NSStackView>,
    texto: Retained<NSTextField>,
    botao: Retained<NSButton>,
}

impl FaixaDaNovidade {
    pub fn nova(mtm: MainThreadMarker, controle: &Controle, tela: &Tela) -> FaixaDaNovidade {
        let simbolo = pecas::vista_do_simbolo(
            mtm,
            "arrow.down.circle.fill",
            "Novidade",
            &NSColor::controlAccentColor(),
        );
        let texto =
            pecas::texto_corrido(mtm, "", &NSFont::systemFontOfSize(NSFont::systemFontSize()));
        // O AppKit só faz o botão com um conteúdo: o de verdade vem com a primeira novidade.
        let botao = pecas::botao(mtm, controle, &tela.procurar);
        let itens: [&NSView; 3] = [&simbolo, &texto, &botao];
        let vista = NSStackView::stackViewWithViews(&NSArray::from_slice(&itens), mtm);
        vista.setSpacing(8.0);
        vista.setDistribution(NSStackViewDistribution::Fill);
        texto.setContentHuggingPriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        vista.setAlignment(NSLayoutAttribute::CenterY);
        vista.setTranslatesAutoresizingMaskIntoConstraints(false);
        vista.setHidden(true);
        FaixaDaNovidade {
            vista,
            texto,
            botao,
        }
    }

    pub fn vista(&self) -> &NSStackView {
        &self.vista
    }

    pub fn mostrar(&self, novidade: Option<&Novidade>) {
        self.vista.setHidden(novidade.is_none());
        if let Some(novidade) = novidade {
            pecas::por_texto(&self.texto, &novidade.texto);
            pecas::mudar_botao_e_texto(&self.botao, &novidade.botao);
        }
    }
}
