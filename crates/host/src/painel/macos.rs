// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela do APK Runtime no macOS (ADR 0049), com os controles do AppKit. Tudo aqui roda na thread
//! principal, menos `mudou` e `abrir_app`.

#[path = "macos/faixa.rs"]
mod faixa;
#[path = "macos/folha.rs"]
mod folha;
#[path = "macos/fundo.rs"]
mod fundo;
#[path = "macos/licencas.rs"]
mod licencas;
#[path = "macos/lista.rs"]
mod lista;
#[path = "macos/menus.rs"]
mod menus;
#[path = "macos/novidade.rs"]
mod novidade;
#[path = "macos/pecas.rs"]
mod pecas;
#[path = "macos/teste.rs"]
mod teste;

use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::CString;
use std::io;
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSApplicationTerminateReply, NSBox, NSBoxType, NSControlTextEditingDelegate, NSMenu,
    NSMenuDelegate, NSModalResponseOK, NSOpenPanel, NSOpenSavePanelDelegate, NSRunningApplication,
    NSStackView, NSTableColumn, NSTableView, NSTableViewDataSource, NSTableViewDelegate, NSToolbar,
    NSToolbarDelegate, NSToolbarDisplayMode, NSToolbarFlexibleSpaceItemIdentifier, NSToolbarItem,
    NSToolbarItemIdentifier, NSUserInterfaceLayoutOrientation, NSView, NSWindow, NSWindowDelegate,
    NSWindowStyleMask, NSWindowToolbarStyle, NSWorkspace, NSWorkspaceOpenConfiguration,
};
use objc2_foundation::{
    NSArray, NSEdgeInsets, NSError, NSInteger, NSNotification, NSObject, NSObjectProtocol, NSSize,
    NSString, NSURL, ns_string,
};

use self::faixa::Faixa;
use self::folha::JanelaDaFolha;
use self::fundo::Fundo;
use self::lista::Lista;
use self::menus::Menus;
use self::novidade::FaixaDaNovidade;
use super::{Acao, Botao, Comando, Conteudo, Simbolo, Tela, TipoDeAviso};
use crate::hospedeiro::macos::{fixar_aparencia, na_principal, sessao_grafica, usar_area_de_teste};

/// O código da tecla Esc no teclado do Mac.
const ESC: u16 = 53;
const TITULO: &str = "APK Runtime";
const TAMANHO: NSSize = NSSize::new(560.0, 420.0);
const MENOR_TAMANHO: NSSize = NSSize::new(440.0, 300.0);

thread_local! {
    static CONTROLE: OnceCell<Retained<Controle>> = const { OnceCell::new() };
}

/// O que a janela é e o que ela mostra agora.
struct Estado {
    conteudo: Arc<dyn Conteudo>,
    partes: OnceCell<Partes>,
    folha: RefCell<Option<JanelaDaFolha>>,
    tela: RefCell<Tela>,
    licencas: RefCell<Option<Retained<NSWindow>>>,
    /// A pessoa mandou encerrar no meio de um trabalho: o processo termina quando ele acabar.
    encerrando: Cell<bool>,
    /// O último trabalho ou aviso que o VoiceOver disse.
    anunciado: RefCell<Option<String>>,
    /// Nulo na janela da pessoa.
    teste: Option<DoTeste>,
}

/// O que não pode aparecer nem ser dito em voz alta no teste.
#[derive(Default)]
struct DoTeste {
    /// O que responde à próxima escolha de arquivo.
    escolha: RefCell<Option<PathBuf>>,
    anuncios: RefCell<Vec<String>>,
}

struct Partes {
    janela: Retained<NSWindow>,
    barra: Retained<NSToolbar>,
    novidade: FaixaDaNovidade,
    separador_da_novidade: Retained<NSBox>,
    lista: Lista,
    separador: Retained<NSBox>,
    faixa: Faixa,
    menus: Menus,
}

