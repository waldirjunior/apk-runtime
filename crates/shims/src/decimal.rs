// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Conversão exata entre ponto flutuante binário e texto, para as larguras do Android: `float`,
//! `double` e o `long double` de 128 bits, que o hospedeiro não tem. Tudo é feito com inteiros de
//! precisão arbitrária e arredondado uma vez, para o par nos empates, como a gdtoa do bionic.

use crate::variadicas::RealLongo;

/// Um inteiro sem sinal de qualquer tamanho, em dígitos de 32 bits, do menos ao mais significativo e
/// sem zeros no alto.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Natural(Vec<u32>);

impl Natural {
    fn novo(mut valor: u128) -> Natural {
        let mut digitos = Vec::new();
        while valor != 0 {
            digitos.push(valor as u32);
            valor >>= 32;
        }
        Natural(digitos)
    }

    fn eh_zero(&self) -> bool {
        self.0.is_empty()
    }

    fn aparar(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn bits(&self) -> u32 {
        self.0
            .last()
            .map_or(0, |alto| self.0.len() as u32 * 32 - alto.leading_zeros())
    }

    fn multiplicar_e_somar(&mut self, fator: u32, parcela: u32) {
        let mut vai_um = u64::from(parcela);
        for digito in &mut self.0 {
            let produto = u64::from(*digito) * u64::from(fator) + vai_um;
            *digito = produto as u32;
            vai_um = produto >> 32;
        }
        if vai_um != 0 {
            self.0.push(vai_um as u32);
        }
    }

    fn multiplicar_por_potencia_de_5(&mut self, mut expoente: u32) {
        const CINCO_A_13: u32 = 1_220_703_125;
        while expoente >= 13 {
            self.multiplicar_e_somar(CINCO_A_13, 0);
            expoente -= 13;
        }
        self.multiplicar_e_somar(5u32.pow(expoente), 0);
    }

    fn deslocar(&mut self, bits: u32) {
        if self.eh_zero() || bits == 0 {
            return;
        }
        let resto = bits % 32;
        if resto != 0 {
            let mut vai = 0;
            for digito in &mut self.0 {
                let novo = *digito << resto | vai;
                vai = *digito >> (32 - resto);
                *digito = novo;
            }
            if vai != 0 {
                self.0.push(vai);
            }
        }
        self.0
            .splice(0..0, std::iter::repeat_n(0, bits as usize / 32));
    }

    /// Divide por `divisor` e devolve o resto.
    fn dividir(&mut self, divisor: u32) -> u32 {
        let mut resto = 0u64;
        for digito in self.0.iter_mut().rev() {
            let parte = resto << 32 | u64::from(*digito);
            *digito = (parte / u64::from(divisor)) as u32;
            resto = parte % u64::from(divisor);
        }
        self.aparar();
        resto as u32
    }

    fn maior_ou_igual(&self, outro: &Natural) -> bool {
        self.0
            .len()
            .cmp(&outro.0.len())
            .then_with(|| self.0.iter().rev().cmp(outro.0.iter().rev()))
            != std::cmp::Ordering::Less
    }

    /// Subtrai um número que não é maior.
    fn subtrair(&mut self, outro: &Natural) {
        let mut empresta = false;
        for (i, digito) in self.0.iter_mut().enumerate() {
            let menos = outro.0.get(i).copied().unwrap_or(0);
            let (parcial, primeiro) = digito.overflowing_sub(menos);
            let (final_, segundo) = parcial.overflowing_sub(u32::from(empresta));
            *digito = final_;
            empresta = primeiro || segundo;
        }
        self.aparar();
    }

    /// Os 128 bits mais altos, o expoente do bit mais baixo deles e se havia mais bits abaixo.
    fn altos(&self) -> (u128, i32, bool) {
        let bits = self.bits();
        let abaixo = bits.saturating_sub(128);
        let mut altos = 0u128;
        let mut sobra = false;
        for (i, &digito) in self.0.iter().enumerate() {
            let posicao = i as i64 * 32 - i64::from(abaixo);
            if posicao >= 0 {
                altos |= u128::from(digito) << posicao;
            } else if posicao > -32 {
                altos |= u128::from(digito >> -posicao);
                sobra |= digito << (32 + posicao) != 0;
            } else {
                sobra |= digito != 0;
            }
        }
        (altos, abaixo as i32, sobra)
    }

    /// Os dígitos decimais, do mais ao menos significativo; nenhum para zero.
    fn para_decimal(mut self) -> Vec<u8> {
        let mut digitos = Vec::with_capacity(self.0.len() * 10);
        while !self.eh_zero() {
            let mut nove = self.dividir(1_000_000_000);
            for _ in 0..9 {
                digitos.push(b'0' + (nove % 10) as u8);
                nove /= 10;
            }
        }
        while digitos.last() == Some(&b'0') {
            digitos.pop();
        }
        digitos.reverse();
        digitos
    }
}

/// Um formato binário do IEEE 754.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Formato {
    /// Bits do significando, com o implícito.
    precisao: u32,
    /// Bits do expoente.
    expoente: u32,
}

