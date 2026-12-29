// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O fundo da janela e o da folha: recebem o APK arrastado e contornam a área enquanto ele está em cima.

use std::cell::OnceCell;
use std::path::PathBuf;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBox, NSBoxType, NSColor, NSDragOperation, NSEvent, NSPasteboard, NSPasteboardTypeFileURL,
    NSTitlePosition, NSView,
};
use objc2_foundation::{NSArray, NSObjectProtocol, NSURL};

use super::{Controle, ESC, caminho, com_o_controle, e_apk, pecas};

define_class!(
    // SAFETY: NSView aceita subclasse, e o fundo não implementa Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "APKRuntimeFundoDoPainel"]
    #[ivars = OnceCell<Retained<NSBox>>]
    pub struct Fundo;

    unsafe impl NSObjectProtocol for Fundo {}

    // O que chega aqui é um NSDraggingInfo, do qual só se usa a área com o que é arrastado.
    impl Fundo {
        #[unsafe(method(draggingEntered:))]
        fn arrastado_entrou(&self, arrasto: &AnyObject) -> NSDragOperation {
            let serve = apk_do(arrasto).is_some()
                && com_o_controle(|c| c.ivars().conteudo.tela().aceita_arquivo) == Some(true);
            self.realcar(serve);
            if serve {
                NSDragOperation::Copy
            } else {
                NSDragOperation::None
            }
        }

        #[unsafe(method(draggingExited:))]
        fn arrastado_saiu(&self, _arrasto: Option<&AnyObject>) {
            self.realcar(false);
        }

        #[unsafe(method(performDragOperation:))]
        fn arrastado_foi_solto(&self, arrasto: &AnyObject) -> bool {
            self.realcar(false);
            apk_do(arrasto).is_some_and(|apk| com_o_controle(|c| c.examinar(apk, None)) == Some(true))
        }

        // A Esc, quando nenhum botão a usa e o teclado está com a própria janela.
        #[unsafe(method(performKeyEquivalent:))]
        fn atender_ao_atalho(&self, evento: &NSEvent) -> bool {
            // SAFETY: o da NSView, com o mesmo evento.
            let atendido: bool = unsafe { msg_send![super(self), performKeyEquivalent: evento] };
            let e_a_esc = !atendido && evento.keyCode() == ESC;
            if e_a_esc {
                com_o_controle(Controle::sair);
            }
            atendido || e_a_esc
        }
    }
);

/// O APK arrastado, se é um arquivo só e é um APK.
fn apk_do(arrasto: &AnyObject) -> Option<PathBuf> {
    // SAFETY: todo NSDraggingInfo responde a draggingPasteboard.
    let area: Retained<NSPasteboard> = unsafe { msg_send![arrasto, draggingPasteboard] };
    let itens = area.pasteboardItems()?;
    if itens.count() != 1 {
        return None;
    }
    // SAFETY: constante do AppKit.
    let endereco = itens
        .objectAtIndex(0)
        .stringForType(unsafe { NSPasteboardTypeFileURL })?;
    let arquivo = caminho(&*NSURL::URLWithString(&endereco)?.filePathURL()?)?;
    e_apk(&arquivo).then_some(arquivo)
}

impl Fundo {
    pub fn novo(mtm: MainThreadMarker) -> Retained<Fundo> {
        let alocado = Fundo::alloc(mtm).set_ivars(OnceCell::new());
        // SAFETY: init de NSView.
        let fundo: Retained<Fundo> = unsafe { msg_send![super(alocado), init] };
        // SAFETY: constante do AppKit.
        fundo.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]));
        fundo
    }

    fn realcar(&self, realcado: bool) {
        self.ivars()
            .get_or_init(|| {
                let contorno = NSBox::new(self.mtm());
                contorno.setBoxType(NSBoxType::Custom);
                contorno.setTitlePosition(NSTitlePosition::NoTitle);
                contorno.setBorderWidth(3.0);
                contorno.setCornerRadius(8.0);
                contorno.setBorderColor(&NSColor::controlAccentColor());
                contorno.setFillColor(&NSColor::clearColor());
                contorno.setTranslatesAutoresizingMaskIntoConstraints(false);
                self.addSubview(&contorno);
                let guia = self.safeAreaLayoutGuide();
                pecas::ativar(&[
                    contorno
                        .leadingAnchor()
                        .constraintEqualToAnchor_constant(&guia.leadingAnchor(), 4.0),
                    contorno
                        .trailingAnchor()
                        .constraintEqualToAnchor_constant(&guia.trailingAnchor(), -4.0),
                    contorno
                        .topAnchor()
                        .constraintEqualToAnchor_constant(&guia.topAnchor(), 4.0),
                    contorno
                        .bottomAnchor()
                        .constraintEqualToAnchor_constant(&guia.bottomAnchor(), -4.0),
                ]);
                contorno
            })
            .setHidden(!realcado);
    }
}
