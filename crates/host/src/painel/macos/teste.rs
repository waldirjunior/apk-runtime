// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O teste que usa a janela como uma pessoa. Ele manda uma linha por vez na entrada padrão e recebe uma
//! linha de JSON na saída. Tudo acontece dentro deste processo: os cliques e as teclas são eventos criados
//! aqui e entregues à própria janela, a árvore de acessibilidade é a que as vistas dela contam, e a foto é
//! ela se desenhando na memória. Nada passa pelo macOS para outro programa nem lê a tela.
//!
//! - `ler`: a árvore da janela e a da folha, com o papel, o nome e o estado de cada elemento.
//! - `clicar NOME`: um clique no meio do botão.
//! - `menu APP;ITEM`: aciona um item do menu Mais ações. O menu não se abre, porque apareceria na tela.
//! - `arrastar ARQUIVO`: passa com o arquivo sobre a janela e o solta. Com `sobre`, não solta.
//! - `escolher ARQUIVO`: responde assim à próxima escolha de arquivo, que também não se abre.
//! - `anuncios`: o que o VoiceOver diria desde a última vez.
//! - `recarregar`: o que a janela faz quando volta para a frente.
//! - `tecla TECLA`: aperta e solta.
//! - `colar TEXTO`: troca o que está no campo da folha pelo texto, como quem o cola.
//! - `programa ITEM`: aciona um item do menu do programa.
//! - `licencas`: aciona o item do menu do programa e diz o que a janela dele mostra.
//! - `aparencia clara|escura` e `foto janela|folha|licencas ARQUIVO`.
//! - `encerrar`: o mesmo que Encerrar, no menu.
//! - `fechar`: clica no botão de fechar da janela.

use std::cell::Cell;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::thread;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObjectProtocol, Sel};
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class,
    msg_send, sel,
};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSBitmapImageFileType, NSBitmapImageRep, NSButton,
    NSDeviceRGBColorSpace, NSDragOperation, NSEvent, NSEventModifierFlags, NSEventType, NSMenu,
    NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypeString, NSScrollView, NSTextView,
    NSView, NSWindow, NSWindowButton, NSWindowStyleMask,
};
use objc2_foundation::{
    NSArray, NSDictionary, NSNumber, NSObject, NSPoint, NSProcessInfo, NSRect, NSString, NSURL,
    NSValue, ns_string,
};

use super::{Controle, DoTeste, com_o_controle};
use crate::hospedeiro::Modificadoras;
use crate::hospedeiro::macos::{evento_do_layout, fixar_aparencia, na_principal_e_esperar};
use crate::painel::Acao;

const ESCALA_DA_FOTO: f64 = 2.0;

define_class!(
    // SAFETY: NSWindow aceita subclasse, e a janela não implementa Drop.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "APKRuntimeJanelaDeTeste"]
    #[ivars = Cell<bool>]
    /// Dá-se por dona do teclado só enquanto o teste aperta uma tecla. O AppKit desliga a Return do botão
    /// principal nas outras, e esta nunca é a do teclado para o macOS.
    pub struct JanelaDeTeste;

    impl JanelaDeTeste {
        #[unsafe(method(isKeyWindow))]
        fn recebe_teclas(&self) -> bool {
            self.ivars().get()
        }
    }
);

