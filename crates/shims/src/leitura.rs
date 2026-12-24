// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O motor da família `scanf`, sobre a `va_list` do Android. Aceita o que o bionic do Android 16
//! aceita: `%m` (aloca o texto), `%w32d` e semelhantes, `%b`, conjuntos com faixas, `%lc` e `%ls` em
//! UTF-8, e `%Lf` com o `long double` de 128 bits.

use std::ffi::c_void;

use host::sistema::fluxos::{self, Fluxo};
use host::sistema::memoria;

use crate::decimal::{DOUBLE, FLOAT, LONG_DOUBLE};
use crate::largos::{self, Decodificado, Estado};
use crate::numeros;
use crate::registro;
use crate::unidade::eh_espaco;
use crate::variadicas::{RealLongo, VaList};

/// De onde os bytes vêm.
pub trait Entrada {
    fn ler(&mut self) -> Option<u8>;
    /// Devolve o último byte lido.
    fn devolver(&mut self, byte: u8);
}

pub struct DoTexto<'a> {
    texto: &'a [u8],
    posicao: usize,
}

impl DoTexto<'_> {
    pub fn novo(texto: &[u8]) -> DoTexto<'_> {
        DoTexto { texto, posicao: 0 }
    }
}

impl Entrada for DoTexto<'_> {
    fn ler(&mut self) -> Option<u8> {
        let byte = self.texto.get(self.posicao).copied()?;
        self.posicao += 1;
        Some(byte)
    }

    fn devolver(&mut self, _byte: u8) {
        self.posicao -= 1;
    }
}

pub struct DoFluxo(Fluxo);

impl DoFluxo {
    /// # Safety
    /// O fluxo fica aberto enquanto a entrada viver.
    pub unsafe fn novo(fluxo: Fluxo) -> DoFluxo {
        DoFluxo(fluxo)
    }
}

impl Entrada for DoFluxo {
    fn ler(&mut self) -> Option<u8> {
        // SAFETY: o fluxo está aberto, pelo contrato de `novo`.
        unsafe { fluxos::ler_byte(self.0) }
    }

    fn devolver(&mut self, byte: u8) {
        // SAFETY: como acima. O hospedeiro aceita devolver tudo o que foi lido.
        unsafe { fluxos::devolver_byte(byte, self.0) };
    }
}

/// A entrada com a conta do que foi consumido.
struct Contada<'a> {
    entrada: &'a mut dyn Entrada,
    lidos: usize,
}

