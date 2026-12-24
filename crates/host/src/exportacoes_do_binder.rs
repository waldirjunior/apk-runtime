// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C de `include/host/binder.h`: o `Parcel`, a identidade do processo e os
//! descritores de arquivo, para os nativos de `android.os` em glue/jni (ADR 0010).

use std::ffi::{CStr, c_char};
use std::sync::OnceLock;

use crate::parcel::{self, Lido, OperacoesDeBinder, Parcel};
use crate::{constantes, descritores, processo};

type Operacao = unsafe extern "C" fn(u64);

static OPERACOES: OnceLock<(Operacao, Operacao)> = OnceLock::new();

fn reter(referencia: u64) {
    let (reter, _) = OPERACOES
        .get()
        .expect("operações de binder definidas antes do primeiro Parcel");
    // SAFETY: a cola de JNI definiu a função para referências que ela mesma criou.
    unsafe { reter(referencia) }
}

fn liberar(referencia: u64) {
    let (_, liberar) = OPERACOES
        .get()
        .expect("operações de binder definidas antes do primeiro Parcel");
    // SAFETY: idem.
    unsafe { liberar(referencia) }
}

/// # Safety
/// As funções valem para toda referência de binder gravada num `Parcel` e podem ser chamadas de
/// qualquer thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_definir_operacoes_de_binder(
    reter: Operacao,
    liberar: Operacao,
) {
    if OPERACOES.set((reter, liberar)).is_err() {
        panic!("operações de binder definidas duas vezes");
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn host_parcel_criar() -> *mut Parcel {
    Box::into_raw(Box::new(Parcel::new(OperacoesDeBinder { reter, liberar })))
}

/// Referência ao `Parcel` de um ponteiro da interface em C.
///
/// # Safety
/// `p` veio de `host_parcel_criar` e não foi destruído, sem outra referência viva a ele.
unsafe fn em<'a>(p: *mut Parcel) -> &'a mut Parcel {
    // SAFETY: pelo contrato da função.
    unsafe { &mut *p }
}

/// # Safety
/// `p` veio de `host_parcel_criar` e não é usado depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_destruir(p: *mut Parcel) {
    // SAFETY: pelo contrato da função, o Box é devolvido uma vez só.
    drop(unsafe { Box::from_raw(p) });
}

fn estado(resultado: Result<(), i32>) -> i32 {
    resultado.err().unwrap_or(parcel::OK)
}

macro_rules! leitura_de_tamanho {
    ($nome:ident, $metodo:ident) => {
        /// # Safety
        /// `p` é um `Parcel` vivo.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $nome(p: *mut Parcel) -> usize {
            // SAFETY: pelo contrato da função.
            unsafe { em(p) }.$metodo()
        }
    };
}
leitura_de_tamanho!(host_parcel_tamanho, tamanho);
leitura_de_tamanho!(host_parcel_posicao, posicao);
leitura_de_tamanho!(host_parcel_capacidade, capacidade);
leitura_de_tamanho!(host_parcel_disponivel, disponivel);
leitura_de_tamanho!(host_parcel_quantidade_de_objetos, quantidade_de_objetos);

macro_rules! mudanca_de_tamanho {
    ($nome:ident, $metodo:ident) => {
        /// # Safety
        /// `p` é um `Parcel` vivo.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $nome(p: *mut Parcel, valor: usize) -> i32 {
            // SAFETY: pelo contrato da função.
            estado(unsafe { em(p) }.$metodo(valor))
        }
    };
}
mudanca_de_tamanho!(host_parcel_definir_posicao, definir_posicao);
mudanca_de_tamanho!(host_parcel_definir_tamanho, definir_tamanho);
mudanca_de_tamanho!(host_parcel_definir_capacidade, definir_capacidade);

macro_rules! escrita {
    ($nome:ident, $tipo:ty, $metodo:ident) => {
        /// # Safety
        /// `p` é um `Parcel` vivo.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $nome(p: *mut Parcel, valor: $tipo) -> i32 {
            // SAFETY: pelo contrato da função.
            estado(unsafe { em(p) }.$metodo(valor))
        }
    };
}
escrita!(host_parcel_escrever_i32, i32, escrever_i32);
escrita!(host_parcel_escrever_i64, i64, escrever_i64);
escrita!(host_parcel_escrever_f32, f32, escrever_f32);
escrita!(host_parcel_escrever_f64, f64, escrever_f64);

