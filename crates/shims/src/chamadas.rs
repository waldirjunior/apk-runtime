// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A função `syscall`: os números do Linux para arm64 que as bibliotecas do app usam (a tabela da
//! meta D2.7), atendidos um a um. Os outros falham com `ENOSYS` e log.

use std::ffi::c_void;
use std::sync::atomic::AtomicU32;
use std::time::Duration;

use host::sistema::{Resultado, memoria, processo, tempo, threads as hospedeiro};

use crate::arquivos::Instante;
use crate::entrada_variadica;
use crate::errno::{self, EFAULT, EINVAL, ENOSYS, EPERM, ESRCH};
use crate::exportacao::{Exportacao, tabela};
use crate::futex;
use crate::registro;
use crate::threads;
use crate::variadicas::VaList;

const FUTEX: i64 = 98;
const RT_SIGPROCMASK: i64 = 135;
const GETCPU: i64 = 168;
const GETTID: i64 = 178;
const PROCESS_VM_READV: i64 = 270;
const GETRANDOM: i64 = 278;

/// # Safety
/// Como `syscall(2)`: os argumentos são os da chamada de número `numero`.
unsafe extern "C" fn chamar(numero: i64, lista: *mut VaList) -> i64 {
    // SAFETY: a lista é a da entrada, válida durante a chamada; os registradores que não foram
    // passados têm lixo, que a chamada não lê.
    let argumentos: [u64; 6] = std::array::from_fn(|_| unsafe { (*lista).proximo() });
    // SAFETY: pelo contrato da função.
    let resultado = unsafe {
        match numero {
            FUTEX => chamar_futex(argumentos),
            RT_SIGPROCMASK => mascara_de_sinais(argumentos),
            GETCPU => getcpu(argumentos),
            GETTID => Ok(i64::from(threads::id())),
            PROCESS_VM_READV => ler_do_processo(argumentos),
            GETRANDOM => aleatorios(argumentos),
            _ => {
                registro::recusar(format!("syscall: numero {numero} recusado"));
                Err(ENOSYS)
            }
        }
    };
    errno::ou(resultado, -1)
}

entrada_variadica!(fn syscall, fixos = 1, chamar);

/// # Safety
/// Os argumentos são os do `futex(2)`: endereço, operação, valor, prazo, segundo endereço e máscara.
unsafe fn chamar_futex([endereco, operacao, valor, prazo, _, mascara]: [u64; 6]) -> Resultado<i64> {
    const ESPERAR: i32 = 0;
    const ACORDAR: i32 = 1;
    const ESPERAR_COM_MASCARA: i32 = 9;
    const ACORDAR_COM_MASCARA: i32 = 10;
    const PRIVADO: i32 = 128;
    const NO_REALTIME: i32 = 256;
    const QUALQUER: u32 = u32::MAX;
    if endereco % 4 != 0 {
        return Err(EINVAL);
    }
    let endereco = endereco as *const AtomicU32;
    if endereco.is_null() {
        return Err(EFAULT);
    }
    let operacao = operacao as i32;
    let no_realtime = operacao & NO_REALTIME != 0;
    let valor = valor as u32;
    let comando = operacao & !(PRIVADO | NO_REALTIME);
    let mascara = match comando {
        ESPERAR_COM_MASCARA | ACORDAR_COM_MASCARA if mascara as u32 == 0 => return Err(EINVAL),
        ESPERAR_COM_MASCARA | ACORDAR_COM_MASCARA => mascara as u32,
        _ => QUALQUER,
    };
    match comando {
        // O prazo do FUTEX_WAIT é relativo; o do FUTEX_WAIT_BITSET, um instante.
        ESPERAR | ESPERAR_COM_MASCARA => {
            // SAFETY: nulo ou um timespec do app.
            let prazo = unsafe { (prazo as *const Instante).as_ref() };
            if comando == ESPERAR && no_realtime {
                return Err(ENOSYS);
            }
            let limite = match prazo {
                None => None,
                Some(prazo) if prazo.segundos < 0 || !(0..1_000_000_000).contains(&prazo.nanos) => {
                    return Err(EINVAL);
                }
                Some(prazo) => {
                    let prazo = Duration::new(prazo.segundos as u64, prazo.nanos as u32);
                    if comando == ESPERAR {
                        Some(prazo)
                    } else {
                        let (segundos, nanos) = tempo::ler(if no_realtime { 0 } else { 1 })?;
                        Some(prazo.saturating_sub(Duration::new(segundos as u64, nanos as u32)))
                    }
                }
            };
            // SAFETY: o endereço é de um inteiro do app, vivo durante a espera.
            futex::esperar(unsafe { &*endereco }, valor, limite, mascara).map(|()| 0)
        }
        ACORDAR | ACORDAR_COM_MASCARA => Ok(i64::from(futex::acordar(endereco, valor, mascara))),
        outra => {
            registro::recusar(format!("futex: operacao {outra} recusada"));
            Err(ENOSYS)
        }
    }
}

