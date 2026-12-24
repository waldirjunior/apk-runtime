// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Datas por extenso (`strftime`), com os nomes e os formatos do locale C, as extensões do Android
//! (`%P`, `%-d`, `%_H`, `%^a`) e a semana da ISO 8601.

use std::ffi::{CStr, c_char};

use host::fuso::{self, Calendario};

/// `struct tm`, igual nos dois sistemas: nove inteiros, a diferença do UTC e a sigla do fuso.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Tm {
    pub segundo: i32,
    pub minuto: i32,
    pub hora: i32,
    pub dia: i32,
    pub mes: i32,
    /// Desde 1900.
    pub ano: i32,
    pub dia_da_semana: i32,
    pub dia_do_ano: i32,
    pub horario_de_verao: i32,
    pub diferenca_do_utc: i64,
    pub sigla: *const c_char,
}

impl From<Calendario> for Tm {
    fn from(calendario: Calendario) -> Tm {
        let [
            segundo,
            minuto,
            hora,
            dia,
            mes,
            ano,
            dia_da_semana,
            dia_do_ano,
            horario_de_verao,
        ] = calendario.campos;
        Tm {
            segundo,
            minuto,
            hora,
            dia,
            mes,
            ano,
            dia_da_semana,
            dia_do_ano,
            horario_de_verao,
            diferenca_do_utc: calendario.diferenca_do_utc,
            sigla: calendario.sigla,
        }
    }
}

const DIAS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MESES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn nome<'a>(nomes: &[&'a str], indice: i32) -> &'a str {
    usize::try_from(indice)
        .ok()
        .and_then(|i| nomes.get(i))
        .copied()
        .unwrap_or("?")
}

fn abreviado(nome: &str) -> &str {
    &nome[..nome.len().min(3)]
}

/// Uma saída que sabe a marca (`_`, `-`, `0`, `^` ou `#`) da conversão em curso.
struct Texto {
    bytes: Vec<u8>,
    marca: Option<u8>,
}

impl Texto {
    fn escrever(&mut self, texto: &[u8]) {
        match self.marca {
            Some(b'^') => self.bytes.extend(texto.to_ascii_uppercase()),
            // Troca a caixa de cada letra.
            Some(b'#') => self.bytes.extend(texto.iter().map(|b| {
                if b.is_ascii_uppercase() {
                    b.to_ascii_lowercase()
                } else {
                    b.to_ascii_uppercase()
                }
            })),
            _ => self.bytes.extend_from_slice(texto),
        }
    }

    /// Um número com pelo menos `largura` posições, preenchidas por `enchimento` se a marca não
    /// pedir outra coisa.
    fn numero(&mut self, valor: i64, largura: usize, enchimento: u8) {
        let texto = match (self.marca, enchimento) {
            (Some(b'-'), _) => valor.to_string(),
            (Some(b'0'), _) => format!("{valor:0largura$}"),
            (Some(b'_'), _) | (_, b' ') => format!("{valor:largura$}"),
            _ => format!("{valor:0largura$}"),
        };
        self.bytes.extend(texto.bytes());
    }
}

fn dias_do_ano(ano: i64) -> i64 {
    if ano % 4 == 0 && (ano % 100 != 0 || ano % 400 == 0) {
        366
    } else {
        365
    }
}

/// O ano e a semana da ISO 8601: a semana é a do ano em que cai a quinta-feira dela.
fn semana_da_iso(tm: &Tm) -> (i64, i64) {
    let ano = i64::from(tm.ano) + 1900;
    // Segunda é 0. A quinta-feira da mesma semana, em dias do ano.
    let desde_segunda = (i64::from(tm.dia_da_semana) + 6) % 7;
    let quinta = i64::from(tm.dia_do_ano) - desde_segunda + 3;
    if quinta < 0 {
        let anterior = ano - 1;
        (anterior, (quinta + dias_do_ano(anterior)) / 7 + 1)
    } else if quinta >= dias_do_ano(ano) {
        (ano + 1, 1)
    } else {
        (ano, quinta / 7 + 1)
    }
}

/// Os segundos desde 1970 da data, lida no fuso do processo, como o `mktime`.
fn desde_1970(tm: &Tm) -> i64 {
    fuso::do_calendario_local([
        tm.segundo,
        tm.minuto,
        tm.hora,
        tm.dia,
        tm.mes,
        tm.ano,
        tm.dia_da_semana,
        tm.dia_do_ano,
        tm.horario_de_verao,
    ])
}

/// # Safety
/// A sigla do fuso é nula ou uma string C.
pub unsafe fn formatar(formato: &[u8], tm: &Tm) -> Vec<u8> {
    let mut texto = Texto {
        bytes: Vec::new(),
        marca: None,
    };
    let sigla = if tm.sigla.is_null() {
        &[]
    } else {
        // SAFETY: pelo contrato da função.
        unsafe { CStr::from_ptr(tm.sigla) }.to_bytes()
    };
    expandir(&mut texto, formato, tm, sigla);
    texto.bytes
}

