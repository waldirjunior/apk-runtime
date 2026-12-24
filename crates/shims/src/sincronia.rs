// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Portions adapted from the Android Open Source Project (bionic), under BSD-2-Clause;
// see third_party/bionic/LICENSE.

//! Mutex, variável de condição, trava de leitura e escrita, `pthread_once` e semáforo.
//!
//! O estado fica no próprio objeto do app, no formato do bionic, sobre a espera por endereço do
//! hospedeiro: nada é alocado, os inicializadores estáticos do Android valem como estão, e o objeto
//! que o app zera, copia parado ou não destrói se comporta como lá. Os algoritmos são os de
//! `libc/bionic/pthread_mutex.cpp`, `pthread_cond.cpp`, `pthread_once.cpp` e `semaphore.cpp` do
//! bionic (ver `THIRD_PARTY.md`); o da trava de leitura e escrita é próprio.

use std::sync::atomic::{AtomicI32, AtomicU32, Ordering, fence};
use std::time::Duration;

use host::sistema::espera::{self, Fim};
use host::sistema::tempo;

use crate::arquivos::Instante;
use crate::errno::{self, EAGAIN, EBUSY, EDEADLK, EINTR, EINVAL, EOVERFLOW, EPERM, ETIMEDOUT};
use crate::exportacao::{Exportacao, tabela};
use crate::registro;
use crate::threads;

const REALTIME: i32 = 0;
const MONOTONIC: i32 = 1;

/// O tempo que falta até um instante absoluto, ou o erro do bionic para um instante inválido.
fn ate(relogio: i32, prazo: &Instante) -> Result<Duration, i32> {
    if !(0..1_000_000_000).contains(&prazo.nanos) {
        return Err(EINVAL);
    }
    if prazo.segundos < 0 {
        return Err(ETIMEDOUT);
    }
    let (segundos, nanos) = tempo::ler(relogio)?;
    let agora = Duration::new(segundos as u64, nanos as u32);
    Ok(Duration::new(prazo.segundos as u64, prazo.nanos as u32).saturating_sub(agora))
}

// ---------------------------------------------------------------- mutex

/// `pthread_mutex_t` (40 bytes). O estado do bionic ocupa os 16 bits baixos do primeiro inteiro: 2 da
/// trava, 11 da recursão, 1 de compartilhado e 2 do tipo, que são os que os inicializadores
/// estáticos preenchem.
#[repr(C)]
pub struct Mutex {
    estado: AtomicU32,
    dono: AtomicI32,
    reservado: [u32; 8],
}

const TRAVA: u32 = 0b11;
const LIVRE: u32 = 0;
const TRAVADO: u32 = 1;
const DISPUTADO: u32 = 2;
const RECURSAO: u32 = 0x1FFC;
const UMA_RECURSAO: u32 = 4;
const TIPO: u32 = 0xC000;
const NORMAL: u32 = 0;
const RECURSIVO: u32 = 0x4000;
const DESTRUIDO: u32 = 0xFFFF;

const TIPO_DO_ATRIBUTO: i64 = 0xF;
const COMPARTILHADO_NO_ATRIBUTO: i64 = 0x10;
const HERDA_PRIORIDADE_NO_ATRIBUTO: i64 = 0x20;

fn usou_destruido(funcao: &str, mutex: &Mutex) -> ! {
    registro::fatal(format!(
        "FORTIFY: {funcao} called on a destroyed mutex ({:p})",
        std::ptr::from_ref(mutex)
    ))
}

