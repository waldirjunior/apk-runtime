// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::ffi::CString;
use std::mem::offset_of;

use super::*;
use crate::de_teste::{Pasta, UID};
use crate::variadicas::de_teste::Lista;

#[test]
fn identidade_do_app() {
    let _pasta = Pasta::nova("identidade");
    assert_eq!(getpid(), std::process::id() as i32);
    assert_eq!(getuid(), UID);
}

#[test]
fn ambiente_sem_as_variaveis_do_hospedeiro() {
    let _pasta = Pasta::nova("ambiente");
    // SAFETY: nomes constantes.
    unsafe {
        assert!(getenv(c"APKRUNTIME_FACHADA".as_ptr()).is_null());
        assert!(getenv(c"NAO_EXISTE_NO_AMBIENTE".as_ptr()).is_null());
        assert!(!getenv(c"PATH".as_ptr()).is_null());
    }
}

#[test]
fn consumo_no_layout_do_android() {
    assert_eq!(size_of::<Rusage>(), 144);
    assert_eq!(offset_of!(Rusage, maior_memoria), 32);
    assert_eq!(offset_of!(Rusage, faltas_leves), 64);
    assert_eq!(offset_of!(Rusage, trocas_forcadas), 136);
    let mut uso = Rusage::default();
    // SAFETY: destino local ou nulo.
    unsafe {
        assert_eq!(getrusage(0, &mut uso), 0);
        // Em KiB: um processo de teste tem mais de 1 MiB e menos de 4 GiB.
        assert!((1 << 10..4 << 20).contains(&uso.maior_memoria), "{uso:?}");
        assert!(uso.no_usuario.micros < 1_000_000);
        assert_eq!(getrusage(1, &mut uso), 0);
        assert_eq!(getrusage(-1, &mut uso), 0);
        assert_eq!(getrusage(5, &mut uso), -1);
        assert_eq!(errno::atual(), EINVAL);
        assert_eq!(getrusage(0, std::ptr::null_mut()), -1);
        assert_eq!(errno::atual(), EFAULT);
    }
}

#[test]
fn limites_pelos_numeros_do_android() {
    assert_eq!(sysconf(39), 16384);
    assert_eq!(sysconf(40), 16384);
    assert!((1..=1024).contains(&sysconf(97)));
    assert!(sysconf(96) >= sysconf(97));
    errno::definir(0);
    assert_eq!(sysconf(9999), -1);
    assert_eq!(errno::atual(), EINVAL);
}

#[test]
fn recursos_da_cpu_sem_o_que_faz_ler_registrador_de_sistema() {
    const HWCAP: u64 = 16;
    let hwcap = getauxval(HWCAP);
    assert_eq!(hwcap & 0b11, 0b11);
    // HWCAP_CPUID e SVE.
    assert_eq!(hwcap & (1 << 11 | 1 << 22), 0);
    // Todo Apple Silicon tem AES, CRC32 e LSE.
    assert_eq!(hwcap & (1 << 3 | 1 << 7 | 1 << 8), 1 << 3 | 1 << 7 | 1 << 8);
    // SVE2 (bit 1) e MTE (bit 18) não são anunciados.
    assert_eq!(getauxval(26) & (1 << 1 | 1 << 18), 0);
    assert_eq!(getauxval(6), 16384);
    errno::definir(0);
    assert_eq!(getauxval(9999), 0);
    assert_eq!(errno::atual(), ENOENT);
}

#[test]
fn nome_da_thread_pelo_prctl() {
    std::thread::spawn(|| {
        let mut nome = [b'#'; 17];
        // SAFETY: os argumentos são os de cada opção.
        unsafe {
            let texto = c"nome_com_mais_de_quinze";
            let lista = Lista::nova().ponteiro(texto.as_ptr());
            assert_eq!(lista.com(|lista| controlar(15, lista)), 0);
            let lista = Lista::nova().ponteiro(nome.as_mut_ptr());
            assert_eq!(lista.com(|lista| controlar(16, lista)), 0);
        }
        assert_eq!(&nome, b"nome_com_mais_d\0#");
    })
    .join()
    .unwrap();
    for opcao in [0x5356_4D41, 4, -1] {
        errno::definir(0);
        // SAFETY: opção recusada antes de ler argumento.
        assert_eq!(Lista::nova().com(|l| unsafe { controlar(opcao, l) }), -1);
        assert_eq!(errno::atual(), EINVAL);
    }
}

#[test]
fn sistema_visto_pelo_app() {
    let mut nomes: Utsname = [[b'#'; 65]; 6];
    assert_eq!(size_of::<Utsname>(), 390);
    // SAFETY: destino local.
    assert_eq!(unsafe { uname(&mut nomes) }, 0);
    let texto = |i: usize| CStr::from_bytes_until_nul(&nomes[i]).unwrap();
    assert_eq!(texto(0), c"Linux");
    assert_eq!(texto(4), c"aarch64");
}

#[test]
fn propriedade_sem_a_cola_e_vazia() {
    let mut valor = [1 as c_char; 92];
    let nome = CString::new("ro.arch").unwrap();
    // SAFETY: o bloco tem os 92 bytes de PROP_VALUE_MAX.
    unsafe {
        assert_eq!(system_property_get(nome.as_ptr(), valor.as_mut_ptr()), 0);
    }
    assert_eq!(valor[0], 0);
}