macro_rules! leitura {
    ($nome:ident, $tipo:ty, $metodo:ident) => {
        /// Lê o valor; na falta de dados devolve zero, como o `libbinder`.
        ///
        /// # Safety
        /// `p` é um `Parcel` vivo.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $nome(p: *mut Parcel) -> $tipo {
            // SAFETY: pelo contrato da função.
            unsafe { em(p) }.$metodo().unwrap_or_default()
        }
    };
}
leitura!(host_parcel_ler_i32, i32, ler_i32);
leitura!(host_parcel_ler_i64, i64, ler_i64);
leitura!(host_parcel_ler_f32, f32, ler_f32);
leitura!(host_parcel_ler_f64, f64, ler_f64);

/// Reserva `comprimento` bytes na posição atual e devolve o endereço deles, ou nulo com o erro em
/// `*erro`. O endereço vale até a próxima mudança no `Parcel`.
///
/// # Safety
/// `p` é um `Parcel` vivo e `erro` aponta para um `int32_t` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_escrever_no_lugar(
    p: *mut Parcel,
    comprimento: usize,
    erro: *mut i32,
) -> *mut u8 {
    // SAFETY: pelo contrato da função.
    match unsafe { em(p) }.escrever_no_lugar(comprimento) {
        Ok(destino) => destino.as_mut_ptr(),
        Err(codigo) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *erro = codigo };
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_ler_no_lugar(p: *mut Parcel, comprimento: usize) -> *const u8 {
    // SAFETY: pelo contrato da função.
    unsafe { em(p) }
        .ler_no_lugar(comprimento)
        .map_or(std::ptr::null(), <[u8]>::as_ptr)
}

/// Grava uma `String16`; `texto` nulo grava o nulo.
///
/// # Safety
/// `p` é um `Parcel` vivo e `texto`, se não nulo, aponta para `comprimento` unidades UTF-16.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_escrever_string16(
    p: *mut Parcel,
    texto: *const u16,
    comprimento: usize,
) -> i32 {
    // SAFETY: pelo contrato da função.
    let texto =
        (!texto.is_null()).then(|| unsafe { std::slice::from_raw_parts(texto, comprimento) });
    // SAFETY: pelo contrato da função.
    estado(unsafe { em(p) }.escrever_string16(texto))
}

/// Lê uma `String16` e devolve o endereço das unidades UTF-16 no `Parcel` e o comprimento delas
/// em `*comprimento`, ou nulo.
///
/// # Safety
/// `p` é um `Parcel` vivo e `comprimento` aponta para um `size_t` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_ler_string16(
    p: *mut Parcel,
    comprimento: *mut usize,
) -> *const u16 {
    // SAFETY: pelo contrato da função.
    match unsafe { em(p) }.ler_string16_no_lugar() {
        Some(bytes) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *comprimento = bytes.len() / 2 };
            bytes.as_ptr().cast()
        }
        None => std::ptr::null(),
    }
}

/// # Safety
/// `p` é um `Parcel` vivo e `texto`, se não nulo, aponta para `comprimento` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_escrever_string8(
    p: *mut Parcel,
    texto: *const c_char,
    comprimento: usize,
) -> i32 {
    // SAFETY: pelo contrato da função.
    let texto = (!texto.is_null())
        .then(|| unsafe { std::slice::from_raw_parts(texto.cast::<u8>(), comprimento) });
    // SAFETY: pelo contrato da função.
    estado(unsafe { em(p) }.escrever_string8(texto))
}

/// # Safety
/// `p` é um `Parcel` vivo e `comprimento` aponta para um `size_t` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_ler_string8(
    p: *mut Parcel,
    comprimento: *mut usize,
) -> *const c_char {
    // SAFETY: pelo contrato da função.
    match unsafe { em(p) }.ler_string8_no_lugar() {
        Some(bytes) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *comprimento = bytes.len() };
            bytes.as_ptr().cast()
        }
        None => std::ptr::null(),
    }
}

