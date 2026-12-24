// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

const SIGUSR2: u64 = 1 << 11;

unsafe extern "C" fn saltar(bloco: *const [u64; 32], valor: i32) {
    // SAFETY: a função em assembly que preencheu o bloco ainda não voltou.
    unsafe { longjmp(bloco, valor) }
}

unsafe extern "C" fn mudar_a_mascara() {
    sinais::mudar_mascara(Some((Mudanca::Bloquear, SIGUSR2))).unwrap();
}

/// Chama `setjmp`, estraga os registradores preservados e a pilha, e salta de volta. Devolve o que
/// `setjmp` devolveu na segunda vez, ou -1 se um registrador não voltou ao que era.
macro_rules! ida_e_volta {
    ($nome:ident, $setjmp:path) => {
        #[unsafe(naked)]
        unsafe extern "C" fn $nome(bloco: *mut [u64; 32], valor: i32) -> i32 {
            core::arch::naked_asm!(
                "stp x29, x30, [sp, #-64]!",
                "mov x29, sp",
                "stp x19, x20, [sp, #16]",
                "stp x27, x28, [sp, #32]",
                "stp d8, d15, [sp, #48]",
                "mov x19, x0",
                "mov w20, w1",
                "mov x28, #1234",
                "fmov d8, #1.5",
                "fmov d15, #2.5",
                "bl {setjmp}",
                "cbnz w0, 2f",
                "bl {mudar}",
                "mov x0, x19",
                "mov w1, w20",
                "mov x19, #0",
                "mov x20, #0",
                "mov x28, #0",
                "fmov d8, xzr",
                "fmov d15, xzr",
                "sub sp, sp, #256",
                "mov x29, #0",
                "bl {saltar}",
                "2:",
                "cmp x28, #1234",
                "fmov d0, #1.5",
                "fccmp d8, d0, #0, eq",
                "fmov d0, #2.5",
                "fccmp d15, d0, #0, eq",
                "mov w9, #-1",
                "csel w0, w0, w9, eq",
                "mov x9, sp",
                "cmp x9, x29",
                "mov w9, #-2",
                "csel w0, w0, w9, eq",
                "ldp x19, x20, [sp, #16]",
                "ldp x27, x28, [sp, #32]",
                "ldp d8, d15, [sp, #48]",
                "ldp x29, x30, [sp], #64",
                "ret",
                setjmp = sym $setjmp,
                mudar = sym mudar_a_mascara,
                saltar = sym saltar,
            )
        }
    };
}

ida_e_volta!(com_mascara, setjmp);
ida_e_volta!(sem_mascara, _setjmp);

#[test]
fn salto_preserva_registradores_e_nao_passa_do_bloco() {
    std::thread::spawn(|| {
        for (valor, esperado) in [(7, 7), (0, 1), (-5, -5)] {
            // O jmp_buf do Android com uma sentinela depois dele.
            let mut bloco = ([0u64; 32], 0xA5A5u64);
            // SAFETY: o bloco é local, e a função só salta para dentro dela mesma.
            unsafe {
                assert_eq!(com_mascara(&mut bloco.0, valor), esperado);
                assert_eq!(sem_mascara(&mut bloco.0, valor), esperado);
            }
            assert_eq!(bloco.1, 0xA5A5);
        }
    })
    .join()
    .unwrap();
}

#[test]
fn so_o_setjmp_restaura_a_mascara() {
    std::thread::spawn(|| {
        let mascara = || sinais::mudar_mascara(None).unwrap() & SIGUSR2;
        let mut bloco = [0u64; 32];
        // SAFETY: como acima.
        unsafe {
            com_mascara(&mut bloco, 1);
            assert_eq!(mascara(), 0);
            sem_mascara(&mut bloco, 1);
            assert_eq!(mascara(), SIGUSR2);
        }
    })
    .join()
    .unwrap();
}
