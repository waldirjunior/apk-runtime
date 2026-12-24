// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O motor da família `printf`, para `char` e `wchar_t`, sobre a `va_list` do Android.
//!
//! Aceita o que o bionic do Android 16 aceita: posições (`%2$s`), `*` com posição, os tamanhos `hh`
//! a `L` e `w8` a `wf64`, `%b`, `%m`, e as conversões antigas `%D`, `%O`, `%U`, `%C` e `%S`. O
//! `long double` tem 128 bits. O `%n` encerra o processo, como no Android.

use crate::decimal::{Classe, Decimal, Partes};
use crate::errno::{self, EILSEQ, EOVERFLOW};
use std::borrow::Cow;

use crate::largos;
use crate::registro;
use crate::textos;
use crate::unidade::{Unidade, ate_o_nul, ate_o_nul_ou};
use crate::variadicas::{RealLongo, VaList};

/// Para onde o texto formatado vai.
pub trait Destino<U> {
    fn escrever(&mut self, unidades: &[U]);
}

impl<U: Copy> Destino<U> for Vec<U> {
    fn escrever(&mut self, unidades: &[U]) {
        self.extend_from_slice(unidades);
    }
}

/// Um bloco de quem chamou, em que o que não cabe é descartado.
pub struct Bloco<U> {
    base: *mut U,
    capacidade: usize,
    escritas: usize,
}

impl<U: Unidade> Bloco<U> {
    /// # Safety
    /// `base` é gravável por `capacidade` unidades enquanto o bloco viver; pode ser nula se a
    /// capacidade for 0.
    pub unsafe fn novo(base: *mut U, capacidade: usize) -> Bloco<U> {
        Bloco {
            base,
            capacidade,
            escritas: 0,
        }
    }

    /// Termina o texto em NUL, no fim dele ou do bloco.
    pub fn terminar(self) {
        if self.capacidade > 0 {
            // SAFETY: a posição está dentro do bloco.
            unsafe {
                *self.base.add(self.escritas.min(self.capacidade - 1)) = U::de_ascii(0);
            }
        }
    }
}

impl<U: Unidade> Destino<U> for Bloco<U> {
    fn escrever(&mut self, unidades: &[U]) {
        let cabem = unidades
            .len()
            .min(self.capacidade.saturating_sub(self.escritas));
        if cabem > 0 {
            // SAFETY: cabem a partir de `escritas`, pelo mínimo acima.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    unidades.as_ptr(),
                    self.base.add(self.escritas),
                    cabem,
                );
            }
        }
        self.escritas += unidades.len();
    }
}

/// Largura ou precisão.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Medida {
    Ausente,
    Fixa(i64),
    /// Um argumento `int`, o próximo ou o da posição.
    Argumento(Option<usize>),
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
#[derive(Clone, Copy, Debug)]
struct Diretiva {
    posicao: Option<usize>,
    a_esquerda: bool,
    sinal: Option<u8>,
    alternativa: bool,
    com_zeros: bool,
    largura: Medida,
    precisao: Medida,
    tamanho: Tamanho,
    conversao: u32,
}

/// Lê o formato, unidade a unidade.
struct Leitor<'a, U> {
    formato: &'a [U],
    posicao: usize,
}

