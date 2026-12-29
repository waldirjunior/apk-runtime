// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O hospedeiro do macOS: o AppKit na thread principal do processo, que roda o laço da aplicação
//! (`executar`), e a VM em outra thread, que pede a janela e entrega quadros por esta implementação.
//! Tudo o que toca o AppKit vai para a fila principal do libdispatch; quem pede não espera, salvo
//! a leitura da janela para os testes. Os buffers são `IOSurface` em RGBA: o Skia escreve na
//! memória deles pela CPU, e a janela os mostra como conteúdo de uma camada do Core Animation, sem
//! cópia; o servidor de janelas os marca em uso enquanto os lê. O que a janela recebe do sistema
//! vai para a fila de eventos na própria thread principal.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use objc2::encode::{Encoding, RefEncode};
use objc2::ffi::class_addProtocol;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{
    AnyClass, AnyObject, AnyProtocol, Bool, Imp, ProtocolBuilder, ProtocolObject, Sel,
};
use objc2::{
    AllocAnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class,
    msg_send, sel,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType, NSColor, NSEvent,
    NSEventMask, NSEventModifierFlags, NSEventType, NSImage, NSMenu, NSMenuItem, NSPasteboard,
    NSPasteboardTypeString, NSScreen, NSTextInputClient, NSView, NSWindow,
    NSWindowCollectionBehavior, NSWindowDelegate, NSWindowDidBecomeKeyNotification,
    NSWindowDidResignKeyNotification, NSWindowOcclusionState, NSWindowStyleMask,
};
use objc2_foundation::{
    NSActivityOptions, NSAppleEventDescriptor, NSAppleEventManager, NSAppleEventSendOptions,
    NSArray, NSAttributedString, NSAttributedStringKey, NSBundle, NSData, NSDefaultRunLoopMode,
    NSDictionary, NSNotFound, NSNotification, NSNotificationCenter, NSNull, NSNumber, NSObject,
    NSObjectProtocol, NSPoint, NSProcessInfo, NSRange, NSRangePointer, NSRect, NSSize, NSString,
    NSUserDefaults, ns_string,
};
use objc2_quartz_core::{CAAction, CAAutoresizingMask, CALayer, CATransaction, kCAGravityTopLeft};

use super::eventos::{AcaoDoBotao, FilaDeEventos};
use super::paginas::{LugarDaPagina, Quadro, Textura, geometria};
use super::{
    ALTURA_MINIMA_PT, ALTURA_PT, AreaDeTransferencia, CamadaFilha, DENSIDADE_DE_UM_PONTO,
    EntradaSintetica, Imagem, Implementacao, LARGURA_MINIMA_PT, LARGURA_PT, Memoria, Modificadoras,
    PONTOS_POR_LINHA, Tarefa, Tela, em_rgba, fechamento, tecla_do_app,
};
use crate::quadros::{RITMO, agora_ns};

type IoSurfaceRef = *mut c_void;
type CfTypeRef = *const c_void;

const FORMATO_RGBA: i64 = 0x5247_4241;
/// O da textura em que o motor da página entrega os quadros.
const FORMATO_BGRA: i64 = 0x4247_5241;
const TRAVA_SO_LEITURA: u32 = 1;
const CF_NUMBER_SINT64: isize = 4;
/// Quanto a thread principal tem para atender o que o sistema mandou antes de o processo sair.
const PRAZO_DO_QUE_CHEGOU: Duration = Duration::from_millis(100);
/// O evento de sair (`kCoreEventClass` e `kAEQuitApplication`), e `kAutoGenerateReturnID`.
const CLASSE_DOS_EVENTOS: u32 = u32::from_be_bytes(*b"aevt");
const EVENTO_DE_SAIR: u32 = u32::from_be_bytes(*b"quit");
const RESPOSTA_QUALQUER: i16 = -1;
/// O código virtual da tecla Comando (`kVK_Command`).
const CODIGO_DO_COMANDO: u16 = 0x37;

#[link(name = "IOSurface", kind = "framework")]
unsafe extern "C" {
    static kIOSurfaceWidth: CfTypeRef;
    static kIOSurfaceHeight: CfTypeRef;
    static kIOSurfaceBytesPerElement: CfTypeRef;
    static kIOSurfaceBytesPerRow: CfTypeRef;
    static kIOSurfacePixelFormat: CfTypeRef;
    fn IOSurfaceCreate(propriedades: CfTypeRef) -> IoSurfaceRef;
    fn IOSurfaceLock(superficie: IoSurfaceRef, opcoes: u32, semente: *mut u32) -> i32;
    fn IOSurfaceUnlock(superficie: IoSurfaceRef, opcoes: u32, semente: *mut u32) -> i32;
    fn IOSurfaceGetBaseAddress(superficie: IoSurfaceRef) -> *mut u8;
    fn IOSurfaceGetBytesPerRow(superficie: IoSurfaceRef) -> usize;
    fn IOSurfaceGetWidth(superficie: IoSurfaceRef) -> usize;
    fn IOSurfaceGetHeight(superficie: IoSurfaceRef) -> usize;
    fn IOSurfaceGetPixelFormat(superficie: IoSurfaceRef) -> u32;
    fn IOSurfaceIsInUse(superficie: IoSurfaceRef) -> u8;
    fn IOSurfaceAlignProperty(propriedade: CfTypeRef, valor: usize) -> usize;
}

#[repr(C)]
struct CfCallbacks {
    _privado: [u8; 0],
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFTypeDictionaryKeyCallBacks: CfCallbacks;
    static kCFTypeDictionaryValueCallBacks: CfCallbacks;
    fn CFDictionaryCreate(
        alocador: CfTypeRef,
        chaves: *const CfTypeRef,
        valores: *const CfTypeRef,
        quantos: isize,
        chamadas_das_chaves: *const CfCallbacks,
        chamadas_dos_valores: *const CfCallbacks,
    ) -> CfTypeRef;
    fn CFNumberCreate(alocador: CfTypeRef, tipo: isize, valor: *const c_void) -> CfTypeRef;
    fn CFRelease(objeto: CfTypeRef);
}

/// O CGContext do Core Graphics.
#[repr(C)]
struct CgContexto {
    _privado: [u8; 0],
}

// SAFETY: a codificação de CGContextRef nas mensagens do Objective-C.
unsafe impl RefEncode for CgContexto {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGContext", &[]));
}

/// O CGColor do Core Graphics.
#[repr(C)]
struct CgCor {
    _privado: [u8; 0],
}

// SAFETY: a codificação de CGColorRef nas mensagens do Objective-C.
unsafe impl RefEncode for CgCor {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGColor", &[]));
}

/// O CGEvent do Core Graphics.
#[repr(C)]
struct CgEvento {
    _privado: [u8; 0],
}

// SAFETY: a codificação de CGEventRef nas mensagens do Objective-C.
unsafe impl RefEncode for CgEvento {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
}

/// RGBA com alfa pré-multiplicado: kCGImageAlphaPremultipliedLast e kCGBitmapByteOrder32Big.
const BITMAP_RGBA: u32 = 1 | 4 << 12;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: CfTypeRef;
    fn CGSessionCopyCurrentDictionary() -> CfTypeRef;
    fn CGColorSpaceCreateWithName(nome: CfTypeRef) -> CfTypeRef;
    fn CGBitmapContextCreate(
        dados: *mut c_void,
        largura: usize,
        altura: usize,
        bits_por_canal: usize,
        bytes_por_linha: usize,
        cores: CfTypeRef,
        formato: u32,
    ) -> *mut CgContexto;
    fn CGContextScaleCTM(contexto: *mut CgContexto, x: f64, y: f64);
    fn CGEventCreateKeyboardEvent(fonte: CfTypeRef, codigo: u16, apertada: bool) -> *mut CgEvento;
    fn CGEventSetFlags(evento: *mut CgEvento, bits: u64);
    fn CGEventCreateScrollWheelEvent2(
        fonte: CfTypeRef,
        unidade: u32,
        eixos: u32,
        baixo: i32,
        direita: i32,
        terceiro: i32,
    ) -> *mut CgEvento;
    fn CGEventSetLocation(evento: *mut CgEvento, ponto: NSPoint);
    fn CGEventSetDoubleValueField(evento: *mut CgEvento, campo: u32, valor: f64);
}

#[repr(C)]
struct FilaDoDispatch {
    _privado: [u8; 0],
}

unsafe extern "C" {
    static _dispatch_main_q: FilaDoDispatch;
    fn dispatch_async_f(
        fila: *const FilaDoDispatch,
        contexto: *mut c_void,
        tarefa: extern "C" fn(*mut c_void),
    );
    fn dispatch_sync_f(
        fila: *const FilaDoDispatch,
        contexto: *mut c_void,
        tarefa: extern "C" fn(*mut c_void),
    );
}

extern "C" fn rodar_tarefa<F: FnOnce(MainThreadMarker)>(contexto: *mut c_void) {
    // SAFETY: o contexto é a caixa que `na_principal` ou `na_principal_e_esperar` criou para F,
    // entregue uma vez só.
    let tarefa = unsafe { Box::from_raw(contexto.cast::<F>()) };
    let mtm = MainThreadMarker::new().expect("a fila principal roda na thread principal");
    tarefa(mtm);
}

/// Roda a tarefa na thread principal, sem esperar.
pub(crate) fn na_principal<F: FnOnce(MainThreadMarker) + Send + 'static>(tarefa: F) {
    let contexto = Box::into_raw(Box::new(tarefa)).cast::<c_void>();
    // SAFETY: a fila principal existe enquanto o processo existe; o contexto é liberado pela
    // tarefa.
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, contexto, rodar_tarefa::<F>) };
}

fn despachar_e_esperar<F: FnOnce(MainThreadMarker)>(tarefa: F) {
    let contexto = Box::into_raw(Box::new(tarefa)).cast::<c_void>();
    // SAFETY: dispatch_sync_f só volta depois de a tarefa rodar, e o que ela empresta vive até lá.
    unsafe { dispatch_sync_f(&raw const _dispatch_main_q, contexto, rodar_tarefa::<F>) };
}

