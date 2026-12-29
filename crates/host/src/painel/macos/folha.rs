// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A folha que desce sobre a lista: o APK conferido, a volta e a remoção, à espera de uma resposta.
//!
//! O que ela diz vem em parte do APK, e rola numa área de altura máxima. O trabalho em curso, o aviso e os
//! botões ficam fora dela: nada os empurra para fora da tela.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBorderType, NSButton, NSColor, NSEventModifierFlags, NSFont, NSFontWeightSemibold,
    NSGridCellPlacement, NSGridView, NSImageView, NSLayoutAttribute, NSLayoutPriorityDefaultHigh,
    NSScrollView, NSStackView, NSTextField, NSUserInterfaceLayoutOrientation, NSView, NSWindow,
    NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSSize, NSString, ns_string};

use super::faixa::Faixa;
use super::fundo::Fundo;
use super::{Controle, pecas};
use crate::painel::{Andamento, Aviso, Campo, Folha, Tom};

const MARGEM: f64 = 20.0;
const LADO_DO_ICONE: f64 = 64.0;
const LARGURA_DO_TEXTO: f64 = 380.0;
/// A maior altura do que rola. Uma folha comum cabe inteira.
const MAIOR_ALTURA: f64 = 320.0;

define_class!(
    // SAFETY: NSView aceita subclasse, e a vista não implementa Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "APKRuntimeConteudoDaFolha"]
    /// O que rola. De cabeça para baixo para o AppKit, o que faz a rolagem começar no alto.
    struct Rolado;

    impl Rolado {
        #[unsafe(method(isFlipped))]
        fn de_cima_para_baixo(&self) -> bool {
            true
        }
    }
);

pub struct JanelaDaFolha {
    janela: Retained<NSWindow>,
    /// O que ela mostra, sem o que muda no lugar.
    folha: RefCell<Folha>,
    icone: Retained<NSImageView>,
    campo: Option<Retained<NSTextField>>,
    detalhes: Option<Detalhes>,
    motivo: Retained<NSTextField>,
    botoes: Vec<Retained<NSButton>>,
    faixa: Faixa,
}

/// O que só interessa a quem quer conferir: começa escondido, com o botão que o mostra.
struct Detalhes {
    botao: Retained<NSButton>,
    grade: Retained<NSGridView>,
}

