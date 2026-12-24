// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O nome, a prioridade e a memória do processo no macOS.

use std::ffi::CString;

pub use super::posix::*;
use crate::constantes;

/// Nome da thread que chama, como o `prctl(PR_SET_NAME)` que o `setArgV0` do Android faz. O macOS
/// não deixa trocar o nome do processo inteiro; o nome da thread aparece nas amostras de pilha e no
/// relatório de queda. Nome com NUL no meio é cortado no NUL.
pub fn definir_nome_da_thread(nome: &str) {
    let ate_o_nul = nome.split('\0').next().unwrap_or_default();
    let nome = CString::new(ate_o_nul).expect("sem NUL depois do corte");
    // SAFETY: o nome é um texto terminado em NUL que vive até o fim da chamada.
    unsafe { libc::pthread_setname_np(nome.as_ptr()) };
}

/// A classe de serviço do macOS para uma prioridade de thread do Android (o nice do Linux, de -20
/// a 19, `android.os.Process.THREAD_PRIORITY_*`). O macOS não tem nice por thread; o escalonador
/// dele prioriza threads pela classe de serviço: as de tela e de áudio (nice abaixo de -2) como
/// interativas, as de primeiro plano como iniciadas pelo usuário, a padrão como padrão, as de fundo
/// até o nice 10 como utilitárias e as de prioridade mais baixa como de fundo.
pub fn classe_de_servico(nice: i32) -> libc::qos_class_t {
    match nice {
        i32::MIN..=-3 => libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE,
        -2..=-1 => libc::qos_class_t::QOS_CLASS_USER_INITIATED,
        0 => libc::qos_class_t::QOS_CLASS_DEFAULT,
        1..=10 => libc::qos_class_t::QOS_CLASS_UTILITY,
        _ => libc::qos_class_t::QOS_CLASS_BACKGROUND,
    }
}

/// Dá à thread que chama a prioridade do Android, pela classe de serviço do macOS; o teto que o
/// processo tiver (o `taskpolicy` dos testes) continua valendo. Devolve o errno do Android na falha.
pub fn definir_prioridade_da_thread(nice: i32) -> Result<(), i32> {
    // SAFETY: muda só a thread que chama; a classe é uma das válidas.
    let resultado = unsafe { libc::pthread_set_qos_class_self_np(classe_de_servico(nice), 0) };
    if resultado == 0 {
        Ok(())
    } else {
        Err(constantes::errno_para_android(resultado))
    }
}

/// Devolve ao sistema a memória que o alocador guarda sem uso, como o `mallopt(M_PURGE)` do Android,
/// que o framework pede depois de destruir uma Activity.
pub fn devolver_memoria() {
    unsafe extern "C" {
        /// De `malloc/malloc.h`: com a zona nula, em todas; com a meta 0, tudo o que puder.
        fn malloc_zone_pressure_relief(zona: *mut libc::c_void, meta: usize) -> usize;
    }
    // SAFETY: a zona nula é aceita, e só a memória já liberada volta ao sistema.
    unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn devolver_memoria_nao_mexe_na_que_esta_em_uso() {
        let mut blocos: Vec<Vec<u8>> = (0..=255).map(|b| vec![b; 64 * 1024]).collect();
        blocos.retain(|bloco| bloco[0] % 2 == 0);
        devolver_memoria();
        for bloco in &blocos {
            assert!(bloco.iter().all(|b| *b == bloco[0]));
        }
    }

    #[test]
    fn prioridade_do_android_vira_classe_de_servico_da_thread() {
        assert_eq!(
            classe_de_servico(-8) as u32,
            libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE as u32
        );
        assert_eq!(
            classe_de_servico(-4) as u32,
            libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE as u32
        );
        assert_eq!(
            classe_de_servico(-2) as u32,
            libc::qos_class_t::QOS_CLASS_USER_INITIATED as u32
        );
        assert_eq!(
            classe_de_servico(0) as u32,
            libc::qos_class_t::QOS_CLASS_DEFAULT as u32
        );
        assert_eq!(
            classe_de_servico(10) as u32,
            libc::qos_class_t::QOS_CLASS_UTILITY as u32
        );
        assert_eq!(
            classe_de_servico(19) as u32,
            libc::qos_class_t::QOS_CLASS_BACKGROUND as u32
        );
        std::thread::spawn(|| {
            definir_prioridade_da_thread(10).unwrap();
            let mut classe = libc::qos_class_t::QOS_CLASS_UNSPECIFIED;
            let mut relativa = 0;
            // SAFETY: lê a classe da própria thread em variáveis locais.
            unsafe {
                libc::pthread_get_qos_class_np(libc::pthread_self(), &mut classe, &mut relativa)
            };
            assert_eq!(classe as u32, libc::qos_class_t::QOS_CLASS_UTILITY as u32);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn nome_da_thread() {
        std::thread::spawn(|| {
            definir_nome_da_thread("com.exemplo\0resto");
            let mut nome = [0 as libc::c_char; 64];
            // SAFETY: buffer de 64 bytes, o tamanho passado.
            unsafe {
                libc::pthread_getname_np(libc::pthread_self(), nome.as_mut_ptr(), nome.len())
            };
            // SAFETY: pthread_getname_np termina o nome em NUL.
            let lido = unsafe { std::ffi::CStr::from_ptr(nome.as_ptr()) };
            assert_eq!(lido.to_str().unwrap(), "com.exemplo");
        })
        .join()
        .unwrap();
    }
}
