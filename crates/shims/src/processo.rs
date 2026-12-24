// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O processo e a máquina, como o Android os mostra ao app.

use std::ffi::{CStr, c_char};
use std::sync::Mutex;

use host::sistema::processo::{self, Consumo};
use host::sistema::threads;

use crate::entrada_variadica;
use crate::errno::{self, EFAULT, EINVAL, ENOENT, zero_ou_menos_um};
use crate::exportacao::{Exportacao, tabela};
use crate::formatacao::{Bloco, formatar};
use crate::ligacoes;
use crate::registro::{self, AVISO, ERRO};
use crate::tempo::Tempo;
use crate::variadicas::VaList;

extern "C" fn getpid() -> i32 {
    processo::id()
}

extern "C" fn getuid() -> u32 {
    processo::uid()
}

unsafe extern "C" fn getenv(nome: *const c_char) -> *mut c_char {
    // SAFETY: como getenv(3).
    processo::variavel(unsafe { CStr::from_ptr(nome) })
}

extern "C" fn abort() {
    registro::abortar()
}

unsafe extern "C" fn assert2(
    arquivo: *const c_char,
    linha: i32,
    funcao: *const c_char,
    expressao: *const c_char,
) {
    let texto = |ponteiro| {
        // SAFETY: o compilador passa três textos constantes.
        unsafe { CStr::from_ptr(ponteiro) }.to_string_lossy()
    };
    registro::fatal(format!(
        "{}:{linha}: {}: assertion \"{}\" failed",
        texto(arquivo),
        texto(funcao),
        texto(expressao)
    ))
}

extern "C" fn stack_chk_fail() {
    registro::fatal("stack corruption detected (-fstack-protector)")
}

unsafe extern "C" fn set_abort_message(texto: *const c_char) {
    let texto = if texto.is_null() {
        c"(null)"
    } else {
        // SAFETY: como android_set_abort_message: nulo ou uma string C.
        unsafe { CStr::from_ptr(texto) }
    };
    registro::definir_mensagem_final(texto);
}

/// `struct rusage` do Android para arm64: os tempos têm microssegundos de 8 bytes, e a memória é em
/// KiB (no macOS, em bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Rusage {
    no_usuario: Tempo,
    no_sistema: Tempo,
    maior_memoria: i64,
    /// `ru_ixrss`, `ru_idrss` e `ru_isrss`, que o Linux deixa em zero.
    sem_uso: [i64; 3],
    faltas_leves: i64,
    faltas_pesadas: i64,
    trocas: i64,
    blocos_lidos: i64,
    blocos_escritos: i64,
    mensagens_enviadas: i64,
    mensagens_recebidas: i64,
    sinais: i64,
    trocas_voluntarias: i64,
    trocas_forcadas: i64,
}

impl From<Consumo> for Rusage {
    fn from(consumo: Consumo) -> Rusage {
        let tempo = |(segundos, micros)| Tempo { segundos, micros };
        Rusage {
            no_usuario: tempo(consumo.no_usuario),
            no_sistema: tempo(consumo.no_sistema),
            maior_memoria: consumo.maior_memoria / 1024,
            sem_uso: [0; 3],
            faltas_leves: consumo.faltas_leves,
            faltas_pesadas: consumo.faltas_pesadas,
            trocas: consumo.trocas,
            blocos_lidos: consumo.blocos_lidos,
            blocos_escritos: consumo.blocos_escritos,
            mensagens_enviadas: consumo.mensagens_enviadas,
            mensagens_recebidas: consumo.mensagens_recebidas,
            sinais: consumo.sinais,
            trocas_voluntarias: consumo.trocas_voluntarias,
            trocas_forcadas: consumo.trocas_forcadas,
        }
    }
}

unsafe extern "C" fn getrusage(quem: i32, destino: *mut Rusage) -> i32 {
    let consumo = match quem {
        0 => processo::consumo(false),
        -1 => processo::consumo(true),
        1 => processo::consumo_da_thread(),
        _ => Err(EINVAL),
    };
    if destino.is_null() {
        errno::definir(EFAULT);
        return -1;
    }
    zero_ou_menos_um(consumo.map(|consumo| {
        // SAFETY: como getrusage(2).
        unsafe { destino.write(consumo.into()) }
    }))
}

extern "C" fn sysconf(nome: i32) -> i64 {
    errno::ou(processo::limite_do_sistema(nome), -1)
}

