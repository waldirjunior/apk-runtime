// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O texto do C nas duas larguras: `char` e o `wchar_t` do Android, de 32 bits (um ponto de código).

/// Uma unidade de texto: `u8` para `char`, `u32` para `wchar_t`.
pub trait Unidade: Copy + PartialEq + 'static {
    fn de_ascii(byte: u8) -> Self;
    fn valor(self) -> u32;

    /// O byte, se a unidade for ASCII.
    fn ascii(self) -> Option<u8> {
        u8::try_from(self.valor()).ok().filter(u8::is_ascii)
    }
}

impl Unidade for u8 {
    fn de_ascii(byte: u8) -> u8 {
        byte
    }
    fn valor(self) -> u32 {
        u32::from(self)
    }
}

impl Unidade for u32 {
    fn de_ascii(byte: u8) -> u32 {
        u32::from(byte)
    }
    fn valor(self) -> u32 {
        self
    }
}

/// O texto até o NUL, sem ele.
///
/// # Safety
/// `inicio` aponta para um texto terminado em NUL que vive enquanto a fatia for usada.
pub unsafe fn ate_o_nul<'a, U: Unidade>(inicio: *const U) -> &'a [U] {
    // SAFETY: pelo contrato da função.
    unsafe { ate_o_nul_ou(inicio, usize::MAX) }
}

/// Como [`ate_o_nul`], sem ler além de `limite` unidades.
///
/// # Safety
/// `inicio` aponta para `limite` unidades legíveis ou para um texto que termina em NUL antes.
pub unsafe fn ate_o_nul_ou<'a, U: Unidade>(inicio: *const U, limite: usize) -> &'a [U] {
    let mut tamanho = 0;
    // SAFETY: cada unidade lida está antes do NUL ou do limite, pelo contrato da função.
    unsafe {
        while tamanho < limite && (*inicio.add(tamanho)).valor() != 0 {
            tamanho += 1;
        }
        std::slice::from_raw_parts(inicio, tamanho)
    }
}

/// O espaço em branco do `isspace` no locale C.
pub fn eh_espaco<U: Unidade>(unidade: U) -> bool {
    matches!(unidade.ascii(), Some(b' ' | b'\t'..=b'\r'))
}