/// Roda a tarefa na thread principal e espera o resultado.
pub(crate) fn na_principal_e_esperar<R: Send, F: FnOnce(MainThreadMarker) -> R + Send>(
    tarefa: F,
) -> R {
    if let Some(mtm) = MainThreadMarker::new() {
        return tarefa(mtm);
    }
    let mut resultado = None;
    despachar_e_esperar(|mtm: MainThreadMarker| resultado = Some(tarefa(mtm)));
    resultado.expect("a tarefa rodou na thread principal")
}

struct MemoriaIoSurface {
    superficie: IoSurfaceRef,
    linha_bytes: usize,
}

// SAFETY: um IOSurface pode ser usado de qualquer thread; a escrita da CPU é feita por quem tirou
// o buffer da superfície, entre a trava e a destrava.
unsafe impl Send for MemoriaIoSurface {}
// SAFETY: idem.
unsafe impl Sync for MemoriaIoSurface {}

impl Drop for MemoriaIoSurface {
    fn drop(&mut self) {
        // SAFETY: a referência veio de IOSurfaceCreate e é liberada uma vez.
        unsafe { CFRelease(self.superficie.cast_const()) };
    }
}

/// A textura do motor da página: um `IOSurface` dele, travado para leitura enquanto este valor vive.
pub struct TexturaIoSurface {
    superficie: IoSurfaceRef,
}

impl TexturaIoSurface {
    /// # Safety
    /// `superficie` é um `IOSurfaceRef` BGRA válido enquanto o valor devolvido viver.
    pub unsafe fn abrir(superficie: *mut c_void) -> io::Result<TexturaIoSurface> {
        // SAFETY: pelo contrato da função.
        let (formato, trava) = unsafe {
            (
                IOSurfaceGetPixelFormat(superficie),
                IOSurfaceLock(superficie, TRAVA_SO_LEITURA, std::ptr::null_mut()),
            )
        };
        if trava != 0 {
            return Err(io::Error::other(format!("IOSurfaceLock: {trava:#x}")));
        }
        let textura = TexturaIoSurface { superficie };
        if i64::from(formato) != FORMATO_BGRA {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("textura no formato {formato:#x}, e não em BGRA"),
            ));
        }
        Ok(textura)
    }
}

impl Drop for TexturaIoSurface {
    fn drop(&mut self) {
        // SAFETY: destrava a trava de `abrir`.
        unsafe { IOSurfaceUnlock(self.superficie, TRAVA_SO_LEITURA, std::ptr::null_mut()) };
    }
}

impl Textura for TexturaIoSurface {
    fn largura(&self) -> u32 {
        // SAFETY: superfície válida, pelo contrato de `abrir`.
        unsafe { IOSurfaceGetWidth(self.superficie) as u32 }
    }

    fn altura(&self) -> u32 {
        // SAFETY: idem.
        unsafe { IOSurfaceGetHeight(self.superficie) as u32 }
    }

    fn linha_bytes(&self) -> usize {
        // SAFETY: idem.
        unsafe { IOSurfaceGetBytesPerRow(self.superficie) }
    }

    fn pixels(&self) -> *const u8 {
        // SAFETY: idem; travada até o fim deste valor.
        unsafe { IOSurfaceGetBaseAddress(self.superficie) }
    }
}

fn numero(valor: i64) -> CfTypeRef {
    // SAFETY: CFNumberCreate copia o inteiro de 64 bits apontado.
    unsafe {
        CFNumberCreate(
            std::ptr::null(),
            CF_NUMBER_SINT64,
            (&raw const valor).cast(),
        )
    }
}

impl MemoriaIoSurface {
    fn nova(largura: u32, altura: u32) -> io::Result<MemoriaIoSurface> {
        // SAFETY: as chaves são constantes do framework; IOSurfaceAlignProperty só calcula.
        let (chaves, linha) = unsafe {
            (
                [
                    kIOSurfaceWidth,
                    kIOSurfaceHeight,
                    kIOSurfaceBytesPerElement,
                    kIOSurfaceBytesPerRow,
                    kIOSurfacePixelFormat,
                ],
                IOSurfaceAlignProperty(kIOSurfaceBytesPerRow, largura as usize * 4),
            )
        };
        let valores = [
            numero(i64::from(largura)),
            numero(i64::from(altura)),
            numero(4),
            numero(linha as i64),
            numero(FORMATO_RGBA),
        ];
        // SAFETY: chaves e valores são objetos CF válidos, retidos pelo dicionário com as chamadas
        // padrão; as referências locais são liberadas em seguida.
        let superficie = unsafe {
            let propriedades = CFDictionaryCreate(
                std::ptr::null(),
                chaves.as_ptr(),
                valores.as_ptr(),
                chaves.len() as isize,
                &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks,
            );
            for valor in valores {
                CFRelease(valor);
            }
            let superficie = IOSurfaceCreate(propriedades);
            CFRelease(propriedades);
            superficie
        };
        if superficie.is_null() {
            return Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                format!("IOSurface de {largura}x{altura} não criado"),
            ));
        }
        Ok(MemoriaIoSurface {
            superficie,
            // SAFETY: superfície válida.
            linha_bytes: unsafe { IOSurfaceGetBytesPerRow(superficie) },
        })
    }
}

impl Memoria for MemoriaIoSurface {
    fn abrir_escrita(&self) -> *mut u8 {
        // SAFETY: superfície válida; a trava sem opções é a de escrita da CPU.
        unsafe {
            IOSurfaceLock(self.superficie, 0, std::ptr::null_mut());
            IOSurfaceGetBaseAddress(self.superficie)
        }
    }

    fn fechar_escrita(&self) {
        // SAFETY: destrava a trava de `abrir_escrita`.
        unsafe { IOSurfaceUnlock(self.superficie, 0, std::ptr::null_mut()) };
    }

    fn linha_bytes(&self) -> usize {
        self.linha_bytes
    }

    fn em_uso(&self) -> bool {
        // SAFETY: superfície válida.
        unsafe { IOSurfaceIsInUse(self.superficie) != 0 }
    }

    fn copiar(&self, largura: u32, altura: u32, destino: &mut [u8]) {
        let linha = largura as usize * 4;
        // SAFETY: trava de leitura; cada linha y < altura tem `linha` bytes a partir de
        // y * linha_bytes no endereço base, que vale até a destrava.
        unsafe {
            IOSurfaceLock(self.superficie, TRAVA_SO_LEITURA, std::ptr::null_mut());
            let base = IOSurfaceGetBaseAddress(self.superficie);
            for y in 0..altura as usize {
                let fonte = std::slice::from_raw_parts(base.add(y * self.linha_bytes), linha);
                destino[y * linha..(y + 1) * linha].copy_from_slice(fonte);
            }
            IOSurfaceUnlock(self.superficie, TRAVA_SO_LEITURA, std::ptr::null_mut());
        }
    }
}

define_class!(
    // SAFETY: a NSApplication aceita subclasse, e a aplicação não implementa Drop.
    #[unsafe(super(NSApplication))]
    #[thread_kind = MainThreadOnly]
    #[name = "APKRuntimeAplicacao"]
    #[ivars = Cell<bool>]
    struct Aplicacao;

    // O protocolo que o motor da página (o Chromium) exige da aplicação do processo: dizer se um
    // evento está sendo entregue, para ele não soltar no meio o que o AppKit ainda usa.
    impl Aplicacao {
        #[unsafe(method_id(init))]
        fn iniciar(this: Allocated<Self>) -> Option<Retained<Self>> {
            let this = this.set_ivars(Cell::new(false));
            // SAFETY: init de NSApplication.
            unsafe { msg_send![super(this), init] }
        }

        #[unsafe(method(isHandlingSendEvent))]
        fn entregando_evento(&self) -> bool {
            self.ivars().get()
        }

        #[unsafe(method(setHandlingSendEvent:))]
        fn definir_entregando_evento(&self, entregando: bool) {
            self.ivars().set(entregando);
        }

        #[unsafe(method(sendEvent:))]
        fn entregar_evento(&self, evento: &NSEvent) {
            let antes = self.ivars().replace(true);
            // SAFETY: o sendEvent: da NSApplication, com o mesmo evento.
            let () = unsafe { msg_send![super(self), sendEvent: evento] };
            self.ivars().set(antes);
        }

        // O Cmd+Q. O da NSApplication sairia do processo sem voltar ao laço, e o motor da página só
        // desliga com o laço livre.
        #[unsafe(method(terminate:))]
        fn sair(&self, _quem: Option<&AnyObject>) {
            DELEGADO.with(|d| {
                if let Some(delegado) = d.borrow().as_ref() {
                    fechamento::pedir(&delegado.ivars().eventos);
                }
            });
        }
    }
);

impl Aplicacao {
    /// A aplicação do processo, criada por esta chamada. O motor da página confere o protocolo pelo
    /// nome, com `conformsToProtocol:`.
    fn do_processo(mtm: MainThreadMarker) -> Retained<NSApplication> {
        let classe = Aplicacao::class();
        for (nome, metodos) in [
            (c"CrAppProtocol", &[sel!(isHandlingSendEvent)][..]),
            (c"CrAppControlProtocol", &[sel!(setHandlingSendEvent:)][..]),
        ] {
            let protocolo = AnyProtocol::get(nome).unwrap_or_else(|| {
                let mut novo = ProtocolBuilder::new(nome).expect("nome de protocolo livre");
                for metodo in metodos {
                    if *metodo == sel!(isHandlingSendEvent) {
                        novo.add_method_description::<(), Bool>(*metodo, true);
                    } else {
                        novo.add_method_description::<(Bool,), ()>(*metodo, true);
                    }
                }
                novo.register()
            });
            // SAFETY: classe e protocolo registrados no runtime do Objective-C.
            unsafe { class_addProtocol(std::ptr::from_ref(classe).cast_mut(), protocolo) };
        }
        // SAFETY: sharedApplication cria a aplicação da classe em que é chamada, na thread principal.
        let aplicacao: Retained<NSApplication> = unsafe { msg_send![classe, sharedApplication] };
        assert!(
            aplicacao.isKindOfClass(classe),
            "a aplicação do processo já existia, de outra classe"
        );
        let _ = mtm;
        aplicacao
    }
}