/// Grava a referência a um objeto binder, já retida por quem chama, ou o binder nulo.
///
/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_escrever_binder(
    p: *mut Parcel,
    referencia: u64,
    nulo: bool,
) -> i32 {
    // SAFETY: pelo contrato da função.
    estado(unsafe { em(p) }.escrever_binder((!nulo).then_some(referencia)))
}

/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_escrever_descritor(p: *mut Parcel, descritor: i32) -> i32 {
    // SAFETY: pelo contrato da função.
    estado(unsafe { em(p) }.escrever_descritor(descritor))
}

pub const OBJETO_BINDER_NULO: i32 = 0;
pub const OBJETO_BINDER: i32 = 1;
pub const OBJETO_DESCRITOR: i32 = 2;

/// Lê o objeto da posição atual: tipo em `*tipo`, e em `*valor` a referência do binder ou o
/// descritor, que continua de posse do `Parcel`.
///
/// # Safety
/// `p` é um `Parcel` vivo e `tipo` e `valor` são graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_ler_objeto(
    p: *mut Parcel,
    tipo: *mut i32,
    valor: *mut u64,
) -> i32 {
    // SAFETY: pelo contrato da função.
    match unsafe { em(p) }.ler_objeto() {
        Ok(lido) => {
            let (t, v) = match lido {
                Lido::BinderNulo => (OBJETO_BINDER_NULO, 0),
                Lido::Binder(referencia) => (OBJETO_BINDER, referencia),
                Lido::Descritor(descritor) => (OBJETO_DESCRITOR, descritor as u32 as u64),
            };
            // SAFETY: ponteiros graváveis, pelo contrato da função.
            unsafe {
                *tipo = t;
                *valor = v;
            }
            parcel::OK
        }
        Err(codigo) => codigo,
    }
}

/// # Safety
/// `p` é um `Parcel` vivo e `interface` aponta para `comprimento` unidades UTF-16.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_escrever_token_de_interface(
    p: *mut Parcel,
    politica: i32,
    fonte_de_trabalho: i32,
    interface: *const u16,
    comprimento: usize,
) -> i32 {
    // SAFETY: pelo contrato da função.
    let interface = unsafe { std::slice::from_raw_parts(interface, comprimento) };
    // SAFETY: pelo contrato da função.
    estado(unsafe { em(p) }.escrever_token_de_interface(politica, fonte_de_trabalho, interface))
}

/// Confere o token; se bate, grava a política e a fonte de trabalho lidas.
///
/// # Safety
/// `p` é um `Parcel` vivo, `interface` aponta para `comprimento` unidades UTF-16 e `politica` e
/// `fonte_de_trabalho` são graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_impor_interface(
    p: *mut Parcel,
    interface: *const u16,
    comprimento: usize,
    politica: *mut i32,
    fonte_de_trabalho: *mut i32,
) -> bool {
    // SAFETY: pelo contrato da função.
    let interface = unsafe { std::slice::from_raw_parts(interface, comprimento) };
    // SAFETY: pelo contrato da função.
    match unsafe { em(p) }.impor_interface(interface) {
        Some((lida, fonte)) => {
            // SAFETY: ponteiros graváveis, pelo contrato da função.
            unsafe {
                *politica = lida;
                *fonte_de_trabalho = fonte;
            }
            true
        }
        None => false,
    }
}

/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_ler_fonte_de_trabalho_chamadora(p: *mut Parcel) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { em(p) }.ler_fonte_de_trabalho_chamadora()
}

/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_substituir_fonte_de_trabalho_chamadora(
    p: *mut Parcel,
    uid: i32,
) -> bool {
    // SAFETY: pelo contrato da função.
    unsafe { em(p) }.substituir_fonte_de_trabalho_chamadora(uid)
}

/// # Safety
/// `p` é um `Parcel` vivo e `erro` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_escrever_blob(
    p: *mut Parcel,
    comprimento: usize,
    erro: *mut i32,
) -> *mut u8 {
    // SAFETY: pelo contrato da função.
    match unsafe { em(p) }.escrever_blob(comprimento) {
        Ok(destino) => destino.as_mut_ptr(),
        Err(codigo) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *erro = codigo };
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `p` é um `Parcel` vivo e `erro` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_ler_blob(
    p: *mut Parcel,
    comprimento: usize,
    erro: *mut i32,
) -> *const u8 {
    // SAFETY: pelo contrato da função.
    match unsafe { em(p) }.ler_blob(comprimento) {
        Ok(bytes) => bytes.as_ptr(),
        Err(codigo) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *erro = codigo };
            std::ptr::null()
        }
    }
}