impl<U: Unidade> Leitor<'_, U> {
    fn atual(&self) -> Option<u8> {
        self.formato.get(self.posicao)?.ascii()
    }

    fn aceitar(&mut self, byte: u8) -> bool {
        let aceita = self.atual() == Some(byte);
        self.posicao += usize::from(aceita);
        aceita
    }

    fn numero(&mut self) -> Option<i64> {
        let inicio = self.posicao;
        let mut valor = 0i64;
        while let Some(digito @ b'0'..=b'9') = self.atual() {
            valor = (valor * 10 + i64::from(digito - b'0')).min(i64::from(i32::MAX) + 1);
            self.posicao += 1;
        }
        (self.posicao > inicio).then_some(valor)
    }

    /// Um número seguido de `$`, ou nada lido.
    fn posicao_de_argumento(&mut self) -> Option<usize> {
        let inicio = self.posicao;
        if let Some(numero @ 1..) = self.numero()
            && self.aceitar(b'$')
        {
            return Some(numero as usize);
        }
        self.posicao = inicio;
        None
    }

    fn medida(&mut self) -> Medida {
        if self.aceitar(b'*') {
            return Medida::Argumento(self.posicao_de_argumento());
        }
        self.numero().map_or(Medida::Ausente, Medida::Fixa)
    }

    /// A diretiva depois do `%`; `None` se o formato acaba no meio dela.
    fn diretiva(&mut self) -> Option<Diretiva> {
        let mut diretiva = Diretiva {
            posicao: self.posicao_de_argumento(),
            a_esquerda: false,
            sinal: None,
            alternativa: false,
            com_zeros: false,
            largura: Medida::Ausente,
            precisao: Medida::Ausente,
            tamanho: Tamanho::Inteiro,
            conversao: 0,
        };
        loop {
            match self.atual() {
                Some(b'-') => diretiva.a_esquerda = true,
                Some(b'+') => diretiva.sinal = Some(b'+'),
                Some(b' ') => {
                    diretiva.sinal.get_or_insert(b' ');
                }
                Some(b'#') => diretiva.alternativa = true,
                Some(b'0') => diretiva.com_zeros = true,
                Some(b'\'') => {}
                _ => break,
            }
            self.posicao += 1;
        }
        diretiva.largura = self.medida();
        if self.aceitar(b'.') {
            diretiva.precisao = match self.medida() {
                Medida::Ausente => Medida::Fixa(0),
                medida => medida,
            };
        }
        diretiva.tamanho = self.tamanho();
        diretiva.conversao = self.formato.get(self.posicao)?.valor();
        self.posicao += 1;
        Some(diretiva)
    }

    fn tamanho(&mut self) -> Tamanho {
        let mut tamanho = Tamanho::Inteiro;
        loop {
            tamanho = match self.atual() {
                Some(b'h') if tamanho == Tamanho::Curto => Tamanho::Byte,
                Some(b'h') => Tamanho::Curto,
                Some(b'l' | b'j' | b'z' | b't' | b'q') => Tamanho::Longo,
                Some(b'L') => Tamanho::RealLongo,
                Some(b'w') => {
                    self.posicao += 1;
                    let rapido = self.aceitar(b'f');
                    match (self.numero(), rapido) {
                        (Some(8), _) => return Tamanho::Byte,
                        (Some(16), false) => return Tamanho::Curto,
                        (Some(32), false) => return Tamanho::Inteiro,
                        (Some(16 | 32 | 64), _) => return Tamanho::Longo,
                        (numero, _) => registro::fatal(format!(
                            "%w{}{} is unsupported",
                            if rapido { "f" } else { "" },
                            numero.unwrap_or(0)
                        )),
                    }
                }
                _ => return tamanho,
            };
            self.posicao += 1;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tipo {
    Inteiro,
    Longo,
    Real,
    RealLongo,
}

impl Diretiva {
    /// A letra da conversão e se o argumento é longo, com as conversões antigas já trocadas.
    fn letra(&self) -> (Option<u8>, bool) {
        let longo = self.tamanho == Tamanho::Longo;
        let letra = u8::try_from(self.conversao).ok();
        match letra {
            Some(b'D') => (Some(b'd'), true),
            Some(b'O') => (Some(b'o'), true),
            Some(b'U') => (Some(b'u'), true),
            Some(b'C') => (Some(b'c'), true),
            Some(b'S') => (Some(b's'), true),
            _ => (letra, longo),
        }
    }

    fn tipo(&self) -> Option<Tipo> {
        let (letra, longo) = self.letra();
        match letra? {
            b'd' | b'i' | b'o' | b'u' | b'x' | b'X' | b'b' | b'B' => {
                Some(if longo { Tipo::Longo } else { Tipo::Inteiro })
            }
            b'c' => Some(Tipo::Inteiro),
            b's' | b'p' => Some(Tipo::Longo),
            b'a' | b'A' | b'e' | b'E' | b'f' | b'F' | b'g' | b'G' => {
                Some(if self.tamanho == Tamanho::RealLongo {
                    Tipo::RealLongo
                } else {
                    Tipo::Real
                })
            }
            _ => None,
        }
    }
}

/// Os argumentos, na ordem ou por posição. Com posição, todos são lidos antes, pelos tipos que o
/// formato diz.
struct Argumentos<'a> {
    lista: &'a mut VaList,
    por_posicao: Option<Vec<u128>>,
    proximo: usize,
}

impl Argumentos<'_> {
    /// # Safety
    /// O próximo argumento da lista existe e tem o tipo.
    unsafe fn ler_da_lista(lista: &mut VaList, tipo: Tipo) -> u128 {
        // SAFETY: pelo contrato da função.
        unsafe {
            match tipo {
                Tipo::Inteiro => u128::from(lista.proximo::<u32>()),
                Tipo::Longo => u128::from(lista.proximo::<u64>()),
                Tipo::Real => u128::from(lista.proximo::<f64>().to_bits()),
                Tipo::RealLongo => lista.proximo::<RealLongo>().0,
            }
        }
    }

    /// # Safety
    /// A lista tem os argumentos que o formato diz, e nenhum foi lido.
    unsafe fn ler_todos<U: Unidade>(&mut self, formato: &[U]) {
        let mut tipos: Vec<Option<Tipo>> = Vec::new();
        let mut proximo = 0;
        let mut anotar = |posicao: Option<usize>, tipo: Tipo| {
            let indice = posicao.map_or(proximo, |p| p - 1);
            proximo = indice + 1;
            if indice >= tipos.len() {
                tipos.resize(indice + 1, None);
            }
            tipos[indice] = Some(tipo);
        };
        let mut leitor = Leitor {
            formato,
            posicao: 0,
        };
        while leitor.posicao < formato.len() {
            if !leitor.aceitar(b'%') {
                leitor.posicao += 1;
                continue;
            }
            let Some(diretiva) = leitor.diretiva() else {
                break;
            };
            for medida in [diretiva.largura, diretiva.precisao] {
                if let Medida::Argumento(posicao) = medida {
                    anotar(posicao, Tipo::Inteiro);
                }
            }
            if let Some(tipo) = diretiva.tipo() {
                anotar(diretiva.posicao, tipo);
            }
        }
        // A posição que o formato pula conta como int, como no bionic.
        self.por_posicao = Some(
            tipos
                .into_iter()
                // SAFETY: os argumentos existem com estes tipos, pelo contrato da função.
                .map(|tipo| unsafe {
                    Self::ler_da_lista(self.lista, tipo.unwrap_or(Tipo::Inteiro))
                })
                .collect(),
        );
    }

    /// # Safety
    /// O argumento existe e tem o tipo.
    unsafe fn obter(&mut self, posicao: Option<usize>, tipo: Tipo) -> u128 {
        let indice = posicao.map_or(self.proximo, |p| p - 1);
        self.proximo = indice + 1;
        match &self.por_posicao {
            Some(valores) => valores[indice],
            // SAFETY: pelo contrato da função.
            None => unsafe { Self::ler_da_lista(self.lista, tipo) },
        }
    }
}