impl Contada<'_> {
    fn ler(&mut self) -> Option<u8> {
        let byte = self.entrada.ler()?;
        self.lidos += 1;
        Some(byte)
    }

    fn devolver(&mut self, byte: u8) {
        self.entrada.devolver(byte);
        self.lidos -= 1;
    }

    /// Lê o próximo byte se ele servir.
    fn aceitar(&mut self, serve: impl FnOnce(u8) -> bool) -> Option<u8> {
        let byte = self.ler()?;
        if serve(byte) {
            return Some(byte);
        }
        self.devolver(byte);
        None
    }

    fn pular_espaco(&mut self) {
        while self.aceitar(eh_espaco).is_some() {}
    }

    fn acabou(&mut self) -> bool {
        match self.ler() {
            Some(byte) => {
                self.devolver(byte);
                false
            }
            None => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tamanho {
    Byte,
    Curto,
    Inteiro,
    Longo,
    RealLongo,
}

/// Uma conversão do formato.
struct Diretiva {
    descarta: bool,
    aloca: bool,
    largura: usize,
    tamanho: Tamanho,
    conversao: u8,
}

struct Formato<'a> {
    texto: &'a [u8],
    posicao: usize,
}

impl Formato<'_> {
    fn proximo(&mut self) -> Option<u8> {
        let byte = self.texto.get(self.posicao).copied()?;
        self.posicao += 1;
        Some(byte)
    }

    fn aceitar(&mut self, byte: u8) -> bool {
        let aceita = self.texto.get(self.posicao) == Some(&byte);
        self.posicao += usize::from(aceita);
        aceita
    }

    fn numero(&mut self) -> usize {
        let mut valor = 0usize;
        while let Some(digito @ b'0'..=b'9') = self.texto.get(self.posicao) {
            valor = valor
                .saturating_mul(10)
                .saturating_add(usize::from(digito - b'0'));
            self.posicao += 1;
        }
        valor
    }

    fn diretiva(&mut self) -> Option<Diretiva> {
        let mut diretiva = Diretiva {
            descarta: false,
            aloca: false,
            largura: 0,
            tamanho: Tamanho::Inteiro,
            conversao: 0,
        };
        loop {
            let byte = self.proximo()?;
            match byte {
                b'*' => diretiva.descarta = true,
                b'm' => diretiva.aloca = true,
                b'0'..=b'9' => {
                    self.posicao -= 1;
                    diretiva.largura = self.numero();
                }
                b'h' if self.aceitar(b'h') => diretiva.tamanho = Tamanho::Byte,
                b'h' => diretiva.tamanho = Tamanho::Curto,
                b'l' | b'j' | b'q' | b't' | b'z' => diretiva.tamanho = Tamanho::Longo,
                b'L' => diretiva.tamanho = Tamanho::RealLongo,
                b'w' => {
                    let rapido = self.aceitar(b'f');
                    diretiva.tamanho = match (self.numero(), rapido) {
                        (8, _) => Tamanho::Byte,
                        (16, false) => Tamanho::Curto,
                        (32, false) => Tamanho::Inteiro,
                        (16 | 32 | 64, _) => Tamanho::Longo,
                        (numero, _) => registro::fatal(format!(
                            "%w{}{numero} is unsupported",
                            if rapido { "f" } else { "" }
                        )),
                    };
                }
                b'D' | b'O' => {
                    diretiva.tamanho = Tamanho::Longo;
                    diretiva.conversao = byte.to_ascii_lowercase();
                    return Some(diretiva);
                }
                _ => {
                    diretiva.conversao = byte;
                    return Some(diretiva);
                }
            }
        }
    }

    /// Os bytes de um conjunto, depois do `[`.
    fn conjunto(&mut self) -> [bool; 256] {
        let nega = self.aceitar(b'^');
        let mut conjunto = [nega; 256];
        let Some(mut anterior) = self.proximo() else {
            return conjunto;
        };
        loop {
            conjunto[usize::from(anterior)] = !nega;
            match self.proximo() {
                None | Some(b']') => return conjunto,
                Some(b'-') => match self.texto.get(self.posicao) {
                    // Uma faixa que desce, ou o `-` antes do `]`, é o próprio caractere.
                    Some(&fim) if fim != b']' && fim >= anterior => {
                        self.posicao += 1;
                        for byte in anterior..=fim {
                            conjunto[usize::from(byte)] = !nega;
                        }
                        anterior = fim;
                    }
                    _ => anterior = b'-',
                },
                Some(byte) => anterior = byte,
            }
        }
    }
}

/// Por que a leitura parou.
enum Parada {
    /// A entrada acabou ou é inválida: -1 se nada foi atribuído.
    FimDaEntrada,
    NaoCasou,
}

/// Lê a entrada pelo formato e devolve quantos valores atribuiu, ou -1 se a entrada acabou antes do
/// primeiro.
///
/// # Safety
/// `lista` tem um ponteiro gravável, do tipo certo, para cada conversão que atribui.
pub unsafe fn ler(entrada: &mut dyn Entrada, formato: &[u8], lista: &mut VaList) -> i32 {
    let mut entrada = Contada { entrada, lidos: 0 };
    let mut formato = Formato {
        texto: formato,
        posicao: 0,
    };
    let mut atribuidos = 0;
    while let Some(byte) = formato.proximo() {
        if eh_espaco(byte) {
            entrada.pular_espaco();
            continue;
        }
        let diretiva = if byte == b'%' {
            match formato.diretiva() {
                Some(diretiva) if diretiva.conversao != b'%' => diretiva,
                Some(_) => {
                    if entrada.acabou() {
                        return se_nada(atribuidos);
                    }
                    if entrada.aceitar(|b| b == b'%').is_none() {
                        return atribuidos;
                    }
                    continue;
                }
                None => return se_nada(0),
            }
        } else {
            if entrada.acabou() {
                return se_nada(atribuidos);
            }
            if entrada.aceitar(|b| b == byte).is_none() {
                return atribuidos;
            }
            continue;
        };
        // SAFETY: a diretiva é a próxima do formato, e a lista segue o formato.
        match unsafe { converter(&mut entrada, &mut formato, &diretiva, lista) } {
            Ok(atribuiu) => atribuidos += i32::from(atribuiu),
            Err(Parada::FimDaEntrada) => return se_nada(atribuidos),
            Err(Parada::NaoCasou) => return atribuidos,
        }
    }
    atribuidos
}