pub const FLOAT: Formato = Formato {
    precisao: 24,
    expoente: 8,
};
pub const DOUBLE: Formato = Formato {
    precisao: 53,
    expoente: 11,
};
pub const LONG_DOUBLE: Formato = Formato {
    precisao: 113,
    expoente: 15,
};

impl Formato {
    fn vies(self) -> i32 {
        (1 << (self.expoente - 1)) - 1
    }

    fn sinal(self) -> u128 {
        1 << (self.precisao - 1 + self.expoente)
    }

    pub fn infinito(self) -> u128 {
        ((1 << self.expoente) - 1) << (self.precisao - 1)
    }

    pub fn nan(self) -> u128 {
        self.infinito() | 1 << (self.precisao - 2)
    }

    pub fn com_sinal(self, bits: u128, negativo: bool) -> u128 {
        if negativo { bits | self.sinal() } else { bits }
    }

    pub fn separar(self, bits: u128) -> Partes {
        let fracao = bits & ((1 << (self.precisao - 1)) - 1);
        let expoente = (bits & self.infinito()) >> (self.precisao - 1);
        let classe = if expoente == (1 << self.expoente) - 1 {
            if fracao == 0 {
                Classe::Infinito
            } else {
                Classe::Nan
            }
        } else {
            let (significando, expoente) = if expoente == 0 {
                (fracao, 1)
            } else {
                (fracao | 1 << (self.precisao - 1), expoente as i32)
            };
            Classe::Finito {
                significando,
                expoente: expoente - self.vies() - (self.precisao as i32 - 1),
            }
        };
        Partes {
            negativo: bits & self.sinal() != 0,
            classe,
        }
    }

    /// O valor mais próximo de `significando * 2^expoente` (mais um resto menor que uma unidade, se
    /// `sobra`), e o que se perdeu.
    pub fn arredondar(self, significando: u128, expoente: i32, sobra: bool) -> (u128, Perda) {
        if significando == 0 {
            let perda = if sobra { Perda::Zerou } else { Perda::Nenhuma };
            return (0, perda);
        }
        let zeros = significando.leading_zeros();
        let significando = significando << zeros;
        // O expoente do bit mais alto, e quantos bits do significando cabem: menos que a precisão
        // abaixo do menor expoente normal.
        let mais_alto = expoente - zeros as i32 + 127;
        if mais_alto > self.vies() {
            return (self.infinito(), Perda::Estourou);
        }
        let menor_normal = 1 - self.vies();
        let cabem = self.precisao as i32 - (menor_normal - mais_alto).max(0);
        if cabem < 0 {
            return (0, Perda::Zerou);
        }
        let descartados = 128 - cabem as u32;
        let (mantidos, meio, resto) = if descartados == 128 {
            (0, true, significando << 1 != 0 || sobra)
        } else {
            (
                significando >> descartados,
                significando >> (descartados - 1) & 1 == 1,
                significando << (cabem as u32 + 1) != 0 || sobra,
            )
        };
        let arredondado = mantidos + u128::from(meio && (resto || mantidos & 1 == 1));
        let expoente_gravado = mais_alto.max(menor_normal) + self.vies();
        // O bit implícito, somado ao campo do expoente, leva o arredondamento que passa de uma
        // potência de 2 para o expoente seguinte.
        let normal = mais_alto >= menor_normal;
        let campo = (expoente_gravado - 1) as u128;
        let bits = if normal {
            (campo << (self.precisao - 1)) + arredondado
        } else {
            arredondado
        };
        if bits >= self.infinito() {
            return (self.infinito(), Perda::Estourou);
        }
        let perda = if bits == 0 {
            Perda::Zerou
        } else if !normal && (meio || resto) {
            Perda::Subnormal
        } else {
            Perda::Nenhuma
        };
        (bits, perda)
    }
}

