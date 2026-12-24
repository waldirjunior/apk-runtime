// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O mínimo de JSON que o registro da Instalação usa: um objeto com textos, números, booleanos,
//! nulos, listas e objetos aninhados (estes só pulados).

/// O texto como literal de JSON.
pub fn texto(texto: &str) -> String {
    let mut literal = String::from("\"");
    for c in texto.chars() {
        match c {
            '"' | '\\' => literal.extend(['\\', c]),
            c if (c as u32) < 0x20 => literal.push_str(&format!("\\u{:04x}", c as u32)),
            c => literal.push(c),
        }
    }
    literal.push('"');
    literal
}

#[derive(Debug, PartialEq)]
pub enum Valor {
    Texto(String),
    Inteiro(i64),
    Outro,
}

struct Leitor<'a> {
    bytes: &'a [u8],
    posicao: usize,
}

pub fn objeto(texto: &str) -> Result<Vec<(String, Valor)>, String> {
    let mut leitor = Leitor {
        bytes: texto.as_bytes(),
        posicao: 0,
    };
    let campos = leitor.objeto()?;
    leitor.espacos();
    if leitor.posicao != leitor.bytes.len() {
        return Err("texto depois do objeto".into());
    }
    Ok(campos)
}

impl Leitor<'_> {
    fn espacos(&mut self) {
        while self
            .bytes
            .get(self.posicao)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.posicao += 1;
        }
    }

    fn esperar(&mut self, byte: u8) -> Result<(), String> {
        self.espacos();
        if self.bytes.get(self.posicao) == Some(&byte) {
            self.posicao += 1;
            Ok(())
        } else {
            Err(format!(
                "esperado {:?} na posição {}",
                byte as char, self.posicao
            ))
        }
    }

    fn objeto(&mut self) -> Result<Vec<(String, Valor)>, String> {
        self.esperar(b'{')?;
        let mut campos = Vec::new();
        self.espacos();
        if self.bytes.get(self.posicao) == Some(&b'}') {
            self.posicao += 1;
            return Ok(campos);
        }
        loop {
            self.espacos();
            let chave = self.texto()?;
            self.esperar(b':')?;
            let valor = self.valor()?;
            campos.push((chave, valor));
            self.espacos();
            match self.bytes.get(self.posicao) {
                Some(b',') => self.posicao += 1,
                Some(b'}') => {
                    self.posicao += 1;
                    return Ok(campos);
                }
                _ => return Err(format!("esperado , ou }} na posição {}", self.posicao)),
            }
        }
    }

    fn valor(&mut self) -> Result<Valor, String> {
        self.espacos();
        match self.bytes.get(self.posicao) {
            Some(b'"') => self.texto().map(Valor::Texto),
            Some(b'{') => self.objeto().map(|_| Valor::Outro),
            Some(b'[') => {
                self.posicao += 1;
                self.espacos();
                if self.bytes.get(self.posicao) == Some(&b']') {
                    self.posicao += 1;
                    return Ok(Valor::Outro);
                }
                loop {
                    self.valor()?;
                    self.espacos();
                    match self.bytes.get(self.posicao) {
                        Some(b',') => self.posicao += 1,
                        Some(b']') => {
                            self.posicao += 1;
                            return Ok(Valor::Outro);
                        }
                        _ => {
                            return Err(format!("esperado , ou ] na posição {}", self.posicao));
                        }
                    }
                }
            }
            Some(c) if c.is_ascii_digit() || *c == b'-' => {
                let inicio = self.posicao;
                while self
                    .bytes
                    .get(self.posicao)
                    .is_some_and(|c| c.is_ascii_digit() || b"-+.eE".contains(c))
                {
                    self.posicao += 1;
                }
                let numero =
                    std::str::from_utf8(&self.bytes[inicio..self.posicao]).unwrap_or_default();
                Ok(numero.parse().map_or(Valor::Outro, Valor::Inteiro))
            }
            _ => {
                for palavra in [&b"true"[..], b"false", b"null"] {
                    if self.bytes[self.posicao..].starts_with(palavra) {
                        self.posicao += palavra.len();
                        return Ok(Valor::Outro);
                    }
                }
                Err(format!("valor inválido na posição {}", self.posicao))
            }
        }
    }

    fn texto(&mut self) -> Result<String, String> {
        self.esperar(b'"')?;
        let mut texto = String::new();
        loop {
            let resto =
                std::str::from_utf8(&self.bytes[self.posicao..]).map_err(|e| e.to_string())?;
            let mut caracteres = resto.chars();
            match caracteres.next() {
                None => return Err("texto sem fim".into()),
                Some('"') => {
                    self.posicao += 1;
                    return Ok(texto);
                }
                Some('\\') => {
                    let escape = caracteres.next().ok_or("escape sem fim")?;
                    self.posicao += 2;
                    match escape {
                        '"' | '\\' | '/' => texto.push(escape),
                        'n' => texto.push('\n'),
                        't' => texto.push('\t'),
                        'r' => texto.push('\r'),
                        'b' => texto.push('\u{8}'),
                        'f' => texto.push('\u{c}'),
                        'u' => {
                            let hex = resto.get(2..6).ok_or("escape \\u incompleto")?;
                            let codigo =
                                u32::from_str_radix(hex, 16).map_err(|_| "escape \\u inválido")?;
                            texto.push(char::from_u32(codigo).ok_or("escape \\u fora do Unicode")?);
                            self.posicao += 4;
                        }
                        _ => return Err(format!("escape inválido \\{escape}")),
                    }
                }
                Some(c) if (c as u32) < 0x20 => {
                    return Err("caractere de controle no texto".into());
                }
                Some(c) => {
                    texto.push(c);
                    self.posicao += c.len_utf8();
                }
            }
        }
    }
}
