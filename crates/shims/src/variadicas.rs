// SPDX-License-Identifier: Apache-2.0
// Adapted from aglose/apksim (native/)
// and modified by the APK Runtime project; see NOTICE.

//! Argumentos variáveis no formato do Android para arm64 (AAPCS64).
//!
//! No Android, os argumentos variáveis ocupam os registradores que os fixos deixaram (x0 a x7 e v0 a
//! v7) e só o que não cabe vai para a pilha; no macOS vão todos para a pilha. A `va_list` do Android
//! é uma estrutura de 32 bytes com a posição em cada uma das três áreas, e a do macOS é um ponteiro.
//! Uma função variádica compilada para o macOS lê, portanto, os argumentos errados.
//!
//! [`entrada_variadica!`](crate::entrada_variadica) cria a entrada em assembly que guarda os
//! registradores, monta a [`VaList`] e chama a implementação com os argumentos fixos e um ponteiro
//! para ela, que é também como o Android passa uma `va_list` a uma função (`vsnprintf`,
//! `CallObjectMethodV`): a mesma implementação serve às duas formas.
//!
//! O arranjo da área de registradores vem de `native/bionic.c` do `aglose/apksim` (ver
//! `THIRD_PARTY.md`).

/// A `va_list` do Android para arm64 (AAPCS64, apêndice B).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VaList {
    /// O próximo argumento da pilha.
    pilha: *const u8,
    /// O fim da área em que x0 a x7 foram guardados.
    fim_dos_gerais: *const u8,
    /// O fim da área em que q0 a q7 foram guardados.
    fim_dos_reais: *const u8,
    /// A distância, negativa, do fim ao próximo registrador geral; 0 ou mais quando acabaram.
    proximo_geral: i32,
    /// O mesmo para os de ponto flutuante.
    proximo_real: i32,
}

/// Um `long double` do Android para arm64: 128 bits no formato binary128 do IEEE 754. No macOS o
/// `long double` é o próprio `double`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RealLongo(pub u128);

/// Tipo que um argumento variável pode ter depois das promoções do C: `char` e `short` chegam como
/// `int`, e `float` como `double`.
pub trait ArgumentoVariavel: Copy {
    /// # Safety
    /// O próximo argumento de `lista` existe e tem este tipo.
    unsafe fn ler(lista: &mut VaList) -> Self;
}

impl VaList {
    /// O próximo argumento, que a lista passa a ter como lido.
    ///
    /// # Safety
    /// A lista veio de quem chama pela ABI do Android, e o próximo argumento existe e tem o tipo
    /// `T`, como em `va_arg`.
    pub unsafe fn proximo<T: ArgumentoVariavel>(&mut self) -> T {
        // SAFETY: pelo contrato da função.
        unsafe { T::ler(self) }
    }

    /// O endereço da vaga de 8 bytes do próximo argumento inteiro ou ponteiro.
    ///
    /// # Safety
    /// Como [`VaList::proximo`].
    unsafe fn vaga_geral(&mut self) -> *const u8 {
        if self.proximo_geral < 0 {
            // SAFETY: a distância está dentro da área guardada, de 64 bytes, que acaba no fim.
            let vaga = unsafe { self.fim_dos_gerais.offset(self.proximo_geral as isize) };
            self.proximo_geral += 8;
            return vaga;
        }
        // SAFETY: o argumento existe, pelo contrato, e ocupa a próxima vaga da pilha.
        unsafe { self.vaga_da_pilha(8) }
    }

    /// O endereço da vaga do próximo argumento de ponto flutuante, de `tamanho` bytes.
    ///
    /// # Safety
    /// Como [`VaList::proximo`].
    unsafe fn vaga_real(&mut self, tamanho: usize) -> *const u8 {
        if self.proximo_real < 0 {
            // SAFETY: a distância está dentro da área guardada, de 128 bytes, que acaba no fim.
            let vaga = unsafe { self.fim_dos_reais.offset(self.proximo_real as isize) };
            self.proximo_real += 16;
            return vaga;
        }
        // SAFETY: o argumento existe, pelo contrato, e ocupa a próxima vaga da pilha.
        unsafe { self.vaga_da_pilha(tamanho) }
    }

    /// # Safety
    /// O argumento está na pilha; `tamanho` é 8 ou 16, e é também o alinhamento dele.
    unsafe fn vaga_da_pilha(&mut self, tamanho: usize) -> *const u8 {
        let vaga = self.pilha.wrapping_add(self.pilha.align_offset(tamanho));
        self.pilha = vaga.wrapping_add(tamanho);
        vaga
    }
}