fn se_nada(atribuidos: i32) -> i32 {
    if atribuidos == 0 { -1 } else { atribuidos }
}

/// Grava um inteiro no tamanho que a diretiva pede.
///
/// # Safety
/// O próximo argumento da lista é um ponteiro gravável para um inteiro desse tamanho.
unsafe fn gravar_inteiro(lista: &mut VaList, tamanho: Tamanho, valor: u64) {
    // SAFETY: pelo contrato da função.
    unsafe {
        let destino = lista.proximo::<*mut c_void>();
        match tamanho {
            Tamanho::Byte => destino.cast::<u8>().write(valor as u8),
            Tamanho::Curto => destino.cast::<u16>().write(valor as u16),
            Tamanho::Inteiro => destino.cast::<u32>().write(valor as u32),
            Tamanho::Longo | Tamanho::RealLongo => destino.cast::<u64>().write(valor),
        }
    }
}

/// Faz uma conversão e diz se ela atribuiu um valor.
///
/// # Safety
/// A lista tem o ponteiro que a diretiva pede.
unsafe fn converter(
    entrada: &mut Contada,
    formato: &mut Formato,
    diretiva: &Diretiva,
    lista: &mut VaList,
) -> Result<bool, Parada> {
    let texto = matches!(diretiva.conversao, b'c' | b's' | b'[');
    if diretiva.aloca && !texto {
        registro::fatal("FORTIFY: scanf 'm' only works with %c/%s/%[");
    }
    if diretiva.aloca && diretiva.descarta {
        registro::fatal("FORTIFY: scanf 'm' makes no sense with '*'");
    }
    if diretiva.conversao == b'n' {
        if !diretiva.descarta {
            // SAFETY: pelo contrato da função.
            unsafe { gravar_inteiro(lista, diretiva.tamanho, entrada.lidos as u64) };
        }
        return Ok(false);
    }
    let conjunto = (diretiva.conversao == b'[').then(|| formato.conjunto());
    if entrada.acabou() {
        return Err(Parada::FimDaEntrada);
    }
    if !matches!(diretiva.conversao, b'c' | b'[') {
        entrada.pular_espaco();
        if entrada.acabou() {
            return Err(Parada::FimDaEntrada);
        }
    }
    if texto {
        // SAFETY: pelo contrato da função.
        return unsafe { converter_texto(entrada, diretiva, conjunto.as_ref(), lista) };
    }
    let largura = match diretiva.largura {
        0 => MAIOR_NUMERO,
        largura => largura.min(MAIOR_NUMERO),
    };
    if matches!(
        diretiva.conversao.to_ascii_lowercase(),
        b'a' | b'e' | b'f' | b'g'
    ) {
        let numero = ler_real(entrada, largura).ok_or(Parada::NaoCasou)?;
        if diretiva.descarta {
            return Ok(false);
        }
        // SAFETY: o argumento é um ponteiro para o real do tamanho pedido.
        unsafe {
            let destino = lista.proximo::<*mut c_void>();
            match diretiva.tamanho {
                Tamanho::RealLongo => {
                    let bits = numeros::real(&numero, LONG_DOUBLE).valor;
                    destino.cast::<RealLongo>().write(RealLongo(bits));
                }
                Tamanho::Longo => destino
                    .cast::<u64>()
                    .write(numeros::real(&numero, DOUBLE).valor as u64),
                _ => destino
                    .cast::<u32>()
                    .write(numeros::real(&numero, FLOAT).valor as u32),
            }
        }
        return Ok(true);
    }
    let (base, sem_sinal) = match diretiva.conversao {
        b'b' => (2, false),
        b'i' => (0, false),
        b'o' => (8, true),
        b'u' => (10, true),
        b'x' | b'X' | b'p' => (16, true),
        _ => (10, false),
    };
    let numero = ler_inteiro(entrada, largura, base).ok_or(Parada::NaoCasou)?;
    if diretiva.descarta {
        return Ok(false);
    }
    let valor = if sem_sinal {
        numeros::sem_sinal(&numero, base).valor
    } else {
        numeros::com_sinal(&numero, base).valor as u64
    };
    let tamanho = match diretiva.conversao {
        b'p' => Tamanho::Longo,
        // Conversão desconhecida em maiúscula é um `long`, por compatibilidade.
        c if c.is_ascii_uppercase() && c != b'X' => Tamanho::Longo,
        _ => diretiva.tamanho,
    };
    // SAFETY: pelo contrato da função.
    unsafe { gravar_inteiro(lista, tamanho, valor) };
    Ok(true)
}