impl Mutex {
    fn travar(&self) -> i32 {
        let estado = self.estado.load(Ordering::Relaxed);
        if estado & TIPO == NORMAL {
            self.travar_normal();
            return 0;
        }
        if estado == DESTRUIDO {
            usou_destruido("pthread_mutex_lock", self);
        }
        let eu = threads::id();
        if self.dono.load(Ordering::Relaxed) == eu {
            return if estado & TIPO == RECURSIVO {
                self.recursar(estado)
            } else {
                EDEADLK
            };
        }
        let tipo = estado & TIPO;
        let mut novo = tipo | TRAVADO;
        loop {
            match self.estado.compare_exchange(
                tipo | LIVRE,
                novo,
                Ordering::Acquire,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    self.dono.store(eu, Ordering::Relaxed);
                    return 0;
                }
                Err(atual) if atual == DESTRUIDO => usou_destruido("pthread_mutex_lock", self),
                Err(atual) => {
                    // Quem dormiu não sabe se é o último: trava já como disputado.
                    novo = tipo | DISPUTADO;
                    let disputado = atual & !TRAVA | DISPUTADO;
                    if atual == disputado
                        || self
                            .estado
                            .compare_exchange(
                                atual,
                                disputado,
                                Ordering::Relaxed,
                                Ordering::Relaxed,
                            )
                            .is_ok()
                    {
                        espera::esperar(&self.estado, disputado, None);
                    }
                }
            }
        }
    }

    fn travar_normal(&self) {
        if self.tentar_normal() {
            return;
        }
        while self.estado.swap(DISPUTADO, Ordering::Acquire) != LIVRE {
            espera::esperar(&self.estado, DISPUTADO, None);
        }
    }

    fn tentar_normal(&self) -> bool {
        self.estado
            .compare_exchange(LIVRE, TRAVADO, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    }

    fn recursar(&self, estado: u32) -> i32 {
        if estado & RECURSAO == RECURSAO {
            return EAGAIN;
        }
        self.estado.fetch_add(UMA_RECURSAO, Ordering::Relaxed);
        0
    }

    fn tentar(&self) -> i32 {
        let estado = self.estado.load(Ordering::Relaxed);
        if estado & TIPO == NORMAL {
            return if self.tentar_normal() { 0 } else { EBUSY };
        }
        if estado == DESTRUIDO {
            usou_destruido("pthread_mutex_trylock", self);
        }
        let eu = threads::id();
        if self.dono.load(Ordering::Relaxed) == eu {
            return if estado & TIPO == RECURSIVO {
                self.recursar(estado)
            } else {
                EBUSY
            };
        }
        let tipo = estado & TIPO;
        match self.estado.compare_exchange(
            tipo | LIVRE,
            tipo | TRAVADO,
            Ordering::Acquire,
            Ordering::Relaxed,
        ) {
            Ok(_) => {
                self.dono.store(eu, Ordering::Relaxed);
                0
            }
            Err(_) => EBUSY,
        }
    }

    fn soltar(&self) -> i32 {
        let estado = self.estado.load(Ordering::Relaxed);
        let tipo = estado & TIPO;
        if tipo != NORMAL {
            if estado == DESTRUIDO {
                usou_destruido("pthread_mutex_unlock", self);
            }
            if self.dono.load(Ordering::Relaxed) != threads::id() {
                return EPERM;
            }
            if estado & RECURSAO != 0 {
                self.estado.fetch_sub(UMA_RECURSAO, Ordering::Relaxed);
                return 0;
            }
            self.dono.store(0, Ordering::Relaxed);
        }
        // Depois da troca, o mutex pode ser destruído por outra thread: dele só se usa o endereço.
        let endereco = &raw const self.estado;
        if self.estado.swap(tipo | LIVRE, Ordering::Release) & TRAVA == DISPUTADO {
            espera::acordar(endereco);
        }
        0
    }
}

unsafe extern "C" fn mutex_init(mutex: *mut Mutex, atributo: *const i64) -> i32 {
    // SAFETY: como pthread_mutex_init(3): o atributo é nulo ou iniciado.
    let atributo = unsafe { atributo.as_ref() }.copied().unwrap_or(0);
    let tipo = atributo & TIPO_DO_ATRIBUTO;
    if !(0..=2).contains(&tipo) {
        return EINVAL;
    }
    // SAFETY: o mutex é um bloco do app do tamanho de pthread_mutex_t.
    unsafe {
        mutex.write(Mutex {
            estado: AtomicU32::new((tipo as u32) << 14),
            dono: AtomicI32::new(0),
            reservado: [0; 8],
        });
    }
    0
}