define_class!(
    // SAFETY: NSObject não tem exigência para subclasse, e o delegado não implementa Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "APKRuntimeDelegado"]
    #[ivars = EstadoDoDelegado]
    struct Delegado;

    unsafe impl NSObjectProtocol for Delegado {}

    unsafe impl NSApplicationDelegate for Delegado {
        // O Encerrar do Dock e o fim da sessão do Mac chegam por um evento, que o AppKit não leva a
        // terminate:. O tratador dele prenderia o laço até o app responder, e responder que não sai
        // interromperia o desligamento do Mac. Respondido o evento, o macOS espera o processo sair.
        // Antes deste aviso, o AppKit poria o dele por cima.
        #[unsafe(method(applicationWillFinishLaunching:))]
        fn vai_abrir(&self, _aviso: &NSNotification) {
            let eventos = NSAppleEventManager::sharedAppleEventManager();
            // SAFETY: o delegado vive até o fim do processo, e o método recebe os dois eventos.
            let () = unsafe {
                msg_send![
                    &eventos,
                    setEventHandler: self,
                    andSelector: sel!(sairPorEvento:resposta:),
                    forEventClass: CLASSE_DOS_EVENTOS,
                    andEventID: EVENTO_DE_SAIR,
                ]
            };
        }

        // O usuário abriu o app, e o macOS achou este processo. Verdadeiro deixa com o AppKit o que
        // ele faz com um app aberto.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reabrir(&self, _aplicacao: &NSApplication, _ha_janelas: bool) -> bool {
            !fechamento::reabrir()
        }
    }

    impl Delegado {
        #[unsafe(method(sairPorEvento:resposta:))]
        fn sair_por_evento(
            &self,
            _evento: &NSAppleEventDescriptor,
            _resposta: &NSAppleEventDescriptor,
        ) {
            fechamento::pedir(&self.ivars().eventos);
        }
    }

    unsafe impl NSWindowDelegate for Delegado {
        #[unsafe(method(windowDidBecomeKey:))]
        fn ganhou_o_foco(&self, _aviso: &NSNotification) {
            self.ivars().eventos.foco(true, agora_ns());
        }

        #[unsafe(method(windowDidResignKey:))]
        fn perdeu_o_foco(&self, _aviso: &NSNotification) {
            self.ivars().eventos.foco(false, agora_ns());
        }

        // Quem tira a janela da vista é o fechamento, que vale para todo pedido.
        #[unsafe(method(windowShouldClose:))]
        fn fechar_janela(&self, _janela: &NSWindow) -> bool {
            fechamento::pedir(&self.ivars().eventos);
            false
        }

        #[unsafe(method(windowDidResize:))]
        fn mudou_de_tamanho(&self, aviso: &NSNotification) {
            self.publicar_tela(aviso);
        }

        // Coberta por outras janelas, minimizada, noutro espaço ou com a tela apagada: ninguém a vê. A
        // de teste fica atrás das outras, e quem a cobre é o teste.
        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn mudou_de_visibilidade(&self, aviso: &NSNotification) {
            if self.ivars().de_teste {
                return;
            }
            let visivel = janela_do_aviso(aviso)
                .occlusionState()
                .contains(NSWindowOcclusionState::Visible);
            RITMO.cobrir(!visivel).expect("ritmo dos quadros");
        }

        #[unsafe(method(windowDidChangeBackingProperties:))]
        fn mudou_de_escala(&self, aviso: &NSNotification) {
            self.publicar_tela(aviso);
        }
    }
);

impl Delegado {
    fn novo(
        mtm: MainThreadMarker,
        eventos: Arc<FilaDeEventos>,
        de_teste: bool,
    ) -> Retained<Delegado> {
        let alocado = Delegado::alloc(mtm).set_ivars(EstadoDoDelegado { eventos, de_teste });
        // SAFETY: init de NSObject.
        unsafe { msg_send![super(alocado), init] }
    }

    fn publicar_tela(&self, aviso: &NSNotification) {
        let janela = janela_do_aviso(aviso);
        self.ivars()
            .eventos
            .tamanho(tela_da_janela(&janela, escala_da_janela(&janela)));
    }
}

struct EstadoDoDelegado {
    eventos: Arc<FilaDeEventos>,
    de_teste: bool,
}

fn janela_do_aviso(aviso: &NSNotification) -> Retained<NSWindow> {
    aviso
        .object()
        .and_then(|o| o.downcast::<NSWindow>().ok())
        .expect("aviso de uma janela")
}

fn periodo_ns(tela: Option<&NSScreen>) -> i64 {
    let quadros_por_segundo = tela.map_or(60, NSScreen::maximumFramesPerSecond).max(1);
    1_000_000_000 / quadros_por_segundo as i64
}

/// A escala da tela em que a janela está, ou a que o processo fez no lugar dela.
fn escala_da_janela(janela: &NSWindow) -> f64 {
    ESCALA.get().unwrap_or_else(|| janela.backingScaleFactor())
}

/// Se o processo está na aparência escura, a do sistema ou a que o teste pôs no lugar dela.
fn aparencia_escura(mtm: MainThreadMarker) -> bool {
    // SAFETY: nomes constantes do AppKit.
    let (clara, escura) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    NSApplication::sharedApplication(mtm)
        .effectiveAppearance()
        .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[clara, escura]))
        .is_some_and(|nome| *nome == *escura)
}