define_class!(
    // SAFETY: NSObject não tem exigência para subclasse, e o controle não implementa Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "APKRuntimeControleDoPainel"]
    #[ivars = Estado]
    struct Controle;

    unsafe impl NSObjectProtocol for Controle {}

    impl Controle {
        /// A ação de todo botão e item de menu: o que ele pede vai no objeto que ele representa.
        #[unsafe(method(pedir:))]
        fn pedir(&self, quem: &AnyObject) {
            if let Some(comando) = pecas::comando_de(quem) {
                self.atender(comando);
            }
        }

        #[unsafe(method(abrirApp:))]
        fn abrir_app(&self, _lista: &AnyObject) {
            self.abrir_a_linha(self.partes().lista.clicada());
        }
    }

    impl Controle {
        #[unsafe(method(seguirDoCampo:))]
        fn seguir_do_campo(&self, _quem: &AnyObject) {
            let folha = self.ivars().tela.borrow().folha.clone();
            let principal = folha.and_then(|f| f.botoes.into_iter().last());
            if let Some(principal) = principal.filter(|b| b.ligado) {
                self.atender(principal.comando);
            }
        }

        #[unsafe(method(mostrarDetalhes:))]
        fn mostrar_detalhes(&self, _quem: &AnyObject) {
            if let Some(folha) = &*self.ivars().folha.borrow() {
                folha.alternar_detalhes();
            }
        }
    }

    impl Controle {
        #[unsafe(method(mostrarLicencas:))]
        fn mostrar_licencas(&self, _quem: Option<&AnyObject>) {
            let mut aberta = self.ivars().licencas.borrow_mut();
            let janela = aberta.get_or_insert_with(|| {
                let arquivo = self.ivars().conteudo.licencas();
                licencas::janela(self.mtm(), &arquivo, self.de_teste())
            });
            self.mostrar(janela);
        }
    }

    unsafe impl NSApplicationDelegate for Controle {
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn terminar_sem_janela(&self, _aplicacao: &NSApplication) -> bool {
            true
        }

        // Instalar, trocar o APK e remover vão até o fim, se já começaram a mudar o app. O preparo do Runtime
        // pode parar em qualquer ponto.
        #[unsafe(method(applicationShouldTerminate:))]
        fn encerrar(&self, _aplicacao: &NSApplication) -> NSApplicationTerminateReply {
            if self.ivars().conteudo.encerrar() {
                return NSApplicationTerminateReply::TerminateNow;
            }
            self.ivars().encerrando.set(true);
            NSApplicationTerminateReply::TerminateLater
        }

        // Enquanto a janela estava atrás, um app pode ter sido aberto ou fechado.
        #[unsafe(method(applicationDidBecomeActive:))]
        fn ficou_na_frente(&self, _aviso: &NSNotification) {
            self.ivars().conteudo.fazer(Acao::Recarregar);
        }
    }

    unsafe impl NSWindowDelegate for Controle {
        // Sem a principal, a das licenças não segura o programa aberto.
        #[unsafe(method(windowWillClose:))]
        fn fechou(&self, _aviso: &NSNotification) {
            if let Some(licencas) = self.ivars().licencas.take() {
                licencas.close();
            }
        }
    }

    unsafe impl NSToolbarDelegate for Controle {
        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn itens_de_inicio(&self, _barra: &NSToolbar) -> Retained<NSArray<NSToolbarItemIdentifier>> {
            // SAFETY: constante do AppKit.
            NSArray::from_slice(&[unsafe { NSToolbarFlexibleSpaceItemIdentifier }])
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn itens_possiveis(&self, _barra: &NSToolbar) -> Retained<NSArray<NSToolbarItemIdentifier>> {
            // SAFETY: constante do AppKit.
            NSArray::from_slice(&[unsafe { NSToolbarFlexibleSpaceItemIdentifier }, item_escolher()])
        }

        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item(
            &self,
            _barra: &NSToolbar,
            nome: &NSToolbarItemIdentifier,
            _entra: bool,
        ) -> Option<Retained<NSToolbarItem>> {
            let mtm = self.mtm();
            let escolher = &self.ivars().tela.borrow().escolher;
            let item = NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(mtm), nome);
            let texto = NSString::from_str(&escolher.texto);
            item.setLabel(&texto);
            item.setView(Some(&pecas::botao(mtm, self, escolher)));
            Some(item)
        }
    }

    unsafe impl NSControlTextEditingDelegate for Controle {}

    unsafe impl NSTableViewDataSource for Controle {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn quantos_apps(&self, _lista: &NSTableView) -> NSInteger {
            // O AppKit pergunta uma vez antes de a janela estar pronta.
            self.ivars()
                .partes
                .get()
                .map_or(0, |p| p.lista.quantos() as NSInteger)
        }
    }

    unsafe impl NSTableViewDelegate for Controle {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn linha(
            &self,
            _lista: &NSTableView,
            _coluna: Option<&NSTableColumn>,
            linha: NSInteger,
        ) -> Option<Retained<NSView>> {
            self.partes().lista.vista_da_linha(linha as usize)
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn mudou_a_escolha(&self, _aviso: &NSNotification) {
            if let Some(partes) = self.ivars().partes.get() {
                partes.menus.mostrar_app(self, partes.lista.escolhida());
            }
        }
    }

    unsafe impl NSMenuDelegate for Controle {
        // O menu do botão direito, que é do app debaixo do ponteiro.
        #[unsafe(method(menuNeedsUpdate:))]
        fn encher_menu(&self, menu: &NSMenu) {
            let botoes = self.partes().lista.clicada().map(|app| app.botoes);
            menus::encher(self, menu, 0, &botoes.unwrap_or_default());
        }
    }

    unsafe impl NSOpenSavePanelDelegate for Controle {
        #[unsafe(method(panel:shouldEnableURL:))]
        fn aceita_na_escolha(&self, _painel: &AnyObject, endereco: &NSURL) -> bool {
            endereco.hasDirectoryPath() || e_apk(&caminho(endereco).unwrap_or_default())
        }
    }
);

fn item_escolher() -> &'static NSString {
    ns_string!("escolher")
}

