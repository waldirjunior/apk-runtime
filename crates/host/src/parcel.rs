// SPDX-License-Identifier: Apache-2.0
// Adapted from the Android Open Source Project (frameworks/native)
// and modified by the APK Runtime project; see NOTICE.

//! O `Parcel` do Runtime (ADR 0010): os dados no formato do `Parcel` do `libbinder` do Android 16
//! (`frameworks/native/libs/binder/Parcel.cpp`), com os objetos binder e os descritores de arquivo
//! só dentro do processo.
//!
//! Formato dos dados, igual ao do Android: valores em little-endian; cada escrita ocupa um múltiplo
//! de 4 bytes, com os bytes de enchimento zerados; `String16` é o comprimento em unidades UTF-16
//! (`int32`, -1 para nulo) seguido dos caracteres e de um NUL de 16 bits; `String8`, o comprimento
//! em bytes seguido dos bytes e de um NUL; o objeto binder ou descritor ocupa os 24 bytes de um
//! `flat_binder_object` (tipo, sinalizadores, valor de 64 bits, cookie de 64 bits), com o
//! deslocamento guardado na tabela de objetos. O token de interface tem a política de StrictMode, a
//! fonte de trabalho, o cabeçalho `SYST` e o nome da interface.
//!
//! O que muda sem o driver de binder: o valor de 64 bits de um objeto binder é a referência que a
//! cola de JNI deu ao objeto Java, e o de um descritor é um descritor deste processo, de posse do
//! `Parcel`; o blob vai sempre no próprio `Parcel`, sem memória compartilhada.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::{constantes, descritores};

/// Códigos de estado do `libbinder` (`utils/Errors.h`), com os valores do Android.
pub const OK: i32 = 0;
pub const SEM_MEMORIA: i32 = -12;
pub const VALOR_INVALIDO: i32 = -22;
pub const DADOS_INSUFICIENTES: i32 = -61;
pub const TIPO_INVALIDO: i32 = 0x8000_0001_u32 as i32;
pub const DESCRITORES_PROIBIDOS: i32 = 0x8000_0007_u32 as i32;

const fn empacotar(a: u8, b: u8, c: u8, d: u8) -> u32 {
    ((a as u32) << 24) | ((b as u32) << 16) | ((c as u32) << 8) | d as u32
}
const TIPO_GRANDE: u8 = 0x85;
pub const TIPO_BINDER: u32 = empacotar(b's', b'b', b'*', TIPO_GRANDE);
pub const TIPO_DESCRITOR: u32 = empacotar(b'f', b'd', b'*', TIPO_GRANDE);
const ACEITA_DESCRITORES: u32 = 0x100;
const TAMANHO_DO_OBJETO: usize = 24;
pub const CABECALHO_DO_TOKEN: i32 = empacotar(b'S', b'Y', b'S', b'T') as i32;
pub const POLITICA_REUNIR_PENALIDADES: i32 = i32::MIN;
pub const FONTE_DE_TRABALHO_INDEFINIDA: i32 = -1;
const BLOB_NO_PARCEL: i32 = 0;
const CAPACIDADE_MINIMA: usize = 128;

static ALOCACOES: AtomicU64 = AtomicU64::new(0);
static BYTES_ALOCADOS: AtomicU64 = AtomicU64::new(0);

/// Retenção e liberação de uma referência a objeto binder, que só a cola de JNI sabe fazer.
#[derive(Clone, Copy)]
pub struct OperacoesDeBinder {
    pub reter: fn(u64),
    pub liberar: fn(u64),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Objeto {
    Binder(u64),
    Descritor(i32),
}

/// Objeto lido do `Parcel`.
#[derive(Debug, PartialEq, Eq)]
pub enum Lido {
    BinderNulo,
    Binder(u64),
    Descritor(i32),
}

pub struct Parcel {
    dados: Vec<u8>,
    tamanho: usize,
    posicao: usize,
    objetos: Vec<(usize, Objeto)>,
    permite_descritores: bool,
    sensivel: bool,
    posicao_da_fonte_de_trabalho: Option<usize>,
    binders: OperacoesDeBinder,
}

const fn enchimento(tamanho: usize) -> usize {
    (tamanho + 3) & !3
}

impl Parcel {
    pub fn new(binders: OperacoesDeBinder) -> Parcel {
        Parcel {
            dados: Vec::new(),
            tamanho: 0,
            posicao: 0,
            objetos: Vec::new(),
            permite_descritores: true,
            sensivel: false,
            posicao_da_fonte_de_trabalho: None,
            binders,
        }
    }

