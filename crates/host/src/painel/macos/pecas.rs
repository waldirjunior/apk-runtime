// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As peças que a lista, a folha e a faixa dividem: textos, símbolos, ícones e botões.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityAnnouncementKey,
    NSAccessibilityAnnouncementRequestedNotification, NSAccessibilityPostNotificationWithUserInfo,
    NSAccessibilityPriorityKey, NSAccessibilityPriorityLevel, NSApplication, NSBackingStoreType,
    NSButton, NSCell, NSColor, NSControl, NSFont, NSImage, NSImageScaling,
    NSImageSymbolConfiguration, NSImageView, NSLayoutConstraint, NSLayoutConstraintOrientation,
    NSMenuItem, NSTextField, NSView, NSWindow, NSWindowAnimationBehavior, NSWindowStyleMask,
};
use objc2_foundation::{
    NSArray, NSData, NSDictionary, NSNumber, NSObject, NSPoint, NSRect, NSSize, NSString,
};

use super::Controle;
use super::teste::JanelaDeTeste;
use crate::hospedeiro::macos::esconder_do_usuario;
use crate::painel::{Botao, Comando, Simbolo};

define_class!(
    // SAFETY: NSObject não tem exigência para subclasse, e o pedido não implementa Drop.
    #[unsafe(super(NSObject))]
    #[name = "APKRuntimePedido"]
    #[ivars = Comando]
    /// O que um botão pede, guardado nele mesmo.
    pub struct Pedido;
);

impl Pedido {
    pub fn novo(comando: &Comando) -> Retained<Pedido> {
        let alocado = Pedido::alloc().set_ivars(comando.clone());
        // SAFETY: init de NSObject.
        unsafe { msg_send![super(alocado), init] }
    }
}

/// O que pede o botão ou o item de menu que mandou a ação.
pub fn comando_de(quem: &AnyObject) -> Option<Comando> {
    let representado = if let Some(botao) = quem.downcast_ref::<NSButton>() {
        botao.cell()?.representedObject()
    } else {
        quem.downcast_ref::<NSMenuItem>()?.representedObject()
    };
    let pedido = representado?.downcast::<Pedido>().ok()?;
    Some(pedido.ivars().clone())
}

/// Uma janela que ainda não aparece. A do teste nunca aparece.
pub fn janela(
    mtm: MainThreadMarker,
    titulo: &str,
    tamanho: NSSize,
    estilo: NSWindowStyleMask,
    de_teste: bool,
) -> Retained<NSWindow> {
    let area = NSRect::new(NSPoint::ZERO, tamanho);
    let janela = if de_teste {
        JanelaDeTeste::nova(mtm, area, estilo)
    } else {
        // SAFETY: janela nova na thread principal, com estilo e tipo de armazenamento válidos.
        unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                area,
                estilo,
                NSBackingStoreType::Buffered,
                false,
            )
        }
    };
    // SAFETY: quem a pede a retém, e não depende de ela se liberar ao fechar.
    unsafe { janela.setReleasedWhenClosed(false) };
    janela.setTitle(&NSString::from_str(titulo));
    // A folha não tem barra de título, e sem isto o VoiceOver não diria do que ela trata.
    janela.setAccessibilityLabel(Some(&NSString::from_str(titulo)));
    if de_teste {
        janela.setAnimationBehavior(NSWindowAnimationBehavior::None);
        esconder_do_usuario(&janela, titulo);
    }
    janela
}

pub fn ativar(restricoes: &[Retained<NSLayoutConstraint>]) {
    NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(restricoes));
}

/// Prende a vista às quatro bordas de outra.
pub fn prender(vista: &NSView, em: &NSView) {
    ativar(&[
        vista
            .leadingAnchor()
            .constraintEqualToAnchor(&em.leadingAnchor()),
        vista
            .trailingAnchor()
            .constraintEqualToAnchor(&em.trailingAnchor()),
        vista.topAnchor().constraintEqualToAnchor(&em.topAnchor()),
        vista
            .bottomAnchor()
            .constraintEqualToAnchor(&em.bottomAnchor()),
    ]);
}

/// Um texto de uma linha só, que termina em reticências se não couber e mostra o resto sob o ponteiro.
pub fn texto_de_uma_linha(
    mtm: MainThreadMarker,
    fonte: &NSFont,
    cor: &NSColor,
) -> Retained<NSTextField> {
    let texto = NSTextField::labelWithString(&NSString::new(), mtm);
    texto.setFont(Some(fonte));
    texto.setTextColor(Some(cor));
    texto.setLineBreakMode(objc2_app_kit::NSLineBreakMode::ByTruncatingTail);
    texto.setAllowsExpansionToolTips(true);
    texto.setTranslatesAutoresizingMaskIntoConstraints(false);
    texto.setContentCompressionResistancePriority_forOrientation(
        250.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    texto
}

/// Um texto que quebra em quantas linhas precisar.
pub fn texto_corrido(mtm: MainThreadMarker, texto: &str, fonte: &NSFont) -> Retained<NSTextField> {
    let vista = NSTextField::wrappingLabelWithString(&NSString::from_str(texto), mtm);
    vista.setFont(Some(fonte));
    vista.setTranslatesAutoresizingMaskIntoConstraints(false);
    vista.setContentCompressionResistancePriority_forOrientation(
        250.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    vista
}

pub fn por_texto(vista: &NSTextField, texto: &str) {
    let texto = NSString::from_str(texto);
    if vista.stringValue() != texto {
        vista.setStringValue(&texto);
    }
}

/// Um símbolo do sistema. A descrição é o que o VoiceOver lê; sem ela, ele passa direto.
pub fn simbolo(nome: &str, descricao: Option<&str>) -> Retained<NSImage> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(nome),
        descricao.map(NSString::from_str).as_deref(),
    )
    .unwrap_or_else(|| panic!("o macOS não tem o símbolo {nome}"))
}