/// A saída com a contagem do que foi escrito.
struct Saida<'a, U> {
    destino: &'a mut dyn Destino<U>,
    escritas: usize,
}

impl<U: Unidade> Saida<'_, U> {
    fn escrever(&mut self, unidades: &[U]) {
        self.destino.escrever(unidades);
        self.escritas += unidades.len();
    }

    fn ascii(&mut self, texto: &[u8]) {
        let mut pedaco = [U::de_ascii(0); 64];
        for parte in texto.chunks(pedaco.len()) {
            for (unidade, byte) in pedaco.iter_mut().zip(parte) {
                *unidade = U::de_ascii(*byte);
            }
            self.escrever(&pedaco[..parte.len()]);
        }
    }

    fn repetir(&mut self, byte: u8, mut vezes: usize) {
        let pedaco = [U::de_ascii(byte); 64];
        while vezes > 0 {
            let agora = vezes.min(pedaco.len());
            self.escrever(&pedaco[..agora]);
            vezes -= agora;
        }
    }
}

/// Um número já convertido: sinal ou prefixo, zeros que a precisão pede, dígitos.
struct Numero {
    prefixo: Vec<u8>,
    zeros: usize,
    corpo: Vec<u8>,
    aceita_zeros_a_esquerda: bool,
}

/// Formata e devolve quantas unidades o texto tem, sem o NUL.
///
/// # Safety
/// `formato` termina em NUL, e `lista` tem os argumentos que ele diz.
pub unsafe fn formatar<U: Saivel>(
    destino: &mut dyn Destino<U>,
    formato: *const U,
    lista: *mut VaList,
) -> Result<i32, i32> {
    let errno_de_quem_chama = errno::atual();
    // SAFETY: pelo contrato da função.
    let (formato, lista) = unsafe { (ate_o_nul(formato), &mut *lista) };
    let mut argumentos = Argumentos {
        lista,
        por_posicao: None,
        proximo: 0,
    };
    if formato.iter().any(|u| u.ascii() == Some(b'$')) {
        // SAFETY: a lista ainda não foi lida.
        unsafe { argumentos.ler_todos(formato) };
    }
    let mut saida = Saida {
        destino,
        escritas: 0,
    };
    let mut leitor = Leitor {
        formato,
        posicao: 0,
    };
    while leitor.posicao < formato.len() {
        let inicio = leitor.posicao;
        while leitor.posicao < formato.len() && leitor.atual() != Some(b'%') {
            leitor.posicao += 1;
        }
        if leitor.posicao > inicio {
            saida.escrever(&formato[inicio..leitor.posicao]);
        }
        if !leitor.aceitar(b'%') {
            break;
        }
        let Some(diretiva) = leitor.diretiva() else {
            break;
        };
        // SAFETY: a diretiva é a próxima do formato, e os argumentos seguem o formato.
        unsafe { converter(&mut saida, &diretiva, &mut argumentos, errno_de_quem_chama) }?;
        if saida.escritas > i32::MAX as usize {
            return Err(EOVERFLOW);
        }
    }
    Ok(saida.escritas as i32)
}