fn caminho(endereco: &NSURL) -> Option<PathBuf> {
    endereco.path().map(|c| PathBuf::from(c.to_string()))
}

fn e_apk(arquivo: &Path) -> bool {
    arquivo
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("apk"))
}

impl Controle {
    fn novo(mtm: MainThreadMarker, conteudo: Arc<dyn Conteudo>, de_teste: bool) -> Retained<Self> {
        let tela = RefCell::new(conteudo.tela());
        let alocado = Controle::alloc(mtm).set_ivars(Estado {
            conteudo,
            partes: OnceCell::new(),
            folha: RefCell::new(None),
            licencas: RefCell::new(None),
            tela,
            encerrando: Cell::new(false),
            anunciado: RefCell::default(),
            teste: de_teste.then(DoTeste::default),
        });
        // SAFETY: init de NSObject.
        unsafe { msg_send![super(alocado), init] }
    }

    fn de_teste(&self) -> bool {
        self.ivars().teste.is_some()
    }

    fn partes(&self) -> &Partes {
        self.ivars().partes.get().expect("a janela está montada")
    }

    fn montar(&self) {
        let mtm = self.mtm();
        let estilo = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;
        let janela = pecas::janela(mtm, TITULO, TAMANHO, estilo, self.de_teste());
        let barra = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), ns_string!("painel"));
        barra.setDelegate(Some(ProtocolObject::from_ref(self)));
        barra.setDisplayMode(NSToolbarDisplayMode::IconOnly);
        barra.setAllowsUserCustomization(false);
        janela.setToolbar(Some(&barra));
        janela.setToolbarStyle(NSWindowToolbarStyle::Unified);
        janela.setDelegate(Some(ProtocolObject::from_ref(self)));
        let lista = Lista::nova(mtm, self, &self.ivars().tela.borrow());
        let faixa = Faixa::nova(mtm, self);
        let novidade = FaixaDaNovidade::nova(mtm, self, &self.ivars().tela.borrow());
        let [separador, separador_da_novidade] = [(); 2].map(|()| {
            let separador = NSBox::new(mtm);
            separador.setBoxType(NSBoxType::Separator);
            separador
        });
        let fundo = Fundo::novo(mtm);
        let itens: [&NSView; 5] = [
            novidade.vista(),
            &separador_da_novidade,
            lista.vista(),
            &separador,
            faixa.vista(),
        ];
        let pilha = NSStackView::stackViewWithViews(&NSArray::from_slice(&itens), mtm);
        pilha.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        pilha.setSpacing(0.0);
        pilha.setTranslatesAutoresizingMaskIntoConstraints(false);
        for vista in [novidade.vista(), faixa.vista()] {
            vista.setEdgeInsets(NSEdgeInsets {
                top: 10.0,
                left: 16.0,
                bottom: 10.0,
                right: 16.0,
            });
        }
        fundo.addSubview(&pilha);
        pecas::prender(&pilha, &fundo);
        for item in itens {
            pecas::ativar(&[item
                .widthAnchor()
                .constraintEqualToAnchor(&pilha.widthAnchor())]);
        }
        janela.setContentView(Some(&fundo));
        janela.setContentMinSize(MENOR_TAMANHO);
        janela.setContentSize(TAMANHO);
        janela.setInitialFirstResponder(Some(lista.tabela()));
        janela.center();
        if !self.de_teste() {
            janela.setFrameAutosaveName(ns_string!("painel"));
        }
        let menus = Menus::novos(self, TITULO);
        let partes = Partes {
            janela,
            barra,
            novidade,
            separador_da_novidade,
            lista,
            separador,
            faixa,
            menus,
        };
        assert!(self.ivars().partes.set(partes).is_ok(), "montada uma vez");
    }

    /// Põe na janela a tela de agora, mudando só o que é diferente: o foco do teclado e o que o VoiceOver
    /// está lendo ficam onde estão.
    fn desenhar(&self) {
        let tela = self.ivars().conteudo.tela();
        self.ivars().tela.replace(tela.clone());
        let partes = self.partes();
        let com_folha = tela.folha.is_some();
        partes.lista.mostrar(self, &tela);
        if !tela.apps.is_empty() {
            self.dar_o_teclado_a_lista();
        }
        partes.novidade.mostrar(tela.novidade.as_ref());
        partes
            .separador_da_novidade
            .setHidden(tela.novidade.is_none());
        partes.menus.mostrar_do_programa(self, &tela);
        partes.menus.mostrar_escolher(self, &tela.escolher);
        partes.menus.mostrar_app(self, partes.lista.escolhida());
        self.mostrar_escolher(&tela.escolher, !tela.apps.is_empty());
        let (trabalho, aviso) = (tela.trabalho.as_ref(), tela.aviso.as_ref());
        partes
            .separador
            .setHidden(com_folha || (trabalho.is_none() && aviso.is_none()));
        partes.faixa.mostrar(
            trabalho.filter(|_| !com_folha),
            aviso.filter(|_| !com_folha),
        );
        let preparo = tela.centro.as_ref().and_then(|c| match c.simbolo {
            Simbolo::App => None,
            Simbolo::Preparo => Some(c.titulo.clone()),
            Simbolo::Falha => Some(format!("{}. {}", c.titulo, c.texto)),
        });
        self.anunciar(
            trabalho
                .map(|t| t.texto.as_str())
                .or(aviso.map(|a| a.texto.as_str()))
                .or(preparo.as_deref()),
        );
        let mut aberta = self.ivars().folha.borrow_mut();
        let mesma = match (&*aberta, &tela.folha) {
            (Some(aberta), Some(folha)) => aberta.serve(folha),
            (None, None) => true,
            _ => false,
        };
        if !mesma && let Some(antiga) = aberta.take() {
            antiga.fechar(&partes.janela);
        }
        if let Some(folha) = &tela.folha {
            let nova = aberta.is_none();
            let janela = aberta.get_or_insert_with(|| JanelaDaFolha::nova(self, folha));
            janela.mostrar(folha, trabalho, aviso);
            if nova {
                janela.abrir(&partes.janela);
            }
        }
        drop(aberta);
        if tela.trabalho.is_none() && self.ivars().encerrando.take() {
            // O que falhou, ou ficou por fazer, a pessoa lê antes. Encerrar de novo, com isso na tela, encerra.
            let falhou = tela.aviso.is_some_and(|a| a.tipo == TipoDeAviso::Falha);
            if falhou {
                self.mostrar(&partes.janela);
            }
            NSApplication::sharedApplication(self.mtm()).replyToApplicationShouldTerminate(!falhou);
        }
    }

    /// Põe a janela na frente, também se a pessoa a tinha fechado. A do teste continua sem aparecer.
    fn mostrar(&self, janela: &NSWindow) {
        if self.de_teste() {
            janela.orderBack(None);
        } else {
            janela.makeKeyAndOrderFront(None);
        }
    }

    /// A lista escondida perde o teclado, e o AppKit não o devolve quando ela volta.
    fn dar_o_teclado_a_lista(&self) {
        let Partes { janela, lista, .. } = self.partes();
        let com_teclado = janela.firstResponder();
        if com_teclado.is_none_or(|quem| quem.downcast_ref::<NSWindow>().is_some()) {
            janela.makeFirstResponder(Some(lista.tabela()));
        }
    }

    /// Com a lista vazia, o botão de escolher está no meio da janela, e não na barra.
    fn mostrar_escolher(&self, escolher: &Botao, na_barra: bool) {
        let barra = &self.partes().barra;
        let itens = barra.items();
        let atual = itens
            .iter()
            .position(|i| &*i.itemIdentifier() == item_escolher());
        match atual {
            Some(lugar) if !na_barra => barra.removeItemAtIndex(lugar as NSInteger),
            Some(lugar) => {
                if let Some(vista) = itens.objectAtIndex(lugar).view() {
                    pecas::mudar_botao(&vista, escolher);
                }
            }
            None if na_barra => barra
                .insertItemWithItemIdentifier_atIndex(item_escolher(), itens.count() as NSInteger),
            None => {}
        }
    }

    fn atender(&self, comando: Comando) {
        match comando {
            Comando::Fazer(acao) => {
                self.ivars().conteudo.fazer(acao);
            }
            Comando::EscolherArquivo { para } => self.escolher_arquivo(para),
            Comando::EnviarCampo(folha) => {
                let aberta = self.ivars().folha.borrow();
                let endereco = aberta.as_ref().map(JanelaDaFolha::escrito);
                drop(aberta);
                self.ivars().conteudo.fazer(Acao::Entender {
                    folha,
                    endereco: endereco.unwrap_or_default(),
                });
            }
        }
    }

    /// O VoiceOver diz o que começou e como terminou sem a pessoa procurar a faixa.
    fn anunciar(&self, texto: Option<&str>) {
        let texto = texto.map(str::to_owned);
        if self.ivars().anunciado.replace(texto.clone()) == texto {
            return;
        }
        let Some(texto) = texto else { return };
        match &self.ivars().teste {
            Some(teste) => teste.anuncios.borrow_mut().push(texto),
            None => pecas::anunciar(self.mtm(), &texto),
        }
    }

    /// A tecla Esc: fecha a folha sem mudar nada ou, sem folha, cancela o trabalho ou fecha o aviso.
    fn sair(&self) {
        let tela = self.ivars().tela.borrow();
        let folha = tela.folha.clone();
        let do_trabalho = tela.trabalho.as_ref().map(|t| t.cancelar.clone());
        let do_aviso = tela.aviso.as_ref().map(|a| a.fechar.clone());
        drop(tela);
        let sair = match folha {
            Some(folha) => folha.botoes.into_iter().next(),
            None => do_trabalho.unwrap_or(do_aviso),
        };
        if let Some(sair) = sair.filter(|b| b.ligado) {
            self.atender(sair.comando);
        }
    }

    fn abrir_a_linha(&self, app: Option<super::LinhaDeApp>) {
        let abrir = app.and_then(|app| app.botoes.into_iter().next());
        if let Some(abrir) = abrir.filter(|b| b.ligado) {
            self.atender(abrir.comando);
        }
    }

    fn examinar(&self, arquivo: PathBuf, para: Option<String>) -> bool {
        self.ivars()
            .conteudo
            .fazer(Acao::Examinar { arquivo, para })
    }

    fn escolher_arquivo(&self, para: Option<String>) {
        if let Some(teste) = &self.ivars().teste {
            if let Some(arquivo) = teste.escolha.take() {
                self.examinar(arquivo, para);
            }
            return;
        }
        let painel = NSOpenPanel::openPanel(self.mtm());
        painel.setCanChooseDirectories(false);
        painel.setAllowsMultipleSelection(false);
        painel.setMessage(Some(ns_string!("Escolha o APK de um app.")));
        painel.setPrompt(Some(ns_string!("Escolher")));
        // SAFETY: o controle vive até o fim do processo.
        unsafe { painel.setDelegate(Some(ProtocolObject::from_ref(self))) };
        let (escolhido, controle) = (painel.clone(), self.retain());
        let ao_escolher = RcBlock::new(move |resposta| {
            if resposta != NSModalResponseOK {
                return;
            }
            if let Some(arquivo) = escolhido.URL().as_deref().and_then(caminho) {
                controle.examinar(arquivo, para.clone());
            }
        });
        painel.beginSheetModalForWindow_completionHandler(&self.partes().janela, &ao_escolher);
    }
}