pub fn vista_do_simbolo(
    mtm: MainThreadMarker,
    nome: &str,
    descricao: &str,
    cor: &NSColor,
) -> Retained<NSImageView> {
    let vista = NSImageView::imageViewWithImage(&simbolo(nome, Some(descricao)), mtm);
    vista.setContentTintColor(Some(cor));
    vista.setTranslatesAutoresizingMaskIntoConstraints(false);
    for direcao in [
        NSLayoutConstraintOrientation::Horizontal,
        NSLayoutConstraintOrientation::Vertical,
    ] {
        vista.setContentHuggingPriority_forOrientation(999.0, direcao);
        vista.setContentCompressionResistancePriority_forOrientation(999.0, direcao);
    }
    vista
}

/// A célula de um controle, que é quem fala por ele à acessibilidade: o que se diz à vista não chega ao
/// VoiceOver.
fn celula(controle: &NSControl) -> Retained<NSCell> {
    controle.cell().expect("controle com célula")
}

/// O nome que o VoiceOver lê, quando o texto do controle não basta.
pub fn chamar(controle: &NSControl, nome: &str) {
    celula(controle).setAccessibilityLabel(Some(&NSString::from_str(nome)));
}

/// O VoiceOver diz o texto, onde quer que ele esteja lendo.
pub fn anunciar(mtm: MainThreadMarker, texto: &str) {
    let texto = NSString::from_str(texto);
    let urgencia = NSNumber::new_isize(NSAccessibilityPriorityLevel::High.0);
    // SAFETY: constantes do AppKit; os valores são os dos dois nomes, e o anúncio é do programa todo.
    unsafe {
        let dados = NSDictionary::from_slices(
            &[NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey],
            &[&*texto as &AnyObject, &*urgencia],
        );
        NSAccessibilityPostNotificationWithUserInfo(
            &NSApplication::sharedApplication(mtm),
            NSAccessibilityAnnouncementRequestedNotification,
            Some(&dados),
        );
    }
}

/// O lugar do ícone de um app, quadrado. O VoiceOver não o lê: o nome está ao lado.
pub fn vista_do_icone(mtm: MainThreadMarker, lado: f64) -> Retained<NSImageView> {
    let vista = NSImageView::imageViewWithImage(&NSImage::new(), mtm);
    vista.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    vista.setTranslatesAutoresizingMaskIntoConstraints(false);
    celula(&vista).setAccessibilityElement(false);
    ativar(&[
        vista.widthAnchor().constraintEqualToConstant(lado),
        vista.heightAnchor().constraintEqualToConstant(lado),
    ]);
    vista
}

/// O ícone do app ou, sem ele, um contorno no lugar.
pub fn por_icone(vista: &NSImageView, png: Option<&[u8]>, lado: f64) {
    let imagem =
        png.and_then(|png| NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png)));
    match imagem {
        Some(imagem) => vista.setImage(Some(&imagem)),
        None => por_simbolo(vista, Simbolo::App, lado),
    }
}

pub fn por_simbolo(vista: &NSImageView, qual: Simbolo, lado: f64) {
    let (nome, cor) = match qual {
        Simbolo::App => ("app.dashed", NSColor::tertiaryLabelColor()),
        Simbolo::Preparo => ("arrow.down.app", NSColor::controlAccentColor()),
        Simbolo::Falha => ("exclamationmark.triangle", NSColor::systemOrangeColor()),
    };
    let tamanho = NSImageSymbolConfiguration::configurationWithPointSize_weight(lado * 0.8, -0.8);
    let imagem = simbolo(nome, None)
        .imageWithSymbolConfiguration(&tamanho)
        .expect("símbolo em outro tamanho");
    vista.setContentTintColor(Some(&cor));
    vista.setImage(Some(&imagem));
}

pub fn botao(mtm: MainThreadMarker, controle: &Controle, dados: &Botao) -> Retained<NSButton> {
    // SAFETY: o controle atende `pedir:` e vive até o fim do processo.
    let botao = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(&dados.texto),
            Some(controle),
            Some(sel!(pedir:)),
            mtm,
        )
    };
    botao.setTranslatesAutoresizingMaskIntoConstraints(false);
    botao.setHasDestructiveAction(dados.destrutivo);
    botao.setContentCompressionResistancePriority_forOrientation(
        999.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    mudar(&botao, dados);
    botao
}

/// Muda o que um botão, já na janela, pede e se está ligado.
pub fn mudar_botao(vista: &NSView, dados: &Botao) {
    mudar(vista.downcast_ref::<NSButton>().expect("um botão"), dados);
}

/// O mesmo, num botão que também pode mudar de texto.
pub fn mudar_botao_e_texto(vista: &NSButton, dados: &Botao) {
    let texto = NSString::from_str(&dados.texto);
    if vista.title() != texto {
        vista.setTitle(&texto);
    }
    mudar(vista, dados);
}

fn mudar(botao: &NSButton, dados: &Botao) {
    // SAFETY: o objeto é um Pedido, que só `comando_de` lê.
    unsafe { celula(botao).setRepresentedObject(Some(&Pedido::novo(&dados.comando))) };
    botao.setEnabled(dados.ligado);
    botao.setToolTip(dados.motivo.as_deref().map(NSString::from_str).as_deref());
}