/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_liberar_dados(p: *mut Parcel) {
    // SAFETY: pelo contrato da função.
    unsafe { em(p) }.liberar_dados();
}

/// Endereço e tamanho dos dados para serializar; falha se houver objeto.
///
/// # Safety
/// `p` é um `Parcel` vivo, e `dados` e `tamanho` são graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_serializar(
    p: *mut Parcel,
    dados: *mut *const u8,
    tamanho: *mut usize,
) -> i32 {
    // SAFETY: pelo contrato da função.
    match unsafe { em(p) }.serializar() {
        Ok(bytes) => {
            // SAFETY: ponteiros graváveis, pelo contrato da função.
            unsafe {
                *dados = bytes.as_ptr();
                *tamanho = bytes.len();
            }
            parcel::OK
        }
        Err(codigo) => codigo,
    }
}

/// # Safety
/// `p` é um `Parcel` vivo e `dados` aponta para `tamanho` bytes, fora do próprio `Parcel`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_desserializar(
    p: *mut Parcel,
    dados: *const u8,
    tamanho: usize,
) -> i32 {
    // SAFETY: pelo contrato da função.
    let bytes = unsafe { std::slice::from_raw_parts(dados, tamanho) };
    // SAFETY: pelo contrato da função.
    estado(unsafe { em(p) }.desserializar(bytes))
}

/// # Safety
/// `p` e `origem` são `Parcel` vivos e distintos.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_anexar_de(
    p: *mut Parcel,
    origem: *mut Parcel,
    deslocamento: usize,
    comprimento: usize,
) -> i32 {
    // SAFETY: pelo contrato da função, `origem` não é `p`.
    let origem = unsafe { &*origem };
    // SAFETY: pelo contrato da função.
    estado(unsafe { em(p) }.anexar_de(origem, deslocamento, comprimento))
}

/// # Safety
/// `p` e `outro` são `Parcel` vivos.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_comparar(p: *mut Parcel, outro: *mut Parcel) -> i32 {
    // SAFETY: pelo contrato da função, só leitura.
    unsafe { (*p).comparar(&*outro) }
}

/// # Safety
/// `p` e `outro` são `Parcel` vivos e `igual` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_comparar_trecho(
    p: *mut Parcel,
    deslocamento: usize,
    outro: *mut Parcel,
    deslocamento_do_outro: usize,
    comprimento: usize,
    igual: *mut bool,
) -> i32 {
    // SAFETY: pelo contrato da função, só leitura.
    let resultado =
        unsafe { (*p).comparar_trecho(deslocamento, &*outro, deslocamento_do_outro, comprimento) };
    match resultado {
        Ok(valor) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *igual = valor };
            parcel::OK
        }
        Err(codigo) => codigo,
    }
}

/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_tem_objetos(p: *mut Parcel, descritores_: bool) -> bool {
    // SAFETY: pelo contrato da função.
    let p = unsafe { em(p) };
    if descritores_ {
        p.tem_descritores()
    } else {
        p.tem_binders()
    }
}

/// # Safety
/// `p` é um `Parcel` vivo e `resultado` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_tem_objetos_no_trecho(
    p: *mut Parcel,
    descritores_: bool,
    deslocamento: usize,
    comprimento: usize,
    resultado: *mut bool,
) -> i32 {
    // SAFETY: pelo contrato da função.
    let p = unsafe { em(p) };
    let tem = if descritores_ {
        p.tem_descritores_no_trecho(deslocamento, comprimento)
    } else {
        p.tem_binders_no_trecho(deslocamento, comprimento)
    };
    match tem {
        Ok(valor) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *resultado = valor };
            parcel::OK
        }
        Err(codigo) => codigo,
    }
}

/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_empilhar_permissao_de_descritores(
    p: *mut Parcel,
    permitir: bool,
) -> bool {
    // SAFETY: pelo contrato da função.
    unsafe { em(p) }.empilhar_permissao_de_descritores(permitir)
}

