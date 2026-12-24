// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Prova que a verificação local compila e testa Rust. Sai quando o primeiro crate real entrar.

pub fn soma_saturada(a: u32, b: u32) -> u32 {
    a.saturating_add(b)
}

#[cfg(test)]
mod testes {
    use super::soma_saturada;

    #[test]
    fn soma_sem_estouro() {
        assert_eq!(soma_saturada(2, 3), 5);
    }

    #[test]
    fn satura_no_maximo() {
        assert_eq!(soma_saturada(u32::MAX, 1), u32::MAX);
    }
}