/// # Safety
/// Os argumentos que a diretiva pede existem.
unsafe fn converter<U: Saivel>(
    saida: &mut Saida<U>,
    diretiva: &Diretiva,
    argumentos: &mut Argumentos,
    errno_de_quem_chama: i32,
) -> Result<(), i32> {
    let mut a_esquerda = diretiva.a_esquerda;
    // SAFETY: a largura e a precisão por argumento são `int`, antes do valor.
    let (largura, precisao) = unsafe {
        let mut medir = |medida| match medida {
            Medida::Ausente => None,
            Medida::Fixa(valor) => Some(valor),
            Medida::Argumento(posicao) => Some(i64::from(
                argumentos.obter(posicao, Tipo::Inteiro) as u32 as i32
            )),
        };
        (medir(diretiva.largura), medir(diretiva.precisao))
    };
    let largura = largura.map_or(0, |largura| {
        a_esquerda |= largura < 0;
        largura.unsigned_abs() as usize
    });
    let precisao = precisao.filter(|p| *p >= 0).map(|p| p as usize);
    if largura > i32::MAX as usize || precisao.is_some_and(|p| p > i32::MAX as usize) {
        return Err(EOVERFLOW);
    }
    let (letra, longo) = diretiva.letra();
    let valor = match diretiva.tipo() {
        // SAFETY: pelo contrato da função.
        Some(tipo) => unsafe { argumentos.obter(diretiva.posicao, tipo) },
        None => 0,
    };
    let campo = |saida: &mut Saida<U>, texto: &[U]| {
        let espaco = largura.saturating_sub(texto.len());
        if !a_esquerda {
            saida.repetir(b' ', espaco);
        }
        saida.escrever(texto);
        if a_esquerda {
            saida.repetir(b' ', espaco);
        }
    };
    let numero = match letra {
        Some(b'd' | b'i') => {
            let valor = match diretiva.tamanho {
                Tamanho::Byte => i64::from(valor as i8),
                Tamanho::Curto => i64::from(valor as i16),
                _ if longo => valor as i64,
                _ => i64::from(valor as i32),
            };
            let sinal = if valor < 0 {
                Some(b'-')
            } else {
                diretiva.sinal
            };
            inteiro(valor.unsigned_abs(), 10, false, precisao, sinal.as_slice())
        }
        Some(c @ (b'u' | b'o' | b'x' | b'X' | b'b' | b'B')) => {
            let valor = match diretiva.tamanho {
                Tamanho::Byte => u64::from(valor as u8),
                Tamanho::Curto => u64::from(valor as u16),
                _ if longo => valor as u64,
                _ => u64::from(valor as u32),
            };
            let base = match c {
                b'u' => 10,
                b'o' => 8,
                b'b' | b'B' => 2,
                _ => 16,
            };
            let prefixo: &[u8] = if diretiva.alternativa && valor != 0 && (base == 16 || base == 2)
            {
                &[b'0', c]
            } else {
                &[]
            };
            let mut numero = inteiro(valor, base, c == b'X', precisao, prefixo);
            if base == 8
                && diretiva.alternativa
                && numero.zeros == 0
                && numero.corpo.first() != Some(&b'0')
                && (valor != 0 || precisao != Some(0))
            {
                numero.corpo.insert(0, b'0');
            }
            numero
        }
        Some(b'p') => inteiro(valor as u64, 16, false, precisao, b"0x"),
        Some(c @ (b'a' | b'A' | b'e' | b'E' | b'f' | b'F' | b'g' | b'G')) => {
            let partes = if diretiva.tamanho == Tamanho::RealLongo {
                Partes::from(RealLongo(valor))
            } else {
                Partes::from(f64::from_bits(valor as u64))
            };
            real(partes, c, precisao, diretiva)
        }
        Some(b'c') => {
            let mut unidades = [U::de_ascii(0); 4];
            let quantas = U::de_caractere(valor as u32, longo, &mut unidades).ok_or(EILSEQ)?;
            campo(saida, &unidades[..quantas]);
            return Ok(());
        }
        Some(b's') => {
            // SAFETY: o argumento é um texto terminado em NUL ou com `precisao` unidades, ou nulo.
            let texto = unsafe { U::do_texto(valor as usize, longo, precisao) }?;
            campo(saida, &texto);
            return Ok(());
        }
        Some(b'm') => {
            if diretiva.alternativa {
                match textos::nome_do_erro(errno_de_quem_chama) {
                    Some(nome) => campo(saida, &unidades_de::<U>(nome.as_bytes(), precisao)),
                    None => {
                        let texto = errno_de_quem_chama.to_string();
                        campo(saida, &unidades_de::<U>(texto.as_bytes(), None));
                    }
                }
            } else {
                let texto = textos::texto_do_erro(errno_de_quem_chama);
                campo(saida, &unidades_de::<U>(texto.as_bytes(), precisao));
            }
            return Ok(());
        }
        Some(b'n') => registro::fatal("FORTIFY: %n not allowed on Android"),
        // Conversão desconhecida, e o próprio `%`: a letra, como se fosse `%c`.
        _ => {
            campo(saida, &[U::da_letra(diretiva.conversao)]);
            return Ok(());
        }
    };
    let tamanho = numero.prefixo.len() + numero.zeros + numero.corpo.len();
    let espaco = largura.saturating_sub(tamanho);
    let com_zeros = diretiva.com_zeros && !a_esquerda && numero.aceita_zeros_a_esquerda;
    if !a_esquerda && !com_zeros {
        saida.repetir(b' ', espaco);
    }
    saida.ascii(&numero.prefixo);
    saida.repetir(b'0', numero.zeros + if com_zeros { espaco } else { 0 });
    saida.ascii(&numero.corpo);
    if a_esquerda {
        saida.repetir(b' ', espaco);
    }
    Ok(())
}