/// O recurso da CPU e o bit dele em `AT_HWCAP`. O `HWCAP_CPUID` (bit 11) fica de fora de propósito:
/// com ele, as bibliotecas leem os registradores `ID_AA64*_EL1`, que no Linux o kernel emula e no
/// macOS são SIGILL. Também não se anuncia SVE nem SME, que o Runtime não prepara.
const RECURSOS: &[(&str, u32)] = &[
    ("FEAT_AES", 3),
    ("FEAT_PMULL", 4),
    ("FEAT_SHA1", 5),
    ("FEAT_SHA256", 6),
    ("FEAT_CRC32", 7),
    ("FEAT_LSE", 8),
    ("FEAT_FP16", 9),
    ("FEAT_FP16", 10),
    ("FEAT_RDM", 12),
    ("FEAT_JSCVT", 13),
    ("FEAT_FCMA", 14),
    ("FEAT_LRCPC", 15),
    ("FEAT_DPB", 16),
    ("FEAT_SHA3", 17),
    ("FEAT_DotProd", 20),
    ("FEAT_SHA512", 21),
    ("FEAT_FHM", 23),
    ("FEAT_DIT", 24),
    ("FEAT_LSE2", 25),
    ("FEAT_LRCPC2", 26),
    ("FEAT_FlagM", 27),
    ("FEAT_SB", 29),
];

/// O mesmo para `AT_HWCAP2`.
const RECURSOS_2: &[(&str, u32)] = &[
    ("FEAT_DPB2", 0),
    ("FEAT_FlagM2", 7),
    ("FEAT_FRINTTS", 8),
    ("FEAT_I8MM", 13),
    ("FEAT_BF16", 14),
];

/// `HWCAP_FP` e `HWCAP_ASIMD`, que todo arm64 do Android tem.
const SEMPRE: u64 = 0b11;

fn bits(recursos: &[(&str, u32)]) -> u64 {
    recursos
        .iter()
        .filter(|(nome, _)| processo::cpu_tem(nome))
        .fold(0, |bits, (_, bit)| bits | 1 << bit)
}

extern "C" fn getauxval(tipo: u64) -> u64 {
    const PAGINA: u64 = 6;
    const HWCAP: u64 = 16;
    const TIQUES_POR_SEGUNDO: u64 = 17;
    const SEGURO: u64 = 23;
    const HWCAP2: u64 = 26;
    match tipo {
        PAGINA => host::sistema::memoria::tamanho_da_pagina() as u64,
        HWCAP => SEMPRE | bits(RECURSOS),
        TIQUES_POR_SEGUNDO => 100,
        SEGURO => 0,
        HWCAP2 => bits(RECURSOS_2),
        _ => {
            errno::definir(ENOENT);
            0
        }
    }
}

/// `prctl`: o nome da thread, e a recusa do resto, como num kernel sem o recurso.
///
/// # Safety
/// Como `prctl(2)`.
unsafe extern "C" fn controlar(opcao: i32, lista: *mut VaList) -> i32 {
    const DEFINIR_NOME: i32 = 15;
    const LER_NOME: i32 = 16;
    /// `PR_SET_VMA`, que só dá nome a um trecho de memória; num kernel sem ele, `EINVAL`.
    const NOMEAR_MEMORIA: i32 = 0x5356_4D41;
    /// Os 16 bytes do nome, com o NUL.
    const TAMANHO: usize = 16;
    match opcao {
        DEFINIR_NOME => {
            // SAFETY: o argumento é uma string C.
            let nome = unsafe { CStr::from_ptr((*lista).proximo::<*const c_char>()) };
            let cortado = &nome.to_bytes()[..nome.count_bytes().min(TAMANHO - 1)];
            zero_ou_menos_um(threads::definir_nome(&registro::em_c(cortado)))
        }
        LER_NOME => {
            let nome = threads::nome();
            let cortado = &nome[..nome.len().min(TAMANHO - 1)];
            let mut bloco = [0u8; TAMANHO];
            bloco[..cortado.len()].copy_from_slice(cortado);
            // SAFETY: o argumento é um bloco de 16 bytes.
            unsafe { (*lista).proximo::<*mut [u8; TAMANHO]>().write(bloco) };
            0
        }
        _ => {
            if opcao != NOMEAR_MEMORIA {
                registro::recusar(format!("prctl: opcao {opcao} recusada"));
            }
            errno::definir(EINVAL);
            -1
        }
    }
}

entrada_variadica!(fn prctl, fixos = 1, controlar);

/// `struct utsname`: seis textos de 65 bytes.
type Utsname = [[u8; 65]; 6];

