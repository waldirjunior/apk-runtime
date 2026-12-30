// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A barra de menus e o menu de cada app: tudo o que a janela faz também está neles, com o atalho.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadOnly, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::{NSInteger, NSString, ns_string};

use super::Controle;
use super::pecas::Pedido;
use crate::painel::{Acao, Botao, Comando, LinhaDeApp, Tela};

pub struct Menus {
    procurar: Retained<NSMenuItem>,
    repor: Retained<NSMenuItem>,
    consertar: Retained<NSMenuItem>,
    escolher: Retained<NSMenuItem>,
    app: Retained<NSMenu>,
}

/// A seta para baixo, que com o Comando abre, como no Finder.
const SETA_PARA_BAIXO: &str = "\u{f701}";
const APAGAR: &str = "\u{8}";

impl Menus {
    /// A barra do processo, com o que todo app do Mac tem e o que é desta janela.
    pub fn novos(controle: &Controle, titulo: &str) -> Menus {
        let mtm = controle.mtm();
        let barra = NSMenu::new(mtm);
        let submenu = |titulo: &str| {
            let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(titulo));
            let item = NSMenuItem::new(mtm);
            item.setSubmenu(Some(&menu));
            barra.addItem(&item);
            menu
        };
        let itens = |menu: &NSMenu, itens: &[(&str, Sel, &str)]| {
            for (nome, acao, tecla) in itens {
                // SAFETY: ações do AppKit sem alvo, que a janela ou a aplicação atendem.
                unsafe {
                    menu.addItemWithTitle_action_keyEquivalent(
                        &NSString::from_str(nome),
                        Some(*acao),
                        &NSString::from_str(tecla),
                    )
                };
            }
        };
        let do_programa = submenu(titulo);
        do_programa.setAutoenablesItems(false);
        let procurar = NSMenuItem::new(mtm);
        do_programa.addItem(&procurar);
        let repor = NSMenuItem::new(mtm);
        do_programa.addItem(&repor);
        let consertar = NSMenuItem::new(mtm);
        do_programa.addItem(&consertar);
        do_programa.addItem(&NSMenuItem::separatorItem(mtm));
        itens(
            &do_programa,
            &[
                (&format!("Ocultar {titulo}"), sel!(hide:), "h"),
                ("Mostrar todos", sel!(unhideAllApplications:), ""),
            ],
        );
        do_programa.addItem(&NSMenuItem::separatorItem(mtm));
        let licencas = NSMenuItem::new(mtm);
        licencas.setTitle(ns_string!("Licenças e avisos"));
        // SAFETY: o controle atende a ação e vive até o fim do processo.
        unsafe {
            licencas.setTarget(Some(controle));
            licencas.setAction(Some(sel!(mostrarLicencas:)));
        }
        do_programa.addItem(&licencas);
        do_programa.addItem(&NSMenuItem::separatorItem(mtm));
        itens(
            &do_programa,
            &[(&format!("Encerrar {titulo}"), sel!(terminate:), "q")],
        );
        let arquivo = submenu("Arquivo");
        arquivo.setAutoenablesItems(false);
        let escolher = NSMenuItem::new(mtm);
        escolher.setKeyEquivalent(ns_string!("o"));
        arquivo.addItem(&escolher);
        arquivo.addItem(&NSMenuItem::separatorItem(mtm));
        itens(&arquivo, &[("Fechar", sel!(performClose:), "w")]);
        itens(
            &submenu("Editar"),
            &[
                ("Recortar", sel!(cut:), "x"),
                ("Copiar", sel!(copy:), "c"),
                ("Colar", sel!(paste:), "v"),
                ("Selecionar tudo", sel!(selectAll:), "a"),
            ],
        );
        let app = submenu("App");
        app.setAutoenablesItems(false);
        itens(
            &submenu("Janela"),
            &[
                ("Minimizar", sel!(performMiniaturize:), "m"),
                ("Zoom", sel!(performZoom:), ""),
            ],
        );
        NSApplication::sharedApplication(mtm).setMainMenu(Some(&barra));
        Menus {
            procurar,
            repor,
            consertar,
            escolher,
            app,
        }
    }

    pub fn mostrar_do_programa(&self, controle: &Controle, tela: &Tela) {
        por(controle, &self.procurar, &tela.procurar);
        self.repor.setHidden(tela.repor.is_none());
        match &tela.repor {
            Some(repor) => por(controle, &self.repor, repor),
            // Fora do menu, ele não atende nem pelo nome de antes.
            None => self.repor.setTitle(ns_string!("")),
        }
        por(controle, &self.consertar, &tela.consertar);
    }

    pub fn mostrar_escolher(&self, controle: &Controle, escolher: &Botao) {
        por(controle, &self.escolher, escolher);
    }

    /// O menu App é do que está escolhido na lista.
    pub fn mostrar_app(&self, controle: &Controle, app: Option<LinhaDeApp>) {
        match app {
            Some(app) => {
                encher(controle, &self.app, 0, &app.botoes);
                for item in self.app.itemArray().iter() {
                    item.setKeyEquivalent(&NSString::from_str(atalho(&item)));
                }
            }
            None => {
                self.app.removeAllItems();
                let nenhum = NSMenuItem::new(controle.mtm());
                nenhum.setTitle(ns_string!("Nenhum app escolhido"));
                nenhum.setEnabled(false);
                self.app.addItem(&nenhum);
            }
        }
    }
}

fn atalho(item: &NSMenuItem) -> &'static str {
    match super::pecas::comando_de(item) {
        Some(Comando::Fazer(Acao::Abrir(_))) => SETA_PARA_BAIXO,
        Some(Comando::Fazer(Acao::PedirRemocao(_))) => APAGAR,
        _ => "",
    }
}

/// Põe os botões no menu, um item para cada, depois dos primeiros `guardados`.
pub fn encher(controle: &Controle, menu: &NSMenu, guardados: usize, botoes: &[Botao]) {
    while menu.numberOfItems() as usize > guardados {
        menu.removeItemAtIndex(guardados as NSInteger);
    }
    for botao in botoes {
        let item = NSMenuItem::new(controle.mtm());
        por(controle, &item, botao);
        menu.addItem(&item);
    }
}

fn por(controle: &Controle, item: &NSMenuItem, botao: &Botao) {
    item.setTitle(&NSString::from_str(&botao.texto));
    // SAFETY: o controle atende `pedir:` e vive até o fim do processo; o objeto é um Pedido.
    unsafe {
        item.setTarget(Some(controle));
        item.setAction(Some(sel!(pedir:)));
        item.setRepresentedObject(Some(&Pedido::novo(&botao.comando)));
    }
    item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
    item.setEnabled(botao.ligado);
    item.setToolTip(botao.motivo.as_deref().map(NSString::from_str).as_deref());
}