fn unidades_de<U: Unidade>(texto: &[u8], precisao: Option<usize>) -> Vec<U> {
    let tamanho = texto.len().min(precisao.unwrap_or(usize::MAX));
    texto[..tamanho].iter().map(|b| U::de_ascii(*b)).collect()
}

fn inteiro(
    mut valor: u64,
    base: u64,
    maiusculas: bool,
    precisao: Option<usize>,
    prefixo: &[u8],
) -> Numero {
    let mut corpo = Vec::with_capacity(20);
    // Zero com precisão zero não tem dígito nenhum.
    if valor != 0 || precisao != Some(0) {
        loop {
            let digito = (valor % base) as u8;
            corpo.push(match digito {
                0..=9 => b'0' + digito,
                _ if maiusculas => b'A' + digito - 10,
                _ => b'a' + digito - 10,
            });
            valor /= base;
            if valor == 0 {
                break;
            }
        }
        corpo.reverse();
    }
    Numero {
        prefixo: prefixo.to_owned(),
        zeros: precisao.unwrap_or(0).saturating_sub(corpo.len()),
        corpo,
        aceita_zeros_a_esquerda: precisao.is_none(),
    }
}

fn real(partes: Partes, letra: u8, precisao: Option<usize>, diretiva: &Diretiva) -> Numero {
    let maiuscula = letra.is_ascii_uppercase();
    let mut prefixo = Vec::new();
    prefixo.extend(if partes.negativo {
        Some(b'-')
    } else {
        diretiva.sinal
    });
    let (significando, expoente) = match partes.classe {
        Classe::Finito {
            significando,
            expoente,
        } => (significando, expoente),
        especial => {
            let texto: &[u8] = match (especial == Classe::Nan, maiuscula) {
                (true, true) => b"NAN",
                (true, false) => b"nan",
                (false, true) => b"INF",
                (false, false) => b"inf",
            };
            return Numero {
                prefixo,
                zeros: 0,
                corpo: texto.to_owned(),
                aceita_zeros_a_esquerda: false,
            };
        }
    };
    let alternativa = diretiva.alternativa;
    let corpo = match letra.to_ascii_lowercase() {
        b'a' => {
            prefixo.extend([b'0', if maiuscula { b'X' } else { b'x' }]);
            let mut corpo = hexadecimal(significando, expoente, precisao, alternativa);
            if maiuscula {
                corpo.make_ascii_uppercase();
            }
            corpo
        }
        b'f' => {
            let decimal = Decimal::exato(significando, expoente);
            fixo(decimal, precisao.unwrap_or(6), alternativa)
        }
        b'e' => {
            let decimal = Decimal::exato(significando, expoente);
            cientifico(decimal, precisao.unwrap_or(6), alternativa, maiuscula)
        }
        _ => {
            let significativos = precisao.unwrap_or(6).max(1);
            let mut decimal = Decimal::exato(significando, expoente);
            decimal.arredondar(significativos as i64);
            let ponto = if decimal.digitos.is_empty() {
                1
            } else {
                decimal.ponto
            };
            // Sem `#`, só os dígitos que sobram depois de cortar os zeros do fim.
            let digitos = if alternativa {
                significativos as i64
            } else {
                decimal.digitos.len() as i64
            };
            if ponto > -4 && i64::from(ponto) <= significativos as i64 {
                let casas = (digitos - i64::from(ponto)).max(0) as usize;
                fixo(decimal, casas, alternativa)
            } else {
                cientifico(decimal, (digitos - 1) as usize, alternativa, maiuscula)
            }
        }
    };
    Numero {
        prefixo,
        zeros: 0,
        corpo,
        aceita_zeros_a_esquerda: true,
    }
}