/// O app vê o Linux do Android, com a versão de kernel do Android 16.
unsafe extern "C" fn uname(destino: *mut Utsname) -> i32 {
    if destino.is_null() {
        errno::definir(EFAULT);
        return -1;
    }
    let mut nomes: Utsname = [[0; 65]; 6];
    let textos = [
        "Linux",
        "localhost",
        "6.12.0-android16-apkruntime",
        "#1 SMP PREEMPT",
        "aarch64",
        "(none)",
    ];
    for (nome, texto) in nomes.iter_mut().zip(textos) {
        nome[..texto.len()].copy_from_slice(texto.as_bytes());
    }
    // SAFETY: como uname(2).
    unsafe { destino.write(nomes) };
    0
}

unsafe extern "C" fn system_property_get(nome: *const c_char, valor: *mut c_char) -> i32 {
    match ligacoes::atuais() {
        // SAFETY: como __system_property_get: uma string C e um bloco de 92 bytes (PROP_VALUE_MAX).
        Some(ligacoes) => unsafe { (ligacoes.propriedade)(nome, valor) },
        None => {
            // SAFETY: como acima.
            unsafe {
                registro::recusar(
                    [
                        b"__system_property_get sem a cola: ",
                        CStr::from_ptr(nome).to_bytes(),
                    ]
                    .concat(),
                );
                valor.write(0);
            }
            0
        }
    }
}

// ---------------------------------------------------------------- syslog

/// A etiqueta de `openlog`, que o app mantém viva, e as opções.
static DO_SYSLOG: Mutex<(usize, i32)> = Mutex::new((0, 0));

fn do_syslog() -> std::sync::MutexGuard<'static, (usize, i32)> {
    DO_SYSLOG.lock().unwrap_or_else(|e| e.into_inner())
}

extern "C" fn openlog(etiqueta: usize, opcoes: i32, _origem: i32) {
    *do_syslog() = (etiqueta, opcoes);
}

extern "C" fn closelog() {
    *do_syslog() = (0, 0);
}

unsafe extern "C" fn vsyslog(prioridade: i32, formato: *const u8, lista: *mut VaList) {
    /// `LOG_PERROR`: também na saída de erro.
    const NO_ERRO_PADRAO: i32 = 0x20;
    const DEPURACAO: i32 = 3;
    const INFORMACAO: i32 = 4;
    let (etiqueta, opcoes) = *do_syslog();
    let mut linha = [0u8; 1024];
    // SAFETY: como vsyslog(3); a linha tem o tamanho passado.
    unsafe {
        let mut bloco = Bloco::novo(linha.as_mut_ptr(), linha.len());
        let formatado = formatar(&mut bloco, formato, lista);
        bloco.terminar();
        if formatado.is_err() {
            return;
        }
    }
    let texto = CStr::from_bytes_until_nul(&linha).unwrap_or_default();
    let etiqueta = if etiqueta == 0 {
        c"app_process64"
    } else {
        // SAFETY: a etiqueta de openlog vive até a troca dela, como no syslog do C.
        unsafe { CStr::from_ptr(etiqueta as *const c_char) }
    };
    let prioridade = match prioridade & 7 {
        0..=3 => ERRO,
        4 => AVISO,
        5 | 6 => INFORMACAO,
        _ => DEPURACAO,
    };
    registro::escrever(prioridade, etiqueta, texto);
    if opcoes & NO_ERRO_PADRAO != 0 {
        let mut linha = [etiqueta.to_bytes(), b": ", texto.to_bytes()].concat();
        if linha.last() != Some(&b'\n') {
            linha.push(b'\n');
        }
        crate::fluxos::escrever_no_erro_padrao(&linha);
    }
}

entrada_variadica!(fn syslog, fixos = 2, vsyslog);

// Ver `fluxos::exportacoes` sobre o `inline`.
#[inline(never)]
pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "__assert2" => assert2,
        "__stack_chk_fail" => stack_chk_fail,
        "__system_property_get" => system_property_get,
        "abort" => abort,
        "android_set_abort_message" => set_abort_message,
        "closelog" => closelog,
        "getauxval" => getauxval,
        "getenv" => getenv,
        "getpid" => getpid,
        "getrusage" => getrusage,
        "getuid" => getuid,
        "openlog" => openlog,
        "prctl" => prctl,
        "sysconf" => sysconf,
        "syslog" => syslog,
        "uname" => uname,
    }
}

#[cfg(test)]
mod testes;