/// O maior número que uma conversão lê, como no bionic.
const MAIOR_NUMERO: usize = 512;

/// Os bytes de um inteiro, com o sinal e o prefixo; `None` se não há dígito, com o sinal devolvido.
fn ler_inteiro(entrada: &mut Contada, largura: usize, base: i32) -> Option<Vec<u8>> {
    let mut numero = Vec::new();
    let mut base = base as u32;
    let aceitar = |entrada: &mut Contada, numero: &mut Vec<u8>, serve: &dyn Fn(u8) -> bool| {
        if numero.len() >= largura {
            return false;
        }
        let aceito = entrada.aceitar(serve);
        numero.extend(aceito);
        aceito.is_some()
    };
    let tem_sinal = aceitar(entrada, &mut numero, &|b| b == b'+' || b == b'-');
    if aceitar(entrada, &mut numero, &|b| b == b'0') {
        let letras: &[(u8, u32)] = match base {
            0 => &[(b'x', 16), (b'b', 2)],
            16 => &[(b'x', 16)],
            2 => &[(b'b', 2)],
            _ => &[],
        };
        let prefixo = letras.iter().find(|(letra, _)| {
            aceitar(entrada, &mut numero, &|b| b.to_ascii_lowercase() == *letra)
        });
        if let Some((_, da_letra)) = prefixo {
            base = *da_letra;
            let eh_digito = |b: u8| (b as char).is_digit(base);
            if !aceitar(entrada, &mut numero, &eh_digito) {
                // Só o prefixo: o número é o 0 antes dele.
                entrada.devolver(numero.pop()?);
                return Some(numero);
            }
        } else if base == 0 {
            base = 8;
        }
    } else if base == 0 {
        base = 10;
    }
    while aceitar(entrada, &mut numero, &|b| (b as char).is_digit(base)) {}
    if numero.len() == usize::from(tem_sinal) {
        if let Some(sinal) = numero.pop() {
            entrada.devolver(sinal);
        }
        return None;
    }
    Some(numero)
}

/// Os bytes de um real, o maior começo da entrada que é um; o resto é devolvido.
fn ler_real(entrada: &mut Contada, largura: usize) -> Option<Vec<u8>> {
    let mut lidos = Vec::new();
    // Junta o que pode ser parte de um real e deixa a leitura de números dizer até onde ele vai.
    while lidos.len() < largura {
        let continua = |b: u8| {
            let mut candidato = lidos.clone();
            candidato.push(b);
            pode_ser_real(&candidato)
        };
        match entrada.aceitar(continua) {
            Some(byte) => lidos.push(byte),
            None => break,
        }
    }
    let usados = numeros::real(&lidos, DOUBLE).consumido;
    while lidos.len() > usados {
        entrada.devolver(lidos.pop()?);
    }
    (usados > 0).then_some(lidos)
}

/// Se o texto é o começo de algum número real.
fn pode_ser_real(texto: &[u8]) -> bool {
    let sem_sinal = texto
        .strip_prefix(b"-")
        .or_else(|| texto.strip_prefix(b"+"))
        .unwrap_or(texto);
    let minusculas = sem_sinal.to_ascii_lowercase();
    if b"infinity".starts_with(&minusculas) {
        return true;
    }
    if b"nan(".starts_with(&minusculas) {
        return true;
    }
    if let Some(dentro) = minusculas.strip_prefix(b"nan(") {
        let nome = dentro.strip_suffix(b")").unwrap_or(dentro);
        return nome.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    }
    let (corpo, hexadecimal) = match minusculas.strip_prefix(b"0x") {
        Some(corpo) => (corpo, true),
        None => (minusculas.as_slice(), false),
    };
    let marca = if hexadecimal { b'p' } else { b'e' };
    let (mantissa, expoente) = match corpo.iter().position(|b| *b == marca) {
        Some(fim) => (&corpo[..fim], Some(&corpo[fim + 1..])),
        None => (corpo, None),
    };
    let eh_digito = |b: &u8| {
        if hexadecimal {
            b.is_ascii_hexdigit()
        } else {
            b.is_ascii_digit()
        }
    };
    let pontos = mantissa.iter().filter(|b| **b == b'.').count();
    if pontos > 1 || !mantissa.iter().all(|b| *b == b'.' || eh_digito(b)) {
        return false;
    }
    expoente.is_none_or(|expoente| {
        let digitos = expoente
            .strip_prefix(b"-")
            .or_else(|| expoente.strip_prefix(b"+"))
            .unwrap_or(expoente);
        mantissa.iter().any(eh_digito) && digitos.iter().all(u8::is_ascii_digit)
    })
}