/// Põe só este processo numa aparência, sem mexer na do sistema: a dos testes não depende de como o
/// usuário deixou o Mac.
pub(crate) fn fixar_aparencia(mtm: MainThreadMarker, escura: bool) {
    // SAFETY: nomes constantes do AppKit.
    let nome = unsafe {
        if escura {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    NSApplication::sharedApplication(mtm)
        .setAppearance(NSAppearance::appearanceNamed(nome).as_deref());
}

/// A tela que a área de conteúdo da janela dá ao app, numa escala.
fn tela_da_janela(janela: &NSWindow, escala: f64) -> Tela {
    let area = janela
        .contentView()
        .expect("janela com vista de conteúdo")
        .bounds()
        .size;
    Tela::da_janela(
        area.width,
        area.height,
        escala,
        periodo_ns(janela.screen().as_deref()),
        aparencia_escura(janela.mtm()),
    )
}

/// Segundos do relógio dos eventos do AppKit, que não conta o tempo do sistema suspenso.
fn segundos_do_sistema() -> f64 {
    agora_ns() as f64 / 1e9
}

/// O instante de um evento do AppKit no relógio monotônico do Runtime, que é o mesmo.
fn instante_ns(evento: &NSEvent) -> i64 {
    (evento.timestamp() * 1e9) as i64
}

define_class!(
    // SAFETY: a NSView aceita subclasse, e a vista não implementa Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "APKRuntimeVistaDaJanela"]
    #[ivars = EstadoDaVista]
    struct VistaDaJanela;

    impl VistaDaJanela {
        #[unsafe(method(acceptsFirstResponder))]
        fn recebe_o_teclado(&self) -> bool {
            true
        }

        // O sistema passou da aparência clara à escura ou de volta, pelo usuário ou pela hora do dia. O
        // AppKit também chama ao pôr a vista na janela, sem nada ter mudado.
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn mudou_de_aparencia(&self) {
            let Some(janela) = self.window() else { return };
            let tela = tela_da_janela(&janela, escala_da_janela(&janela));
            if ESCURA.get().is_some_and(|sabida| sabida != tela.escura) {
                ESCURA.set(Some(tela.escura));
                self.ivars().eventos.tamanho(tela);
            }
        }

        #[unsafe(method(mouseDown:))]
        fn botao_apertado(&self, evento: &NSEvent) {
            self.botao(AcaoDoBotao::Aperta, evento);
        }

        #[unsafe(method(mouseDragged:))]
        fn botao_arrastado(&self, evento: &NSEvent) {
            self.botao(AcaoDoBotao::Arrasta, evento);
        }

        #[unsafe(method(mouseUp:))]
        fn botao_solto(&self, evento: &NSEvent) {
            self.botao(AcaoDoBotao::Solta, evento);
        }

        #[unsafe(method(scrollWheel:))]
        fn rolou(&self, evento: &NSEvent) {
            self.rolagem(evento);
        }

        #[unsafe(method(keyDown:))]
        fn tecla_apertada(&self, evento: &NSEvent) {
            // Com uma composição em aberto (o acento que espera a letra), toda tecla é dela.
            let tecla = if self.ivars().em_composicao.get() == 0 {
                tecla_do_evento(evento)
            } else {
                None
            };
            match tecla {
                Some(codigo) => self.apertar_tecla(codigo, evento),
                None => self.compor_texto(evento),
            }
        }

        #[unsafe(method(keyUp:))]
        fn tecla_solta(&self, evento: &NSEvent) {
            self.ivars().eventos.tecla_solta(
                evento.keyCode(),
                modificadoras(evento).do_android(),
                instante_ns(evento),
            );
        }

        #[unsafe(method(flagsChanged:))]
        fn modificadoras_mudaram(&self, evento: &NSEvent) {
            self.ivars()
                .eventos
                .modificadoras(modificadoras(evento).do_android(), instante_ns(evento));
        }
    }

    unsafe impl NSTextInputClient for VistaDaJanela {
        #[unsafe(method(insertText:replacementRange:))]
        fn inserir_texto(&self, texto: &AnyObject, _no_lugar: NSRange) {
            self.ivars().em_composicao.set(0);
            let texto = texto_puro(texto);
            if !texto.is_empty() {
                self.ivars().eventos.texto(texto, agora_ns());
            }
        }

        // O comando de edição que o macOS dá à tecla (mover o cursor, apagar) é do app, que recebe a
        // tecla.
        #[unsafe(method(doCommandBySelector:))]
        fn fazer_comando(&self, _comando: Sel) {
            self.ivars().virou_comando.set(true);
        }

        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        fn compor(&self, texto: &AnyObject, _selecao: NSRange, _no_lugar: NSRange) {
            let tamanho = texto_puro(texto).encode_utf16().count();
            self.ivars().em_composicao.set(tamanho);
        }

        #[unsafe(method(unmarkText))]
        fn terminar_composicao(&self) {
            self.ivars().em_composicao.set(0);
        }

        #[unsafe(method(selectedRange))]
        fn selecao(&self) -> NSRange {
            NSRange::new(self.ivars().em_composicao.get(), 0)
        }

        #[unsafe(method(markedRange))]
        fn composicao(&self) -> NSRange {
            match self.ivars().em_composicao.get() {
                0 => NSRange::new(NSNotFound as usize, 0),
                tamanho => NSRange::new(0, tamanho),
            }
        }

        #[unsafe(method(hasMarkedText))]
        fn tem_composicao(&self) -> bool {
            self.ivars().em_composicao.get() > 0
        }

        #[unsafe(method_id(attributedSubstringForProposedRange:actualRange:))]
        fn trecho_do_texto(
            &self,
            _trecho: NSRange,
            _achado: NSRangePointer,
        ) -> Option<Retained<NSAttributedString>> {
            None
        }

        #[unsafe(method_id(validAttributesForMarkedText))]
        fn atributos_da_composicao(&self) -> Retained<NSArray<NSAttributedStringKey>> {
            NSArray::new()
        }

        // Onde o sistema põe o painel de emoji e o de candidatos: na borda de baixo da janela. A
        // posição do cursor é do app, que não a informa.
        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        fn lugar_do_texto(&self, _trecho: NSRange, _achado: NSRangePointer) -> NSRect {
            let vista = self.convertRect_toView(self.bounds(), None);
            let janela = self.window().map_or(vista, |j| j.convertRectToScreen(vista));
            NSRect::new(janela.origin, NSSize::new(janela.size.width, 0.0))
        }

        #[unsafe(method(characterIndexForPoint:))]
        fn caractere_no_ponto(&self, _ponto: NSPoint) -> usize {
            NSNotFound as usize
        }
    }
);

struct EstadoDaVista {
    eventos: Arc<FilaDeEventos>,
    /// O tamanho, em UTF-16, do texto que o sistema de entrada está compondo.
    em_composicao: Cell<usize>,
    /// Se o sistema de entrada fez da tecla que está interpretando um comando de edição.
    virou_comando: Cell<bool>,
}

/// O texto que o sistema de entrada entrega como NSString ou NSAttributedString.
fn texto_puro(texto: &AnyObject) -> String {
    match texto.downcast_ref::<NSAttributedString>() {
        Some(com_atributos) => com_atributos.string().to_string(),
        None => texto
            .downcast_ref::<NSString>()
            .expect("texto do sistema de entrada")
            .to_string(),
    }
}

fn modificadoras(evento: &NSEvent) -> Modificadoras {
    let bits = evento.modifierFlags();
    Modificadoras {
        shift: bits.contains(NSEventModifierFlags::Shift),
        ctrl: bits.contains(NSEventModifierFlags::Control),
        alt: bits.contains(NSEventModifierFlags::Option),
        comando: bits.contains(NSEventModifierFlags::Command),
        caps_lock: bits.contains(NSEventModifierFlags::CapsLock),
    }
}

fn tecla_do_evento(evento: &NSEvent) -> Option<i32> {
    let caractere = evento
        .charactersIgnoringModifiers()
        .and_then(|c| c.to_string().chars().next());
    tecla_do_app(evento.keyCode(), caractere, modificadoras(evento))
}

impl VistaDaJanela {
    fn nova(
        mtm: MainThreadMarker,
        area: NSRect,
        eventos: Arc<FilaDeEventos>,
    ) -> Retained<VistaDaJanela> {
        let alocada = VistaDaJanela::alloc(mtm).set_ivars(EstadoDaVista {
            eventos,
            em_composicao: Cell::new(0),
            virou_comando: Cell::new(false),
        });
        // SAFETY: init de NSView com a área da vista.
        unsafe { msg_send![super(alocada), initWithFrame: area] }
    }

    fn apertar_tecla(&self, codigo: i32, evento: &NSEvent) {
        self.ivars().eventos.tecla_apertada(
            evento.keyCode(),
            codigo,
            modificadoras(evento).do_android(),
            instante_ns(evento),
        );
    }

    /// O sistema de entrada de texto compõe o texto e o devolve por insertText. Com um acento à
    /// espera da letra, uma tecla que não é letra (Enter, Tab, seta) confirma o acento sozinho e vira
    /// um comando de edição: ela é do app, depois do texto.
    fn compor_texto(&self, evento: &NSEvent) {
        self.ivars().virou_comando.set(false);
        self.interpretKeyEvents(&NSArray::from_slice(&[evento]));
        if self.ivars().virou_comando.get()
            && let Some(codigo) = tecla_do_evento(evento)
        {
            self.apertar_tecla(codigo, evento);
        }
    }

    fn escala(&self) -> f64 {
        self.window().map_or(1.0, |j| escala_da_janela(&j))
    }

    /// Um ponto da janela em pixels a partir do canto superior esquerdo da vista: o AppKit conta o Y
    /// a partir da borda de baixo; o Android, da de cima.
    fn em_pixels(&self, na_janela: NSPoint) -> (f32, f32) {
        let ponto = self.convertPoint_fromView(na_janela, None);
        let escala = self.escala();
        let y = self.bounds().size.height - ponto.y;
        ((ponto.x * escala) as f32, (y * escala) as f32)
    }

    fn botao(&self, acao: AcaoDoBotao, evento: &NSEvent) {
        let (x, y) = self.em_pixels(evento.locationInWindow());
        self.ivars().eventos.botao(acao, x, y, instante_ns(evento));
    }

    /// O trackpad dá o deslocamento em pontos, com a inércia, e a roda, em linhas. O evento sem janela
    /// é o do processo, e a posição dele é na tela.
    fn rolagem(&self, evento: &NSEvent) {
        let ponto = evento.locationInWindow();
        let ponto = match (evento.windowNumber(), self.window()) {
            (0, Some(janela)) => janela.convertPointFromScreen(ponto),
            _ => ponto,
        };
        let pontos = if evento.hasPreciseScrollingDeltas() {
            1.0
        } else {
            PONTOS_POR_LINHA
        };
        let pixels = self.escala() * pontos;
        self.ivars().eventos.rolagem(
            self.em_pixels(ponto),
            (
                evento.scrollingDeltaX() * pixels,
                evento.scrollingDeltaY() * pixels,
            ),
            modificadoras(evento).do_android(),
            instante_ns(evento),
        );
    }
}

/// O que só a thread principal toca.
struct Principal {
    janela: Retained<NSWindow>,
    /// A camada que a vista hospeda, com todas as outras dentro.
    raiz: Retained<CALayer>,
    /// A camada da janela de baixo do app.
    camada: Retained<CALayer>,
    base: Cell<Option<u64>>,
    /// O quadro que a camada de baixo mostra, seguro enquanto está nela.
    quadro: RefCell<Option<Arc<MemoriaIoSurface>>>,
    filhas: RefCell<HashMap<u64, Filha>>,
    mostrada: Cell<bool>,
}

/// A página de um WebView: a camada que a recorta e, dentro dela, a do conteúdo.
struct Pagina {
    recorte: Retained<CALayer>,
    conteudo: Retained<CALayer>,
    quadro: RefCell<Option<Arc<MemoriaIoSurface>>>,
    lugar: LugarDaPagina,
}

impl Pagina {
    fn nova(lugar: LugarDaPagina) -> Pagina {
        let recorte = nova_camada();
        recorte.setMasksToBounds(true);
        recorte.setAutoresizingMask(CAAutoresizingMask::LayerMinYMargin);
        let conteudo = nova_camada();
        recorte.addSublayer(&conteudo);
        Pagina {
            recorte,
            conteudo,
            quadro: RefCell::new(None),
            lugar,
        }
    }

    /// Põe a página no lugar, ou a tira. Antes de a janela abrir, o lugar fica guardado: quem põe a
    /// página na janela é o `arrumar` das janelas do app.
    fn arrumar(id: u64, lugar: Option<LugarDaPagina>) {
        PAGINAS.with(|paginas| {
            let mut paginas = paginas.borrow_mut();
            let Some(lugar) = lugar else {
                if let Some(pagina) = paginas.remove(&id) {
                    pagina.recorte.removeFromSuperlayer();
                }
                return;
            };
            let pagina = paginas.entry(id).or_insert_with(|| Pagina::nova(lugar));
            pagina.lugar = lugar;
            PRINCIPAL.with(|p| {
                if let Some(principal) = p.borrow().as_ref() {
                    principal.por_pagina(pagina);
                }
            });
        });
    }

    /// Mostra o quadro na página. Falso se ele não é de uma página.
    fn mostrar(id: u64, novo: &Arc<MemoriaIoSurface>, densidade_dpi: u32) -> bool {
        PAGINAS.with(|paginas| {
            let paginas = paginas.borrow();
            let Some(pagina) = paginas.get(&id) else {
                return false;
            };
            por_quadro(
                &pagina.conteudo,
                &pagina.quadro,
                Arc::clone(novo),
                densidade_dpi,
            );
            true
        })
    }
}

/// A camada de uma janela do app por cima da de baixo, e a que escurece o que está abaixo dela.
struct Filha {
    camada: Retained<CALayer>,
    quadro: RefCell<Option<Arc<MemoriaIoSurface>>>,
    sombra: Retained<CALayer>,
    /// O canto dela na área de conteúdo, em pixels.
    canto: (i32, i32),
}

impl Filha {
    fn nova() -> Filha {
        let camada = nova_camada();
        let sombra = nova_camada();
        pintar_fundo(&sombra, &NSColor::blackColor());
        // A distância até o topo da janela fica a mesma quando ela muda de tamanho.
        camada.setAutoresizingMask(CAAutoresizingMask::LayerMinYMargin);
        sombra.setAutoresizingMask(
            CAAutoresizingMask::LayerWidthSizable | CAAutoresizingMask::LayerHeightSizable,
        );
        Filha {
            camada,
            quadro: RefCell::new(None),
            sombra,
            canto: (0, 0),
        }
    }

    fn tirar(&self) {
        self.camada.removeFromSuperlayer();
        self.sombra.removeFromSuperlayer();
    }
}

fn pintar_fundo(camada: &CALayer, cor: &NSColor) {
    // SAFETY: a cor é do NSColor, e a camada a retém.
    unsafe {
        let cor: *mut CgCor = msg_send![cor, CGColor];
        let () = msg_send![camada, setBackgroundColor: cor];
    }
}

/// Uma camada que mostra o quadro a partir do canto superior esquerdo, sem esticar e sem animação.
fn nova_camada() -> Retained<CALayer> {
    let camada = CALayer::new();
    // SAFETY: constante do Core Animation.
    camada.setContentsGravity(unsafe { kCAGravityTopLeft });
    camada.setOpaque(false);
    parar_animacoes(&camada);
    camada
}

/// Põe o quadro na camada, no lugar do anterior, que deixa de ser segurado.
fn por_quadro(
    camada: &CALayer,
    quadro: &RefCell<Option<Arc<MemoriaIoSurface>>>,
    novo: Arc<MemoriaIoSurface>,
    densidade_dpi: u32,
) {
    sem_animar(|| {
        camada.setContentsScale(f64::from(densidade_dpi) / f64::from(DENSIDADE_DE_UM_PONTO));
        // SAFETY: um IOSurfaceRef é um objeto Objective-C (IOSurface), aceito como conteúdo de
        // camada; a camada o retém.
        unsafe { camada.setContents(Some(&*novo.superficie.cast::<AnyObject>())) };
    });
    *quadro.borrow_mut() = Some(novo);
}

impl Principal {
    /// Mostra o quadro na camada. Falso se a janela dele saiu enquanto ele vinha.
    fn mostrar(&self, id: u64, novo: Arc<MemoriaIoSurface>, densidade_dpi: u32) -> bool {
        if self.base.get() == Some(id) {
            por_quadro(&self.camada, &self.quadro, novo, densidade_dpi);
            return true;
        }
        let filhas = self.filhas.borrow();
        let Some(filha) = filhas.get(&id) else {
            return false;
        };
        por_quadro(&filha.camada, &filha.quadro, novo, densidade_dpi);
        true
    }

    /// Põe a página atrás da camada da janela dona, no lugar dela; com a dona fora da tela, ou sem
    /// nada visível, a página fica escondida.
    fn por_pagina(&self, pagina: &Pagina) {
        let filhas = self.filhas.borrow();
        let dona = if self.base.get() == Some(pagina.lugar.dona) {
            Some((self.camada.clone(), (0, 0)))
        } else {
            filhas
                .get(&pagina.lugar.dona)
                .map(|f| (f.camada.clone(), f.canto))
        };
        let lugar = dona.and_then(|(camada, canto)| {
            let altura = self.raiz.bounds().size.height;
            geometria(&pagina.lugar, canto, altura, escala_da_janela(&self.janela))
                .map(|g| (camada, g))
        });
        let Some((dona, geometria)) = lugar else {
            pagina.recorte.removeFromSuperlayer();
            return;
        };
        self.raiz.insertSublayer_below(&pagina.recorte, Some(&dona));
        pagina.recorte.setZPosition(dona.zPosition());
        pagina.recorte.setFrame(retangulo(geometria.recorte));
        pagina.conteudo.setFrame(retangulo(geometria.conteudo));
        pintar_fundo(&pagina.recorte, &cor(pagina.lugar.fundo));
    }

    fn arrumar(&self, base: Option<u64>, filhas: &[CamadaFilha]) {
        self.base.set(base);
        let mut atuais = self.filhas.borrow_mut();
        atuais.retain(|id, filha| {
            let fica = filhas.iter().any(|f| f.camada == *id);
            if !fica {
                filha.tirar();
            }
            fica
        });
        let escala = escala_da_janela(&self.janela);
        let area = self.raiz.bounds();
        for (i, f) in filhas.iter().enumerate() {
            let filha = atuais.entry(f.camada).or_insert_with(|| {
                let nova = Filha::nova();
                self.raiz.addSublayer(&nova.sombra);
                self.raiz.addSublayer(&nova.camada);
                nova
            });
            filha.canto = (f.x, f.y);
            filha.sombra.setFrame(area);
            filha.sombra.setOpacity(f.escurecer);
            filha.sombra.setZPosition(2.0 * i as f64 + 1.0);
            filha.camada.setZPosition(2.0 * i as f64 + 2.0);
            // O Core Animation conta o Y a partir de baixo.
            let (largura, altura) = (f64::from(f.largura) / escala, f64::from(f.altura) / escala);
            filha.camada.setFrame(NSRect::new(
                NSPoint::new(
                    f64::from(f.x) / escala,
                    area.size.height - f64::from(f.y) / escala - altura,
                ),
                NSSize::new(largura, altura),
            ));
        }
        drop(atuais);
        PAGINAS.with(|paginas| {
            for pagina in paginas.borrow().values() {
                self.por_pagina(pagina);
            }
        });
    }
}

fn retangulo(quadro: Quadro) -> NSRect {
    NSRect::new(
        NSPoint::new(quadro.x, quadro.y),
        NSSize::new(quadro.largura, quadro.altura),
    )
}

/// A janela e a camada, sem segurar o estado: o AppKit chama o delegado de volta no meio de uma
/// operação da janela.
fn principal<R>(operacao: impl FnOnce(&Principal) -> R) -> R {
    PRINCIPAL.with(|p| {
        let principal = p.borrow();
        operacao(
            principal
                .as_ref()
                .expect("operação na janela antes de ela abrir"),
        )
    })
}

thread_local! {
    static PRINCIPAL: RefCell<Option<Principal>> = const { RefCell::new(None) };
    /// As páginas, que o app cria sem esperar a janela abrir.
    static PAGINAS: RefCell<HashMap<u64, Pagina>> = RefCell::new(HashMap::new());
    static DELEGADO: RefCell<Option<Retained<Delegado>>> = const { RefCell::new(None) };
    static FUNDO: Cell<Option<u32>> = const { Cell::new(None) };
    /// A escala sintética, dos testes.
    static ESCALA: Cell<Option<f64>> = const { Cell::new(None) };
    /// A aparência que o app sabe, depois de a janela abrir.
    static ESCURA: Cell<Option<bool>> = const { Cell::new(None) };
    /// O app sumiu da vista e não volta.
    static SUMIU: Cell<bool> = const { Cell::new(false) };
    /// O laço que toma o lugar do da aplicação quando ele parar.
    static PROXIMO_LACO: RefCell<Option<Tarefa>> = const { RefCell::new(None) };
}

pub struct Macos {
    /// A tela anunciada ao app antes de a janela abrir.
    tela: Mutex<Tela>,
    aberta: AtomicBool,
    de_teste: bool,
    eventos: Arc<FilaDeEventos>,
}

pub(crate) fn sessao_grafica() -> io::Result<()> {
    // SAFETY: devolve um dicionário retido ou nulo.
    let sessao = unsafe { CGSessionCopyCurrentDictionary() };
    if sessao.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "a sessão não tem interface gráfica: a janela nativa precisa de uma sessão de usuário \
             do macOS com o servidor de janelas",
        ));
    }
    // SAFETY: liberado uma vez.
    unsafe { CFRelease(sessao) };
    Ok(())
}

