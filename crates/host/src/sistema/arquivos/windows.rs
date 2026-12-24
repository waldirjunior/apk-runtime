// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos arquivos no Windows.

use std::ffi::{CStr, c_void};

use super::super::Resultado;
use super::{Data, Entrada, Estado, Volume};
use crate::falta::{falta, parar};

falta! {
    "sistema::arquivos";
    pub fn abrir(diretorio: i32, caminho: &CStr, opcoes: i32, modo: u32) -> Resultado<i32>;
    pub fn fechar(descritor: i32) -> Resultado<()>;
    pub unsafe fn ler(descritor: i32, destino: *mut c_void, tamanho: usize) -> Resultado<usize>;
    pub unsafe fn ler_em(descritor: i32, destino: *mut c_void, tamanho: usize, posicao: i64) -> Resultado<usize>;
    pub unsafe fn escrever(descritor: i32, origem: *const c_void, tamanho: usize) -> Resultado<usize>;
    pub fn duplicar(descritor: i32) -> Resultado<i32>;
    pub fn posicionar(descritor: i32, posicao: i64, origem: i32) -> Resultado<i64>;
    pub fn controlar(descritor: i32, comando_android: i32, argumento: i32) -> Resultado<i32>;
    pub fn eh_terminal(descritor: i32) -> Resultado<()>;
    pub fn sincronizar(descritor: i32) -> Resultado<()>;
    pub fn travar(descritor: i32, operacao: i32) -> Resultado<()>;
    pub fn cortar_descritor(descritor: i32, tamanho: i64) -> Resultado<()>;
    pub fn mudar_modo_do_descritor(descritor: i32, modo: u32) -> Resultado<()>;
    pub fn estado_do_caminho(caminho: &CStr, segue_link: bool) -> Resultado<Estado>;
    pub fn estado_do_descritor(descritor: i32) -> Resultado<Estado>;
    pub fn conferir_acesso(caminho: &CStr, modo: i32) -> Resultado<()>;
    pub fn mudar_de_diretorio(caminho: &CStr) -> Resultado<()>;
    pub fn criar_diretorio(caminho: &CStr, modo: u32) -> Resultado<()>;
    pub fn apagar(diretorio: i32, caminho: &CStr, pasta: bool) -> Resultado<()>;
    pub fn renomear(origem: &CStr, destino: &CStr) -> Resultado<()>;
    pub fn criar_link(origem: &CStr, destino: &CStr) -> Resultado<()>;
    pub fn criar_link_simbolico(alvo: &CStr, link: &CStr) -> Resultado<()>;
    pub unsafe fn ler_link(caminho: &CStr, saida: *mut u8, tamanho: usize) -> Resultado<usize>;
    pub fn resolver(caminho: &CStr) -> Resultado<Vec<u8>>;
    pub fn cortar(caminho: &CStr, tamanho: i64) -> Resultado<()>;
    pub fn mudar_modo(diretorio: i32, caminho: &CStr, modo: u32, segue_link: bool) -> Resultado<()>;
    pub fn datar(diretorio: i32, caminho: &CStr, datas: [Data; 2], segue_link: bool) -> Resultado<()>;
    pub fn esperar_eventos(itens: &mut [(i32, i16, i16)], limite_ms: i32) -> Resultado<i32>;
    pub fn volume(caminho: &CStr) -> Resultado<Volume>;
}

/// Um diretório aberto para leitura.
pub struct Diretorio(());

impl Diretorio {
    pub fn abrir(_caminho: &CStr) -> Resultado<Diretorio> {
        parar("sistema::arquivos::Diretorio::abrir")
    }

    pub fn do_descritor(_descritor: i32) -> Resultado<Diretorio> {
        parar("sistema::arquivos::Diretorio::do_descritor")
    }

    pub fn proxima(&mut self) -> Resultado<Option<Entrada>> {
        parar("sistema::arquivos::Diretorio::proxima")
    }

    pub fn fechar(self) -> Resultado<()> {
        parar("sistema::arquivos::Diretorio::fechar")
    }
}