macro_rules! inteiro {
    ($($tipo:ty),+) => {$(
        impl ArgumentoVariavel for $tipo {
            unsafe fn ler(lista: &mut VaList) -> Self {
                // SAFETY: a vaga tem 8 bytes, alinhada em 8; o valor ocupa os primeiros.
                unsafe { lista.vaga_geral().cast::<$tipo>().read() }
            }
        }
    )+};
}

inteiro!(i32, u32, i64, u64, isize, usize);

impl<T> ArgumentoVariavel for *const T {
    unsafe fn ler(lista: &mut VaList) -> Self {
        // SAFETY: a vaga tem os 8 bytes do ponteiro.
        unsafe { lista.vaga_geral().cast::<*const T>().read() }
    }
}

impl<T> ArgumentoVariavel for *mut T {
    unsafe fn ler(lista: &mut VaList) -> Self {
        // SAFETY: a vaga tem os 8 bytes do ponteiro.
        unsafe { lista.vaga_geral().cast::<*mut T>().read() }
    }
}

impl ArgumentoVariavel for f64 {
    unsafe fn ler(lista: &mut VaList) -> Self {
        // SAFETY: a vaga tem pelo menos os 8 bytes do double.
        unsafe { lista.vaga_real(8).cast::<f64>().read() }
    }
}

impl ArgumentoVariavel for RealLongo {
    unsafe fn ler(lista: &mut VaList) -> Self {
        // SAFETY: a vaga tem 16 bytes, alinhada em 16 na pilha e na área guardada, que é parte do
        // quadro da entrada.
        unsafe { lista.vaga_real(16).cast::<RealLongo>().read() }
    }
}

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

#[cfg(test)]
mod testes;

/// Uma `va_list` montada como o código do Android monta, para os testes das outras partes.
#[cfg(test)]
pub(crate) mod de_teste {
    use super::VaList;

    #[derive(Clone, Copy)]
    enum Argumento {
        Geral(u64),
        Real(u128),
        RealLongo(u128),
    }

    #[derive(Clone, Default)]
    pub struct Lista(Vec<Argumento>);

    impl Lista {
        pub fn nova() -> Lista {
            Lista::default()
        }

        /// Um `int`, com lixo na metade alta do registrador.
        pub fn int(self, valor: i32) -> Lista {
            self.longo(0xDEAD_BEEF_0000_0000 | u64::from(valor as u32))
        }

        pub fn longo(mut self, valor: u64) -> Lista {
            self.0.push(Argumento::Geral(valor));
            self
        }

        pub fn ponteiro<T>(self, valor: *const T) -> Lista {
            self.longo(valor as u64)
        }

        pub fn real(mut self, valor: f64) -> Lista {
            self.0.push(Argumento::Real(u128::from(valor.to_bits())));
            self
        }

        pub fn real_longo(mut self, bits: u128) -> Lista {
            self.0.push(Argumento::RealLongo(bits));
            self
        }

        /// Chama a função com a lista: os primeiros argumentos nas áreas dos registradores, menores que
        /// as inteiras para que alguns já caiam na pilha.
        pub fn com<T>(self, usar: impl FnOnce(*mut VaList) -> T) -> T {
            const GERAIS: usize = 3;
            const REAIS: usize = 2;
            let mut gerais: Vec<u64> = Vec::new();
            let mut reais: Vec<u128> = Vec::new();
            // A pilha em unidades de 16 bytes, para o `long double` cair alinhado.
            let mut pilha: Vec<u64> = Vec::new();
            for argumento in self.0 {
                match argumento {
                    Argumento::Geral(valor) if gerais.len() < GERAIS => gerais.push(valor),
                    Argumento::Geral(valor) => pilha.push(valor),
                    Argumento::Real(bits) | Argumento::RealLongo(bits) if reais.len() < REAIS => {
                        reais.push(bits);
                    }
                    Argumento::Real(bits) => pilha.push(bits as u64),
                    Argumento::RealLongo(bits) => {
                        if pilha.len() % 2 == 1 {
                            pilha.push(0);
                        }
                        pilha.extend([bits as u64, (bits >> 64) as u64]);
                    }
                }
            }
            gerais.resize(GERAIS, 0);
            reais.resize(REAIS, 0);
            let pilha: Vec<[u64; 2]> = pilha
                .chunks(2)
                .map(|par| [par[0], par.get(1).copied().unwrap_or(0)])
                .collect();
            let pilha: Vec<u128> = pilha
                .into_iter()
                .map(|[baixa, alta]| u128::from(alta) << 64 | u128::from(baixa))
                .collect();
            let mut lista = VaList {
                pilha: pilha.as_ptr().cast(),
                fim_dos_gerais: gerais.as_ptr_range().end.cast(),
                fim_dos_reais: reais.as_ptr_range().end.cast(),
                proximo_geral: -8 * GERAIS as i32,
                proximo_real: -16 * REAIS as i32,
            };
            usar(&mut lista)
        }
    }
}