impl Macos {
    /// O hospedeiro de janela; chamado na thread principal, antes do laço da aplicação.
    pub fn nova(de_teste: bool, eventos: Arc<FilaDeEventos>) -> io::Result<Macos> {
        let mtm = MainThreadMarker::new().ok_or_else(|| {
            io::Error::other("o hospedeiro de janela é iniciado na thread principal do processo")
        })?;
        sessao_grafica()?;
        let aplicacao = Aplicacao::do_processo(mtm);
        aplicacao.setActivationPolicy(if de_teste {
            NSApplicationActivationPolicy::Accessory
        } else {
            NSApplicationActivationPolicy::Regular
        });
        // Segurar uma tecla repete a letra, como no teclado do Android, em vez de abrir o painel de
        // acentos do macOS, que troca a letra já entregue ao app. E nenhuma tecla faz o macOS oferecer as
        // senhas do usuário: a lista vem de outro processo, que o sandbox não deixa chamar, e o AppKit
        // tenta de novo sem parar, com até metade de um núcleo. A API pública não desliga a oferta.
        let nao = NSNumber::new_bool(false);
        let preferencias = NSDictionary::from_slices(
            &[
                ns_string!("ApplePressAndHoldEnabled"),
                ns_string!("NSAutoFillHeuristicsEnabled"),
            ],
            &[&*nao as &AnyObject, &*nao],
        );
        // SAFETY: os valores são de lista de propriedades.
        unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&preferencias) };
        if !de_teste {
            // Sem isto, o macOS afrouxa os temporizadores e a prioridade de um app que ninguém vê (o
            // App Nap), e o app perderia a hora de falar com o servidor. Quem poupa com a janela
            // coberta é o ritmo dos quadros. A máquina continua podendo dormir. O sistema guarda a
            // atividade até o fim do processo.
            let atividade = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
                ns_string!("temporizadores do app Android"),
            );
            std::mem::forget(atividade);
        }
        let delegado = Delegado::novo(mtm, Arc::clone(&eventos), de_teste);
        aplicacao.setDelegate(Some(ProtocolObject::from_ref(&*delegado)));
        DELEGADO.with(|d| *d.borrow_mut() = Some(delegado));
        let tela = NSScreen::mainScreen(mtm)
            .ok_or_else(|| io::Error::other("o macOS não informou a tela principal"))?;
        if de_teste {
            usar_area_de_teste();
            fixar_aparencia(mtm, false);
        }
        Ok(Macos {
            tela: Mutex::new(Tela::da_janela(
                f64::from(LARGURA_PT),
                f64::from(ALTURA_PT),
                tela.backingScaleFactor(),
                periodo_ns(Some(&tela)),
                aparencia_escura(mtm),
            )),
            aberta: AtomicBool::new(false),
            de_teste,
            eventos,
        })
    }
}

