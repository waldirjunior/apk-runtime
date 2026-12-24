// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A memória do código que o Runtime carrega e gera: a imagem de uma biblioteca do APK e os trechos
//! da ponte JNI.
//!
//! A [`Reserva`] nasce toda de código, do tamanho da imagem inteira, no endereço que o sistema escolhe;
//! as partes que não são código são trocadas por memória comum. Ela é atômica: outra thread não tem como
//! ocupar um pedaço dela no meio.
//!
//! Nenhuma página é gravável e executável ao mesmo tempo para uma thread: [`Reserva::gravar_codigo`]
//! abre a escrita só durante a gravação, sem executar nada da reserva nesse meio.

use std::io;
use std::ptr::NonNull;

#[cfg_attr(target_os = "macos", path = "imagem/macos.rs")]
#[cfg_attr(target_os = "linux", path = "imagem/linux.rs")]
#[cfg_attr(target_os = "windows", path = "imagem/windows.rs")]
mod do_sistema;

#[cfg(unix)]
mod posix;

pub use crate::sistema::processo::aleatorios as aleatorio;

/// O tamanho de página do macOS arm64 e o alinhamento que as bibliotecas do APK precisam ter.
pub const PAGINA: usize = 16384;

/// O que uma troca de páginas da reserva deixa fazer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Acesso {
    /// Ler e escrever.
    Dados,
    Nenhum,
}

pub struct Reserva {
    base: NonNull<u8>,
    tamanho: usize,
}

// SAFETY: a reserva é só o dono do mapeamento; as escritas pedem `&mut self`.
unsafe impl Send for Reserva {}

// SAFETY: idem; por `&self` só saem o endereço e o tamanho.
unsafe impl Sync for Reserva {}

impl Reserva {
    /// Reserva `tamanho` bytes, arredondados para cima até a página, que nascem zerados.
    pub fn nova(tamanho: usize) -> io::Result<Reserva> {
        let tamanho = tamanho
            .checked_next_multiple_of(PAGINA)
            .filter(|t| *t > 0)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        do_sistema::reservar(tamanho).map(|base| Reserva { base, tamanho })
    }

    pub fn base(&self) -> usize {
        self.base.as_ptr() as usize
    }

    pub fn tamanho(&self) -> usize {
        self.tamanho
    }

    /// O endereço do trecho, conferido contra os limites da reserva.
    fn trecho(&self, inicio: usize, tamanho: usize) -> io::Result<*mut u8> {
        match inicio.checked_add(tamanho) {
            // SAFETY: o deslocamento está dentro do mapeamento.
            Some(fim) if fim <= self.tamanho => Ok(unsafe { self.base.as_ptr().add(inicio) }),
            _ => Err(io::Error::from(io::ErrorKind::InvalidInput)),
        }
    }

    fn por_cima(&mut self, inicio: usize, tamanho: usize, acesso: Acesso) -> io::Result<()> {
        let alvo = self.trecho(inicio, tamanho)?;
        if tamanho == 0 {
            return Ok(());
        }
        // SAFETY: o trecho é desta reserva, que `&mut self` garante sem outro uso.
        unsafe { do_sistema::trocar(alvo, tamanho, acesso) }
    }

    /// Troca as páginas do trecho por memória de dados zerada, de leitura e escrita.
    pub fn trocar_por_dados(&mut self, inicio: usize, tamanho: usize) -> io::Result<()> {
        self.por_cima(inicio, tamanho, Acesso::Dados)
    }

    /// Troca as páginas do trecho por páginas sem acesso nenhum.
    pub fn trocar_por_vazio(&mut self, inicio: usize, tamanho: usize) -> io::Result<()> {
        self.por_cima(inicio, tamanho, Acesso::Nenhum)
    }

    /// Deixa só para leitura as páginas de dados do trecho.
    pub fn proteger_dados(&mut self, inicio: usize, tamanho: usize) -> io::Result<()> {
        let alvo = self.trecho(inicio, tamanho)?;
        // SAFETY: o trecho é desta reserva; o de código é recusado.
        unsafe { do_sistema::proteger(alvo, tamanho) }
    }