/// O que um arredondamento perdeu além da precisão normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perda {
    Nenhuma,
    /// Virou infinito.
    Estourou,
    /// Virou zero sem ser zero.
    Zerou,
    /// Perdeu bits por ser menor que o menor normal.
    Subnormal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classe {
    /// `significando * 2^expoente`.
    Finito {
        significando: u128,
        expoente: i32,
    },
    Infinito,
    Nan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Partes {
    pub negativo: bool,
    pub classe: Classe,
}

impl From<f64> for Partes {
    fn from(valor: f64) -> Partes {
        DOUBLE.separar(u128::from(valor.to_bits()))
    }
}

impl From<RealLongo> for Partes {
    fn from(valor: RealLongo) -> Partes {
        LONG_DOUBLE.separar(valor.0)
    }
}

/// Um valor em decimal: `0,DÍGITOS * 10^ponto`, sem zeros nas pontas; zero não tem dígitos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decimal {
    pub digitos: Vec<u8>,
    pub ponto: i32,
}

impl Decimal {
    /// Todos os dígitos de `significando * 2^expoente`.
    pub fn exato(significando: u128, expoente: i32) -> Decimal {
        let mut inteiro = Natural::novo(significando);
        let casas = if expoente >= 0 {
            inteiro.deslocar(expoente as u32);
            0
        } else {
            // m / 2^k = m * 5^k / 10^k
            inteiro.multiplicar_por_potencia_de_5(expoente.unsigned_abs());
            expoente.unsigned_abs() as i32
        };
        let mut decimal = Decimal {
            digitos: inteiro.para_decimal(),
            ponto: 0,
        };
        decimal.ponto = decimal.digitos.len() as i32 - casas;
        decimal.aparar();
        decimal
    }

    fn aparar(&mut self) {
        while self.digitos.last() == Some(&b'0') {
            self.digitos.pop();
        }
        if self.digitos.is_empty() {
            self.ponto = 0;
        }
    }

    /// Fica com os `quantos` primeiros dígitos, arredondados para o mais próximo.
    pub fn arredondar(&mut self, quantos: i64) {
        if quantos >= self.digitos.len() as i64 {
            return;
        }
        if quantos < 0 {
            self.digitos.clear();
            return self.aparar();
        }
        let quantos = quantos as usize;
        let fora = &self.digitos[quantos..];
        let sobe = match fora[0].cmp(&b'5') {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
            // Sem zeros no fim, há resto se houver outro dígito.
            std::cmp::Ordering::Equal => {
                fora.len() > 1 || quantos > 0 && (self.digitos[quantos - 1] - b'0') % 2 == 1
            }
        };
        self.digitos.truncate(quantos);
        if sobe {
            loop {
                match self.digitos.pop() {
                    Some(b'9') => {}
                    Some(digito) => {
                        self.digitos.push(digito + 1);
                        break;
                    }
                    None => {
                        self.digitos.push(b'1');
                        self.ponto += 1;
                        break;
                    }
                }
            }
        }
        self.aparar();
    }
}