/// Usa o controle da janela, se ela já existe.
fn com_o_controle<R>(uso: impl FnOnce(&Controle) -> R) -> Option<R> {
    CONTROLE.with(|c| c.get().map(|controle| uso(controle)))
}

pub fn mudou() {
    na_principal(|_| {
        com_o_controle(Controle::desenhar);
    });
}

pub fn abrir(conteudo: Arc<dyn Conteudo>, de_teste: bool) -> io::Result<()> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| io::Error::other("a janela é aberta na thread principal do processo"))?;
    sessao_grafica()?;
    let aplicacao = NSApplication::sharedApplication(mtm);
    if de_teste {
        aplicacao.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        usar_area_de_teste();
        fixar_aparencia(mtm, false);
    } else {
        aplicacao.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    }
    let controle = Controle::novo(mtm, conteudo, de_teste);
    controle.montar();
    aplicacao.setDelegate(Some(ProtocolObject::from_ref(&*controle)));
    controle.desenhar();
    let janela = controle.partes().janela.clone();
    CONTROLE.with(|c| assert!(c.set(controle).is_ok(), "uma janela por processo"));
    if de_teste {
        janela.orderBack(None);
        teste::ouvir();
    } else {
        janela.makeKeyAndOrderFront(None);
        aplicacao.activate();
    }
    aplicacao.run();
    Ok(())
}