    /// Copia `bytes` para um trecho de dados.
    ///
    /// # Safety
    /// O trecho já passou por `trocar_por_dados` e não por `proteger_dados`.
    pub unsafe fn gravar_dados(&mut self, inicio: usize, bytes: &[u8]) -> io::Result<()> {
        let alvo = self.trecho(inicio, bytes.len())?;
        // SAFETY: cabe no trecho, que é gravável pelo contrato da função.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), alvo, bytes.len()) };
        Ok(())
    }

    /// Copia `bytes` para um trecho de código e o deixa pronto para executar em qualquer thread.
    ///
    /// # Safety
    /// O trecho continua sendo da reserva original (não foi trocado), e nenhuma thread o executa
    /// durante a gravação.
    pub unsafe fn gravar_codigo(&mut self, inicio: usize, bytes: &[u8]) -> io::Result<()> {
        let alvo = self.trecho(inicio, bytes.len())?;
        // SAFETY: cabe na reserva, e o trecho é de código, sem ninguém a executá-lo, pelo contrato da
        // função.
        unsafe { do_sistema::gravar_codigo(alvo, bytes) }
    }
}

impl Drop for Reserva {
    fn drop(&mut self) {
        // SAFETY: o mapeamento é desta reserva; quem a derruba garante que nada mais aponta para ela.
        unsafe { do_sistema::soltar(self.base, self.tamanho) };
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// `mov w0, #valor; ret`
    fn devolve(valor: u16) -> Vec<u8> {
        [0x5280_0000 | u32::from(valor) << 5, 0xd65f_03c0]
            .iter()
            .flat_map(|i: &u32| i.to_le_bytes())
            .collect()
    }

    fn chamar(reserva: &Reserva, inicio: usize) -> i32 {
        // SAFETY: o teste gravou ali uma função sem argumentos que devolve um inteiro.
        let funcao: extern "C" fn() -> i32 =
            unsafe { std::mem::transmute(reserva.base() + inicio) };
        funcao()
    }

    #[test]
    fn codigo_e_dados_na_mesma_reserva() {
        let mut reserva = Reserva::nova(3 * PAGINA).unwrap();
        reserva.trocar_por_dados(PAGINA, PAGINA).unwrap();
        reserva.trocar_por_vazio(2 * PAGINA, PAGINA).unwrap();
        // SAFETY: a primeira página é de código e a segunda, de dados.
        unsafe {
            reserva.gravar_codigo(0, &devolve(42)).unwrap();
            reserva.gravar_dados(PAGINA, &[7; 8]).unwrap();
        }
        reserva.proteger_dados(PAGINA, PAGINA).unwrap();
        assert_eq!(chamar(&reserva, 0), 42);
        // SAFETY: página de dados, legível.
        assert_eq!(unsafe { *((reserva.base() + PAGINA) as *const u8) }, 7);
        // SAFETY: como a primeira gravação.
        unsafe { reserva.gravar_codigo(64, &devolve(43)).unwrap() };
        assert_eq!(chamar(&reserva, 64), 43);
        assert_eq!(chamar(&reserva, 0), 42);
    }

    #[test]
    fn o_codigo_gravado_executa_em_outra_thread() {
        let mut reserva = Reserva::nova(1).unwrap();
        assert_eq!(reserva.tamanho(), PAGINA);
        // SAFETY: a página é de código.
        unsafe { reserva.gravar_codigo(0, &devolve(9)).unwrap() };
        let obtido = std::thread::scope(|s| s.spawn(|| chamar(&reserva, 0)).join().unwrap());
        assert_eq!(obtido, 9);
    }

    #[test]
    fn trecho_fora_da_reserva_ou_da_pagina_e_recusado() {
        let mut reserva = Reserva::nova(PAGINA).unwrap();
        assert!(reserva.trocar_por_dados(0, PAGINA + 1).is_err());
        assert!(reserva.trocar_por_dados(usize::MAX, 2).is_err());
        assert!(reserva.trocar_por_dados(8, 16).is_err());
        assert!(reserva.proteger_dados(0, PAGINA).is_err(), "é de código");
        assert!(Reserva::nova(0).is_err());
        assert!(Reserva::nova(usize::MAX).is_err());
    }

    #[test]
    fn aleatorio_preenche_tudo() {
        let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
        aleatorio(&mut a);
        aleatorio(&mut b);
        assert_ne!(a, b);
    }
}