impl JanelaDaFolha {
    pub fn nova(controle: &Controle, folha: &Folha) -> JanelaDaFolha {
        let mtm = controle.mtm();
        let icone = pecas::vista_do_icone(mtm, LADO_DO_ICONE);
        pecas::por_icone(&icone, folha.icone.as_deref(), LADO_DO_ICONE);
        let faixa = Faixa::nova(mtm, controle);
        let detalhes =
            (!folha.detalhes.is_empty()).then(|| Detalhes::novos(mtm, controle, &folha.detalhes));
        let campo = folha.campo.as_ref().map(|dados| campo(controle, dados));
        let coluna = coluna(mtm, folha, campo.as_deref(), detalhes.as_ref(), &faixa);
        let motivo = pecas::texto_corrido(mtm, "", &NSFont::systemFontOfSize(11.0));
        motivo.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let ultimo = folha.botoes.len() - 1;
        let botoes: Vec<_> = folha
            .botoes
            .iter()
            .enumerate()
            .map(|(lugar, dados)| {
                let botao = pecas::botao(mtm, controle, dados);
                // O que apaga não responde à tecla Return, que se aperta sem ler: pede ⌘⌫, como no Finder. A
                // tecla é 0x7F num botão e 0x08 num menu: o AppKit só reconhece assim.
                if dados.destrutivo {
                    botao.setKeyEquivalent(ns_string!("\u{7f}"));
                    botao.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
                } else if lugar == ultimo {
                    botao.setKeyEquivalent(ns_string!("\r"));
                } else if lugar == 0 {
                    botao.setKeyEquivalent(ns_string!("\u{1b}"));
                }
                pecas::ativar(&[botao
                    .widthAnchor()
                    .constraintGreaterThanOrEqualToConstant(84.0)]);
                botao
            })
            .collect();
        let fundo = Fundo::novo(mtm);
        let vistas: Vec<&NSView> = botoes.iter().map(|b| &***b as &NSView).collect();
        let pe = NSStackView::stackViewWithViews(&NSArray::from_slice(&vistas), mtm);
        pe.setSpacing(8.0);
        pe.setTranslatesAutoresizingMaskIntoConstraints(false);
        let partes: [&NSView; 4] = [&icone, &coluna, &motivo, &pe];
        for parte in partes {
            fundo.addSubview(parte);
        }
        pecas::ativar(&[
            icone
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&fundo.leadingAnchor(), MARGEM),
            icone
                .topAnchor()
                .constraintEqualToAnchor_constant(&fundo.topAnchor(), MARGEM),
            coluna
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&icone.trailingAnchor(), 16.0),
            coluna
                .topAnchor()
                .constraintEqualToAnchor(&icone.topAnchor()),
            coluna
                .widthAnchor()
                .constraintEqualToConstant(LARGURA_DO_TEXTO),
            coluna
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&fundo.trailingAnchor(), -MARGEM),
            pe.topAnchor()
                .constraintGreaterThanOrEqualToAnchor_constant(&coluna.bottomAnchor(), MARGEM),
            pe.topAnchor()
                .constraintGreaterThanOrEqualToAnchor_constant(&icone.bottomAnchor(), MARGEM),
            pe.trailingAnchor()
                .constraintEqualToAnchor(&coluna.trailingAnchor()),
            pe.bottomAnchor()
                .constraintEqualToAnchor_constant(&fundo.bottomAnchor(), -MARGEM),
            motivo
                .leadingAnchor()
                .constraintEqualToAnchor(&coluna.leadingAnchor()),
            motivo
                .trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&pe.leadingAnchor(), -12.0),
            motivo
                .centerYAnchor()
                .constraintEqualToAnchor(&pe.centerYAnchor()),
        ]);
        let janela = pecas::janela(
            mtm,
            &folha.titulo,
            NSSize::new(LARGURA_DO_TEXTO, LADO_DO_ICONE),
            NSWindowStyleMask::Titled,
            controle.de_teste(),
        );
        janela.setContentView(Some(&fundo));
        // Encerrar o programa com a folha aberta é o mesmo que cancelar.
        janela.setPreventsApplicationTerminationWhenModal(false);
        JanelaDaFolha {
            janela,
            folha: RefCell::new(folha.clone()),
            icone,
            campo,
            detalhes,
            motivo,
            botoes,
            faixa,
        }
    }

    /// Se esta janela serve para a folha dada, mudando só o ícone, os botões e a faixa.
    pub fn serve(&self, outra: &Folha) -> bool {
        let folha = self.folha.borrow();
        let comandos =
            |f: &Folha| -> Vec<_> { f.botoes.iter().map(|b| b.comando.clone()).collect() };
        (
            &folha.titulo,
            &folha.linhas,
            &folha.campo,
            &folha.detalhes,
            comandos(&folha),
        ) == (
            &outra.titulo,
            &outra.linhas,
            &outra.campo,
            &outra.detalhes,
            comandos(outra),
        )
    }

    pub fn mostrar(&self, folha: &Folha, trabalho: Option<&Andamento>, aviso: Option<&Aviso>) {
        let antes = self.folha.replace(folha.clone());
        if antes.icone != folha.icone {
            pecas::por_icone(&self.icone, folha.icone.as_deref(), LADO_DO_ICONE);
        }
        for (botao, dados) in self.botoes.iter().zip(&folha.botoes) {
            pecas::mudar_botao(botao, dados);
        }
        let motivo = folha.botoes.iter().find_map(|b| b.motivo.as_deref());
        self.motivo.setHidden(motivo.is_none());
        pecas::por_texto(&self.motivo, motivo.unwrap_or_default());
        self.faixa.mostrar(trabalho, aviso);
    }

    pub fn alternar_detalhes(&self) {
        if let Some(detalhes) = &self.detalhes {
            detalhes.alternar();
        }
    }

    /// O que está escrito no campo.
    pub fn escrito(&self) -> String {
        let campo = self.campo.as_ref();
        campo.map_or_else(String::new, |c| c.stringValue().to_string())
    }

    /// O botão que sai sem mudar nada.
    pub fn sair(&self) -> &NSButton {
        &self.botoes[0]
    }

    pub fn abrir(&self, sobre: &NSWindow) {
        // O que apaga pede que a pessoa vá até ele: sem um campo, o foco começa no que sai sem mudar nada.
        let primeiro = self.campo.as_ref().map(|c| &***c as &NSView);
        self.janela
            .setInitialFirstResponder(Some(primeiro.unwrap_or(self.sair())));
        sobre.beginSheet_completionHandler(&self.janela, None);
    }

    pub fn fechar(self, sobre: &NSWindow) {
        sobre.endSheet(&self.janela);
        self.janela.orderOut(None);
    }
}

