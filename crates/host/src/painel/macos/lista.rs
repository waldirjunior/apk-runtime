// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A lista dos apps instalados, um por linha, e o que aparece no lugar dela quando não há nenhum.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSBorderType, NSButton, NSColor, NSEvent, NSFont, NSFontWeightSemibold,
    NSImageView, NSLayoutAttribute, NSLayoutConstraintOrientation, NSLineBreakMode, NSMenu,
    NSPopUpArrowPosition, NSPopUpButton, NSPopUpButtonCell, NSProgressIndicator,
    NSProgressIndicatorStyle, NSScrollView, NSStackView, NSTableCellView, NSTableColumn,
    NSTableView, NSTableViewStyle, NSTextAlignment, NSTextField, NSUserInterfaceLayoutOrientation,
    NSView,
};
use objc2_foundation::{NSArray, NSIndexSet, NSObjectProtocol, NSRect, NSString, ns_string};

use super::{Controle, ESC, com_o_controle, menus, pecas};
use crate::painel::{Centro, LinhaDeApp, Tela};

const ALTURA_DA_LINHA: f64 = 60.0;
const LADO_DO_ICONE: f64 = 40.0;
const LADO_DO_SIMBOLO: f64 = 64.0;
const LARGURA_DO_ANDAMENTO: f64 = 280.0;
/// As teclas que abrem o app escolhido: Return e a Enter do teclado numérico.
const TECLAS_DE_ABRIR: [u16; 2] = [36, 76];

define_class!(
    // SAFETY: NSTableView aceita subclasse, e a tabela não implementa Drop.
    #[unsafe(super(NSTableView))]
    #[thread_kind = MainThreadOnly]
    #[name = "APKRuntimeTabelaDeApps"]
    struct Tabela;

    unsafe impl NSObjectProtocol for Tabela {}

    impl Tabela {
        #[unsafe(method(keyDown:))]
        fn tecla_apertada(&self, evento: &NSEvent) {
            let tecla = evento.keyCode();
            if TECLAS_DE_ABRIR.contains(&tecla) && self.selectedRow() >= 0 {
                com_o_controle(|c| c.abrir_a_linha(c.partes().lista.escolhida()));
                return;
            }
            if tecla == ESC {
                com_o_controle(|c| c.sair());
                return;
            }
            // SAFETY: o keyDown: da NSTableView, com o mesmo evento.
            let () = unsafe { msg_send![super(self), keyDown: evento] };
        }
    }
);

struct Linha {
    app: LinhaDeApp,
    vista: Retained<NSTableCellView>,
    icone: Retained<NSImageView>,
    nome: Retained<NSTextField>,
    descricao: Retained<NSTextField>,
    novidade: Retained<NSButton>,
    abrir: Retained<NSButton>,
    mais: Retained<NSPopUpButton>,
}

/// O que aparece no lugar da lista.
struct Meio {
    vista: Retained<NSView>,
    simbolo: Retained<NSImageView>,
    titulo: Retained<NSTextField>,
    texto: Retained<NSTextField>,
    barra: Retained<NSProgressIndicator>,
    botao: Retained<NSButton>,
}

pub struct Lista {
    vista: Retained<NSView>,
    rolagem: Retained<NSScrollView>,
    tabela: Retained<Tabela>,
    meio: Meio,
    linhas: RefCell<Vec<Linha>>,
}