fn fixo(mut decimal: Decimal, casas: usize, alternativa: bool) -> Vec<u8> {
    decimal.arredondar(i64::from(decimal.ponto) + casas as i64);
    let ponto = decimal.ponto;
    let mut corpo = Vec::new();
    let digito = |posicao: i64| {
        usize::try_from(posicao)
            .ok()
            .and_then(|p| decimal.digitos.get(p))
            .copied()
            .unwrap_or(b'0')
    };
    if ponto <= 0 {
        corpo.push(b'0');
    } else {
        corpo.extend((0..i64::from(ponto)).map(digito));
    }
    if casas > 0 || alternativa {
        corpo.push(b'.');
    }
    corpo.extend((0..casas as i64).map(|casa| digito(i64::from(ponto) + casa)));
    corpo
}

fn cientifico(mut decimal: Decimal, casas: usize, alternativa: bool, maiuscula: bool) -> Vec<u8> {
    decimal.arredondar(casas as i64 + 1);
    let expoente = if decimal.digitos.is_empty() {
        0
    } else {
        decimal.ponto - 1
    };
    let mut digitos = decimal
        .digitos
        .iter()
        .copied()
        .chain(std::iter::repeat(b'0'));
    let mut corpo: Vec<u8> = digitos.by_ref().take(1).collect();
    if casas > 0 || alternativa {
        corpo.push(b'.');
    }
    corpo.extend(digitos.take(casas));
    corpo.push(if maiuscula { b'E' } else { b'e' });
    corpo.extend(format!("{expoente:+03}").bytes());
    corpo
}