unsafe extern "C" fn mutex_destroy(mutex: *const Mutex) -> i32 {
    // SAFETY: como pthread_mutex_destroy(3).
    let mutex = unsafe { &*mutex };
    let estado = mutex.estado.load(Ordering::Relaxed);
    if estado == DESTRUIDO {
        usou_destruido("pthread_mutex_destroy", mutex);
    }
    if estado & TRAVA == LIVRE
        && mutex
            .estado
            .compare_exchange(estado, DESTRUIDO, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        0
    } else {
        EBUSY
    }
}

unsafe extern "C" fn mutex_lock(mutex: *const Mutex) -> i32 {
    // SAFETY: como pthread_mutex_lock(3).
    unsafe { &*mutex }.travar()
}

unsafe extern "C" fn mutex_trylock(mutex: *const Mutex) -> i32 {
    // SAFETY: como pthread_mutex_trylock(3).
    unsafe { &*mutex }.tentar()
}

unsafe extern "C" fn mutex_unlock(mutex: *const Mutex) -> i32 {
    // SAFETY: como pthread_mutex_unlock(3).
    unsafe { &*mutex }.soltar()
}

unsafe extern "C" fn mutexattr_init(atributo: *mut i64) -> i32 {
    // SAFETY: como pthread_mutexattr_init(3).
    unsafe { *atributo = 0 };
    0
}

unsafe extern "C" fn mutexattr_destroy(atributo: *mut i64) -> i32 {
    // SAFETY: como pthread_mutexattr_destroy(3).
    unsafe { *atributo = -1 };
    0
}

unsafe extern "C" fn mutexattr_settype(atributo: *mut i64, tipo: i32) -> i32 {
    if !(0..=2).contains(&tipo) {
        return EINVAL;
    }
    // SAFETY: como pthread_mutexattr_settype(3).
    unsafe {
        *atributo = *atributo & (COMPARTILHADO_NO_ATRIBUTO | HERDA_PRIORIDADE_NO_ATRIBUTO)
            | i64::from(tipo);
    }
    0
}

// ---------------------------------------------------------------- variável de condição

/// `pthread_cond_t` (48 bytes): um contador com duas marcas nos bits baixos, e quantas threads
/// esperam.
#[repr(C)]
pub struct Condicao {
    estado: AtomicU32,
    esperando: AtomicU32,
    reservado: [u32; 10],
}

const MARCAS: u32 = 0b11;
const RELOGIO_MONOTONIC: u32 = 0b10;
const UM_AVISO: u32 = 0b100;

impl Condicao {
    fn avisar(&self, todas: bool) -> i32 {
        if self.esperando.load(Ordering::Relaxed) == 0 {
            return 0;
        }
        // Avisada, a condição pode ser destruída: dela só se usa o endereço.
        let endereco = &raw const self.estado;
        self.estado.fetch_add(UM_AVISO, Ordering::Relaxed);
        if todas {
            espera::acordar_todas(endereco);
        } else {
            espera::acordar(endereco);
        }
        0
    }

    fn esperar(&self, mutex: &Mutex, prazo: Option<&Instante>) -> i32 {
        let antes = self.estado.load(Ordering::Relaxed);
        let relogio = if antes & RELOGIO_MONOTONIC != 0 {
            MONOTONIC
        } else {
            REALTIME
        };
        let limite = match prazo.map(|prazo| ate(relogio, prazo)).transpose() {
            Ok(limite) => limite,
            Err(erro) => return erro,
        };
        self.esperando.fetch_add(1, Ordering::Relaxed);
        let solto = mutex.soltar();
        if solto != 0 {
            self.esperando.fetch_sub(1, Ordering::Relaxed);
            return solto;
        }
        let fim = espera::esperar(&self.estado, antes, limite);
        self.esperando.fetch_sub(1, Ordering::Relaxed);
        mutex.travar();
        if fim == Fim::TempoEsgotado {
            ETIMEDOUT
        } else {
            0
        }
    }
}

