// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O JSON que o Runtime lê: o registro da Instalação, que o Instalador escreve, e o que a origem de
//! versões responde, que vem de fora. Por isso a leitura custa o tamanho do texto, e o aninhamento tem
//! limite: um texto feito para derrubar quem o lê é só um erro.

use std::iter::Peekable;
use std::str::CharIndices;

/// Quantas listas e objetos cabem um dentro do outro.
const MAIOR_ANINHAMENTO: usize = 64;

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
    Logico(bool),
    Lista(Vec<Valor>),
    Objeto(Vec<(String, Valor)>),
    /// Nulo, ou um número que não cabe num inteiro de 64 bits.
    Outro,
}

impl Valor {
    /// O campo do objeto com este nome.
    pub fn campo(&self, nome: &str) -> Option<&Valor> {
        match self {
            Valor::Objeto(campos) => campos.iter().find(|(n, _)| n == nome).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn como_texto(&self) -> Option<&str> {
        match self {
            Valor::Texto(texto) => Some(texto),
            _ => None,
        }
    }

    pub fn como_inteiro(&self) -> Option<i64> {
        match self {
            Valor::Inteiro(numero) => Some(*numero),
            _ => None,
        }
    }

    pub fn como_lista(&self) -> Option<&[Valor]> {
        match self {
            Valor::Lista(itens) => Some(itens),
            _ => None,
        }
    }
}

/// O valor que o texto inteiro descreve.
pub fn valor(texto: &str) -> Result<Valor, String> {
    let mut leitor = Leitor {
        texto,
        letras: texto.char_indices().peekable(),
        dentro_de: 0,
    };
    let valor = leitor.valor()?;
    leitor.espacos();
    match leitor.letras.peek() {
        Some(_) => Err("texto depois do valor".into()),
        None => Ok(valor),
    }
}

/// Os campos do objeto que o texto inteiro descreve.
pub fn objeto(texto: &str) -> Result<Vec<(String, Valor)>, String> {
    match valor(texto)? {
        Valor::Objeto(campos) => Ok(campos),
        _ => Err("esperado um objeto".into()),
    }
}

struct Leitor<'a> {
    texto: &'a str,
    letras: Peekable<CharIndices<'a>>,
    dentro_de: usize,
}

impl Leitor<'_> {
    fn posicao(&mut self) -> usize {
        self.letras.peek().map_or(self.texto.len(), |(i, _)| *i)
    }

    fn espacos(&mut self) {
        while self
            .letras
            .next_if(|(_, c)| c.is_ascii_whitespace())
            .is_some()
        {}
    }

    /// Passa pelos espaços e, se a próxima letra é esta, por ela.
    fn passar(&mut self, letra: char) -> bool {
        self.espacos();
        self.letras.next_if(|(_, c)| *c == letra).is_some()
    }

    fn esperar(&mut self, letra: char) -> Result<(), String> {
        if self.passar(letra) {
            Ok(())
        } else {
            Err(format!("esperado {letra:?} na posição {}", self.posicao()))
        }
    }

    fn valor(&mut self) -> Result<Valor, String> {
        self.espacos();
        let inicio = self.posicao();
        match self.letras.peek().map(|(_, c)| *c) {
            Some('"') => self.literal().map(Valor::Texto),
            Some('{') => self.itens('}', Self::campo).map(Valor::Objeto),
            Some('[') => self.itens(']', Self::valor).map(Valor::Lista),
            Some(c) if c.is_ascii_digit() || c == '-' => {
                while self
                    .letras
                    .next_if(|(_, c)| c.is_ascii_digit() || "-+.eE".contains(*c))
                    .is_some()
                {}
                let numero = &self.texto[inicio..self.posicao()];
                Ok(numero.parse().map_or(Valor::Outro, Valor::Inteiro))
            }
            _ => {
                let palavras = [
                    ("true", Valor::Logico(true)),
                    ("false", Valor::Logico(false)),
                    ("null", Valor::Outro),
                ];
                for (palavra, valor) in palavras {
                    if self.texto[inicio..].starts_with(palavra) {
                        self.letras.nth(palavra.len() - 1);
                        return Ok(valor);
                    }
                }
                Err(format!("valor inválido na posição {inicio}"))
            }
        }
    }

    /// Os itens de uma lista ou de um objeto, da letra que abre à que fecha.
    fn itens<T>(
        &mut self,
        fim: char,
        item: fn(&mut Self) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        self.letras.next();
        if self.dentro_de == MAIOR_ANINHAMENTO {
            return Err(format!(
                "mais de {MAIOR_ANINHAMENTO} listas e objetos um dentro do outro"
            ));
        }
        self.dentro_de += 1;
        let mut itens = Vec::new();
        if !self.passar(fim) {
            loop {
                itens.push(item(self)?);
                if self.passar(fim) {
                    break;
                }
                if !self.passar(',') {
                    return Err(format!("esperado , ou {fim} na posição {}", self.posicao()));
                }
            }
        }
        self.dentro_de -= 1;
        Ok(itens)
    }

