// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A zona de alocação provisória do processo (Degrau 4; ADR 0022), para o motor das páginas poder
//! carregar com as threads do app rodando.
//!
//! O Chromium troca o alocador do processo inteiro quando a biblioteca dele carrega: tira a zona do
//! sistema da lista da libmalloc, põe a dele na frente e devolve a do sistema. Entre uma coisa e outra,
//! o `free` de outra thread não acha a dona do endereço e derruba o processo. Para o Chrome, o próprio
//! Chromium tem a saída: antes da primeira thread, o executável põe na frente uma zona que só repassa à
//! do sistema, com um nome que ele reconhece; ao carregar, ele troca essa, e a do sistema não sai da
//! lista. O CEF não oferece essa parte a quem o usa.
//!
//! A zona repassa as alocações e responde que não é dona de nenhum endereço: o `free` acha a do sistema.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering};

/// O nome pelo qual o Chromium reconhece a zona que ele deve trocar.
const NOME: &CStr = c"DelegatingDefaultZoneForPartitionAlloc";
/// A versão da estrutura com o último campo preenchido aqui, `try_free_default`.
const VERSAO: c_uint = 13;

type Endereco = *mut c_void;

/// O `malloc_zone_t` do sistema (`malloc/malloc.h`) até a versão 13. A zona do sistema tem mais
/// campos depois destes, e por isso só é usada por ponteiro.
#[repr(C)]
pub struct Zona {
    reservado: [Endereco; 2],
    size: unsafe extern "C" fn(*mut Zona, *const c_void) -> usize,
    malloc: unsafe extern "C" fn(*mut Zona, usize) -> Endereco,
    calloc: unsafe extern "C" fn(*mut Zona, usize, usize) -> Endereco,
    valloc: unsafe extern "C" fn(*mut Zona, usize) -> Endereco,
    free: unsafe extern "C" fn(*mut Zona, Endereco),
    realloc: unsafe extern "C" fn(*mut Zona, Endereco, usize) -> Endereco,
    destroy: Option<unsafe extern "C" fn(*mut Zona)>,
    nome: *const c_char,
    batch_malloc: unsafe extern "C" fn(*mut Zona, usize, *mut Endereco, c_uint) -> c_uint,
    batch_free: unsafe extern "C" fn(*mut Zona, *mut Endereco, c_uint),
    introspeccao: *mut Introspeccao,
    versao: c_uint,
    memalign: unsafe extern "C" fn(*mut Zona, usize, usize) -> Endereco,
    free_definite_size: unsafe extern "C" fn(*mut Zona, Endereco, usize),
    pressure_relief: Option<unsafe extern "C" fn(*mut Zona, usize) -> usize>,
    claimed_address: Option<unsafe extern "C" fn(*mut Zona, Endereco) -> c_int>,
    try_free_default: Option<unsafe extern "C" fn(*mut Zona, Endereco)>,
}

/// O `malloc_introspection_t` do sistema até a versão 12. Os depuradores e o `fork` chamam as funções
/// dele em todas as zonas, e a do sistema continua na lista: esta não conta nem trava nada.
#[repr(C)]
struct Introspeccao {
    enumerator: unsafe extern "C" fn(c_uint, Endereco, c_uint, usize, Endereco, Endereco) -> c_int,
    good_size: unsafe extern "C" fn(*mut Zona, usize) -> usize,
    check: unsafe extern "C" fn(*mut Zona) -> c_int,
    print: unsafe extern "C" fn(*mut Zona, c_int),
    log: unsafe extern "C" fn(*mut Zona, Endereco),
    force_lock: unsafe extern "C" fn(*mut Zona),
    force_unlock: unsafe extern "C" fn(*mut Zona),
    statistics: unsafe extern "C" fn(*mut Zona, Endereco),
    zone_locked: unsafe extern "C" fn(*mut Zona) -> c_int,
    enable_discharge_checking: unsafe extern "C" fn(*mut Zona) -> c_int,
    disable_discharge_checking: unsafe extern "C" fn(*mut Zona),
    discharge: unsafe extern "C" fn(*mut Zona, Endereco),
    enumerate_discharged_pointers: Endereco,
    reinit_lock: unsafe extern "C" fn(*mut Zona),
    print_task: Endereco,
    task_statistics: Endereco,
}

unsafe extern "C" {
    static mach_task_self_: c_uint;
    fn malloc_get_all_zones(
        tarefa: c_uint,
        leitor: *const c_void,
        zonas: *mut *mut *mut Zona,
        quantas: *mut c_uint,
    ) -> c_int;
    fn malloc_default_purgeable_zone() -> *mut Zona;
    fn malloc_zone_register(zona: *mut Zona);
    fn malloc_zone_unregister(zona: *mut Zona);
}

static DO_SISTEMA: AtomicPtr<Zona> = AtomicPtr::new(null_mut());

fn do_sistema() -> *mut Zona {
    DO_SISTEMA.load(Ordering::Relaxed)
}

/// As funções da zona, que a libmalloc chama com os argumentos dela. As que repassam trocam o ponteiro
/// da zona: a do sistema guarda os dados dela depois da estrutura.
mod funcoes {
    use super::*;

    macro_rules! repassar {
        ($($nome:ident($($argumento:ident: $tipo:ty),*) $(-> $retorno:ty)?;)*) => {$(
            pub unsafe extern "C" fn $nome(_: *mut Zona, $($argumento: $tipo),*) $(-> $retorno)? {
                let zona = do_sistema();
                // SAFETY: a zona do sistema vale até o fim do processo, e os argumentos são os que a
                // libmalloc deu.
                unsafe { ((*zona).$nome)(zona, $($argumento),*) }
            }
        )*};
    }