    pub fn tamanho(&self) -> usize {
        self.tamanho
    }

    pub fn posicao(&self) -> usize {
        self.posicao
    }

    pub fn capacidade(&self) -> usize {
        self.dados.len()
    }

    pub fn disponivel(&self) -> usize {
        self.tamanho.saturating_sub(self.posicao)
    }

    pub fn dados(&self) -> &[u8] {
        &self.dados[..self.tamanho]
    }

    pub fn quantidade_de_objetos(&self) -> usize {
        self.objetos.len()
    }

    fn realocar(&mut self, capacidade: usize) {
        let anterior = self.dados.len();
        if self.sensivel {
            let mut novos = vec![0; capacidade];
            let copiar = anterior.min(capacidade);
            novos[..copiar].copy_from_slice(&self.dados[..copiar]);
            self.dados.fill(0);
            self.dados = novos;
        } else {
            self.dados.resize(capacidade, 0);
        }
        if anterior == 0 && capacidade > 0 {
            ALOCACOES.fetch_add(1, Ordering::Relaxed);
        } else if capacidade == 0 && anterior > 0 {
            ALOCACOES.fetch_sub(1, Ordering::Relaxed);
        }
        BYTES_ALOCADOS.fetch_add(capacidade as u64, Ordering::Relaxed);
        BYTES_ALOCADOS.fetch_sub(anterior as u64, Ordering::Relaxed);
    }

    fn crescer(&mut self, comprimento: usize) -> Result<(), i32> {
        if comprimento > i32::MAX as usize || self.posicao > self.tamanho {
            return Err(VALOR_INVALIDO);
        }
        let novo = (self.tamanho + comprimento) * 3 / 2;
        if novo > i32::MAX as usize {
            return Err(SEM_MEMORIA);
        }
        self.realocar(novo.max(CAPACIDADE_MINIMA));
        Ok(())
    }

    /// Reserva `comprimento` bytes na posição atual, com o enchimento até múltiplo de 4 zerado, e
    /// avança a posição (`writeInplace`).
    pub fn escrever_no_lugar(&mut self, comprimento: usize) -> Result<&mut [u8], i32> {
        if comprimento > i32::MAX as usize {
            return Err(VALOR_INVALIDO);
        }
        let ocupado = enchimento(comprimento);
        let fim = self.posicao + ocupado;
        if fim > self.dados.len() {
            self.crescer(ocupado)?;
            if fim > self.dados.len() {
                return Err(SEM_MEMORIA);
            }
        }
        if self.sobrepoe_objeto(self.posicao, fim) {
            return Err(VALOR_INVALIDO);
        }
        let inicio = self.posicao;
        self.dados[inicio + comprimento..fim].fill(0);
        self.posicao = fim;
        self.tamanho = self.tamanho.max(fim);
        Ok(&mut self.dados[inicio..inicio + comprimento])
    }

    fn sobrepoe_objeto(&self, inicio: usize, fim: usize) -> bool {
        self.objetos.iter().any(|(deslocamento, _)| {
            *deslocamento < fim && inicio < deslocamento + TAMANHO_DO_OBJETO
        })
    }

    pub fn escrever_i32(&mut self, valor: i32) -> Result<(), i32> {
        self.escrever_no_lugar(4)?
            .copy_from_slice(&valor.to_le_bytes());
        Ok(())
    }

    pub fn escrever_i64(&mut self, valor: i64) -> Result<(), i32> {
        self.escrever_no_lugar(8)?
            .copy_from_slice(&valor.to_le_bytes());
        Ok(())
    }

    pub fn escrever_f32(&mut self, valor: f32) -> Result<(), i32> {
        self.escrever_i32(valor.to_bits() as i32)
    }

    pub fn escrever_f64(&mut self, valor: f64) -> Result<(), i32> {
        self.escrever_i64(valor.to_bits() as i64)
    }

    /// Lê `comprimento` bytes da posição atual e avança pelo enchimento (`readInplace`).
    pub fn ler_no_lugar(&mut self, comprimento: usize) -> Option<&[u8]> {
        if comprimento > i32::MAX as usize {
            return None;
        }
        let fim = self.posicao.checked_add(enchimento(comprimento))?;
        if fim > self.tamanho || self.sobrepoe_objeto(self.posicao, fim) {
            return None;
        }
        let inicio = self.posicao;
        self.posicao = fim;
        Some(&self.dados[inicio..inicio + comprimento])
    }