pub fn abrir_app(app: &Path) -> Result<(), String> {
    let endereco = NSURL::fileURLWithPath(&NSString::from_str(&app.to_string_lossy()));
    let (aberto, espera) = mpsc::channel();
    let ao_abrir = RcBlock::new(
        move |_processo: *mut NSRunningApplication, erro: *mut NSError| {
            // SAFETY: nulo ou um erro válido durante a chamada.
            let motivo = unsafe { erro.as_ref() }.map(|e| e.localizedDescription().to_string());
            // Quem espera só vai embora depois da resposta.
            let _ = aberto.send(motivo.map_or(Ok(()), Err));
        },
    );
    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(
        &endereco,
        &NSWorkspaceOpenConfiguration::configuration(),
        Some(&ao_abrir),
    );
    espera
        .recv()
        .unwrap_or_else(|_| Err("o macOS não respondeu".into()))
}

pub fn so_de_leitura(pasta: &Path) -> io::Result<bool> {
    let caminho = CString::new(pasta.as_os_str().as_bytes())?;
    let mut disco = MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: o caminho termina em NUL, e a chamada preenche a estrutura quando devolve zero.
    unsafe {
        if libc::statfs(caminho.as_ptr(), disco.as_mut_ptr()) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(disco.assume_init().f_flags & libc::MNT_RDONLY as u32 != 0)
    }
}