impl Lista {
    pub fn nova(mtm: MainThreadMarker, controle: &Controle, tela: &Tela) -> Lista {
        // SAFETY: init de NSTableView.
        let tabela: Retained<Tabela> = unsafe {
            msg_send![super(Tabela::alloc(mtm).set_ivars(())), initWithFrame: NSRect::ZERO]
        };
        let coluna =
            NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), ns_string!("app"));
        tabela.addTableColumn(&coluna);
        tabela.setHeaderView(None);
        tabela.setStyle(NSTableViewStyle::Inset);
        tabela.setRowHeight(ALTURA_DA_LINHA);
        tabela.setAllowsMultipleSelection(false);
        tabela.setAllowsColumnReordering(false);
        tabela.setAccessibilityLabel(Some(ns_string!("Apps instalados")));
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        menu.setDelegate(Some(ProtocolObject::from_ref(controle)));
        // SAFETY: o controle vive até o fim do processo e atende a ação.
        unsafe {
            tabela.setMenu(Some(&menu));
            tabela.setTarget(Some(controle));
            tabela.setDoubleAction(Some(sel!(abrirApp:)));
            tabela.setDataSource(Some(ProtocolObject::from_ref(controle)));
            tabela.setDelegate(Some(ProtocolObject::from_ref(controle)));
        }
        let rolagem = NSScrollView::new(mtm);
        rolagem.setDocumentView(Some(&tabela));
        rolagem.setHasVerticalScroller(true);
        rolagem.setAutohidesScrollers(true);
        rolagem.setBorderType(NSBorderType::NoBorder);
        rolagem.setTranslatesAutoresizingMaskIntoConstraints(false);
        let meio = Meio::novo(mtm, controle, tela);
        let vista = NSView::new(mtm);
        vista.setTranslatesAutoresizingMaskIntoConstraints(false);
        vista.addSubview(&rolagem);
        vista.addSubview(&meio.vista);
        pecas::prender(&rolagem, &vista);
        pecas::prender(&meio.vista, &vista);
        Lista {
            vista,
            rolagem,
            tabela,
            meio,
            linhas: RefCell::default(),
        }
    }

    pub fn vista(&self) -> &NSView {
        &self.vista
    }

    pub fn tabela(&self) -> &NSTableView {
        &self.tabela
    }

    pub fn quantos(&self) -> usize {
        self.linhas.borrow().len()
    }

    pub fn vista_da_linha(&self, linha: usize) -> Option<Retained<NSView>> {
        let linhas = self.linhas.borrow();
        Some(linhas.get(linha)?.vista.clone().into_super())
    }

    /// O app da linha escolhida com o teclado ou com um clique.
    pub fn escolhida(&self) -> Option<LinhaDeApp> {
        self.app(self.tabela.selectedRow())
    }

    /// O app da linha em que foi o último clique.
    pub fn clicada(&self) -> Option<LinhaDeApp> {
        self.app(self.tabela.clickedRow())
    }

    fn app(&self, linha: isize) -> Option<LinhaDeApp> {
        let linhas = self.linhas.borrow();
        Some(linhas.get(usize::try_from(linha).ok()?)?.app.clone())
    }

    /// O menu Mais ações do app com este nome, para o teste, que não abre o menu na tela.
    pub fn menu_de(&self, nome: &str) -> Option<Retained<NSMenu>> {
        let linhas = self.linhas.borrow();
        linhas.iter().find(|l| l.app.nome == nome)?.mais.menu()
    }

    pub fn mostrar(&self, controle: &Controle, tela: &Tela) {
        self.rolagem.setHidden(tela.centro.is_some());
        self.meio.vista.setHidden(tela.centro.is_none());
        if let Some(centro) = &tela.centro {
            self.meio.mostrar(centro);
        }
        let mesmos = {
            let linhas = self.linhas.borrow();
            linhas
                .iter()
                .map(|l| &l.app.pacote)
                .eq(tela.apps.iter().map(|a| &a.pacote))
        };
        if mesmos {
            for (linha, app) in self.linhas.borrow_mut().iter_mut().zip(&tela.apps) {
                linha.mostrar(controle, app);
            }
            return;
        }
        let escolhida = self.escolhida().map(|a| a.pacote);
        let mut antigas = self.linhas.take();
        let novas = tela.apps.iter().map(|app| {
            let antiga = antigas.iter().position(|l| l.app.pacote == app.pacote);
            let mut linha = antiga.map_or_else(
                || Linha::nova(controle, app),
                |lugar| antigas.swap_remove(lugar),
            );
            linha.mostrar(controle, app);
            linha
        });
        let novas: Vec<Linha> = novas.collect();
        let lugar = novas
            .iter()
            .position(|l| Some(&l.app.pacote) == escolhida.as_ref());
        self.linhas.replace(novas);
        self.tabela.reloadData();
        if let Some(lugar) = lugar {
            let indice = NSIndexSet::indexSetWithIndex(lugar);
            self.tabela
                .selectRowIndexes_byExtendingSelection(&indice, false);
        }
    }
}