/// O valor de `0,DÍGITOS * 10^ponto` no formato, e o que se perdeu.
pub fn de_decimal(formato: Formato, digitos: &[u8], ponto: i64) -> (u128, Perda) {
    // Mais que isto não muda o arredondamento de nenhum formato: basta saber que há resto.
    const DIGITOS_QUE_CONTAM: usize = 12_000;
    let inicio = digitos
        .iter()
        .position(|&d| d != b'0')
        .unwrap_or(digitos.len());
    let ponto = ponto - inicio as i64;
    let digitos = &digitos[inicio..];
    let (digitos, resto) = digitos.split_at(digitos.len().min(DIGITOS_QUE_CONTAM));
    let sobra = resto.iter().any(|&d| d != b'0');
    if digitos.is_empty() {
        return (0, Perda::Nenhuma);
    }
    let maior = i64::from(formato.vies()) / 3 + 2;
    if ponto > maior {
        return (formato.infinito(), Perda::Estourou);
    }
    if ponto < -maior - 40 {
        return (0, Perda::Zerou);
    }
    let mut numerador = Natural(Vec::new());
    for grupo in digitos.chunks(9) {
        let valor = grupo
            .iter()
            .fold(0, |soma, d| soma * 10 + u32::from(d - b'0'));
        numerador.multiplicar_e_somar(10u32.pow(grupo.len() as u32), valor);
    }
    let expoente = ponto - digitos.len() as i64;
    if expoente >= 0 {
        numerador.multiplicar_por_potencia_de_5(expoente as u32);
        let (altos, abaixo, mais) = numerador.altos();
        return formato.arredondar(altos, abaixo + expoente as i32, sobra || mais);
    }
    // n / 10^k = (n / 5^k) / 2^k, com o quociente em 120 bits, que bastam para o maior formato.
    const BITS: u32 = 120;
    let mut denominador = Natural::novo(1);
    denominador.multiplicar_por_potencia_de_5(expoente.unsigned_abs() as u32);
    let diferenca = numerador.bits() as i32 - denominador.bits() as i32;
    if diferenca < 0 {
        numerador.deslocar(diferenca.unsigned_abs());
    } else {
        denominador.deslocar(diferenca as u32);
    }
    let mut quociente = 0u128;
    for _ in 0..BITS {
        quociente <<= 1;
        if numerador.maior_ou_igual(&denominador) {
            numerador.subtrair(&denominador);
            quociente |= 1;
        }
        numerador.deslocar(1);
    }
    formato.arredondar(
        quociente,
        diferenca - (BITS as i32 - 1) + expoente as i32,
        sobra || !numerador.eh_zero(),
    )
}

/// A raiz quadrada de um `long double`, arredondada.
pub fn raiz(valor: RealLongo) -> RealLongo {
    let partes = Partes::from(valor);
    match partes.classe {
        Classe::Finito {
            significando: 0, ..
        } => valor,
        Classe::Infinito if !partes.negativo => valor,
        Classe::Nan => RealLongo(valor.0 | 1 << 111),
        _ if partes.negativo => RealLongo(LONG_DOUBLE.nan()),
        Classe::Finito {
            significando,
            expoente,
        } => {
            // Radicando com expoente par e o bit mais alto num dos dois primeiros; cada volta desce
            // dois bits dele e acha um da raiz.
            let zeros = significando.leading_zeros();
            let expoente = expoente - zeros as i32;
            let par = expoente.rem_euclid(2) as u32;
            let mut radicando = significando << zeros >> par;
            let expoente = expoente + par as i32;
            const BITS: i32 = 118;
            let (mut raiz, mut resto) = (0u128, 0u128);
            for _ in 0..BITS {
                resto = resto << 2 | radicando >> 126;
                radicando <<= 2;
                let tentativa = raiz << 2 | 1;
                raiz <<= 1;
                if resto >= tentativa {
                    resto -= tentativa;
                    raiz |= 1;
                }
            }
            RealLongo(
                LONG_DOUBLE
                    .arredondar(raiz, expoente / 2 + 64 - BITS, resto != 0)
                    .0,
            )
        }
        Classe::Infinito => unreachable!("o infinito negativo é tratado acima"),
    }
}

#[cfg(test)]
mod testes;