unsafe extern "C" fn cond_init(condicao: *mut Condicao, atributo: *const i64) -> i32 {
    // SAFETY: como pthread_cond_init(3): o atributo é nulo ou iniciado.
    let marcas = unsafe { atributo.as_ref() }.map_or(0, |a| *a as u32 & MARCAS);
    // SAFETY: a condição é um bloco do app do tamanho de pthread_cond_t.
    unsafe {
        condicao.write(Condicao {
            estado: AtomicU32::new(marcas),
            esperando: AtomicU32::new(0),
            reservado: [0; 10],
        });
    }
    0
}

unsafe extern "C" fn cond_destroy(condicao: *const Condicao) -> i32 {
    // SAFETY: como pthread_cond_destroy(3).
    unsafe { &*condicao }
        .estado
        .store(0xDEAD_C04D, Ordering::Relaxed);
    0
}

unsafe extern "C" fn cond_signal(condicao: *const Condicao) -> i32 {
    // SAFETY: como pthread_cond_signal(3).
    unsafe { &*condicao }.avisar(false)
}

unsafe extern "C" fn cond_broadcast(condicao: *const Condicao) -> i32 {
    // SAFETY: como pthread_cond_broadcast(3).
    unsafe { &*condicao }.avisar(true)
}

unsafe extern "C" fn cond_wait(condicao: *const Condicao, mutex: *const Mutex) -> i32 {
    // SAFETY: como pthread_cond_wait(3).
    unsafe { (*condicao).esperar(&*mutex, None) }
}

unsafe extern "C" fn cond_timedwait(
    condicao: *const Condicao,
    mutex: *const Mutex,
    prazo: *const Instante,
) -> i32 {
    // SAFETY: como pthread_cond_timedwait(3).
    unsafe { (*condicao).esperar(&*mutex, prazo.as_ref()) }
}

// ---------------------------------------------------------------- leitura e escrita

/// `pthread_rwlock_t` (56 bytes): zerada, está livre.
#[repr(C)]
pub struct TravaDeLeitura {
    /// Quantos leitores, ou `ESCRITOR`; o bit mais alto diz que alguém dorme.
    estado: AtomicU32,
    escritor: AtomicI32,
    reservado: [u32; 12],
}

const DORMINDO: u32 = 1 << 31;
const ESCRITOR: u32 = DORMINDO - 1;

impl TravaDeLeitura {
    fn travar(&self, para_escrita: bool) -> i32 {
        loop {
            let estado = self.estado.load(Ordering::Relaxed);
            let donos = estado & !DORMINDO;
            let novo = match (para_escrita, donos) {
                (true, 0) => Some(estado | ESCRITOR),
                (false, 0..ESCRITOR) if donos + 1 == ESCRITOR => return EAGAIN,
                (false, 0..ESCRITOR) => Some(estado + 1),
                _ => None,
            };
            if let Some(novo) = novo {
                if self
                    .estado
                    .compare_exchange_weak(estado, novo, Ordering::Acquire, Ordering::Relaxed)
                    .is_ok()
                {
                    if para_escrita {
                        self.escritor.store(threads::id(), Ordering::Relaxed);
                    }
                    return 0;
                }
                continue;
            }
            if donos == ESCRITOR && self.escritor.load(Ordering::Relaxed) == threads::id() {
                return EDEADLK;
            }
            let com_marca = estado | DORMINDO;
            if estado == com_marca
                || self
                    .estado
                    .compare_exchange_weak(estado, com_marca, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            {
                espera::esperar(&self.estado, com_marca, None);
            }
        }
    }

    fn soltar(&self) -> i32 {
        let endereco = &raw const self.estado;
        let mut estado = self.estado.load(Ordering::Relaxed);
        if estado & !DORMINDO == ESCRITOR {
            if self.escritor.load(Ordering::Relaxed) != threads::id() {
                return EPERM;
            }
            self.escritor.store(0, Ordering::Relaxed);
            if self.estado.swap(0, Ordering::Release) & DORMINDO != 0 {
                espera::acordar_todas(endereco);
            }
            return 0;
        }
        loop {
            let leitores = estado & !DORMINDO;
            if leitores == 0 {
                return EPERM;
            }
            let novo = if leitores == 1 { 0 } else { estado - 1 };
            match self.estado.compare_exchange_weak(
                estado,
                novo,
                Ordering::Release,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    if novo == 0 && estado & DORMINDO != 0 {
                        espera::acordar_todas(endereco);
                    }
                    return 0;
                }
                Err(atual) => estado = atual,
            }
        }
    }
}