/// O conjunto novo é lido antes de a operação ser conferida, como no kernel: o desenrolador de pilha
/// do C++ passa uma operação inválida só para saber se o endereço pode ser lido.
///
/// # Safety
/// Os argumentos são os do `rt_sigprocmask(2)`: operação, conjunto novo, onde gravar o anterior (nulo
/// ou gravável) e o tamanho de um conjunto.
unsafe fn mascara_de_sinais([como, nova, anterior, tamanho, ..]: [u64; 6]) -> Resultado<i64> {
    if tamanho != size_of::<u64>() as u64 {
        return Err(EINVAL);
    }
    let nova = if nova == 0 {
        None
    } else {
        let mut conjunto = [0; size_of::<u64>()];
        memoria::ler(nova as usize, &mut conjunto)?;
        Some(u64::from_le_bytes(conjunto))
    };
    let valia = threads::mudar_mascara(como as i32, nova)?;
    // SAFETY: pelo contrato da função.
    if let Some(anterior) = unsafe { (anterior as *mut u64).as_mut() } {
        *anterior = valia;
    }
    Ok(0)
}

/// # Safety
/// Os argumentos são os do `getcpu(2)`: onde gravar a CPU e o nó, cada um nulo ou gravável.
unsafe fn getcpu([cpu, no, ..]: [u64; 6]) -> Resultado<i64> {
    // SAFETY: pelo contrato da função.
    unsafe {
        if let Some(cpu) = (cpu as *mut u32).as_mut() {
            *cpu = hospedeiro::cpu();
        }
        if let Some(no) = (no as *mut u32).as_mut() {
            *no = 0;
        }
    }
    Ok(0)
}

/// `struct iovec`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Trecho {
    endereco: usize,
    tamanho: usize,
}

/// Só do próprio processo: é como o desenrolador de pilha do C++ lê uma instrução sem cair se o
/// endereço não valer.
///
/// # Safety
/// Os argumentos são os do `process_vm_readv(2)`: processo, trechos daqui e quantos, trechos de lá e
/// quantos, e opções; os trechos daqui são graváveis.
unsafe fn ler_do_processo(
    [
        processo_,
        daqui,
        quantos_daqui,
        de_la,
        quantos_de_la,
        opcoes,
    ]: [u64; 6],
) -> Resultado<i64> {
    const MAIS_TRECHOS: u64 = 1024;
    if opcoes != 0 || quantos_daqui > MAIS_TRECHOS || quantos_de_la > MAIS_TRECHOS {
        return Err(EINVAL);
    }
    let processo_ = processo_ as i32;
    if processo_ != processo::id() {
        return Err(if processo_ <= 0 { ESRCH } else { EPERM });
    }
    let trechos = |endereco: u64, quantos: u64| {
        if quantos == 0 {
            &[]
        } else {
            // SAFETY: pelo contrato da função.
            unsafe { std::slice::from_raw_parts(endereco as *const Trecho, quantos as usize) }
        }
    };
    let mut destinos = trechos(daqui, quantos_daqui).iter().copied();
    let mut destino = destinos.next();
    let mut lidos = 0;
    for origem in trechos(de_la, quantos_de_la) {
        let mut feito = 0;
        while feito < origem.tamanho {
            let Some(atual) = destino.filter(|d| d.tamanho > 0) else {
                match destinos.next() {
                    Some(proximo) => destino = Some(proximo),
                    None => return Ok(lidos),
                }
                continue;
            };
            let pedaco = atual.tamanho.min(origem.tamanho - feito);
            // SAFETY: o trecho daqui é gravável, pelo contrato da função.
            let bloco =
                unsafe { std::slice::from_raw_parts_mut(atual.endereco as *mut u8, pedaco) };
            if let Err(erro) = memoria::ler(origem.endereco.wrapping_add(feito), bloco) {
                return if lidos > 0 { Ok(lidos) } else { Err(erro) };
            }
            feito += pedaco;
            lidos += pedaco as i64;
            destino = Some(Trecho {
                endereco: atual.endereco + pedaco,
                tamanho: atual.tamanho - pedaco,
            });
        }
    }
    Ok(lidos)
}

/// # Safety
/// Os argumentos são os do `getrandom(2)`: o bloco, gravável, o tamanho e as opções.
unsafe fn aleatorios([bloco, tamanho, opcoes, ..]: [u64; 6]) -> Resultado<i64> {
    /// `GRND_NONBLOCK`, `GRND_RANDOM` e `GRND_INSECURE`: o gerador do hospedeiro nunca bloqueia.
    const OPCOES: u32 = 0b111;
    if opcoes as u32 & !OPCOES != 0 {
        return Err(EINVAL);
    }
    if tamanho == 0 {
        return Ok(0);
    }
    let bloco = bloco as *mut c_void;
    if bloco.is_null() {
        return Err(EFAULT);
    }
    let tamanho = (tamanho as usize).min(i32::MAX as usize);
    // SAFETY: pelo contrato da função.
    processo::aleatorios(unsafe { std::slice::from_raw_parts_mut(bloco.cast(), tamanho) });
    Ok(tamanho as i64)
}

// Ver `fluxos::exportacoes` sobre o `inline`.
#[inline(never)]
pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "syscall" => syscall,
    }
}

#[cfg(test)]
mod testes;