/// Tira da vista e do alcance do usuário a janela que só o teste usa: transparente, sem receber o mouse
/// dele e fora do Mission Control. A transparência não muda o que o macOS considera visível nem o ritmo
/// dos quadros, e a foto do teste é da camada, que continua opaca. Fora da tela o macOS a traria de volta.
pub(crate) fn esconder_do_usuario(janela: &NSWindow, titulo: &str) {
    janela.setTitle(&NSString::from_str(&format!(
        "Teste do APK Runtime: {titulo}"
    )));
    janela.setAlphaValue(0.0);
    janela.setIgnoresMouseEvents(true);
    janela.setCollectionBehavior(
        NSWindowCollectionBehavior::Transient | NSWindowCollectionBehavior::IgnoresCycle,
    );
}

fn abrir_na_principal(
    mtm: MainThreadMarker,
    titulo: &str,
    icone_png: Option<&[u8]>,
    anunciada: Tela,
    eventos: Arc<FilaDeEventos>,
    de_teste: bool,
) {
    let retangulo = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(f64::from(LARGURA_PT), f64::from(ALTURA_PT)),
    );
    let estilo = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable;
    // SAFETY: janela nova na thread principal, com estilo e tipo de armazenamento válidos.
    let janela = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            retangulo,
            estilo,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // SAFETY: a janela é retida pelo Runtime, que não depende de ela se liberar ao fechar.
    unsafe { janela.setReleasedWhenClosed(false) };
    janela.setTitle(&NSString::from_str(titulo));
    if de_teste {
        esconder_do_usuario(&janela, titulo);
    }
    criar_menus(mtm, titulo);
    janela.setContentMinSize(NSSize::new(
        f64::from(LARGURA_MINIMA_PT),
        f64::from(ALTURA_MINIMA_PT),
    ));
    // Onde o quadro não chega, enquanto o app não desenha o tamanho novo, aparece o fundo da janela.
    let raiz = nova_camada();
    raiz.setMasksToBounds(true);
    // As duas do mesmo tamanho antes de a vista mudar o da raiz: a de dentro acompanha a diferença.
    raiz.setFrame(retangulo);
    let camada = nova_camada();
    camada.setMasksToBounds(true);
    camada.setFrame(retangulo);
    camada.setAutoresizingMask(
        CAAutoresizingMask::LayerWidthSizable | CAAutoresizingMask::LayerHeightSizable,
    );
    raiz.addSublayer(&camada);
    let vista = VistaDaJanela::nova(mtm, retangulo, Arc::clone(&eventos));
    // A camada própria antes de pedir camada à vista: a vista passa a hospedar a camada e não
    // desenha nela.
    vista.setLayer(Some(&raiz));
    vista.setWantsLayer(true);
    janela.setContentView(Some(&vista));
    janela.makeFirstResponder(Some(&vista));
    DELEGADO.with(|d| {
        janela.setDelegate(d.borrow().as_deref().map(ProtocolObject::from_ref));
    });
    janela.center();
    // A tela anunciada ao app é a do foco do teclado; a janela pode abrir noutra, de outra escala.
    let da_janela = Tela {
        periodo_ns: janela
            .screen()
            .map_or(anunciada.periodo_ns, |t| periodo_ns(Some(&t))),
        ..tela_da_janela(&janela, escala_da_janela(&janela))
    };
    if da_janela != anunciada {
        eventos.tamanho(da_janela);
    }
    ESCURA.set(Some(da_janela.escura));
    // Aberto pelo Lançador, o app já tem no Dock o ícone do pacote dele.
    let sem_pacote = NSBundle::mainBundle().bundleIdentifier().is_none();
    if let Some(png) = icone_png.filter(|_| sem_pacote) {
        let dados = NSData::with_bytes(png);
        if let Some(imagem) = NSImage::initWithData(NSImage::alloc(), &dados) {
            // SAFETY: imagem válida, na thread principal.
            unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&imagem)) };
        }
    }
    if let Some(argb) = FUNDO.get() {
        janela.setBackgroundColor(Some(&cor(argb)));
    }
    PRINCIPAL.with(|p| {
        *p.borrow_mut() = Some(Principal {
            janela,
            raiz,
            camada,
            base: Cell::new(None),
            quadro: RefCell::new(None),
            filhas: RefCell::new(HashMap::new()),
            mostrada: Cell::new(false),
        });
    });
}

/// A barra de menus do app, com o que todo app do macOS tem: sair, fechar e minimizar.
fn criar_menus(mtm: MainThreadMarker, titulo: &str) {
    let barra = NSMenu::new(mtm);
    let submenu = |titulo: &str, itens: &[(&str, Sel, &str)]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(titulo));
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
        let item = NSMenuItem::new(mtm);
        item.setSubmenu(Some(&menu));
        barra.addItem(&item);
    };
    submenu(
        titulo,
        &[(&format!("Encerrar {titulo}"), sel!(terminate:), "q")],
    );
    submenu(
        "Janela",
        &[
            ("Fechar", sel!(performClose:), "w"),
            ("Minimizar", sel!(performMiniaturize:), "m"),
        ],
    );
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&barra));
}

fn cor(argb: u32) -> Retained<NSColor> {
    let canal = |deslocamento: u32| f64::from((argb >> deslocamento) & 0xff) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(canal(16), canal(8), canal(0), canal(24))
}

/// O que a camada mostra, sobre a cor do fundo da janela, na escala dela. É o próprio Core Animation
/// que desenha a camada na memória do processo: não é captura de tela, que pediria permissão.
fn fotografar_camada(camada: &CALayer, escala: f64, fundo: u32) -> Imagem {
    let area = camada.bounds().size;
    let largura = (area.width * escala).round() as usize;
    let altura = (area.height * escala).round() as usize;
    let mut pixels = em_rgba(fundo).repeat(largura * altura);
    // SAFETY: o contexto escreve em `pixels`, que vive até ele ser liberado, com o tamanho e a linha
    // dados; as referências criadas aqui são liberadas uma vez.
    unsafe {
        let cores = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        let contexto = CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            largura,
            altura,
            8,
            largura * 4,
            cores,
            BITMAP_RGBA,
        );
        assert!(!contexto.is_null(), "contexto de {largura}x{altura}");
        CGContextScaleCTM(contexto, escala, escala);
        let () = msg_send![camada, renderInContext: contexto];
        CFRelease(contexto.cast_const().cast());
        CFRelease(cores);
    }
    Imagem {
        largura: largura as u32,
        altura: altura as u32,
        pixels,
    }
}

/// Para o laço da aplicação. O `stop:` só vale depois do próximo evento, e este é um vazio.
fn parar_laco(mtm: MainThreadMarker) {
    let aplicacao = NSApplication::sharedApplication(mtm);
    aplicacao.stop(None);
    let vazio = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined,
        NSPoint::new(0.0, 0.0),
        NSEventModifierFlags::empty(),
        0.0,
        0,
        None,
        0,
        0,
        0,
    )
    .expect("evento vazio");
    aplicacao.postEvent_atStart(&vazio, true);
}

fn sem_animar(mudar: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    mudar();
    CATransaction::commit();
}

/// Tira as animações implícitas da camada: o tamanho e o quadro mudam na hora.
fn parar_animacoes(camada: &CALayer) {
    let nada = NSNull::null();
    let nada: &ProtocolObject<dyn CAAction> = ProtocolObject::from_ref(&*nada);
    let chaves = ["bounds", "position", "contents", "contentsScale"].map(NSString::from_str);
    let acoes = NSDictionary::from_slices(&chaves.each_ref().map(|c| &**c), &[nada; 4]);
    camada.setActions(Some(&acoes));
}

/// Entrega à vista da janela um evento do botão esquerdo como o que o servidor de janelas manda à
/// janela. Direto à vista, como a janela faz quando tem o foco: sem o foco, que a janela de teste não
/// toma, a janela guarda o primeiro clique para se ativar.
fn entregar_botao(janela: &NSWindow, acao: AcaoDoBotao, x_pt: f64, y_pt: f64) {
    let vista = janela.contentView().expect("janela com vista de conteúdo");
    let na_vista = NSPoint::new(x_pt, vista.bounds().size.height - y_pt);
    let tipo = match acao {
        AcaoDoBotao::Aperta => NSEventType::LeftMouseDown,
        AcaoDoBotao::Arrasta => NSEventType::LeftMouseDragged,
        AcaoDoBotao::Solta => NSEventType::LeftMouseUp,
    };
    let evento = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        tipo,
        vista.convertPoint_toView(na_vista, None),
        NSEventModifierFlags::empty(),
        segundos_do_sistema(),
        janela.windowNumber(),
        None,
        0,
        1,
        if acao == AcaoDoBotao::Solta { 0.0 } else { 1.0 },
    )
    .expect("evento do botão do mouse");
    match acao {
        AcaoDoBotao::Aperta => vista.mouseDown(&evento),
        AcaoDoBotao::Arrasta => vista.mouseDragged(&evento),
        AcaoDoBotao::Solta => vista.mouseUp(&evento),
    }
}