impl JanelaDeTeste {
    pub fn nova(
        mtm: MainThreadMarker,
        area: NSRect,
        estilo: NSWindowStyleMask,
    ) -> Retained<NSWindow> {
        let alocada = JanelaDeTeste::alloc(mtm).set_ivars(Cell::new(false));
        // SAFETY: init de NSWindow, com estilo e tipo de armazenamento válidos.
        let janela: Retained<JanelaDeTeste> = unsafe {
            msg_send![
                super(alocada),
                initWithContentRect: area,
                styleMask: estilo,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        janela.into_super()
    }
}

/// Atende o teste em outra thread. Quando ele fecha a entrada, o processo termina: nada fica aberto.
pub fn ouvir() {
    thread::spawn(|| {
        for linha in std::io::stdin().lock().lines() {
            let Ok(linha) = linha else { break };
            let resposta = na_principal_e_esperar(|_| {
                com_o_controle(|c| responder(c, &linha)).expect("a janela está aberta")
            });
            let resposta = match resposta {
                Ok(valor) => format!("{{\"certo\":{valor}}}"),
                Err(motivo) => format!("{{\"erro\":{}}}", texto(&motivo)),
            };
            let mut saida = std::io::stdout().lock();
            if writeln!(saida, "{resposta}")
                .and_then(|()| saida.flush())
                .is_err()
            {
                break;
            }
        }
        std::process::exit(0);
    });
}

/// O resultado, já em JSON.
fn responder(controle: &Controle, linha: &str) -> Result<String, String> {
    let (comando, resto) = linha.split_once(' ').unwrap_or((linha, ""));
    let feito = |()| "true".to_owned();
    match comando {
        "ler" => Ok(ler(controle)),
        "clicar" => clicar(controle, resto).map(feito),
        "menu" => pelo_menu(controle, resto).map(feito),
        "arrastar" => Ok(arrastar(controle, resto, true).to_string()),
        "sobre" => Ok(arrastar(controle, resto, false).to_string()),
        "escolher" => {
            do_teste(controle)
                .escolha
                .replace(Some(PathBuf::from(resto)));
            Ok(feito(()))
        }
        "recarregar" => {
            controle.ivars().conteudo.fazer(Acao::Recarregar);
            Ok(feito(()))
        }
        "tecla" => apertar(controle, resto).map(feito),
        "aparencia" => {
            fixar_aparencia(controle.mtm(), resto == "escura");
            Ok(feito(()))
        }
        "colar" => colar(controle, resto).map(feito),
        "programa" => pelo_menu_do_programa(controle, resto).map(feito),
        "licencas" => licencas(controle).map(|t| texto(&t)),
        "foto" => fotografar(controle, resto).map(feito),
        "anuncios" => {
            let ditos = do_teste(controle).anuncios.take();
            let ditos: Vec<String> = ditos.iter().map(|t| texto(t)).collect();
            Ok(format!("[{}]", ditos.join(",")))
        }
        "encerrar" => {
            // Fora desta chamada: encerrar pode esperar um trabalho, e a fila principal não anda dentro dela.
            let aplicacao = NSApplication::sharedApplication(controle.mtm());
            // SAFETY: terminate: recebe quem pede, que pode ser nulo.
            let () = unsafe {
                msg_send![&aplicacao, performSelector: sel!(terminate:), withObject: None::<&AnyObject>, afterDelay: 0.0f64]
            };
            Ok(feito(()))
        }
        "fechar" => {
            let botao = controle
                .partes()
                .janela
                .standardWindowButton(NSWindowButton::CloseButton);
            let celula = botao.and_then(|b| b.cell());
            let celula = celula.ok_or("a janela não tem o botão de fechar")?;
            clicar_no(
                &controle.partes().janela,
                &Elemento(celula.into_super().into_super()),
            )
            .map(feito)
        }
        outro => Err(format!("comando desconhecido: {outro}")),
    }
}

fn do_teste(controle: &Controle) -> &DoTeste {
    let teste = controle.ivars().teste.as_ref();
    teste.expect("a janela é de teste")
}

fn texto(texto: &str) -> String {
    let mut json = String::from("\"");
    for letra in texto.chars() {
        match letra {
            '"' | '\\' => json.extend(['\\', letra]),
            c if c.is_control() => json.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => json.push(c),
        }
    }
    json.push('"');
    json
}

/// O que uma vista, uma célula ou uma janela conta à acessibilidade.
struct Elemento(Retained<AnyObject>);

impl Elemento {
    /// Pelo nome que o VoiceOver usa. As linhas de uma tabela só respondem assim.
    fn atributo(&self, nome: &str) -> Option<Retained<AnyObject>> {
        let nome = NSString::from_str(nome);
        // SAFETY: o NSObject do AppKit responde às duas, com uma lista de textos e com um objeto ou nulo.
        unsafe {
            let nomes: Option<Retained<NSArray<NSString>>> =
                msg_send![&self.0, accessibilityAttributeNames];
            if !nomes?.containsObject(&nome) {
                return None;
            }
            msg_send![&self.0, accessibilityAttributeValue: &*nome]
        }
    }

    /// O que o código da janela diz por cima do que o controle já conta.
    fn dito(&self, metodo: Sel) -> Option<String> {
        // SAFETY: o método é um dos que devolvem um texto ou nulo, e só é chamado se existe.
        let texto: Option<Retained<NSString>> = unsafe {
            let existe: bool = msg_send![&self.0, respondsToSelector: metodo];
            existe.then(|| msg_send![&self.0, performSelector: metodo])?
        };
        texto.map(|t| t.to_string()).filter(|t| !t.is_empty())
    }

    fn texto(&self, atributo: &str) -> String {
        let valor = self.atributo(atributo);
        let texto = valor.and_then(|v| v.downcast::<NSString>().ok());
        texto.map(|t| t.to_string()).unwrap_or_default()
    }

    fn papel(&self) -> String {
        self.texto("AXRole")
    }

    /// O que o VoiceOver diz que ele é: o rótulo, o título ou, num texto, o que está escrito.
    fn nome(&self) -> String {
        let valor = if self.papel() == "AXStaticText" {
            "AXValue"
        } else {
            "AXTitle"
        };
        let nomes = [self.texto("AXDescription"), self.texto(valor)];
        self.dito(sel!(accessibilityLabel))
            .or_else(|| nomes.into_iter().find(|n| !n.is_empty()))
            .unwrap_or_default()
    }

    fn sim(&self, atributo: &str) -> Option<bool> {
        let valor = self.atributo(atributo)?.downcast::<NSNumber>().ok()?;
        Some(valor.as_bool())
    }

    fn ligado(&self) -> bool {
        self.sim("AXEnabled") != Some(false)
    }

    /// Na tela.
    fn lugar(&self) -> Option<NSRect> {
        let valor = |nome| self.atributo(nome)?.downcast::<NSValue>().ok();
        Some(NSRect::new(
            valor("AXPosition")?.get_point()?,
            valor("AXSize")?.get_size()?,
        ))
    }

    fn filhos(&self) -> Vec<Elemento> {
        let filhos = self.atributo("AXChildren");
        let filhos = filhos.and_then(|f| f.downcast::<NSArray>().ok());
        filhos.iter().flat_map(|f| f.iter()).map(Elemento).collect()
    }

    fn json(&self) -> String {
        let filhos: Vec<String> = self
            .filhos()
            .iter()
            .filter(|f| f.0.downcast_ref::<NSWindow>().is_none())
            .map(Elemento::json)
            .collect();
        format!(
            "{{\"papel\":{},\"tipo\":{},\"nome\":{},\"ajuda\":{},\"ligado\":{},\"foco\":{},\"filhos\":[{}]}}",
            texto(&self.papel()),
            texto(&self.texto("AXSubrole")),
            texto(&self.nome()),
            texto(&self.texto("AXHelp")),
            self.ligado(),
            self.sim("AXFocused") == Some(true),
            filhos.join(",")
        )
    }

    fn achar(self, nome: &str) -> Option<Elemento> {
        if self.papel() == "AXButton" && self.nome() == nome {
            return Some(self);
        }
        self.filhos().into_iter().find_map(|f| f.achar(nome))
    }
}

fn elemento(objeto: &NSWindow) -> Elemento {
    let objeto: &AnyObject = objeto;
    Elemento(objeto.retain())
}

/// A janela que responde agora: a folha, se há uma.
fn da_frente(controle: &Controle) -> Retained<NSWindow> {
    let janela = &controle.partes().janela;
    janela.attachedSheet().unwrap_or_else(|| janela.clone())
}

fn ler(controle: &Controle) -> String {
    let janela = &controle.partes().janela;
    janela.layoutIfNeeded();
    let folha = janela.attachedSheet().map_or("null".to_owned(), |folha| {
        folha.layoutIfNeeded();
        assert_eq!(folha.alphaValue(), 0.0, "a folha do teste apareceu");
        elemento(&folha).json()
    });
    format!(
        "{{\"janela\":{},\"folha\":{folha}}}",
        elemento(janela).json()
    )
}

fn clicar(controle: &Controle, nome: &str) -> Result<(), String> {
    let janela = da_frente(controle);
    janela.layoutIfNeeded();
    let achado = elemento(&janela)
        .achar(nome)
        .ok_or_else(|| format!("{nome} não está na janela"))?;
    if !achado.ligado() {
        return Err(format!("{nome} está desligado"));
    }
    clicar_no(&janela, &achado)
}

/// Aperta e solta o botão do mouse no meio do elemento. Quem recebe é o que estiver na frente nesse
/// ponto.
fn clicar_no(janela: &NSWindow, alvo: &Elemento) -> Result<(), String> {
    let onde = alvo.lugar().ok_or("o botão não diz onde está")?;
    let onde = janela.convertRectFromScreen(onde);
    let ponto = NSPoint::new(
        onde.origin.x + onde.size.width / 2.0,
        onde.origin.y + onde.size.height / 2.0,
    );
    let evento = |tipo| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            tipo,
            ponto,
            NSEventModifierFlags::empty(),
            NSProcessInfo::processInfo().systemUptime(),
            janela.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
        .ok_or_else(|| "o AppKit não criou o clique".to_owned())
    };
    let apertado = evento(NSEventType::LeftMouseDown)?;
    let recebe = moldura(janela)?.hitTest(ponto);
    let recebe = recebe.ok_or("não há nada nesse ponto da janela")?;
    if recebe.acceptsFirstMouse(Some(&apertado)) {
        let solto = evento(NSEventType::LeftMouseUp)?;
        // Uns controles esperam o solto na fila do processo antes de devolver, e outros o recebem depois.
        NSApplication::sharedApplication(janela.mtm()).postEvent_atStart(&solto, true);
        janela.sendEvent(&apertado);
        return Ok(());
    }
    // O AppKit não aceita num botão que apaga o clique que também ativaria o programa, e o do teste nunca é
    // o ativo. Esse vai como o VoiceOver o aperta, depois de se ver que é ele que está nesse ponto.
    let e_ele = recebe
        .downcast_ref::<NSButton>()
        .and_then(|b| b.cell())
        .is_some_and(|c| std::ptr::eq(Retained::as_ptr(&c).cast(), Retained::as_ptr(&alvo.0)));
    if !e_ele {
        return Err("há outra coisa na frente do botão".into());
    }
    // SAFETY: o elemento é a célula do botão, que atende a esta ação.
    let () = unsafe { msg_send![&alvo.0, accessibilityPerformAction: ns_string!("AXPress")] };
    Ok(())
}

/// A vista de cima, com a barra de título e o conteúdo. A origem dela é a da janela.
fn moldura(janela: &NSWindow) -> Result<Retained<NSView>, String> {
    let conteudo = janela.contentView().ok_or("janela sem conteúdo")?;
    // SAFETY: a vista vive com a janela.
    unsafe { conteudo.superview() }.ok_or_else(|| "janela sem moldura".into())
}

fn pelo_menu(controle: &Controle, resto: &str) -> Result<(), String> {
    let (app, item) = resto.split_once(';').ok_or("menu pede APP;ITEM")?;
    let menu = controle.partes().lista.menu_de(app);
    let menu = menu.ok_or_else(|| format!("{app} não está na lista"))?;
    acionar(&menu, item)
}

fn acionar(menu: &NSMenu, item: &str) -> Result<(), String> {
    let lugar = menu.indexOfItemWithTitle(&NSString::from_str(item));
    if lugar < 0 {
        return Err(format!("{item} não está no menu"));
    }
    if !menu.itemAtIndex(lugar).is_some_and(|i| i.isEnabled()) {
        return Err(format!("{item} está desligado"));
    }
    menu.performActionForItemAtIndex(lugar);
    Ok(())
}

fn pelo_menu_do_programa(controle: &Controle, item: &str) -> Result<(), String> {
    let menus = NSApplication::sharedApplication(controle.mtm()).mainMenu();
    let do_programa = menus.and_then(|m| m.itemAtIndex(0)?.submenu());
    let do_programa = do_programa.ok_or("sem o menu do programa")?;
    acionar(&do_programa, item)
}

/// Pela área de transferência do teste, e a quem está com o teclado na folha: é o que os itens do menu Editar
/// fazem. Eles não passam por aqui porque a aplicação só os entrega à janela do teclado para o macOS.
fn colar(controle: &Controle, texto: &str) -> Result<(), String> {
    let area = NSPasteboard::generalPasteboard();
    area.clearContents();
    // SAFETY: constante do AppKit.
    area.setString_forType(&NSString::from_str(texto), unsafe {
        NSPasteboardTypeString
    });
    let com_teclado = da_frente(controle).firstResponder();
    let com_teclado = com_teclado.ok_or("ninguém está com o teclado")?;
    for acao in [sel!(selectAll:), sel!(paste:)] {
        // SAFETY: as duas ações recebem quem pede, que pode ser nulo.
        if !unsafe { com_teclado.tryToPerform_with(acao, None) } {
            return Err("quem está com o teclado não aceita um texto".into());
        }
    }
    Ok(())
}

fn licencas(controle: &Controle) -> Result<String, String> {
    pelo_menu_do_programa(controle, "Licenças e avisos")?;
    let aberta = controle.ivars().licencas.borrow();
    let rolagem = aberta.as_ref().and_then(|j| j.contentView());
    let rolagem = rolagem.and_then(|v| v.downcast::<NSScrollView>().ok());
    let texto = rolagem.and_then(|r| r.documentView()?.downcast::<NSTextView>().ok());
    let texto = texto.ok_or("a janela das licenças não abriu")?;
    Ok(texto.string().to_string())
}

define_class!(
    // SAFETY: NSObject não tem exigência para subclasse, e o arrasto não implementa Drop.
    #[unsafe(super(NSObject))]
    #[name = "APKRuntimeArrastoDeTeste"]
    #[ivars = Retained<NSPasteboard>]
    struct Arrasto;

    impl Arrasto {
        #[unsafe(method_id(draggingPasteboard))]
        fn area(&self) -> Retained<NSPasteboard> {
            self.ivars().clone()
        }
    }
);

/// Se a janela aceitou o arquivo. O arrasto vai pela vista que o AppKit escolheria, com uma área só dele.
fn arrastar(controle: &Controle, arquivo: &str, soltar: bool) -> bool {
    let area = NSPasteboard::pasteboardWithUniqueName();
    let endereco = NSURL::fileURLWithPath(&NSString::from_str(arquivo));
    let endereco = endereco.absoluteString().expect("endereço de arquivo");
    // SAFETY: constante do AppKit.
    area.setString_forType(&endereco, unsafe { NSPasteboardTypeFileURL });
    let alocado = Arrasto::alloc().set_ivars(area.clone());
    // SAFETY: init de NSObject.
    let arrasto: Retained<Arrasto> = unsafe { msg_send![super(alocado), init] };
    let fundo = da_frente(controle).contentView().expect("janela com fundo");
    // SAFETY: o fundo das duas janelas é um Fundo, que só pede ao arrasto a área.
    let aceito = unsafe {
        let entrou: NSDragOperation = msg_send![&fundo, draggingEntered: &*arrasto];
        match (entrou, soltar) {
            (NSDragOperation::None, _) => false,
            (_, false) => true,
            (_, true) => msg_send![&fundo, performDragOperation: &*arrasto],
        }
    };
    // SAFETY: a área é só deste arrasto, que terminou.
    let () = unsafe { msg_send![&area, releaseGlobally] };
    aceito
}

/// O código da tecla no teclado do Mac.
fn tecla(nome: &str) -> Option<u16> {
    Some(match nome {
        "o" => 31,
        "i" => 34,
        "return" => 36,
        "apagar" => 51,
        "esc" => 53,
        "baixo" => 125,
        _ => return None,
    })
}

/// Num campo de texto, a tecla passa antes pelo método de entrada, que só atende o programa ativo. O que ele
/// devolve ao texto é a ordem que corresponde à tecla.
fn ordem_do_texto(janela: &NSWindow, tecla: &str) -> Option<(Retained<NSTextView>, Sel)> {
    let texto = janela.firstResponder()?.downcast::<NSTextView>().ok()?;
    let ordem = match tecla {
        "return" => sel!(insertNewline:),
        "esc" => sel!(cancelOperation:),
        _ => return None,
    };
    Some((texto, ordem))
}

fn apertar(controle: &Controle, nome: &str) -> Result<(), String> {
    let (comando, simples) = match nome.strip_prefix("cmd+") {
        Some(simples) => (true, simples),
        None => (false, nome),
    };
    let codigo = tecla(simples).ok_or_else(|| format!("tecla desconhecida: {nome}"))?;
    let modificadoras = Modificadoras {
        comando,
        ..Modificadoras::default()
    };
    let janela = da_frente(controle);
    let do_teste = janela.downcast_ref::<JanelaDeTeste>();
    let do_teste = do_teste.expect("a janela é de teste").ivars();
    do_teste.set(true);
    janela.becomeKeyWindow();
    // O programa do teste nunca é o ativo, e a aplicação não lhe entregaria a tecla. A ordem é a dela: com o
    // Comando, a janela e depois a barra de menus; sem ele, quem está com o teclado.
    let apertada = evento_do_layout(true, codigo, modificadoras);
    if let Some(ordem) = ordem_do_texto(&janela, nome) {
        // SAFETY: a ordem é uma das que o texto recebe do teclado, com quem pede, que pode ser nulo.
        let () = unsafe { msg_send![&ordem.0, doCommandBySelector: ordem.1] };
    } else if !comando {
        janela.sendEvent(&apertada);
        janela.sendEvent(&evento_do_layout(false, codigo, modificadoras));
    } else if !janela.performKeyEquivalent(&apertada)
        && let Some(menus) = NSApplication::sharedApplication(janela.mtm()).mainMenu()
    {
        menus.performKeyEquivalent(&apertada);
    }
    do_teste.set(false);
    janela.resignKeyWindow();
    Ok(())
}

/// A janela inteira, com a barra de título, desenhada por ela mesma.
fn fotografar(controle: &Controle, resto: &str) -> Result<(), String> {
    let (qual, arquivo) = resto
        .split_once(' ')
        .ok_or("foto pede janela|folha|licencas e o arquivo")?;
    let principal = &controle.partes().janela;
    let janela = match qual {
        "folha" => principal.attachedSheet().ok_or("não há folha aberta")?,
        "licencas" => {
            let aberta = controle.ivars().licencas.borrow();
            aberta.clone().ok_or("as licenças não estão abertas")?
        }
        _ => principal.clone(),
    };
    let do_teste = janela.title();
    let titulo = do_teste.to_string();
    janela.setTitle(&NSString::from_str(
        titulo.rsplit_once(": ").map_or(titulo.as_str(), |(_, t)| t),
    ));
    let png = foto(&janela);
    janela.setTitle(&do_teste);
    std::fs::write(arquivo, png?).map_err(|e| format!("{arquivo}: {e}"))
}

fn foto(janela: &NSWindow) -> Result<Vec<u8>, String> {
    janela.layoutIfNeeded();
    let moldura = moldura(janela)?;
    let area = moldura.bounds();
    // SAFETY: sem planos, o AppKit aloca a memória da imagem, no formato dado.
    let imagem = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            (area.size.width * ESCALA_DA_FOTO) as isize,
            (area.size.height * ESCALA_DA_FOTO) as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }
    .ok_or("sem memória para a foto")?;
    imagem.setSize(area.size);
    // O vidro do macOS 26 em volta dos itens da barra é feito na tela, e não aqui: na foto viraria uma
    // mancha branca por cima do botão.
    let vidros = vidros_de(&moldura);
    vidros.iter().for_each(|v| v.setHidden(true));
    moldura.cacheDisplayInRect_toBitmapImageRep(area, &imagem);
    vidros.iter().for_each(|v| v.setHidden(false));
    // SAFETY: nenhuma propriedade.
    let png = unsafe {
        imagem.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    Ok(png.ok_or("a foto não virou PNG")?.to_vec())
}

fn vidros_de(vista: &NSView) -> Vec<Retained<NSView>> {
    let Some(vidro) = AnyClass::get(c"NSGlassEffectView") else {
        return Vec::new();
    };
    let mut achados = Vec::new();
    for filha in vista.subviews().iter() {
        if filha.isKindOfClass(vidro) {
            achados.push(filha);
        } else {
            achados.extend(vidros_de(&filha));
        }
    }
    achados
}