unsafe extern "C" fn rwlock_init(trava: *mut TravaDeLeitura, _atributo: *const i64) -> i32 {
    // SAFETY: a trava é um bloco do app do tamanho de pthread_rwlock_t.
    unsafe {
        trava.write(TravaDeLeitura {
            estado: AtomicU32::new(0),
            escritor: AtomicI32::new(0),
            reservado: [0; 12],
        });
    }
    0
}

unsafe extern "C" fn rwlock_destroy(trava: *const TravaDeLeitura) -> i32 {
    // SAFETY: como pthread_rwlock_destroy(3).
    if unsafe { &*trava }.estado.load(Ordering::Relaxed) == 0 {
        0
    } else {
        EBUSY
    }
}

unsafe extern "C" fn rwlock_rdlock(trava: *const TravaDeLeitura) -> i32 {
    // SAFETY: como pthread_rwlock_rdlock(3).
    unsafe { &*trava }.travar(false)
}

unsafe extern "C" fn rwlock_wrlock(trava: *const TravaDeLeitura) -> i32 {
    // SAFETY: como pthread_rwlock_wrlock(3).
    unsafe { &*trava }.travar(true)
}

unsafe extern "C" fn rwlock_unlock(trava: *const TravaDeLeitura) -> i32 {
    // SAFETY: como pthread_rwlock_unlock(3).
    unsafe { &*trava }.soltar()
}

// ---------------------------------------------------------------- uma vez

unsafe extern "C" fn once(controle: *const AtomicU32, iniciar: extern "C" fn()) -> i32 {
    const NAO_COMECOU: u32 = 0;
    const EM_CURSO: u32 = 1;
    const PRONTO: u32 = 2;
    // SAFETY: como pthread_once(3).
    let controle = unsafe { &*controle };
    loop {
        match controle.compare_exchange(NAO_COMECOU, EM_CURSO, Ordering::Acquire, Ordering::Acquire)
        {
            Ok(_) => {
                iniciar();
                controle.store(PRONTO, Ordering::Release);
                espera::acordar_todas(controle);
                return 0;
            }
            Err(PRONTO) => return 0,
            Err(_) => {
                espera::esperar(controle, EM_CURSO, None);
            }
        }
    }
}

// ---------------------------------------------------------------- semáforo

/// O maior valor de um semáforo do Android.
const MAIOR_VALOR: i32 = 0x3FFF_FFFF;

/// `sem_t` (16 bytes): o valor nos 31 bits altos, com sinal; -1 é zero com alguém dormindo. O bit
/// baixo marca o semáforo compartilhado entre processos.
#[repr(C)]
pub struct Semaforo {
    contagem: AtomicU32,
    reservado: [i32; 3],
}

const COMPARTILHADO: u32 = 1;

impl Semaforo {
    fn valor(contagem: u32) -> i32 {
        contagem as i32 >> 1
    }

