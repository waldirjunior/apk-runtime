// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O trampolim em arm64.

use super::{Descricao, preparar};

/// A entrada comum: guarda os registradores de argumento, abre a área da pilha do Android, prepara a
/// chamada em Rust e chama a função da biblioteca. `x17` tem a [`Descricao`].
///
/// O quadro, a partir de `x29`: abaixo, `x0` a `x7`, `d0` a `d7` e a descrição (144 bytes) e a área
/// dos argumentos; acima do par `x29` e `x30`, os argumentos da pilha de quem chamou.
#[unsafe(naked)]
unsafe extern "C" fn entrada() {
    core::arch::naked_asm!(
        "stp x29, x30, [sp, #-16]!",
        "mov x29, sp",
        "sub sp, sp, #144",
        "stp x0, x1, [sp, #0]",
        "stp x2, x3, [sp, #16]",
        "stp x4, x5, [sp, #32]",
        "stp x6, x7, [sp, #48]",
        "stp d0, d1, [sp, #64]",
        "stp d2, d3, [sp, #80]",
        "stp d4, d5, [sp, #96]",
        "stp d6, d7, [sp, #112]",
        "str x17, [sp, #128]",
        "ldr x9, [x17, #8]",
        "sub sp, sp, x9",
        "mov x1, x0",
        "mov x0, x17",
        "mov x2, sp",
        "add x3, x29, #16",
        "bl {preparar}",
        "ldr x16, [x29, #-16]",
        "ldr x16, [x16]",
        "ldr x1, [x29, #-136]",
        "ldp x2, x3, [x29, #-128]",
        "ldp x4, x5, [x29, #-112]",
        "ldp x6, x7, [x29, #-96]",
        "ldp d0, d1, [x29, #-80]",
        "ldp d2, d3, [x29, #-64]",
        "ldp d4, d5, [x29, #-48]",
        "ldp d6, d7, [x29, #-32]",
        "blr x16",
        "mov sp, x29",
        "ldp x29, x30, [sp], #16",
        "ret",
        preparar = sym preparar,
    )
}

/// O tamanho do trecho de um trampolim.
pub const TRECHO: usize = 32;

/// Sem `inline`, pelo mesmo motivo de `libdl::biblioteca`: ela cita uma função `naked`.
#[inline(never)]
pub fn trecho(descricao: &'static Descricao) -> [u8; TRECHO] {
    let mut bytes = [0; TRECHO];
    let instrucoes: [u32; 4] = [
        0x5800_0091, // ldr x17, a descrição, 16 bytes adiante
        0x5800_00b0, // ldr x16, a entrada, 20 bytes adiante
        0xd61f_0200, // br x16
        0xd420_0020, // brk #1
    ];
    for (vaga, instrucao) in bytes.chunks_exact_mut(4).zip(instrucoes) {
        vaga.copy_from_slice(&instrucao.to_le_bytes());
    }
    bytes[16..24].copy_from_slice(&(&raw const *descricao as usize).to_le_bytes());
    bytes[24..32].copy_from_slice(&(entrada as *const () as usize).to_le_bytes());
    bytes
}