fn coluna(
    mtm: MainThreadMarker,
    folha: &Folha,
    campo: Option<&NSTextField>,
    detalhes: Option<&Detalhes>,
    faixa: &Faixa,
) -> Retained<NSStackView> {
    // SAFETY: constante do AppKit.
    let forte = unsafe { NSFontWeightSemibold };
    let titulo = pecas::texto_corrido(
        mtm,
        &folha.titulo,
        &NSFont::systemFontOfSize_weight(15.0, forte),
    );
    let coluna =
        NSStackView::stackViewWithViews(&NSArray::from_slice(&[&**titulo as &NSView]), mtm);
    coluna.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    coluna.setAlignment(NSLayoutAttribute::Leading);
    coluna.setSpacing(8.0);
    coluna.setTranslatesAutoresizingMaskIntoConstraints(false);
    for (tom, texto) in &folha.linhas {
        coluna.addArrangedSubview(&linha(mtm, *tom, texto));
    }
    if let Some(detalhes) = detalhes {
        coluna.addArrangedSubview(&detalhes.botao);
        coluna.addArrangedSubview(&detalhes.grade);
    }
    let rolagem = com_rolagem(mtm, &coluna);
    let mut partes: Vec<&NSView> = vec![&rolagem];
    // Fora do que rola, que cortaria a borda e o anel do foco.
    partes.extend(campo.map(|c| c as &NSView));
    partes.push(faixa.vista());
    let com_a_faixa = NSStackView::stackViewWithViews(&NSArray::from_slice(&partes), mtm);
    com_a_faixa.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    com_a_faixa.setAlignment(NSLayoutAttribute::Leading);
    com_a_faixa.setSpacing(12.0);
    com_a_faixa.setTranslatesAutoresizingMaskIntoConstraints(false);
    let da_largura = partes[..partes.len() - 1].iter().map(|parte| {
        parte
            .widthAnchor()
            .constraintEqualToAnchor(&com_a_faixa.widthAnchor())
    });
    pecas::ativar(&da_largura.collect::<Vec<_>>());
    com_a_faixa
}

/// A vista na altura dela, até a maior; dali em diante, ela rola.
fn com_rolagem(mtm: MainThreadMarker, vista: &NSView) -> Retained<NSScrollView> {
    // SAFETY: init de NSView.
    let rolado: Retained<Rolado> =
        unsafe { msg_send![super(Rolado::alloc(mtm).set_ivars(())), init] };
    rolado.setTranslatesAutoresizingMaskIntoConstraints(false);
    rolado.addSubview(vista);
    let rolagem = NSScrollView::new(mtm);
    rolagem.setDocumentView(Some(&rolado));
    rolagem.setDrawsBackground(false);
    rolagem.setBorderType(NSBorderType::NoBorder);
    rolagem.setHasVerticalScroller(true);
    rolagem.setAutohidesScrollers(true);
    rolagem.setTranslatesAutoresizingMaskIntoConstraints(false);
    pecas::prender(vista, &rolado);
    let area = rolagem.contentView();
    let na_altura_dela = rolagem
        .heightAnchor()
        .constraintEqualToAnchor(&rolado.heightAnchor());
    // Menor que a dos textos, para a área ceder antes de eles perderem linhas, e maior que a de a janela
    // ficar do tamanho em que nasceu.
    na_altura_dela.setPriority(NSLayoutPriorityDefaultHigh - 50.0);
    pecas::ativar(&[
        rolado
            .leadingAnchor()
            .constraintEqualToAnchor(&area.leadingAnchor()),
        rolado
            .trailingAnchor()
            .constraintEqualToAnchor(&area.trailingAnchor()),
        rolado
            .topAnchor()
            .constraintEqualToAnchor(&area.topAnchor()),
        na_altura_dela,
        rolagem
            .heightAnchor()
            .constraintLessThanOrEqualToConstant(MAIOR_ALTURA),
    ]);
    rolagem
}