/// `1.8p+1`: o dígito antes do ponto é 1, se o valor não é zero nem o arredondamento o muda.
fn hexadecimal(
    significando: u128,
    expoente: i32,
    precisao: Option<usize>,
    alternativa: bool,
) -> Vec<u8> {
    // O 1 da frente vai para o bit 124, e cada dígito são 4 bits abaixo dele.
    const CASAS: usize = 31;
    let (mut bits, expoente) = if significando == 0 {
        (0, 0)
    } else {
        let zeros = significando.leading_zeros();
        (significando << zeros >> 3, expoente + 127 - zeros as i32)
    };
    if let Some(casas) = precisao.filter(|casas| *casas < CASAS) {
        // O arredondamento é o da `dorounding` da gdtoa do Android: no meio, olha só o dígito
        // seguinte, e o que sobe do primeiro dígito fica nele (`0x2.0p+0`).
        let fora = (CASAS - casas) as u32 * 4;
        let digito = bits >> (fora - 4) & 0xF;
        let seguinte = if fora >= 8 {
            bits >> (fora - 8) & 0xF
        } else {
            0
        };
        bits >>= fora;
        bits += u128::from(digito > 8 || digito == 8 && seguinte & 1 == 1);
        bits <<= fora;
    }
    let mut digitos: Vec<u8> = format!("{bits:032x}").into_bytes();
    match precisao {
        Some(casas) => digitos.resize(casas + 1, b'0'),
        None => {
            while digitos.len() > 1 && digitos.last() == Some(&b'0') {
                digitos.pop();
            }
        }
    }
    if digitos.len() > 1 || alternativa {
        digitos.insert(1, b'.');
    }
    digitos.extend(format!("p{expoente:+}").bytes());
    digitos
}

/// O que muda entre o `printf` de `char` e o de `wchar_t`: como `%c` e `%s` viram unidades.
pub trait Saivel: Unidade {
    /// O caractere de `%c` (`longo` para `%lc`) e quantas unidades ele ocupa.
    fn de_caractere(valor: u32, longo: bool, unidades: &mut [Self; 4]) -> Option<usize>;