/// Entrega à vista uma rolagem como a que o servidor de janelas manda à janela sob o ponteiro, com ou
/// sem o foco. O evento do Core Graphics é criado e nunca é mandado ao sistema.
fn entregar_rolagem(
    janela: &NSWindow,
    (x_pt, y_pt): (f64, f64),
    (direita, baixo): (f64, f64),
    trackpad: bool,
) {
    const UNIDADE_PIXEL: u32 = 0;
    const UNIDADE_LINHA: u32 = 1;
    // kCGScrollWheelEventFixedPtDeltaAxis1 e 2, e kCGScrollWheelEventPointDeltaAxis1 e 2: o NSEvent
    // lê a roda dos primeiros e o trackpad dos outros.
    const LINHAS: [u32; 2] = [93, 94];
    const PONTOS: [u32; 2] = [96, 97];
    let vista = janela.contentView().expect("janela com vista de conteúdo");
    let na_vista = NSPoint::new(x_pt, vista.bounds().size.height - y_pt);
    let na_tela = janela.convertPointToScreen(vista.convertPoint_toView(na_vista, None));
    // O Core Graphics conta o Y a partir do topo da tela principal, a primeira da lista.
    let mtm = MainThreadMarker::new().expect("a entrada sintética roda na thread principal");
    let altura = NSScreen::screens(mtm)
        .firstObject()
        .map_or(0.0, |tela| tela.frame().size.height);
    // SAFETY: evento criado e liberado aqui; o NSEvent retém o que usa dele.
    let evento = unsafe {
        let unidade = if trackpad {
            UNIDADE_PIXEL
        } else {
            UNIDADE_LINHA
        };
        let bruto = CGEventCreateScrollWheelEvent2(std::ptr::null(), unidade, 2, 0, 0, 0);
        CGEventSetLocation(bruto, NSPoint::new(na_tela.x, altura - na_tela.y));
        for (campo, valor) in (if trackpad { PONTOS } else { LINHAS })
            .into_iter()
            .zip([baixo, direita])
        {
            CGEventSetDoubleValueField(bruto, campo, valor);
        }
        let evento: Option<Retained<NSEvent>> =
            msg_send![objc2::class!(NSEvent), eventWithCGEvent: bruto];
        CFRelease(bruto.cast_const().cast());
        evento.expect("evento de rolagem")
    };
    vista.scrollWheel(&evento);
}

fn bits_das_modificadoras(modificadoras: Modificadoras) -> NSEventModifierFlags {
    [
        (modificadoras.shift, NSEventModifierFlags::Shift),
        (modificadoras.ctrl, NSEventModifierFlags::Control),
        (modificadoras.alt, NSEventModifierFlags::Option),
        (modificadoras.comando, NSEventModifierFlags::Command),
        (modificadoras.caps_lock, NSEventModifierFlags::CapsLock),
    ]
    .into_iter()
    .filter_map(|(apertada, bit)| apertada.then_some(bit))
    .collect()
}

/// Um evento de tecla só com a posição dela: o texto, e a composição da tecla morta com a letra, são
/// do layout em uso. O evento do Core Graphics é criado e nunca é mandado ao sistema.
pub(crate) fn evento_do_layout(
    apertada: bool,
    codigo_do_macos: u16,
    modificadoras: Modificadoras,
) -> Retained<NSEvent> {
    // SAFETY: evento criado e liberado aqui; o NSEvent retém o que usa dele.
    unsafe {
        let bruto = CGEventCreateKeyboardEvent(std::ptr::null(), codigo_do_macos, apertada);
        CGEventSetFlags(bruto, bits_das_modificadoras(modificadoras).0 as u64);
        let evento: Option<Retained<NSEvent>> =
            msg_send![objc2::class!(NSEvent), eventWithCGEvent: bruto];
        CFRelease(bruto.cast_const().cast());
        evento.expect("evento de tecla do layout")
    }
}

/// Um evento de tecla como o que o servidor de janelas manda à janela com o foco.
fn evento_da_tecla(
    janela: &NSWindow,
    apertada: bool,
    codigo_do_macos: u16,
    texto: &str,
    sem_modificadoras: &str,
    modificadoras: Modificadoras,
) -> Retained<NSEvent> {
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        if apertada { NSEventType::KeyDown } else { NSEventType::KeyUp },
        NSPoint::new(0.0, 0.0),
        bits_das_modificadoras(modificadoras),
        segundos_do_sistema(),
        janela.windowNumber(),
        None,
        &NSString::from_str(texto),
        &NSString::from_str(sem_modificadoras),
        false,
        codigo_do_macos,
    )
    .expect("evento de tecla")
}

/// A mudança das modificadoras, como o servidor de janelas a manda à janela com o foco.
fn evento_das_modificadoras(janela: &NSWindow, modificadoras: Modificadoras) -> Retained<NSEvent> {
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::FlagsChanged,
        NSPoint::new(0.0, 0.0),
        bits_das_modificadoras(modificadoras),
        segundos_do_sistema(),
        janela.windowNumber(),
        None,
        ns_string!(""),
        ns_string!(""),
        false,
        CODIGO_DO_COMANDO,
    )
    .expect("evento das modificadoras")
}

/// Avisa a janela de que ela ganhou ou perdeu o foco do teclado, sem mexer no foco do sistema: o
/// mesmo aviso que o AppKit publica quando o foco muda.
/// O evento com que o macOS manda sair no fim da sessão, deste processo para ele mesmo.
fn sair_por_evento() {
    // SAFETY: o método cria um evento e só recebe números e um descritor vivo.
    let evento: Retained<NSAppleEventDescriptor> = unsafe {
        msg_send![
            NSAppleEventDescriptor::class(),
            appleEventWithEventClass: CLASSE_DOS_EVENTOS,
            eventID: EVENTO_DE_SAIR,
            targetDescriptor: &*NSAppleEventDescriptor::currentProcessDescriptor(),
            returnID: RESPOSTA_QUALQUER,
            transactionID: 0_i32,
        ]
    };
    evento
        .sendEventWithOptions_timeout_error(NSAppleEventSendOptions::NoReply, 0.0)
        .expect("o evento de sair");
}

fn avisar_foco(janela: &NSWindow, foco: bool) {
    // SAFETY: nomes constantes do AppKit; o objeto do aviso é a janela, como no aviso do sistema.
    unsafe {
        NSNotificationCenter::defaultCenter().postNotificationName_object(
            if foco {
                NSWindowDidBecomeKeyNotification
            } else {
                NSWindowDidResignKeyNotification
            },
            Some(janela),
        );
    }
}

/// Troca a área de transferência geral deste processo, que é a do usuário, por uma com nome próprio.
/// Vale também para o motor das páginas, que usa a geral sem passar por aqui.
pub(crate) fn usar_area_de_teste() {
    type Geral = extern "C-unwind" fn(&AnyClass, Sel) -> *mut NSPasteboard;
    extern "C-unwind" fn de_teste(_classe: &AnyClass, _seletor: Sel) -> *mut NSPasteboard {
        let nome = format!("apkruntime.teste.{}", std::process::id());
        let area = NSPasteboard::pasteboardWithName(&NSString::from_str(&nome));
        Retained::autorelease_return(area)
    }
    let geral = NSPasteboard::class()
        .class_method(sel!(generalPasteboard))
        .expect("NSPasteboard com a área geral");
    // SAFETY: a função nova tem a assinatura de `generalPasteboard`, sem argumento e com o objeto
    // devolvido em autorelease, e nenhuma outra thread usa a área antes de o hospedeiro existir.
    unsafe {
        geral.set_implementation(std::mem::transmute::<Geral, Imp>(de_teste));
    }
}

/// O NSPasteboard geral: o do usuário, ou o de teste. Usado na thread principal, como o resto do
/// AppKit; ler espera o app que pôs o conteúdo, e a resposta do usuário se o macOS perguntar.
struct AreaDoMacos;

impl AreaDoMacos {
    fn usar<T: Send>(uso: impl FnOnce(&NSPasteboard) -> T + Send) -> T {
        na_principal_e_esperar(|_| uso(&NSPasteboard::generalPasteboard()))
    }
}

fn tipo_texto() -> &'static NSString {
    // SAFETY: constante do AppKit.
    unsafe { NSPasteboardTypeString }
}

impl AreaDeTransferencia for AreaDoMacos {
    fn geracao(&self) -> i64 {
        Self::usar(|area| area.changeCount() as i64)
    }

    fn tem_texto(&self) -> bool {
        Self::usar(|area| {
            area.availableTypeFromArray(&NSArray::from_slice(&[tipo_texto()]))
                .is_some()
        })
    }

    fn ler(&self) -> Option<String> {
        Self::usar(|area| area.stringForType(tipo_texto()).map(|t| t.to_string()))
    }

    fn escrever(&self, texto: Option<&str>) -> i64 {
        Self::usar(|area| {
            area.clearContents();
            if let Some(texto) = texto {
                area.setString_forType(&NSString::from_str(texto), tipo_texto());
            }
            area.changeCount() as i64
        })
    }
}