fn expandir(texto: &mut Texto, formato: &[u8], tm: &Tm, sigla: &[u8]) {
    let mut resto = formato;
    while let Some((&byte, depois)) = resto.split_first() {
        resto = depois;
        if byte != b'%' {
            texto.bytes.push(byte);
            continue;
        }
        texto.marca = None;
        let conversao = loop {
            let Some((&byte, depois)) = resto.split_first() else {
                // O formato acaba no `%`: ele próprio.
                texto.bytes.push(b'%');
                return;
            };
            resto = depois;
            match byte {
                b'E' | b'O' => {}
                b'_' | b'-' | b'0' | b'^' | b'#' => texto.marca = Some(byte),
                _ => break byte,
            }
        };
        converter(texto, conversao, tm, sigla);
    }
}

fn converter(texto: &mut Texto, conversao: u8, tm: &Tm, sigla: &[u8]) {
    let ano = i64::from(tm.ano) + 1900;
    let hora_de_12 = i64::from((tm.hora + 11).rem_euclid(12) + 1);
    let composto = match conversao {
        b'D' | b'x' => Some("%m/%d/%y"),
        b'F' => Some("%Y-%m-%d"),
        b'R' => Some("%H:%M"),
        b'T' | b'X' => Some("%H:%M:%S"),
        b'c' => Some("%a %b %e %H:%M:%S %Y"),
        b'r' => Some("%I:%M:%S %p"),
        b'v' => Some("%e-%b-%Y"),
        b'+' => Some("%a %b %e %H:%M:%S %Z %Y"),
        _ => None,
    };
    if let Some(composto) = composto {
        return expandir(texto, composto.as_bytes(), tm, sigla);
    }
    match conversao {
        b'A' => texto.escrever(nome(&DIAS, tm.dia_da_semana).as_bytes()),
        b'a' => texto.escrever(abreviado(nome(&DIAS, tm.dia_da_semana)).as_bytes()),
        b'B' => texto.escrever(nome(&MESES, tm.mes).as_bytes()),
        b'b' | b'h' => texto.escrever(abreviado(nome(&MESES, tm.mes)).as_bytes()),
        b'C' => texto.numero(ano.div_euclid(100), 2, b'0'),
        b'd' => texto.numero(tm.dia.into(), 2, b'0'),
        b'e' => texto.numero(tm.dia.into(), 2, b' '),
        b'G' => texto.numero(semana_da_iso(tm).0, 4, b'0'),
        b'g' => texto.numero(semana_da_iso(tm).0.rem_euclid(100), 2, b'0'),
        b'H' => texto.numero(tm.hora.into(), 2, b'0'),
        b'I' => texto.numero(hora_de_12, 2, b'0'),
        b'j' => texto.numero(i64::from(tm.dia_do_ano) + 1, 3, b'0'),
        b'k' => texto.numero(tm.hora.into(), 2, b' '),
        b'l' => texto.numero(hora_de_12, 2, b' '),
        b'M' => texto.numero(tm.minuto.into(), 2, b'0'),
        b'm' => texto.numero(i64::from(tm.mes) + 1, 2, b'0'),
        b'n' => texto.bytes.push(b'\n'),
        b'P' => texto.bytes.extend(metade_do_dia(tm).to_ascii_lowercase()),
        b'p' => texto.escrever(metade_do_dia(tm)),
        b'S' => texto.numero(tm.segundo.into(), 2, b'0'),
        b's' => texto.escrever(desde_1970(tm).to_string().as_bytes()),
        b't' => texto.bytes.push(b'\t'),
        b'U' => texto.numero(
            i64::from((tm.dia_do_ano + 7 - tm.dia_da_semana) / 7),
            2,
            b'0',
        ),
        b'u' => texto.numero(i64::from((tm.dia_da_semana + 6) % 7 + 1), 1, b'0'),
        b'V' => texto.numero(semana_da_iso(tm).1, 2, b'0'),
        b'W' => texto.numero(
            i64::from((tm.dia_do_ano + 7 - (tm.dia_da_semana + 6) % 7) / 7),
            2,
            b'0',
        ),
        b'w' => texto.numero(tm.dia_da_semana.into(), 1, b'0'),
        b'Y' => texto.numero(ano, 4, b'0'),
        b'y' => texto.numero(ano.rem_euclid(100), 2, b'0'),
        b'Z' => texto.escrever(sigla),
        b'z' => {
            let diferenca = tm.diferenca_do_utc;
            let negativa = diferenca < 0 || diferenca == 0 && sigla.first() == Some(&b'-');
            texto.bytes.push(if negativa { b'-' } else { b'+' });
            let minutos = diferenca.abs() / 60;
            texto.numero(minutos / 60 * 100 + minutos % 60, 4, b'0');
        }
        // `%%` e as conversões que não existem: a própria letra.
        outra => texto.bytes.push(outra),
    }
}

fn metade_do_dia(tm: &Tm) -> &'static [u8] {
    if tm.hora >= 12 { b"PM" } else { b"AM" }
}