/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_restaurar_permissao_de_descritores(
    p: *mut Parcel,
    anterior: bool,
) {
    // SAFETY: pelo contrato da função.
    unsafe { em(p) }.restaurar_permissao_de_descritores(anterior);
}

/// # Safety
/// `p` é um `Parcel` vivo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_marcar_sensivel(p: *mut Parcel) {
    // SAFETY: pelo contrato da função.
    unsafe { em(p) }.marcar_sensivel();
}

/// # Safety
/// `contagem` e `bytes` são graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_parcel_alocacoes_globais(contagem: *mut u64, bytes: *mut u64) {
    let (c, b) = parcel::alocacoes_globais();
    // SAFETY: ponteiros graváveis, pelo contrato da função.
    unsafe {
        *contagem = c;
        *bytes = b;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn host_processo_pid() -> i32 {
    processo::pid()
}

#[unsafe(no_mangle)]
pub extern "C" fn host_processo_uid() -> i32 {
    processo::uid()
}

/// # Safety
/// `nome` é um texto UTF-8 terminado em NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_processo_definir_nome_da_thread(nome: *const c_char) {
    // SAFETY: pelo contrato da função.
    let nome = unsafe { CStr::from_ptr(nome) };
    processo::definir_nome_da_thread(&nome.to_string_lossy());
}

/// Envia o sinal (número do Android); devolve 0 ou o errno do Android.
#[unsafe(no_mangle)]
pub extern "C" fn host_processo_enviar_sinal(pid: i32, sinal: i32) -> i32 {
    processo::enviar_sinal(pid, sinal).err().unwrap_or(0)
}

/// Dá à thread que chama a prioridade do Android (nice de -20 a 19). Devolve 0 ou o errno do
/// Android.
#[unsafe(no_mangle)]
pub extern "C" fn host_processo_definir_prioridade_da_thread(nice: i32) -> i32 {
    processo::definir_prioridade_da_thread(nice).map_or_else(|errno| errno, |()| 0)
}

/// Devolve ao sistema a memória que o alocador guarda sem uso.
#[unsafe(no_mangle)]
pub extern "C" fn host_processo_devolver_memoria() {
    processo::devolver_memoria();
}

/// Cópia do descritor, ou o errno do Android negativo.
#[unsafe(no_mangle)]
pub extern "C" fn host_descritor_duplicar(descritor: i32) -> i32 {
    descritores::duplicar(descritor).unwrap_or_else(|errno| -constantes::errno_para_android(errno))
}

#[unsafe(no_mangle)]
pub extern "C" fn host_descritor_fechar(descritor: i32) {
    descritores::fechar(descritor);
}

#[cfg(test)]
mod testes {
    use super::*;

    fn enum_do_cabecalho(cabecalho: &str, prefixo: &str) -> Vec<(String, i32)> {
        cabecalho
            .lines()
            .filter_map(|linha| linha.trim().strip_prefix(prefixo))
            .filter_map(|resto| resto.trim_end_matches(',').split_once(" = "))
            .map(|(nome, numero)| (nome.to_owned(), numero.parse().expect("número do enum")))
            .collect()
    }

    #[test]
    fn tipos_de_objeto_do_cabecalho_em_c_sao_os_do_rust() {
        let declarados =
            enum_do_cabecalho(include_str!("../include/host/binder.h"), "HOST_OBJETO_");
        let esperados = vec![
            ("BINDER_NULO".to_owned(), OBJETO_BINDER_NULO),
            ("BINDER".to_owned(), OBJETO_BINDER),
            ("DESCRITOR".to_owned(), OBJETO_DESCRITOR),
        ];
        assert_eq!(declarados, esperados);
    }

    #[test]
    fn eventos_do_cabecalho_em_c_sao_os_do_rust() {
        let declarados = enum_do_cabecalho(include_str!("../include/host/fila.h"), "HOST_EVENTO_");
        let esperados = vec![
            ("ENTRADA".to_owned(), crate::fila::ENTRADA),
            ("SAIDA".to_owned(), crate::fila::SAIDA),
            ("ERRO".to_owned(), crate::fila::ERRO),
        ];
        assert_eq!(declarados, esperados);
    }
}
