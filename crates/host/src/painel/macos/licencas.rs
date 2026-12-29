// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela com as licenças e os avisos de tudo o que o programa leva.

use std::fs;
use std::path::Path;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSFont, NSTextView, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSSize, NSString};

use super::pecas;

const TITULO: &str = "Licenças e avisos";
const TAMANHO: NSSize = NSSize::new(660.0, 520.0);
const MENOR_TAMANHO: NSSize = NSSize::new(360.0, 240.0);
const MARGEM: NSSize = NSSize::new(12.0, 12.0);

pub fn janela(mtm: MainThreadMarker, arquivo: &Path, de_teste: bool) -> Retained<NSWindow> {
    let texto = fs::read_to_string(arquivo)
        .unwrap_or_else(|e| format!("As licenças não foram lidas: {}: {e}", arquivo.display()));
    let rolagem = NSTextView::scrollableTextView(mtm);
    let vista = rolagem.documentView();
    let vista = vista.and_then(|v| v.downcast::<NSTextView>().ok());
    let vista = vista.expect("a rolagem de texto tem um texto");
    vista.setEditable(false);
    vista.setTextContainerInset(MARGEM);
    vista.setString(&NSString::from_str(&texto));
    // SAFETY: peso comum.
    vista.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(11.0, 0.0)));
    let estilo = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable;
    let janela = pecas::janela(mtm, TITULO, TAMANHO, estilo, de_teste);
    janela.setContentView(Some(&rolagem));
    janela.setContentMinSize(MENOR_TAMANHO);
    janela.setContentSize(TAMANHO);
    janela.center();
    janela
}