/// # Safety
/// A lista tem o ponteiro que a diretiva pede: o bloco que recebe o texto, ou com `%m`, onde gravar
/// o endereço do bloco alocado.
unsafe fn converter_texto(
    entrada: &mut Contada,
    diretiva: &Diretiva,
    conjunto: Option<&[bool; 256]>,
    lista: &mut VaList,
) -> Result<bool, Parada> {
    let um_so = diretiva.conversao == b'c';
    let largura = match diretiva.largura {
        0 if um_so => 1,
        0 => usize::MAX,
        largura => largura,
    };
    let serve = |byte: u8| match conjunto {
        Some(conjunto) => conjunto[usize::from(byte)],
        None => um_so || !eh_espaco(byte),
    };
    if diretiva.tamanho == Tamanho::Longo {
        let mut texto: Vec<u32> = Vec::new();
        while texto.len() < largura {
            match ler_largo(entrada)? {
                None => break,
                Some((caractere, bytes)) => {
                    // Fora do ASCII, um conjunto aceita qualquer caractere, e o espaço do Unicode
                    // termina uma palavra.
                    let aceita = match u8::try_from(caractere) {
                        Ok(byte) if byte.is_ascii() => serve(byte),
                        _ if conjunto.is_none() && !um_so => {
                            char::from_u32(caractere).is_none_or(|c| !c.is_whitespace())
                        }
                        _ => true,
                    };
                    if !aceita {
                        for byte in bytes.iter().rev() {
                            entrada.devolver(*byte);
                        }
                        break;
                    }
                    texto.push(caractere);
                }
            }
        }
        if conjunto.is_some() && texto.is_empty() {
            return Err(Parada::NaoCasou);
        }
        // SAFETY: pelo contrato da função.
        return unsafe { entregar(texto, !um_so, diretiva, lista) };
    }
    let mut texto: Vec<u8> = Vec::new();
    while texto.len() < largura {
        match entrada.aceitar(serve) {
            Some(byte) => texto.push(byte),
            None => break,
        }
    }
    if conjunto.is_some() && texto.is_empty() {
        return Err(Parada::NaoCasou);
    }
    // SAFETY: pelo contrato da função.
    unsafe { entregar(texto, !um_so, diretiva, lista) }
}

/// Um caractere UTF-8 da entrada e os bytes dele, ou `None` no fim.
fn ler_largo(entrada: &mut Contada) -> Result<Option<(u32, Vec<u8>)>, Parada> {
    let mut estado = Estado::default();
    let mut bytes = Vec::with_capacity(4);
    loop {
        let Some(byte) = entrada.ler() else {
            return if bytes.is_empty() {
                Ok(None)
            } else {
                Err(Parada::FimDaEntrada)
            };
        };
        bytes.push(byte);
        // SAFETY: lê só o byte da variável local.
        match unsafe { largos::decodificar(&byte, 1, &mut estado) } {
            Decodificado::Caractere(caractere, _) => return Ok(Some((caractere, bytes))),
            Decodificado::Incompleto => {}
            Decodificado::Invalido => return Err(Parada::FimDaEntrada),
        }
    }
}

/// Grava o texto no bloco de quem chamou ou num alocado, com o NUL se `termina`.
///
/// # Safety
/// Como [`converter_texto`].
unsafe fn entregar<U: crate::unidade::Unidade>(
    mut texto: Vec<U>,
    termina: bool,
    diretiva: &Diretiva,
    lista: &mut VaList,
) -> Result<bool, Parada> {
    if diretiva.descarta {
        return Ok(false);
    }
    if termina {
        texto.push(U::de_ascii(0));
    }
    // SAFETY: o argumento é o bloco que recebe o texto ou o lugar do endereço dele, pelo contrato; o
    // bloco alocado tem o tamanho do texto.
    unsafe {
        let destino = if diretiva.aloca {
            let bloco = memoria::alocar(size_of_val(texto.as_slice()).max(1)).cast::<U>();
            if bloco.is_null() {
                return Err(Parada::FimDaEntrada);
            }
            lista.proximo::<*mut *mut U>().write(bloco);
            bloco
        } else {
            lista.proximo::<*mut U>()
        };
        std::ptr::copy_nonoverlapping(texto.as_ptr(), destino, texto.len());
    }
    Ok(true)
}

#[cfg(test)]
mod testes;