    fn ler_bytes<const N: usize>(&mut self) -> Result<[u8; N], i32> {
        self.ler_no_lugar(N)
            .map(|bytes| bytes.try_into().expect("comprimento pedido"))
            .ok_or(DADOS_INSUFICIENTES)
    }

    pub fn ler_i32(&mut self) -> Result<i32, i32> {
        self.ler_bytes::<4>().map(i32::from_le_bytes)
    }

    pub fn ler_i64(&mut self) -> Result<i64, i32> {
        self.ler_bytes::<8>().map(i64::from_le_bytes)
    }

    pub fn ler_f32(&mut self) -> Result<f32, i32> {
        self.ler_i32().map(|bits| f32::from_bits(bits as u32))
    }

    pub fn ler_f64(&mut self) -> Result<f64, i32> {
        self.ler_i64().map(|bits| f64::from_bits(bits as u64))
    }

    pub fn escrever_string16(&mut self, texto: Option<&[u16]>) -> Result<(), i32> {
        let Some(texto) = texto else {
            return self.escrever_i32(-1);
        };
        self.escrever_i32(i32::try_from(texto.len()).map_err(|_| VALOR_INVALIDO)?)?;
        let destino = self.escrever_no_lugar((texto.len() + 1) * 2)?;
        for (par, unidade) in destino.chunks_exact_mut(2).zip(texto.iter().chain([&0])) {
            par.copy_from_slice(&unidade.to_le_bytes());
        }
        Ok(())
    }

    /// Lê uma `String16` e devolve os bytes UTF-16LE dela no próprio `Parcel`, sem o NUL; nulo,
    /// comprimento inválido ou falta de terminador dão `None`, como em `readString16Inplace`.
    pub fn ler_string16_no_lugar(&mut self) -> Option<&[u8]> {
        let comprimento = usize::try_from(self.ler_i32().ok()?).ok()?;
        let bytes = self.ler_no_lugar((comprimento + 1).checked_mul(2)?)?;
        let (texto, nul) = bytes.split_at(comprimento * 2);
        (nul == [0, 0]).then_some(texto)
    }

    pub fn ler_string16(&mut self) -> Option<Vec<u16>> {
        let bytes = self.ler_string16_no_lugar()?;
        Some(
            bytes
                .chunks_exact(2)
                .map(|par| u16::from_le_bytes([par[0], par[1]]))
                .collect(),
        )
    }

    pub fn escrever_string8(&mut self, texto: Option<&[u8]>) -> Result<(), i32> {
        let Some(texto) = texto else {
            return self.escrever_i32(-1);
        };
        self.escrever_i32(i32::try_from(texto.len()).map_err(|_| VALOR_INVALIDO)?)?;
        let destino = self.escrever_no_lugar(texto.len() + 1)?;
        destino[..texto.len()].copy_from_slice(texto);
        destino[texto.len()] = 0;
        Ok(())
    }

    /// Lê uma `String8` e devolve os bytes dela no próprio `Parcel`, sem o NUL.
    pub fn ler_string8_no_lugar(&mut self) -> Option<&[u8]> {
        let comprimento = usize::try_from(self.ler_i32().ok()?).ok()?;
        let bytes = self.ler_no_lugar(comprimento.checked_add(1)?)?;
        (bytes[comprimento] == 0).then_some(&bytes[..comprimento])
    }

    pub fn ler_string8(&mut self) -> Option<Vec<u8>> {
        self.ler_string8_no_lugar().map(<[u8]>::to_vec)
    }

    /// Grava um objeto binder (`Some`, a referência já retida pela cola) ou o binder nulo.
    pub fn escrever_binder(&mut self, binder: Option<u64>) -> Result<(), i32> {
        match binder {
            Some(referencia) => self.escrever_objeto(Objeto::Binder(referencia)),
            None => self
                .escrever_cabecalho_de_objeto(TIPO_BINDER, 0, 0)
                .map(|_| ()),
        }
    }

    /// Grava uma cópia de `descritor` (`writeDupFileDescriptor`).
    pub fn escrever_descritor(&mut self, descritor: i32) -> Result<(), i32> {
        if !self.permite_descritores {
            return Err(DESCRITORES_PROIBIDOS);
        }
        let copia = descritores::duplicar(descritor)
            .map_err(|errno| -constantes::errno_para_android(errno))?;
        self.escrever_objeto(Objeto::Descritor(copia))
            .inspect_err(|_| descritores::fechar(copia))
    }