impl Linha {
    fn nova(controle: &Controle, app: &LinhaDeApp) -> Linha {
        let mtm = controle.mtm();
        // SAFETY: constante do AppKit.
        let forte = unsafe { NSFontWeightSemibold };
        let icone = pecas::vista_do_icone(mtm, LADO_DO_ICONE);
        let nome = pecas::texto_de_uma_linha(
            mtm,
            &NSFont::systemFontOfSize_weight(13.0, forte),
            &NSColor::labelColor(),
        );
        let descricao = pecas::texto_de_uma_linha(
            mtm,
            &NSFont::systemFontOfSize(11.0),
            &NSColor::secondaryLabelColor(),
        );
        let novidade = pecas::botao(mtm, controle, &app.botoes[0]);
        novidade.setBezelColor(Some(&NSColor::controlAccentColor()));
        // A versão pode ter um nome comprido, e o do app vale mais.
        novidade.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        novidade.setContentCompressionResistancePriority_forOrientation(
            240.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        let abrir = pecas::botao(mtm, controle, &app.botoes[0]);
        let mais =
            NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), NSRect::ZERO, true);
        mais.setBordered(false);
        mais.setAutoenablesItems(false);
        mais.setTranslatesAutoresizingMaskIntoConstraints(false);
        mais.addItemWithTitle(&NSString::new());
        mais.itemAtIndex(0)
            .expect("o item que o botão mostra")
            .setImage(Some(&pecas::simbolo("ellipsis.circle", None)));
        if let Some(celula) = mais
            .cell()
            .and_then(|c| c.downcast::<NSPopUpButtonCell>().ok())
        {
            celula.setArrowPosition(NSPopUpArrowPosition::NoArrow);
        }
        let vista = NSTableCellView::new(mtm);
        let partes: [&NSView; 6] = [&icone, &nome, &descricao, &novidade, &abrir, &mais];
        for parte in partes {
            vista.addSubview(parte);
        }
        // SAFETY: as duas são filhas da célula, que a tabela mantém.
        unsafe {
            vista.setTextField(Some(&nome));
            vista.setImageView(Some(&icone));
        }
        let meio = vista.centerYAnchor();
        pecas::ativar(&[
            icone
                .leadingAnchor()
                .constraintEqualToAnchor_constant(&vista.leadingAnchor(), 4.0),
            icone.centerYAnchor().constraintEqualToAnchor(&meio),
            nome.leadingAnchor()
                .constraintEqualToAnchor_constant(&icone.trailingAnchor(), 12.0),
            nome.bottomAnchor()
                .constraintEqualToAnchor_constant(&meio, 0.0),
            nome.trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&novidade.leadingAnchor(), -12.0),
            descricao
                .leadingAnchor()
                .constraintEqualToAnchor(&nome.leadingAnchor()),
            descricao
                .topAnchor()
                .constraintEqualToAnchor_constant(&meio, 3.0),
            descricao
                .trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&novidade.leadingAnchor(), -12.0),
            novidade.centerYAnchor().constraintEqualToAnchor(&meio),
            novidade
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&abrir.leadingAnchor(), -12.0),
            abrir.centerYAnchor().constraintEqualToAnchor(&meio),
            abrir
                .trailingAnchor()
                .constraintEqualToAnchor_constant(&mais.leadingAnchor(), -8.0),
            mais.centerYAnchor().constraintEqualToAnchor(&meio),
            mais.trailingAnchor()
                .constraintEqualToAnchor_constant(&vista.trailingAnchor(), -4.0),
        ]);
        let linha = Linha {
            app: app.clone(),
            vista,
            icone,
            nome,
            descricao,
            novidade,
            abrir,
            mais,
        };
        linha.encher(controle, app, true);
        linha
    }

    fn mostrar(&mut self, controle: &Controle, app: &LinhaDeApp) {
        if self.app != *app {
            self.encher(controle, app, self.app.icone != app.icone);
            self.app = app.clone();
        }
    }

    fn encher(&self, controle: &Controle, app: &LinhaDeApp, icone_novo: bool) {
        if icone_novo {
            pecas::por_icone(&self.icone, app.icone.as_deref(), LADO_DO_ICONE);
        }
        pecas::por_texto(&self.nome, &app.nome);
        pecas::por_texto(&self.descricao, &app.descricao);
        self.novidade.setHidden(app.novidade.is_none());
        if let Some(baixar) = &app.novidade {
            pecas::mudar_botao_e_texto(&self.novidade, baixar);
            pecas::chamar(&self.novidade, &format!("{} de {}", baixar.texto, app.nome));
        }
        pecas::mudar_botao(&self.abrir, &app.botoes[0]);
        pecas::chamar(
            &self.abrir,
            &format!("{} {}", app.botoes[0].texto, app.nome),
        );
        pecas::chamar(&self.mais, &format!("Mais ações para {}", app.nome));
        self.mais.setToolTip(Some(ns_string!("Mais ações")));
        let menu = self.mais.menu().expect("botão de menu com menu");
        menus::encher(controle, &menu, 1, &app.botoes[1..]);
    }
}

