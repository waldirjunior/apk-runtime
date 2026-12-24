// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A `libdl.so` do Android, sobre o carregador do processo: as seis funções que as bibliotecas do
//! Orca Mobile importam, com os valores e as estruturas do bionic.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::sync::OnceLock;

use crate::carregador::{Carregador, Modo};
use crate::elf::CabecalhoDePrograma;
use crate::sistema::{BibliotecaDeSistema, Exportado};

// Os valores do bionic em 64 bits (libc/include/dlfcn.h).
const RTLD_NOLOAD: c_int = 0x4;
const RTLD_GLOBAL: c_int = 0x100;
const RTLD_NODELETE: c_int = 0x1000;
const RTLD_DEFAULT: usize = 0;
const RTLD_NEXT: usize = usize::MAX;

static PROCESSO: OnceLock<Carregador> = OnceLock::new();

/// A alça de `dlopen(NULL)`: o programa principal, em que se procura como em `RTLD_DEFAULT`.
static PRINCIPAL: u8 = 0;

fn alca_do_principal() -> usize {
    &raw const PRINCIPAL as usize
}

/// Define o carregador do processo, uma vez só.
pub fn instalar(carregador: Carregador) -> &'static Carregador {
    assert!(
        PROCESSO.set(carregador).is_ok(),
        "carregador do processo já definido"
    );
    do_processo()
}

/// O carregador do processo, criado por `criar` se ainda não existe.
pub(crate) fn do_processo_ou(criar: impl FnOnce() -> Carregador) -> &'static Carregador {
    PROCESSO.get_or_init(criar)
}

/// O carregador do processo. Só código que ele mesmo carregou chama as funções daqui: ele existe.
pub fn do_processo() -> &'static Carregador {
    PROCESSO.get().expect("carregador do processo não definido")
}

/// As funções da `libdl.so`, para a lista de bibliotecas de sistema do carregador.
///
/// Sem `inline`: o rustc deixa uma função `naked` com ligação local ao módulo dela, e a referência
/// levada para outro módulo não acha o símbolo ao ligar em modo release.
#[inline(never)]
pub fn biblioteca() -> BibliotecaDeSistema {
    let exportado = |nome, endereco: *const c_void| Exportado {
        nome,
        endereco: endereco as usize,
    };
    BibliotecaDeSistema::nova(
        "libdl.so",
        [
            exportado("dlopen", dlopen as *const c_void),
            exportado("dlsym", dlsym as *const c_void),
            exportado("dlclose", dlclose as *const c_void),
            exportado("dlerror", dlerror as *const c_void),
            exportado("dladdr", dladdr as *const c_void),
            exportado("dl_iterate_phdr", dl_iterate_phdr as *const c_void),
        ],
    )
}

#[derive(Default)]
struct Erros {
    pendente: Option<CString>,
    /// O último texto devolvido, que vale até a próxima chamada de `dlerror` na thread.
    devolvido: Option<CString>,
}

thread_local! {
    static ERROS: RefCell<Erros> = RefCell::default();
}

pub(crate) fn definir_erro(mensagem: String) {
    let texto = CString::new(mensagem.replace('\0', "")).unwrap_or_default();
    ERROS.with(|e| e.borrow_mut().pendente = Some(texto));
}

/// # Safety
/// `caminho` é nulo ou uma string C.
unsafe extern "C" fn dlopen(caminho: *const c_char, opcoes: c_int) -> *mut c_void {
    if caminho.is_null() {
        return alca_do_principal() as *mut c_void;
    }
    // SAFETY: pelo contrato de dlopen.
    let caminho = unsafe { CStr::from_ptr(caminho) }.to_string_lossy();
    let modo = Modo {
        global: opcoes & RTLD_GLOBAL != 0,
        so_carregada: opcoes & RTLD_NOLOAD != 0,
        permanente: opcoes & RTLD_NODELETE != 0,
    };
    match do_processo().abrir(&caminho, modo) {
        Ok(aberta) => aberta.alca() as *mut c_void,
        Err(erro) => {
            definir_erro(erro);
            ptr::null_mut()
        }
    }
}

/// `dlsym` com o endereço de volta de quem chama, que decide o que `RTLD_DEFAULT` e `RTLD_NEXT`
/// veem: `x30` na entrada é o terceiro argumento da função em Rust.
#[unsafe(naked)]
unsafe extern "C" fn dlsym(alca: *mut c_void, nome: *const c_char) -> *mut c_void {
    core::arch::naked_asm!("mov x2, x30", "b {}", sym procurar)
}

