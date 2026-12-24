// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A ponte entre o ART e o loader, pela interface NativeBridge do próprio ART
//! (`art/libnativebridge`), feita para bibliotecas nativas de outra ABI ([ADR 0017]).
//!
//! O ART carrega uma biblioteca primeiro pelo carregador do hospedeiro e, se ele recusa e
//! [`suportada`] aceita, por aqui; daí em diante pede a esta ponte um trampolim para cada método
//! nativo dela, achado pelo nome ou registrado com `RegisterNatives`. As bibliotecas JNI do próprio
//! Runtime são do hospedeiro e não passam por aqui.
//!
//! [ADR 0017]: ../../../docs/adr/0017-ponte-jni-pela-native-bridge.md

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;

use crate::carregador::Modo;
use crate::jni::{self, DescricaoCurta};
use crate::libdl;
use crate::processo;
use crate::trampolim::{self, Primeiro};

/// A versão da interface: a oitava trouxe o reconhecimento de ponteiro pelo endereço.
const VERSAO: u32 = 8;

/// `JNICallType::kJNICallTypeCriticalNative`.
const CHAMADA_CRITICA: c_int = 2;

/// `NativeBridgeRuntimeCallbacks`: o que o ART oferece à ponte.
#[repr(C)]
pub struct FuncoesDoArt {
    descricao_curta: DescricaoCurta,
    quantos_nativos: *const c_void,
    nativos: *const c_void,
}

/// `NativeBridgeCallbacks`, na ordem de `nativebridge/native_bridge.h`.
#[repr(C)]
pub struct Interface {
    versao: u32,
    iniciar: unsafe extern "C" fn(*const FuncoesDoArt, *const c_char, *const c_char) -> bool,
    carregar: unsafe extern "C" fn(*const c_char, c_int) -> *mut c_void,
    trampolim: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, u32) -> *mut c_void,
    suportada: unsafe extern "C" fn(*const c_char) -> bool,
    ambiente_do_app: extern "C" fn(*const c_char) -> *const c_void,
    compativel: extern "C" fn(u32) -> bool,
    tratador_de_sinal: extern "C" fn(c_int) -> *const c_void,
    descarregar: extern "C" fn(*mut c_void) -> c_int,
    erro: extern "C" fn() -> *const c_char,
    pasta_suportada: extern "C" fn(*const c_char) -> bool,
    sem_uso: extern "C" fn(*const c_char, *const c_char) -> bool,
    criar_espaco: extern "C" fn(
        *const c_char,
        *const c_char,
        *const c_char,
        u64,
        *const c_char,
        *mut c_void,
    ) -> *mut c_void,
    ligar_espacos: extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> bool,
    carregar_no_espaco: extern "C" fn(*const c_char, c_int, *mut c_void) -> *mut c_void,
    espaco_do_fabricante: extern "C" fn() -> *mut c_void,
    espaco_exportado: extern "C" fn(*const c_char) -> *mut c_void,
    antes_do_fork: extern "C" fn(),
    trampolim_por_tipo:
        unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, u32, c_int) -> *mut c_void,
    trampolim_do_ponteiro:
        unsafe extern "C" fn(*const c_void, *const c_char, u32, c_int) -> *mut c_void,
    ponteiro_do_app: extern "C" fn(*const c_void) -> bool,
}

/// O símbolo que o `libnativebridge` procura na biblioteca dada em `-XX:NativeBridge`.
#[unsafe(no_mangle)]
pub static NativeBridgeItf: Interface = Interface {
    versao: VERSAO,
    iniciar,
    carregar,
    trampolim: trampolim_comum,
    suportada,
    ambiente_do_app,
    compativel,
    tratador_de_sinal,
    descarregar,
    erro,
    pasta_suportada,
    sem_uso,
    criar_espaco,
    ligar_espacos,
    carregar_no_espaco,
    espaco_do_fabricante,
    espaco_exportado,
    antes_do_fork,
    trampolim_por_tipo,
    trampolim_do_ponteiro,
    ponteiro_do_app,
};

/// # Safety
/// `texto` é nulo ou uma string C que vive durante o uso.
unsafe fn texto<'a>(texto: *const c_char) -> Option<&'a CStr> {
    // SAFETY: pelo contrato da função.
    (!texto.is_null()).then(|| unsafe { CStr::from_ptr(texto) })
}

/// # Safety
/// `art` é a tabela do ART, que vive até o fim do processo.
unsafe extern "C" fn iniciar(
    art: *const FuncoesDoArt,
    _pasta_do_app: *const c_char,
    _conjunto_de_instrucoes: *const c_char,
) -> bool {
    // SAFETY: pelo contrato da função.
    jni::definir_descricao_curta(unsafe { (*art).descricao_curta });
    processo::carregador();
    true
}

/// # Safety
/// `caminho` é uma string C.
unsafe extern "C" fn carregar(caminho: *const c_char, _modo: c_int) -> *mut c_void {
    // SAFETY: pelo contrato da função.
    let caminho = unsafe { texto(caminho) }.map(CStr::to_string_lossy);
    match processo::carregador().abrir(&caminho.unwrap_or_default(), Modo::default()) {
        Ok(aberta) => aberta.alca() as *mut c_void,
        Err(erro) => {
            libdl::definir_erro(erro);
            ptr::null_mut()
        }
    }
}

extern "C" fn descarregar(alca: *mut c_void) -> c_int {
    match processo::carregador().fechar(alca as usize) {
        Ok(()) => 0,
        Err(erro) => {
            libdl::definir_erro(erro);
            -1
        }
    }
}