impl Meio {
    fn novo(mtm: MainThreadMarker, controle: &Controle, tela: &Tela) -> Meio {
        // SAFETY: constante do AppKit.
        let forte = unsafe { NSFontWeightSemibold };
        let simbolo = pecas::vista_do_icone(mtm, LADO_DO_SIMBOLO);
        let titulo = pecas::texto_corrido(mtm, "", &NSFont::systemFontOfSize_weight(17.0, forte));
        let texto = pecas::texto_corrido(mtm, "", &NSFont::systemFontOfSize(13.0));
        texto.setTextColor(Some(&NSColor::secondaryLabelColor()));
        for corrido in [&titulo, &texto] {
            corrido.setAlignment(NSTextAlignment::Center);
        }
        let barra = NSProgressIndicator::new(mtm);
        barra.setStyle(NSProgressIndicatorStyle::Bar);
        barra.setIndeterminate(false);
        barra.setMaxValue(1.0);
        barra.setTranslatesAutoresizingMaskIntoConstraints(false);
        let botao = pecas::botao(mtm, controle, &tela.escolher);
        botao.setKeyEquivalent(ns_string!("\r"));
        let itens: [&NSView; 5] = [&simbolo, &titulo, &texto, &barra, &botao];
        let pilha = NSStackView::stackViewWithViews(&NSArray::from_slice(&itens), mtm);
        pilha.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        pilha.setAlignment(NSLayoutAttribute::CenterX);
        pilha.setSpacing(6.0);
        pilha.setCustomSpacing_afterView(12.0, &simbolo);
        pilha.setCustomSpacing_afterView(16.0, &texto);
        pilha.setTranslatesAutoresizingMaskIntoConstraints(false);
        let vista = NSView::new(mtm);
        vista.setTranslatesAutoresizingMaskIntoConstraints(false);
        vista.addSubview(&pilha);
        pecas::ativar(&[
            barra
                .widthAnchor()
                .constraintEqualToConstant(LARGURA_DO_ANDAMENTO),
            pilha
                .centerXAnchor()
                .constraintEqualToAnchor(&vista.centerXAnchor()),
            pilha
                .centerYAnchor()
                .constraintEqualToAnchor(&vista.centerYAnchor()),
            pilha
                .widthAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&vista.widthAnchor(), -40.0),
        ]);
        Meio {
            vista,
            simbolo,
            titulo,
            texto,
            barra,
            botao,
        }
    }

    fn mostrar(&self, centro: &Centro) {
        pecas::por_simbolo(&self.simbolo, centro.simbolo, LADO_DO_SIMBOLO);
        pecas::por_texto(&self.titulo, &centro.titulo);
        pecas::por_texto(&self.texto, &centro.texto);
        self.barra.setHidden(centro.fracao.is_none());
        self.barra.setDoubleValue(centro.fracao.unwrap_or_default());
        self.botao.setHidden(centro.botao.is_none());
        if let Some(botao) = &centro.botao {
            self.botao.setTitle(&NSString::from_str(&botao.texto));
            pecas::mudar_botao(&self.botao, botao);
        }
    }
}