/// # Safety
/// `nome` é nulo ou uma string C.
unsafe extern "C" fn procurar(
    alca: *mut c_void,
    nome: *const c_char,
    chamador: usize,
) -> *mut c_void {
    if nome.is_null() {
        definir_erro("dlsym failed: symbol name is null".into());
        return ptr::null_mut();
    }
    // SAFETY: pelo contrato de dlsym.
    let nome = unsafe { CStr::from_ptr(nome) }.to_string_lossy();
    let carregador = do_processo();
    let endereco = match alca as usize {
        RTLD_NEXT => carregador.procurar_depois(chamador, &nome),
        RTLD_DEFAULT => carregador.procurar_em_todas(chamador, &nome),
        alca if alca == alca_do_principal() => carregador.procurar_em_todas(0, &nome),
        alca => {
            let Some(aberta) = carregador.pela_alca(alca) else {
                definir_erro("dlsym failed: invalid handle".into());
                return ptr::null_mut();
            };
            carregador.procurar(&aberta, &nome)
        }
    };
    endereco.map_or_else(
        || {
            definir_erro(format!("undefined symbol: {nome}"));
            ptr::null_mut()
        },
        |endereco| endereco as *mut c_void,
    )
}

extern "C" fn dlclose(alca: *mut c_void) -> c_int {
    if alca as usize == alca_do_principal() {
        return 0;
    }
    match do_processo().fechar(alca as usize) {
        Ok(()) => 0,
        Err(erro) => {
            definir_erro(erro);
            -1
        }
    }
}

pub(crate) extern "C" fn dlerror() -> *const c_char {
    ERROS.with(|e| {
        let mut erros = e.borrow_mut();
        erros.devolvido = erros.pendente.take();
        erros
            .devolvido
            .as_ref()
            .map_or(ptr::null(), |texto| texto.as_ptr())
    })
}

/// O `Dl_info` do bionic.
#[repr(C)]
pub struct InformacaoDeEndereco {
    pub arquivo: *const c_char,
    pub base: *mut c_void,
    pub simbolo: *const c_char,
    pub endereco_do_simbolo: *mut c_void,
}

/// Só conhece as bibliotecas do app: as de sistema não têm imagem, e o endereço delas volta como não
/// achado.
///
/// # Safety
/// `info` é gravável.
unsafe extern "C" fn dladdr(endereco: *const c_void, info: *mut InformacaoDeEndereco) -> c_int {
    let Some(modulo) = do_processo().modulo_no_endereco(endereco as usize) else {
        return 0;
    };
    let (simbolo, inicio) = modulo
        .simbolo_no_endereco(endereco as usize)
        .unwrap_or((ptr::null(), 0));
    // SAFETY: pelo contrato de dladdr. Os textos vivem enquanto a biblioteca está carregada, como no
    // Android.
    unsafe {
        info.write(InformacaoDeEndereco {
            arquivo: modulo.caminho_c.as_ptr(),
            base: modulo.base() as *mut c_void,
            simbolo,
            endereco_do_simbolo: inicio as *mut c_void,
        });
    }
    1
}

/// O `dl_phdr_info` do bionic.
#[repr(C)]
pub struct InformacaoDeCabecalhos {
    pub base: u64,
    pub nome: *const c_char,
    pub cabecalhos: *const CabecalhoDePrograma,
    pub quantos: u16,
    pub carregadas: u64,
    pub descarregadas: u64,
    pub modulo_de_tls: usize,
    pub dados_de_tls: *mut c_void,
}

type Visita = unsafe extern "C" fn(*mut InformacaoDeCabecalhos, usize, *mut c_void) -> c_int;

/// As bibliotecas do app, na ordem de carga. É por aqui que o desenrolador da `libc++_shared` acha
/// as tabelas de exceção de cada uma. A visita roda sem trava: pode lançar, carregar e descarregar.
///
/// # Safety
/// `visita` é uma função com a assinatura do Android.
unsafe extern "C" fn dl_iterate_phdr(visita: Visita, dados: *mut c_void) -> c_int {
    let carregador = do_processo();
    let lista = carregador.lista();
    let (carregadas, descarregadas) = carregador.contagem();
    for modulo in lista.iter() {
        let mut informacao = InformacaoDeCabecalhos {
            base: modulo.base() as u64,
            nome: modulo.caminho_c.as_ptr(),
            cabecalhos: modulo.elf.cabecalhos.as_ptr(),
            quantos: modulo.elf.cabecalhos.len() as u16,
            carregadas,
            descarregadas,
            modulo_de_tls: 0,
            dados_de_tls: ptr::null_mut(),
        };
        // SAFETY: pelo contrato da função; a informação vive durante a chamada.
        let resultado =
            unsafe { visita(&mut informacao, size_of::<InformacaoDeCabecalhos>(), dados) };
        if resultado != 0 {
            return resultado;
        }
    }
    0
}