impl Implementacao for Macos {
    fn tela(&self) -> Tela {
        *self.tela.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn definir_fundo(&self, argb: u32) {
        na_principal(move |_| {
            FUNDO.set(Some(argb));
            PRINCIPAL.with(|p| {
                if let Some(principal) = p.borrow().as_ref() {
                    principal.janela.setBackgroundColor(Some(&cor(argb)));
                }
            });
        });
    }

    fn abrir_janela(&self, titulo: &str, icone_png: Option<&[u8]>) {
        let titulo = titulo.to_owned();
        let icone = icone_png.map(<[u8]>::to_vec);
        let eventos = Arc::clone(&self.eventos);
        self.aberta.store(true, Ordering::Release);
        let anunciada = self.tela();
        let de_teste = self.de_teste;
        na_principal(move |mtm| {
            abrir_na_principal(mtm, &titulo, icone.as_deref(), anunciada, eventos, de_teste);
        });
    }

    fn descrever_janela(&self) -> String {
        na_principal_e_esperar(|mtm| {
            PRINCIPAL.with(|p| match p.borrow().as_ref() {
                None => "nenhuma janela aberta".to_owned(),
                Some(principal) => {
                    let icone = NSApplication::sharedApplication(mtm)
                        .applicationIconImage()
                        .map(|imagem| imagem.size());
                    let area = tela_da_janela(&principal.janela, 1.0);
                    let minimo = principal.janela.contentMinSize();
                    format!(
                        "janela do macOS: título \"{}\", ícone {}, conteúdo de {}x{} pontos (mínimo \
                         de {}x{}), escala {}, fundo {}, {}, opacidade {}, {}",
                        principal.janela.title(),
                        icone.map_or("padrão".to_owned(), |t| format!(
                            "de {}x{} pontos",
                            t.width, t.height
                        )),
                        area.largura_px,
                        area.altura_px,
                        minimo.width,
                        minimo.height,
                        escala_da_janela(&principal.janela),
                        FUNDO
                            .get()
                            .map_or("padrão".to_owned(), |argb| format!("#{argb:08x}")),
                        if principal.janela.isVisible() {
                            "visível"
                        } else {
                            "ainda sem quadro"
                        },
                        principal.janela.alphaValue(),
                        if principal.janela.ignoresMouseEvents() {
                            "sem o mouse do usuário"
                        } else {
                            "com o mouse do usuário"
                        }
                    )
                }
            })
        })
    }

    fn fotografar(&self) -> Imagem {
        na_principal_e_esperar(|_| {
            principal(|p| {
                let fundo = FUNDO.get().unwrap_or(0);
                fotografar_camada(&p.raiz, escala_da_janela(&p.janela), fundo)
            })
        })
    }

    fn nova_memoria(&self, largura: u32, altura: u32) -> io::Result<Arc<dyn Memoria>> {
        Ok(Arc::new(MemoriaIoSurface::nova(largura, altura)?))
    }

    fn arrumar(&self, base: Option<u64>, filhas: &[CamadaFilha]) {
        let filhas = filhas.to_vec();
        na_principal(move |_| principal(|p| sem_animar(|| p.arrumar(base, &filhas))));
    }

    fn mostrar(
        &self,
        camada: u64,
        memoria: Arc<dyn Memoria>,
        _tamanho: (u32, u32),
        densidade_dpi: u32,
    ) {
        let de_teste = self.de_teste;
        let memoria: Arc<dyn Any + Send + Sync> = memoria;
        let Ok(superficie) = memoria.downcast::<MemoriaIoSurface>() else {
            panic!("buffer que não é desta implementação");
        };
        na_principal(move |mtm| {
            // O quadro de uma página não faz a janela aparecer.
            if Pagina::mostrar(camada, &superficie, densidade_dpi) {
                return;
            }
            let primeiro = principal(|p| {
                let mostrou = p.mostrar(camada, superficie, densidade_dpi) && !SUMIU.get();
                (mostrou && !p.mostrada.replace(true)).then(|| p.janela.clone())
            });
            if let Some(janela) = primeiro {
                if de_teste {
                    janela.orderBack(None);
                } else {
                    janela.makeKeyAndOrderFront(None);
                    NSApplication::sharedApplication(mtm).activate();
                }
            }
        });
    }

    fn area_de_transferencia(&self) -> &dyn AreaDeTransferencia {
        &AreaDoMacos
    }

    fn arrumar_pagina(&self, pagina: u64, lugar: Option<LugarDaPagina>) {
        na_principal(move |_| sem_animar(|| Pagina::arrumar(pagina, lugar)));
    }

    fn na_principal(&self, tarefa: Tarefa) -> io::Result<()> {
        na_principal(move |_| tarefa());
        Ok(())
    }

    fn trocar_laco(&self, laco: Tarefa) -> io::Result<()> {
        na_principal(move |mtm| {
            PROXIMO_LACO.with(|p| *p.borrow_mut() = Some(laco));
            parar_laco(mtm);
        });
        Ok(())
    }

    fn sumir(&self) {
        let de_teste = self.de_teste;
        na_principal(move |mtm| {
            SUMIU.set(true);
            let janela = PRINCIPAL.with(|p| p.borrow().as_ref().map(|p| p.janela.clone()));
            if let Some(janela) = janela {
                // Só tirada da frente, a janela em tela cheia deixaria o espaço dela preto.
                janela.close();
            }
            if !de_teste {
                // Escondido, o app passa o teclado ao que estava atrás dele. Sem lugar no Dock, só o
                // processo continua.
                let aplicacao = NSApplication::sharedApplication(mtm);
                aplicacao.hide(None);
                aplicacao.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
            }
        });
    }

    fn atender_o_que_chegou(&self) {
        let (avisar, aviso) = mpsc::channel();
        na_principal(move |mtm| {
            // Um pedido de abrir o app de novo que chegou com a thread ocupada espera nesta fila.
            while let Some(evento) = NSApplication::sharedApplication(mtm)
                .nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    None,
                    // SAFETY: a constante existe em todo macOS.
                    unsafe { NSDefaultRunLoopMode },
                    true,
                )
            {
                NSApplication::sharedApplication(mtm).sendEvent(&evento);
            }
            // Quem espera pode ter desistido.
            let _ = avisar.send(());
        });
        // Sem resposta, o processo sai do mesmo jeito.
        let _ = aviso.recv_timeout(PRAZO_DO_QUE_CHEGOU);
    }

    fn sintetizar(&self, entrada: EntradaSintetica) {
        if let EntradaSintetica::EscalaDoMonitor(escala) = entrada {
            assert!(!self.aberta.load(Ordering::Acquire), "a janela já abriu");
            na_principal_e_esperar(move |_| ESCALA.set(Some(escala)));
        }
        if let EntradaSintetica::Escala(escala) | EntradaSintetica::EscalaDoMonitor(escala) =
            entrada
            && !self.aberta.load(Ordering::Acquire)
        {
            let mut tela = self.tela.lock().unwrap_or_else(|e| e.into_inner());
            *tela = Tela::da_janela(
                f64::from(LARGURA_PT),
                f64::from(ALTURA_PT),
                escala,
                tela.periodo_ns,
                tela.escura,
            );
            return;
        }
        if let EntradaSintetica::Escura(escura) = entrada {
            assert!(
                self.de_teste,
                "a aparência da janela do usuário é a do sistema"
            );
            na_principal_e_esperar(move |mtm| fixar_aparencia(mtm, escura));
            self.tela.lock().unwrap_or_else(|e| e.into_inner()).escura = escura;
            return;
        }
        if let EntradaSintetica::Copiado(texto) = &entrada {
            assert!(
                self.de_teste,
                "a área de transferência do usuário não é dos testes"
            );
            AreaDoMacos.escrever(Some(texto));
            return;
        }
        let eventos = Arc::clone(&self.eventos);
        na_principal(move |mtm| {
            let janela = principal(|p| p.janela.clone());
            match entrada {
                EntradaSintetica::Botao { acao, x_pt, y_pt } => {
                    entregar_botao(&janela, acao, x_pt, y_pt);
                }
                EntradaSintetica::Rolagem {
                    x_pt,
                    y_pt,
                    direita,
                    baixo,
                    trackpad,
                } => entregar_rolagem(&janela, (x_pt, y_pt), (direita, baixo), trackpad),
                EntradaSintetica::Foco(foco) => avisar_foco(&janela, foco),
                EntradaSintetica::Tamanho {
                    largura_pt,
                    altura_pt,
                } => {
                    let minimo = janela.contentMinSize();
                    janela.setContentSize(NSSize::new(
                        largura_pt.max(minimo.width),
                        altura_pt.max(minimo.height),
                    ));
                }
                EntradaSintetica::Escala(escala) => {
                    ESCALA.set(Some(escala));
                    eventos.tamanho(tela_da_janela(&janela, escala));
                }
                EntradaSintetica::Tecla {
                    apertada,
                    codigo_do_macos,
                    texto,
                    sem_modificadoras,
                    modificadoras,
                } => {
                    let evento = if texto.is_empty() {
                        evento_do_layout(apertada, codigo_do_macos, modificadoras)
                    } else {
                        evento_da_tecla(
                            &janela,
                            apertada,
                            codigo_do_macos,
                            &texto,
                            &sem_modificadoras,
                            modificadoras,
                        )
                    };
                    let vista = janela.contentView().expect("janela com vista de conteúdo");
                    // A janela com o foco tem o sistema de entrada de texto ativo; a de teste não
                    // toma o foco.
                    if let Some(entrada) = vista.inputContext() {
                        entrada.activate();
                    }
                    if apertada {
                        vista.keyDown(&evento);
                    } else {
                        vista.keyUp(&evento);
                    }
                }
                EntradaSintetica::Modificadoras(apertadas) => {
                    let evento = evento_das_modificadoras(&janela, apertadas);
                    janela
                        .contentView()
                        .expect("janela com vista de conteúdo")
                        .flagsChanged(&evento);
                }
                // O painel de emoji e o ditado entregam o texto à vista pelo sistema de entrada.
                EntradaSintetica::Texto(texto) => {
                    let vista = janela.contentView().expect("janela com vista de conteúdo");
                    // SAFETY: a vista da janela é a VistaDaJanela, que é um NSTextInputClient.
                    let () = unsafe {
                        msg_send![
                            &vista,
                            insertText: &*NSString::from_str(&texto),
                            replacementRange: NSRange::new(NSNotFound as usize, 0),
                        ]
                    };
                }
                EntradaSintetica::Copiado(_)
                | EntradaSintetica::Escura(_)
                | EntradaSintetica::EscalaDoMonitor(_) => {
                    unreachable!("tratado antes da fila principal")
                }
                EntradaSintetica::Coberta(coberta) => {
                    RITMO.cobrir(coberta).expect("ritmo dos quadros");
                }
                EntradaSintetica::FecharJanela => janela.performClose(None),
                EntradaSintetica::Sair => NSApplication::sharedApplication(mtm).terminate(None),
                EntradaSintetica::FimDaSessao => sair_por_evento(),
                EntradaSintetica::PrincipalParada => loop {
                    std::thread::park();
                },
                EntradaSintetica::Reabrir => {
                    let aplicacao = NSApplication::sharedApplication(mtm);
                    let delegado = aplicacao.delegate().expect("a aplicação tem delegado");
                    delegado.applicationShouldHandleReopen_hasVisibleWindows(&aplicacao, false);
                }
            }
        });
    }

    fn executar(&self) -> ! {
        let mtm = MainThreadMarker::new().expect("o laço da aplicação roda na thread principal");
        loop {
            NSApplication::sharedApplication(mtm).run();
            let Some(laco) = PROXIMO_LACO.with(|p| p.borrow_mut().take()) else {
                std::process::exit(0)
            };
            laco();
        }
    }
}