fn linha(mtm: MainThreadMarker, tom: Tom, texto: &str) -> Retained<NSView> {
    let texto = pecas::texto_corrido(mtm, texto, &NSFont::systemFontOfSize(13.0));
    let simbolo = match tom {
        Tom::Comum => return texto.into_super().into_super(),
        Tom::Atencao => pecas::vista_do_simbolo(
            mtm,
            "exclamationmark.triangle.fill",
            "Atenção",
            &NSColor::systemOrangeColor(),
        ),
        Tom::Impede => pecas::vista_do_simbolo(
            mtm,
            "xmark.octagon.fill",
            "Impede",
            &NSColor::systemRedColor(),
        ),
    };
    let itens: [&NSView; 2] = [&simbolo, &texto];
    let linha = NSStackView::stackViewWithViews(&NSArray::from_slice(&itens), mtm);
    linha.setAlignment(NSLayoutAttribute::FirstBaseline);
    linha.setSpacing(6.0);
    linha.into_super()
}

/// Um campo de uma linha, que anda para o lado com o que não cabe. A tecla Return segue adiante.
fn campo(controle: &Controle, dados: &Campo) -> Retained<NSTextField> {
    let campo = NSTextField::textFieldWithString(&NSString::new(), controle.mtm());
    campo.setPlaceholderString(Some(&NSString::from_str(&dados.exemplo)));
    pecas::chamar(&campo, &dados.nome);
    if let Some(celula) = campo.cell() {
        celula.setUsesSingleLineMode(true);
        celula.setScrollable(true);
        celula.setSendsActionOnEndEditing(false);
    }
    // SAFETY: o controle vive até o fim do processo e atende a ação.
    unsafe {
        campo.setTarget(Some(controle));
        campo.setAction(Some(sel!(seguirDoCampo:)));
    }
    campo.setTranslatesAutoresizingMaskIntoConstraints(false);
    campo
}

impl Detalhes {
    fn novos(
        mtm: MainThreadMarker,
        controle: &Controle,
        detalhes: &[(String, String)],
    ) -> Detalhes {
        let grade = NSGridView::gridViewWithNumberOfColumns_rows(2, 0, mtm);
        grade.setRowSpacing(4.0);
        grade.setColumnSpacing(8.0);
        grade.setTranslatesAutoresizingMaskIntoConstraints(false);
        grade.setHidden(true);
        for (nome, valor) in detalhes {
            let fonte = NSFont::systemFontOfSize(11.0);
            let rotulo = NSTextField::labelWithString(&NSString::from_str(nome), mtm);
            rotulo.setFont(Some(&fonte));
            rotulo.setTextColor(Some(&NSColor::secondaryLabelColor()));
            let valor = pecas::texto_corrido(mtm, valor, &fonte);
            valor.setSelectable(true);
            let par: [&NSView; 2] = [&rotulo, &valor];
            grade.addRowWithViews(&NSArray::from_slice(&par));
        }
        grade
            .columnAtIndex(0)
            .setXPlacement(NSGridCellPlacement::Trailing);
        // SAFETY: o controle vive até o fim do processo e atende a ação.
        let botao = unsafe {
            NSButton::buttonWithTitle_target_action(
                ns_string!("Mostrar detalhes"),
                Some(controle as &AnyObject),
                Some(sel!(mostrarDetalhes:)),
                mtm,
            )
        };
        botao.setKeyEquivalent(ns_string!("i"));
        botao.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        botao.setToolTip(Some(ns_string!("⌘I")));
        botao.setBordered(false);
        botao.setContentTintColor(Some(&NSColor::controlAccentColor()));
        botao.setTranslatesAutoresizingMaskIntoConstraints(false);
        Detalhes { botao, grade }
    }

    fn alternar(&self) {
        let mostrar = self.grade.isHidden();
        self.grade.setHidden(!mostrar);
        self.botao.setTitle(if mostrar {
            ns_string!("Ocultar detalhes")
        } else {
            ns_string!("Mostrar detalhes")
        });
        if mostrar {
            // Eles vêm no fim do que rola, e podem ter ficado fora da área.
            if let Some(janela) = self.grade.window() {
                janela.layoutIfNeeded();
            }
            self.grade.scrollRectToVisible(self.grade.bounds());
        }
    }
}