/// O texto nunca é nulo: o ART o copia sem conferir.
extern "C" fn erro() -> *const c_char {
    let erro = libdl::dlerror();
    if erro.is_null() { c"".as_ptr() } else { erro }
}

/// Uma biblioteca ELF da Instalação ou uma de sistema.
///
/// # Safety
/// `caminho` é nulo ou uma string C.
unsafe extern "C" fn suportada(caminho: *const c_char) -> bool {
    // SAFETY: pelo contrato da função.
    unsafe { texto(caminho) }.is_some_and(|c| processo::atende(&c.to_string_lossy()))
}

/// # Safety
/// Como a função da interface: `nome` é uma string C, e `curta`, nula ou uma string C.
unsafe extern "C" fn trampolim_comum(
    alca: *mut c_void,
    nome: *const c_char,
    curta: *const c_char,
    tamanho: u32,
) -> *mut c_void {
    // SAFETY: o mesmo contrato.
    unsafe { trampolim_por_tipo(alca, nome, curta, tamanho, 1) }
}

/// # Safety
/// Como a função da interface: `nome` é uma string C, e `curta`, nula ou uma string C.
unsafe extern "C" fn trampolim_por_tipo(
    alca: *mut c_void,
    nome: *const c_char,
    curta: *const c_char,
    _tamanho: u32,
    tipo: c_int,
) -> *mut c_void {
    // SAFETY: pelo contrato da função.
    let (Some(nome), curta) = (unsafe { (texto(nome), texto(curta)) }) else {
        return ptr::null_mut();
    };
    let nome = nome.to_string_lossy();
    let carregador = processo::carregador();
    // Como o dlsym do Android, procura também nas dependências da biblioteca.
    let Some(funcao) = carregador
        .pela_alca(alca as usize)
        .and_then(|aberta| carregador.procurar(&aberta, &nome))
    else {
        return ptr::null_mut();
    };
    match (curta, nome.as_ref()) {
        (Some(curta), _) => criar(funcao, curta.to_bytes(), tipo),
        (None, "JNI_OnLoad") => criar_com(funcao, b"IL", Primeiro::Maquina),
        (None, "JNI_OnUnload") => criar_com(funcao, b"VL", Primeiro::Maquina),
        (None, _) => ptr::null_mut(),
    }
}

/// # Safety
/// Como a função da interface: `curta` é uma string C.
unsafe extern "C" fn trampolim_do_ponteiro(
    funcao: *const c_void,
    curta: *const c_char,
    _tamanho: u32,
    tipo: c_int,
) -> *mut c_void {
    // SAFETY: pelo contrato da função.
    match unsafe { texto(curta) } {
        Some(curta) => criar(funcao as usize, curta.to_bytes(), tipo),
        None => ptr::null_mut(),
    }
}

fn criar(funcao: usize, curta: &[u8], tipo: c_int) -> *mut c_void {
    let primeiro = if tipo == CHAMADA_CRITICA {
        Primeiro::DoMetodo
    } else {
        Primeiro::Ambiente
    };
    criar_com(funcao, curta, primeiro)
}

fn criar_com(funcao: usize, curta: &[u8], primeiro: Primeiro) -> *mut c_void {
    match trampolim::para(funcao, curta, primeiro) {
        Ok(endereco) => endereco as *mut c_void,
        Err(erro) => {
            libdl::definir_erro(format!("sem memória para o trampolim: {erro}"));
            ptr::null_mut()
        }
    }
}

extern "C" fn ponteiro_do_app(funcao: *const c_void) -> bool {
    processo::carregador()
        .modulo_no_endereco(funcao as usize)
        .is_some()
}

extern "C" fn compativel(versao: u32) -> bool {
    versao <= VERSAO
}

/// O conjunto de instruções é o do próprio processo: nenhuma propriedade muda.
extern "C" fn ambiente_do_app(_conjunto_de_instrucoes: *const c_char) -> *const c_void {
    ptr::null()
}

/// Nenhum sinal é da ponte.
extern "C" fn tratador_de_sinal(_sinal: c_int) -> *const c_void {
    ptr::null()
}

/// O processo do Runtime não nasce de um zigoto.
extern "C" fn antes_do_fork() {}

// Os espaços de nomes do carregador só existem no ART do aparelho; o de hospedeiro abre pelo
// caminho. Cada função responde que não atende.

extern "C" fn pasta_suportada(_pasta: *const c_char) -> bool {
    false
}

extern "C" fn sem_uso(_: *const c_char, _: *const c_char) -> bool {
    false
}

extern "C" fn criar_espaco(
    _nome: *const c_char,
    _caminho: *const c_char,
    _caminho_padrao: *const c_char,
    _tipo: u64,
    _permitido: *const c_char,
    _pai: *mut c_void,
) -> *mut c_void {
    libdl::definir_erro("espaço de nomes do carregador não atendido".into());
    ptr::null_mut()
}

extern "C" fn ligar_espacos(_de: *mut c_void, _para: *mut c_void, _nomes: *const c_char) -> bool {
    libdl::definir_erro("espaço de nomes do carregador não atendido".into());
    false
}

extern "C" fn carregar_no_espaco(
    _caminho: *const c_char,
    _modo: c_int,
    _espaco: *mut c_void,
) -> *mut c_void {
    libdl::definir_erro("espaço de nomes do carregador não atendido".into());
    ptr::null_mut()
}

extern "C" fn espaco_do_fabricante() -> *mut c_void {
    ptr::null_mut()
}

extern "C" fn espaco_exportado(_nome: *const c_char) -> *mut c_void {
    ptr::null_mut()
}