    /// O texto de `%s` (`longo` para `%ls`), com a precisão aplicada; `(null)` para nulo.
    ///
    /// # Safety
    /// `endereco` é nulo ou o de um texto terminado em NUL, ou com pelo menos `precisao` unidades.
    unsafe fn do_texto(
        endereco: usize,
        longo: bool,
        precisao: Option<usize>,
    ) -> Result<Cow<'static, [Self]>, i32>;

    /// A letra de uma conversão desconhecida.
    fn da_letra(valor: u32) -> Self;
}

impl Saivel for u8 {
    fn de_caractere(valor: u32, longo: bool, unidades: &mut [u8; 4]) -> Option<usize> {
        if longo {
            return largos::codificar(valor, unidades);
        }
        unidades[0] = valor as u8;
        Some(1)
    }

    unsafe fn do_texto(
        endereco: usize,
        longo: bool,
        precisao: Option<usize>,
    ) -> Result<Cow<'static, [u8]>, i32> {
        let limite = precisao.unwrap_or(usize::MAX);
        if endereco == 0 {
            return Ok(Cow::Borrowed(&b"(null)"[..limite.min(6)]));
        }
        if !longo {
            // SAFETY: pelo contrato da função.
            return Ok(Cow::Borrowed(unsafe {
                ate_o_nul_ou(endereco as *const u8, limite)
            }));
        }
        // A precisão conta bytes, e o caractere que não cabe inteiro fica de fora.
        let mut texto = Vec::new();
        let mut proximo = endereco as *const u32;
        let mut bytes = [0; 4];
        while texto.len() < limite {
            // SAFETY: o texto não acabou: o NUL encerra o laço antes de passar dele.
            let caractere = unsafe { *proximo };
            if caractere == 0 {
                break;
            }
            let quantos = largos::codificar(caractere, &mut bytes).ok_or(EILSEQ)?;
            if texto.len() + quantos > limite {
                break;
            }
            texto.extend_from_slice(&bytes[..quantos]);
            proximo = proximo.wrapping_add(1);
        }
        Ok(Cow::Owned(texto))
    }

    fn da_letra(valor: u32) -> u8 {
        valor as u8
    }
}

impl Saivel for u32 {
    fn de_caractere(valor: u32, longo: bool, unidades: &mut [u32; 4]) -> Option<usize> {
        unidades[0] = if longo {
            valor
        } else {
            // `btowc`: só o byte ASCII é um caractere.
            largos::de_um_byte(valor as u8).unwrap_or(u32::MAX)
        };
        Some(1)
    }

    unsafe fn do_texto(
        endereco: usize,
        longo: bool,
        precisao: Option<usize>,
    ) -> Result<Cow<'static, [u32]>, i32> {
        let limite = precisao.unwrap_or(usize::MAX);
        if endereco == 0 {
            let nulo: Vec<u32> = b"(null)"[..limite.min(6)]
                .iter()
                .map(|b| u32::from(*b))
                .collect();
            return Ok(Cow::Owned(nulo));
        }
        if longo {
            // SAFETY: pelo contrato da função.
            return Ok(Cow::Borrowed(unsafe {
                ate_o_nul_ou(endereco as *const u32, limite)
            }));
        }
        // A precisão conta caracteres.
        let mut texto = Vec::new();
        let mut proximo = endereco as *const u8;
        while texto.len() < limite {
            let mut estado = largos::Estado::default();
            // SAFETY: o texto não acabou, e a leitura para no primeiro byte que não continua o
            // caractere, que o NUL não continua.
            match unsafe { largos::decodificar(proximo, 4, &mut estado) } {
                largos::Decodificado::Caractere(0, _) => break,
                largos::Decodificado::Caractere(caractere, bytes) => {
                    texto.push(caractere);
                    proximo = proximo.wrapping_add(bytes);
                }
                _ => return Err(EILSEQ),
            }
        }
        Ok(Cow::Owned(texto))
    }

    fn da_letra(valor: u32) -> u32 {
        valor
    }
}

#[cfg(test)]
mod testes;
