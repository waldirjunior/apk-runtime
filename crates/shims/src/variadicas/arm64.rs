// SPDX-License-Identifier: Apache-2.0
// Adapted from aglose/apksim (native/)
// and modified by the APK Runtime project; see NOTICE.

//! A entrada variádica em arm64.

/// Cria a entrada de uma função variádica chamada pela ABI do Android.
///
/// ```
/// use std::ffi::c_int;
/// use shims::variadicas::VaList;
///
/// unsafe extern "C" fn somar(quantos: c_int, lista: *mut VaList) -> c_int {
///     // SAFETY: a entrada passa a lista do quadro dela, e quem chama passou `quantos` inteiros.
///     (0..quantos).map(|_| unsafe { (*lista).proximo::<c_int>() }).sum()
/// }
///
/// shims::entrada_variadica!(
///     /// `int somar(int quantos, ...)`
///     pub fn entrada_de_somar, fixos = 1, somar
/// );
/// let endereco = entrada_de_somar as *const () as usize;
/// # assert_ne!(endereco, 0);
/// ```
///
/// `fixos` é o número de argumentos fixos, de 1 a 7, todos inteiros ou ponteiros. A implementação é
/// uma `extern "C" fn` que recebe os fixos e, por último, `*mut VaList`; o que ela devolve, inteiro
/// ou de ponto flutuante, é o que a entrada devolve. A entrada só serve pelo endereço: quem a chama é
/// código que segue a ABI do Android.
#[macro_export]
macro_rules! entrada_variadica {
    ($(#[$atributo:meta])* $visibilidade:vis fn $nome:ident, fixos = $fixos:literal, $destino:path) => {
        $(#[$atributo])*
        ///
        /// # Safety
        /// Chamada só pela ABI do Android, com os argumentos que a implementação lê.
        #[unsafe(naked)]
        $visibilidade unsafe extern "C" fn $nome() {
            // O quadro, a partir de sp: x0 a x7 (64 bytes), q0 a q7 (128), a VaList (32) e, acima, o
            // registro de x29 e x30. Os argumentos da pilha de quem chama começam logo depois dele.
            ::core::arch::naked_asm!(
                "stp x29, x30, [sp, #-16]!",
                "mov x29, sp",
                "sub sp, sp, #224",
                "stp x0, x1, [sp, #0]",
                "stp x2, x3, [sp, #16]",
                "stp x4, x5, [sp, #32]",
                "stp x6, x7, [sp, #48]",
                "stp q0, q1, [sp, #64]",
                "stp q2, q3, [sp, #96]",
                "stp q4, q5, [sp, #128]",
                "stp q6, q7, [sp, #160]",
                "add x9, x29, #16",
                "add x10, sp, #64",
                "stp x9, x10, [sp, #192]",
                "add x9, sp, #192",
                "str x9, [sp, #208]",
                "mov w9, #{proximo_geral}",
                "mov w10, #-128",
                "stp w9, w10, [sp, #216]",
                "add x{fixos}, sp, #192",
                "bl {destino}",
                "mov sp, x29",
                "ldp x29, x30, [sp], #16",
                "ret",
                proximo_geral = const -8 * (8 - $fixos),
                fixos = const $fixos,
                destino = sym $destino,
            )
        }
    };
}