    fn escrever_cabecalho_de_objeto(
        &mut self,
        tipo: u32,
        sinais: u32,
        valor: u64,
    ) -> Result<usize, i32> {
        let inicio = self.posicao;
        let destino = self.escrever_no_lugar(TAMANHO_DO_OBJETO)?;
        destino[0..4].copy_from_slice(&tipo.to_le_bytes());
        destino[4..8].copy_from_slice(&sinais.to_le_bytes());
        destino[8..16].copy_from_slice(&valor.to_le_bytes());
        destino[16..24].fill(0);
        Ok(inicio)
    }

    fn escrever_objeto(&mut self, objeto: Objeto) -> Result<(), i32> {
        let (tipo, sinais, valor) = match objeto {
            Objeto::Binder(referencia) => (TIPO_BINDER, ACEITA_DESCRITORES, referencia),
            Objeto::Descritor(descritor) => (TIPO_DESCRITOR, 0, descritor as u32 as u64),
        };
        let deslocamento = self.escrever_cabecalho_de_objeto(tipo, sinais, valor)?;
        let indice = self.objetos.partition_point(|(d, _)| *d < deslocamento);
        self.objetos.insert(indice, (deslocamento, objeto));
        Ok(())
    }

    /// Lê o objeto da posição atual: tem de estar na tabela de objetos, salvo o binder nulo.
    pub fn ler_objeto(&mut self) -> Result<Lido, i32> {
        let deslocamento = self.posicao;
        let fim = deslocamento + TAMANHO_DO_OBJETO;
        if fim > self.tamanho {
            return Err(DADOS_INSUFICIENTES);
        }
        let tipo = u32::from_le_bytes(
            self.dados[deslocamento..deslocamento + 4]
                .try_into()
                .unwrap(),
        );
        let valor = u64::from_le_bytes(
            self.dados[deslocamento + 8..deslocamento + 16]
                .try_into()
                .unwrap(),
        );
        let lido = match self
            .objetos
            .binary_search_by_key(&deslocamento, |(d, _)| *d)
        {
            Ok(indice) => match self.objetos[indice].1 {
                Objeto::Binder(referencia) => Lido::Binder(referencia),
                Objeto::Descritor(descritor) => Lido::Descritor(descritor),
            },
            Err(_) if tipo == TIPO_BINDER && valor == 0 => Lido::BinderNulo,
            Err(_) => return Err(TIPO_INVALIDO),
        };
        self.posicao = fim;
        Ok(lido)
    }

    /// Token de interface com a política de StrictMode e a fonte de trabalho de quem escreve.
    pub fn escrever_token_de_interface(
        &mut self,
        politica: i32,
        fonte_de_trabalho: i32,
        interface: &[u16],
    ) -> Result<(), i32> {
        self.escrever_i32(politica | POLITICA_REUNIR_PENALIDADES)?;
        self.posicao_da_fonte_de_trabalho = Some(self.posicao);
        self.escrever_i32(fonte_de_trabalho)?;
        self.escrever_i32(CABECALHO_DO_TOKEN)?;
        self.escrever_string16(Some(interface))
    }

    /// Lê o token e confere a interface: devolve a política e a fonte de trabalho lidas, ou `None`
    /// se o cabeçalho ou a interface não batem.
    pub fn impor_interface(&mut self, interface: &[u16]) -> Option<(i32, i32)> {
        let politica = self.ler_i32().unwrap_or(0);
        self.posicao_da_fonte_de_trabalho = Some(self.posicao);
        let fonte_de_trabalho = self.ler_i32().unwrap_or(0);
        if self.ler_i32().ok()? != CABECALHO_DO_TOKEN {
            return None;
        }
        (self.ler_string16()?.as_slice() == interface).then_some((politica, fonte_de_trabalho))
    }

    pub fn ler_fonte_de_trabalho_chamadora(&self) -> i32 {
        match self.posicao_da_fonte_de_trabalho {
            Some(posicao) if posicao + 4 <= self.tamanho => {
                i32::from_le_bytes(self.dados[posicao..posicao + 4].try_into().unwrap())
            }
            _ => FONTE_DE_TRABALHO_INDEFINIDA,
        }
    }