    repassar! {
        malloc(tamanho: usize) -> Endereco;
        calloc(quantos: usize, tamanho: usize) -> Endereco;
        valloc(tamanho: usize) -> Endereco;
        realloc(endereco: Endereco, tamanho: usize) -> Endereco;
        memalign(alinhamento: usize, tamanho: usize) -> Endereco;
        batch_malloc(tamanho: usize, saida: *mut Endereco, quantos: c_uint) -> c_uint;
        free(endereco: Endereco);
        free_definite_size(endereco: Endereco, tamanho: usize);
        batch_free(enderecos: *mut Endereco, quantos: c_uint);
    }

    pub unsafe extern "C" fn size(_: *mut Zona, _: *const c_void) -> usize {
        0
    }

    pub unsafe extern "C" fn pressure_relief(_: *mut Zona, _: usize) -> usize {
        0
    }

    pub unsafe extern "C" fn try_free_default(_: *mut Zona, endereco: Endereco) {
        let zona = do_sistema();
        // SAFETY: só é posta na zona quando a do sistema tem a função.
        unsafe {
            if let Some(soltar) = (*zona).try_free_default {
                soltar(zona, endereco);
            }
        }
    }

    pub unsafe extern "C" fn enumerator(
        _: c_uint,
        _: Endereco,
        _: c_uint,
        _: usize,
        _: Endereco,
        _: Endereco,
    ) -> c_int {
        0
    }

    pub unsafe extern "C" fn good_size(_: *mut Zona, tamanho: usize) -> usize {
        let zona = do_sistema();
        // SAFETY: a zona do sistema vale até o fim do processo e tem a introspecção.
        unsafe { ((*(*zona).introspeccao).good_size)(zona, tamanho) }
    }

    pub unsafe extern "C" fn sim(_: *mut Zona) -> c_int {
        1
    }

    pub unsafe extern "C" fn nao(_: *mut Zona) -> c_int {
        0
    }

    pub unsafe extern "C" fn nada(_: *mut Zona) {}

    pub unsafe extern "C" fn nada_com_numero(_: *mut Zona, _: c_int) {}

    pub unsafe extern "C" fn nada_com_endereco(_: *mut Zona, _: Endereco) {}
}

/// As zonas do processo, a padrão primeiro.
fn zonas() -> &'static [*mut Zona] {
    let (mut lista, mut quantas) = (null_mut(), 0);
    // SAFETY: as saídas são gravadas pela libmalloc, e a lista é a dela, deste processo.
    unsafe {
        let erro = malloc_get_all_zones(mach_task_self_, null(), &mut lista, &mut quantas);
        assert_eq!(erro, 0, "a libmalloc não listou as zonas do processo");
        std::slice::from_raw_parts(lista, quantas as usize)
    }
}

/// Põe a zona provisória na frente da do sistema e a devolve. Custa ao processo uma chamada a mais por
/// alocação.
///
/// # Safety
/// Uma vez no processo, e antes da segunda thread dele: a lista de zonas não tem trava para quem aloca.
pub unsafe fn instalar() -> *mut Zona {
    // SAFETY: cria a zona da memória descartável, para ela existir antes da troca de ordem.
    let descartavel = unsafe { malloc_default_purgeable_zone() };
    let sistema = zonas()[0];
    DO_SISTEMA.store(sistema, Ordering::Relaxed);
    // SAFETY: a primeira zona da lista é válida.
    let tenta_soltar =
        unsafe { (*sistema).versao >= VERSAO && (*sistema).try_free_default.is_some() };
    let introspeccao = Box::leak(Box::new(Introspeccao {
        enumerator: funcoes::enumerator,
        good_size: funcoes::good_size,
        check: funcoes::sim,
        print: funcoes::nada_com_numero,
        log: funcoes::nada_com_endereco,
        force_lock: funcoes::nada,
        force_unlock: funcoes::nada,
        statistics: funcoes::nada_com_endereco,
        zone_locked: funcoes::nao,
        enable_discharge_checking: funcoes::nao,
        disable_discharge_checking: funcoes::nada,
        discharge: funcoes::nada_com_endereco,
        enumerate_discharged_pointers: null_mut(),
        reinit_lock: funcoes::nada,
        print_task: null_mut(),
        task_statistics: null_mut(),
    }));
    let zona = Box::leak(Box::new(Zona {
        reservado: [null_mut(); 2],
        size: funcoes::size,
        malloc: funcoes::malloc,
        calloc: funcoes::calloc,
        valloc: funcoes::valloc,
        free: funcoes::free,
        realloc: funcoes::realloc,
        destroy: None,
        nome: NOME.as_ptr(),
        batch_malloc: funcoes::batch_malloc,
        batch_free: funcoes::batch_free,
        introspeccao,
        versao: VERSAO,
        memalign: funcoes::memalign,
        free_definite_size: funcoes::free_definite_size,
        pressure_relief: Some(funcoes::pressure_relief),
        claimed_address: None,
        try_free_default: tenta_soltar.then_some(funcoes::try_free_default as _),
    }));
    // Registrar põe no fim da lista, e tirar põe a última no lugar da que saiu. A descartável fica
    // depois da do sistema, como a libmalloc espera.
    // SAFETY: as três são zonas válidas até o fim do processo, e ninguém aloca no meio da troca.
    unsafe {
        malloc_zone_register(zona);
        malloc_zone_unregister(sistema);
        malloc_zone_register(sistema);
        malloc_zone_unregister(descartavel);
        malloc_zone_register(descartavel);
    }
    let zona: *mut Zona = zona;
    assert_eq!(zonas()[0], zona, "a zona provisória não ficou na frente");
    zona
}
