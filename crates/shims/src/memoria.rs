// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O alocador e os mapeamentos de memória.

use std::ffi::c_void;
use std::ops::Range;

use host::sistema::Resultado;
use host::sistema::memoria::{self, Pedido};

use crate::errno::{self, EFAULT, EINVAL, ENOMEM, codigo};
use crate::exportacao::{Exportacao, tabela};
use crate::registro;

fn ou_sem_memoria(bloco: *mut c_void) -> *mut c_void {
    if bloco.is_null() {
        errno::definir(ENOMEM);
    }
    bloco
}

extern "C" fn malloc(tamanho: usize) -> *mut c_void {
    // SAFETY: quem recebe libera com free.
    ou_sem_memoria(unsafe { memoria::alocar(tamanho) })
}

extern "C" fn calloc(quantos: usize, tamanho: usize) -> *mut c_void {
    // SAFETY: como malloc.
    ou_sem_memoria(unsafe { memoria::alocar_zerado(quantos, tamanho) })
}

/// O alocador do Android libera o bloco quando o tamanho novo é zero, e devolve nulo.
unsafe extern "C" fn realloc(bloco: *mut c_void, tamanho: usize) -> *mut c_void {
    if tamanho == 0 && !bloco.is_null() {
        // SAFETY: como realloc(3).
        unsafe { memoria::liberar(bloco) };
        return std::ptr::null_mut();
    }
    // SAFETY: como realloc(3).
    ou_sem_memoria(unsafe { memoria::realocar(bloco, tamanho) })
}

/// O bionic arredonda o alinhamento para a potência de 2 seguinte, e o hospedeiro exige pelo menos o
/// tamanho de um ponteiro.
extern "C" fn memalign(alinhamento: usize, tamanho: usize) -> *mut c_void {
    let alinhado = alinhamento
        .max(size_of::<usize>())
        .checked_next_power_of_two()
        .ok_or(ENOMEM)
        .and_then(|alinhamento| memoria::alocar_alinhado(alinhamento, tamanho));
    errno::ou(alinhado, std::ptr::null_mut())
}

unsafe extern "C" fn posix_memalign(
    destino: *mut *mut c_void,
    alinhamento: usize,
    tamanho: usize,
) -> i32 {
    if !alinhamento.is_power_of_two() || alinhamento < size_of::<usize>() {
        return EINVAL;
    }
    codigo(memoria::alocar_alinhado(alinhamento, tamanho).map(|bloco| {
        // SAFETY: como posix_memalign(3): o destino é gravável.
        unsafe { *destino = bloco };
    }))
}

extern "C" fn getpagesize() -> i32 {
    memoria::tamanho_da_pagina() as i32
}

const FALHA: usize = usize::MAX;

const COMPARTILHADO: i32 = 0x01;
const PRIVADO: i32 = 0x02;
const COMPARTILHADO_CONFERIDO: i32 = 0x03;
const TIPO: i32 = 0x0F;
const FIXO: i32 = 0x10;
const ANONIMO: i32 = 0x20;
const SEM_RESERVA: i32 = 0x4000;
const FIXO_SEM_TROCAR: i32 = 0x10_0000;
/// `MAP_DENYWRITE`, `MAP_EXECUTABLE`, `MAP_LOCKED`, `MAP_POPULATE`, `MAP_NONBLOCK`, `MAP_STACK` e
/// `MAP_GROWSDOWN`: o kernel as ignora, ou só mudam quando as páginas entram na memória.
const SEM_EFEITO: i32 = 0x0800 | 0x1000 | 0x2000 | 0x8000 | 0x1_0000 | 0x2_0000 | 0x0100;

unsafe extern "C" fn mmap(
    endereco: usize,
    tamanho: usize,
    protecao: i32,
    opcoes: i32,
    descritor: i32,
    deslocamento: i64,
) -> usize {
    let compartilhado = match opcoes & TIPO {
        COMPARTILHADO => true,
        PRIVADO => false,
        COMPARTILHADO_CONFERIDO
            if opcoes & !(TIPO | FIXO | ANONIMO | SEM_RESERVA | SEM_EFEITO) == 0 =>
        {
            true
        }
        _ => {
            errno::definir(EINVAL);
            return FALHA;
        }
    };
    let sem_trocar = opcoes & FIXO_SEM_TROCAR != 0;
    if sem_trocar
        && memoria::regiao(endereco).is_some_and(|r| r.inicio < endereco.saturating_add(tamanho))
    {
        errno::definir(errno::EEXIST);
        return FALHA;
    }
    let pedido = Pedido {
        endereco,
        tamanho,
        protecao,
        compartilhado,
        fixo: opcoes & FIXO != 0 || sem_trocar,
        sem_reserva: opcoes & SEM_RESERVA != 0,
        descritor: (opcoes & ANONIMO == 0).then_some(descritor),
        deslocamento,
    };
    // SAFETY: como mmap(2).
    errno::ou(unsafe { memoria::mapear(&pedido) }, FALHA)
}