    pub fn substituir_fonte_de_trabalho_chamadora(&mut self, uid: i32) -> bool {
        match self.posicao_da_fonte_de_trabalho {
            Some(posicao) if posicao + 4 <= self.tamanho => {
                self.dados[posicao..posicao + 4].copy_from_slice(&uid.to_le_bytes());
                true
            }
            _ => false,
        }
    }

    /// Blob de `comprimento` bytes, sempre no próprio `Parcel`.
    pub fn escrever_blob(&mut self, comprimento: usize) -> Result<&mut [u8], i32> {
        self.escrever_i32(BLOB_NO_PARCEL)?;
        self.escrever_no_lugar(comprimento)
    }

    pub fn ler_blob(&mut self, comprimento: usize) -> Result<&[u8], i32> {
        if self.ler_i32()? != BLOB_NO_PARCEL {
            return Err(TIPO_INVALIDO);
        }
        self.ler_no_lugar(comprimento).ok_or(DADOS_INSUFICIENTES)
    }

    pub fn definir_posicao(&mut self, posicao: usize) -> Result<(), i32> {
        if posicao > i32::MAX as usize {
            return Err(VALOR_INVALIDO);
        }
        self.posicao = posicao;
        Ok(())
    }

    /// Muda o tamanho dos dados: cresce a capacidade se preciso e solta os objetos que ficam fora.
    pub fn definir_tamanho(&mut self, tamanho: usize) -> Result<(), i32> {
        if tamanho > i32::MAX as usize {
            return Err(VALOR_INVALIDO);
        }
        if tamanho > self.dados.len() {
            self.realocar(tamanho);
        }
        let mantidos = self
            .objetos
            .partition_point(|(d, _)| d + TAMANHO_DO_OBJETO <= tamanho);
        for (_, objeto) in self.objetos.drain(mantidos..).collect::<Vec<_>>() {
            self.soltar(objeto);
        }
        self.tamanho = tamanho;
        self.posicao = self.posicao.min(tamanho);
        Ok(())
    }

    pub fn definir_capacidade(&mut self, capacidade: usize) -> Result<(), i32> {
        if capacidade > i32::MAX as usize {
            return Err(VALOR_INVALIDO);
        }
        if capacidade > self.dados.len() {
            self.realocar(capacidade);
        }
        Ok(())
    }

    fn soltar(&self, objeto: Objeto) {
        match objeto {
            Objeto::Binder(referencia) => (self.binders.liberar)(referencia),
            Objeto::Descritor(descritor) => descritores::fechar(descritor),
        }
    }

    /// Libera os dados e os objetos, como um `Parcel` novo (`freeData`).
    pub fn liberar_dados(&mut self) {
        for (_, objeto) in std::mem::take(&mut self.objetos) {
            self.soltar(objeto);
        }
        if self.sensivel {
            self.dados.fill(0);
        }
        self.realocar(0);
        self.tamanho = 0;
        self.posicao = 0;
        self.posicao_da_fonte_de_trabalho = None;
    }

    /// Os bytes dos dados, para `marshall`; falha se houver objeto, que não sai do processo.
    pub fn serializar(&self) -> Result<&[u8], i32> {
        if self.objetos.is_empty() {
            Ok(self.dados())
        } else {
            Err(TIPO_INVALIDO)
        }
    }

    /// Troca o conteúdo pelos bytes dados, com a posição no início (`unmarshall`).
    pub fn desserializar(&mut self, bytes: &[u8]) -> Result<(), i32> {
        self.liberar_dados();
        self.definir_tamanho(bytes.len())?;
        self.escrever_no_lugar(bytes.len())?.copy_from_slice(bytes);
        self.posicao = 0;
        Ok(())
    }