    /// Troca o valor e devolve o que era.
    fn trocar(&self, novo: impl Fn(i32) -> Option<i32>) -> i32 {
        let trocado = self
            .contagem
            .fetch_update(Ordering::SeqCst, Ordering::Relaxed, |contagem| {
                novo(Self::valor(contagem))
                    .map(|valor| (valor as u32) << 1 | contagem & COMPARTILHADO)
            });
        Self::valor(trocado.unwrap_or_else(|contagem| contagem))
    }

    fn esperar(&self) -> i32 {
        loop {
            // Abaixo de zero só até -1, que marca que há quem durma.
            if self.trocar(|valor| (valor >= 0).then(|| valor - 1)) > 0 {
                return 0;
            }
            let dormindo = u32::MAX << 1 | self.contagem.load(Ordering::Relaxed) & COMPARTILHADO;
            if espera::esperar(&self.contagem, dormindo, None) == Fim::Interrompida {
                errno::definir(EINTR);
                return -1;
            }
        }
    }

    fn liberar(&self) -> i32 {
        let endereco = &raw const self.contagem;
        let antes = self.trocar(|valor| (valor != MAIOR_VALOR).then(|| valor.max(0) + 1));
        if antes == MAIOR_VALOR {
            errno::definir(EOVERFLOW);
            return -1;
        }
        if antes < 0 {
            // Todas: o -1 não diz quantas dormem, e quem acordar sem valor volta a dormir.
            espera::acordar_todas(endereco);
        }
        0
    }
}

unsafe extern "C" fn sem_init(semaforo: *mut Semaforo, compartilhado: i32, valor: u32) -> i32 {
    if valor > MAIOR_VALOR as u32 {
        errno::definir(EINVAL);
        return -1;
    }
    // SAFETY: o semáforo é um bloco do app do tamanho de sem_t.
    unsafe {
        semaforo.write(Semaforo {
            contagem: AtomicU32::new(valor << 1 | u32::from(compartilhado != 0)),
            reservado: [0; 3],
        });
    }
    0
}

/// O semáforo não guarda nada fora do objeto: destruir só exige que as escritas de quem o usou
/// tenham sido vistas.
unsafe extern "C" fn sem_destroy(_semaforo: *mut Semaforo) -> i32 {
    fence(Ordering::Acquire);
    0
}

unsafe extern "C" fn sem_wait(semaforo: *const Semaforo) -> i32 {
    // SAFETY: como sem_wait(3).
    unsafe { &*semaforo }.esperar()
}

unsafe extern "C" fn sem_post(semaforo: *const Semaforo) -> i32 {
    // SAFETY: como sem_post(3).
    unsafe { &*semaforo }.liberar()
}

pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "pthread_cond_broadcast" => cond_broadcast,
        "pthread_cond_destroy" => cond_destroy,
        "pthread_cond_init" => cond_init,
        "pthread_cond_signal" => cond_signal,
        "pthread_cond_timedwait" => cond_timedwait,
        "pthread_cond_wait" => cond_wait,
        "pthread_mutex_destroy" => mutex_destroy,
        "pthread_mutex_init" => mutex_init,
        "pthread_mutex_lock" => mutex_lock,
        "pthread_mutex_trylock" => mutex_trylock,
        "pthread_mutex_unlock" => mutex_unlock,
        "pthread_mutexattr_destroy" => mutexattr_destroy,
        "pthread_mutexattr_init" => mutexattr_init,
        "pthread_mutexattr_settype" => mutexattr_settype,
        "pthread_once" => once,
        "pthread_rwlock_destroy" => rwlock_destroy,
        "pthread_rwlock_init" => rwlock_init,
        "pthread_rwlock_rdlock" => rwlock_rdlock,
        "pthread_rwlock_unlock" => rwlock_unlock,
        "pthread_rwlock_wrlock" => rwlock_wrlock,
        "sem_destroy" => sem_destroy,
        "sem_init" => sem_init,
        "sem_post" => sem_post,
        "sem_wait" => sem_wait,
    }
}

#[cfg(test)]
mod testes;