unsafe extern "C" fn munmap(endereco: usize, tamanho: usize) -> i32 {
    // SAFETY: como munmap(2).
    errno::zero_ou_menos_um(unsafe { memoria::desmapear(endereco, tamanho) })
}

unsafe extern "C" fn mprotect(endereco: usize, tamanho: usize, protecao: i32) -> i32 {
    // SAFETY: como mprotect(2).
    errno::zero_ou_menos_um(unsafe { memoria::proteger(endereco, tamanho, protecao) })
}

extern "C" fn mlock(endereco: usize, tamanho: usize) -> i32 {
    errno::zero_ou_menos_um(memoria::travar(endereco, tamanho))
}

extern "C" fn munlock(endereco: usize, tamanho: usize) -> i32 {
    errno::zero_ou_menos_um(memoria::destravar(endereco, tamanho))
}

unsafe extern "C" fn madvise(endereco: usize, tamanho: usize, conselho: i32) -> i32 {
    // SAFETY: como madvise(2).
    errno::zero_ou_menos_um(unsafe {
        memoria::aconselhar_como_no_linux(endereco, tamanho, conselho)
    })
}

const PODE_MOVER: i32 = 1;

/// A região da faixa, se ela for um mapeamento só para o Linux. O macOS divide em regiões vizinhas o
/// que o Linux mantém inteiro, como depois de [`descartar`] uma parte.
fn um_mapeamento(faixa: &Range<usize>) -> Option<memoria::Regiao> {
    let primeira = memoria::regiao(faixa.start).filter(|r| r.inicio <= faixa.start)?;
    let mut fim = primeira.fim;
    while fim < faixa.end {
        let vizinha = memoria::regiao(fim).filter(|r| {
            r.inicio == fim && (r.protecao, r.anonima) == (primeira.protecao, primeira.anonima)
        })?;
        fim = vizinha.fim;
    }
    Some(primeira)
}

/// O macOS não tem `mremap`. Encolher solta o fim; crescer mapeia outro lugar, copia e solta o
/// antigo, só para memória anônima e com `MREMAP_MAYMOVE`, o caso das bibliotecas.
///
/// # Safety
/// Como `mremap(2)`.
unsafe fn remapear(endereco: usize, antigo: usize, novo: usize, opcoes: i32) -> Resultado<usize> {
    let velha = memoria::paginas(endereco, antigo).ok_or(EINVAL)?;
    let nova = memoria::paginas(endereco, novo).ok_or(EINVAL)?;
    if velha.is_empty() || nova.is_empty() || opcoes & !PODE_MOVER != 0 {
        return Err(EINVAL);
    }
    if nova.end <= velha.end {
        if nova.end < velha.end {
            // SAFETY: o fim da faixa é do app, que abriu mão dele.
            unsafe { memoria::desmapear(nova.end, velha.end - nova.end) }?;
        }
        return Ok(endereco);
    }
    let regiao = um_mapeamento(&velha).ok_or(EFAULT)?;
    if !regiao.anonima || regiao.protecao & memoria::LEITURA == 0 {
        registro::recusar("mremap: so cresce memoria anonima legivel");
        return Err(EINVAL);
    }
    if opcoes & PODE_MOVER == 0 {
        return Err(ENOMEM);
    }
    let pedido = Pedido {
        endereco: 0,
        tamanho: nova.len(),
        protecao: memoria::LEITURA | memoria::ESCRITA,
        compartilhado: false,
        fixo: false,
        sem_reserva: false,
        descritor: None,
        deslocamento: 0,
    };
    // SAFETY: a faixa nova é livre e a velha é legível e do app, que passa a usar só a nova.
    unsafe {
        let destino = memoria::mapear(&pedido)?;
        std::ptr::copy_nonoverlapping(endereco as *const u8, destino as *mut u8, velha.len());
        if regiao.protecao != pedido.protecao {
            memoria::proteger(destino, nova.len(), regiao.protecao)?;
        }
        memoria::desmapear(endereco, velha.len())?;
        Ok(destino)
    }
}

unsafe extern "C" fn mremap(endereco: usize, antigo: usize, novo: usize, opcoes: i32) -> usize {
    // SAFETY: como mremap(2).
    errno::ou(unsafe { remapear(endereco, antigo, novo, opcoes) }, FALHA)
}

pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "calloc" => calloc,
        "getpagesize" => getpagesize,
        "madvise" => madvise,
        "malloc" => malloc,
        "memalign" => memalign,
        "mlock" => mlock,
        "mmap" => mmap,
        "mprotect" => mprotect,
        "mremap" => mremap,
        "munlock" => munlock,
        "munmap" => munmap,
        "posix_memalign" => posix_memalign,
        "realloc" => realloc,
    }
}

#[cfg(test)]
mod testes;