    /// Acrescenta na posição atual `comprimento` bytes de `origem` a partir de `deslocamento`, com
    /// os objetos do trecho: binder retido de novo, descritor duplicado (`appendFrom`).
    pub fn anexar_de(
        &mut self,
        origem: &Parcel,
        deslocamento: usize,
        comprimento: usize,
    ) -> Result<(), i32> {
        let fim = deslocamento
            .checked_add(comprimento)
            .ok_or(VALOR_INVALIDO)?;
        if fim > origem.tamanho {
            return Err(VALOR_INVALIDO);
        }
        let trecho: Vec<&(usize, Objeto)> = origem
            .objetos
            .iter()
            .filter(|(d, _)| *d >= deslocamento && d + TAMANHO_DO_OBJETO <= fim)
            .collect();
        if !self.permite_descritores
            && trecho
                .iter()
                .any(|(_, o)| matches!(o, Objeto::Descritor(_)))
        {
            return Err(DESCRITORES_PROIBIDOS);
        }
        let inicio = self.posicao;
        self.escrever_no_lugar(comprimento)?
            .copy_from_slice(&origem.dados[deslocamento..fim]);
        for (d, objeto) in trecho {
            let novo = match objeto {
                Objeto::Binder(referencia) => {
                    (self.binders.reter)(*referencia);
                    Objeto::Binder(*referencia)
                }
                Objeto::Descritor(descritor) => {
                    let copia = descritores::duplicar(*descritor)
                        .map_err(|errno| -constantes::errno_para_android(errno))?;
                    let valor = inicio + d - deslocamento + 8;
                    self.dados[valor..valor + 8]
                        .copy_from_slice(&(copia as u32 as u64).to_le_bytes());
                    Objeto::Descritor(copia)
                }
            };
            let posicao = inicio + d - deslocamento;
            let indice = self.objetos.partition_point(|(o, _)| *o < posicao);
            self.objetos.insert(indice, (posicao, novo));
        }
        Ok(())
    }

    /// Compara os dados (`compareData`): 0 se iguais.
    pub fn comparar(&self, outro: &Parcel) -> i32 {
        i32::from(self.dados() != outro.dados())
    }

    pub fn comparar_trecho(
        &self,
        deslocamento: usize,
        outro: &Parcel,
        deslocamento_do_outro: usize,
        comprimento: usize,
    ) -> Result<bool, i32> {
        let a = self
            .dados()
            .get(deslocamento..deslocamento + comprimento)
            .ok_or(VALOR_INVALIDO)?;
        let b = outro
            .dados()
            .get(deslocamento_do_outro..deslocamento_do_outro + comprimento)
            .ok_or(VALOR_INVALIDO)?;
        Ok(a == b)
    }

    fn tem_no_trecho(
        &self,
        deslocamento: usize,
        comprimento: usize,
        descritor: bool,
    ) -> Result<bool, i32> {
        let fim = deslocamento
            .checked_add(comprimento)
            .ok_or(VALOR_INVALIDO)?;
        if fim > self.tamanho {
            return Err(VALOR_INVALIDO);
        }
        Ok(self.objetos.iter().any(|(d, o)| {
            *d >= deslocamento
                && d + TAMANHO_DO_OBJETO <= fim
                && matches!(o, Objeto::Descritor(_)) == descritor
        }))
    }

    pub fn tem_descritores(&self) -> bool {
        self.objetos
            .iter()
            .any(|(_, o)| matches!(o, Objeto::Descritor(_)))
    }

    pub fn tem_descritores_no_trecho(
        &self,
        deslocamento: usize,
        comprimento: usize,
    ) -> Result<bool, i32> {
        self.tem_no_trecho(deslocamento, comprimento, true)
    }

    pub fn tem_binders(&self) -> bool {
        self.objetos
            .iter()
            .any(|(_, o)| matches!(o, Objeto::Binder(_)))
    }

    pub fn tem_binders_no_trecho(
        &self,
        deslocamento: usize,
        comprimento: usize,
    ) -> Result<bool, i32> {
        self.tem_no_trecho(deslocamento, comprimento, false)
    }

    /// Permite ou proíbe descritores; devolve a permissão anterior (`pushAllowFds`).
    pub fn empilhar_permissao_de_descritores(&mut self, permitir: bool) -> bool {
        let anterior = self.permite_descritores;
        if !permitir {
            self.permite_descritores = false;
        }
        anterior
    }

    pub fn restaurar_permissao_de_descritores(&mut self, anterior: bool) {
        self.permite_descritores = anterior;
    }

    /// Os dados passam a ser zerados ao serem liberados ou realocados.
    pub fn marcar_sensivel(&mut self) {
        self.sensivel = true;
    }
}

impl Drop for Parcel {
    fn drop(&mut self) {
        self.liberar_dados();
    }
}

/// Quantos `Parcel` têm dados alocados e quantos bytes somam (`getGlobalAllocCount` e
/// `getGlobalAllocSize`).
pub fn alocacoes_globais() -> (u64, u64) {
    (
        ALOCACOES.load(Ordering::Relaxed),
        BYTES_ALOCADOS.load(Ordering::Relaxed),
    )
}

#[cfg(test)]
mod testes;