    fn campo(&mut self) -> Result<(String, Valor), String> {
        let nome = self.literal()?;
        self.esperar(':')?;
        Ok((nome, self.valor()?))
    }

    fn literal(&mut self) -> Result<String, String> {
        self.esperar('"')?;
        let mut texto = String::new();
        loop {
            match self.letras.next().map(|(_, c)| c) {
                None => return Err("texto sem fim".into()),
                Some('"') => return Ok(texto),
                Some('\\') => texto.push(self.escape()?),
                Some(c) if (c as u32) < 0x20 => {
                    return Err("caractere de controle no texto".into());
                }
                Some(c) => texto.push(c),
            }
        }
    }

    fn escape(&mut self) -> Result<char, String> {
        let (_, escape) = self.letras.next().ok_or("escape sem fim")?;
        Ok(match escape {
            '"' | '\\' | '/' => escape,
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'u' => {
                let primeiro = self.unidade()?;
                // O que não cabe em 16 bits vem em dois escapes, como no UTF-16.
                let unidades = if (0xd800..0xdc00).contains(&primeiro) {
                    let segue = [self.letras.next(), self.letras.next()];
                    if segue.map(|l| l.map(|(_, c)| c)) != [Some('\\'), Some('u')] {
                        return Err("escape \\u pela metade".into());
                    }
                    vec![primeiro, self.unidade()?]
                } else {
                    vec![primeiro]
                };
                char::decode_utf16(unidades)
                    .next()
                    .and_then(Result::ok)
                    .ok_or("escape \\u fora do Unicode")?
            }
            _ => return Err(format!("escape inválido \\{escape}")),
        })
    }

    fn unidade(&mut self) -> Result<u16, String> {
        let mut unidade = 0;
        for _ in 0..4 {
            let (_, letra) = self.letras.next().ok_or("escape \\u incompleto")?;
            let digito = letra.to_digit(16).ok_or("escape \\u inválido")?;
            unidade = unidade << 4 | digito as u16;
        }
        Ok(unidade)
    }
}

#[cfg(test)]
mod testes {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn le_o_que_ha_dentro_de_listas_e_objetos() {
        let lido = valor(
            r#" {"nome": "a", "previa": true, "nada": null, "meio": 1.5, "itens": [{"n": -7}, []]} "#,
        )
        .unwrap();
        let campo = |nome| lido.campo(nome).unwrap();
        assert_eq!(campo("nome").como_texto(), Some("a"));
        assert_eq!(campo("previa"), &Valor::Logico(true));
        assert_eq!(campo("nada"), &Valor::Outro);
        assert_eq!(campo("meio"), &Valor::Outro);
        let itens = campo("itens").como_lista().unwrap();
        assert_eq!(itens[0].campo("n").and_then(Valor::como_inteiro), Some(-7));
        assert_eq!(itens[1], Valor::Lista(vec![]));
        assert_eq!(lido.campo("outro"), None);
        assert_eq!(campo("nome").campo("nome"), None);
    }

    #[test]
    fn o_escape_de_duas_partes_e_uma_letra_so() {
        assert_eq!(
            valor(r#""\ud83d\ude00\u00e9ç\/""#),
            Ok(Valor::Texto("😀éç/".into()))
        );
        for errado in [
            r#""\ud83d""#,
            r#""\ud83dx""#,
            r#""\ud83d\u0041""#,
            r#""\ude00""#,
            r#""\u00g0""#,
            r#""\u+123""#,
            r#""\u12"#,
            r#""\x""#,
        ] {
            assert!(valor(errado).is_err(), "{errado}");
        }
    }

    #[test]
    fn texto_malformado_e_erro() {
        for errado in [
            "", "{", "[1", "[1,]", "[1 2]", "{\"a\"}", "{\"a\":}", "{a:1}", "tru", "\"\n\"", "\"a",
            "[] []", "}",
        ] {
            assert!(valor(errado).is_err(), "{errado:?}");
        }
        assert!(objeto("[]").is_err());
    }

    #[test]
    fn aninhamento_sem_fim_e_erro_e_nao_derruba_o_processo() {
        for abre in ["[", "{\"a\":"] {
            assert!(valor(&abre.repeat(1_000_000)).is_err());
        }
        let no_limite = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(valor(&no_limite(MAIOR_ANINHAMENTO)).is_ok());
        assert!(valor(&no_limite(MAIOR_ANINHAMENTO + 1)).is_err());
        // Listas lado a lado não contam como uma dentro da outra.
        assert!(valor(&format!("[{}[]]", "[],".repeat(1000))).is_ok());
    }

    #[test]
    fn um_texto_grande_custa_o_tamanho_dele() {
        let grande = texto(&"á".repeat(1_000_000));
        let inicio = Instant::now();
        assert!(valor(&grande).is_ok());
        // Conferir de novo o resto do texto a cada letra levaria minutos.
        assert!(inicio.elapsed() < Duration::from_secs(5));
    }
}
