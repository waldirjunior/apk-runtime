// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os mapas de caracteres de teclado (arquivos .kcm do Android, Degrau B, B.6): o que cada tecla
//! produz com cada combinação de modificadores, lido do formato do KeyCharacterMap do libinput, para
//! os nativos de android.view.KeyCharacterMap em glue/jni. O leitor aceita o que o mapa do teclado
//! virtual (Virtual.kcm) usa: o tipo do teclado, os blocos de tecla com rótulo, comportamentos por
//! combinação de modificadores, caracteres literais, `none` e `fallback`. O resto do formato
//! (`map`, `number`, `replace`) e o que não for do formato são recusados com o arquivo e a linha.
//! As tabelas de códigos de tecla e de bits meta vêm dos cabeçalhos do NDK, gerados pelo build.rs.

use std::collections::BTreeMap;
use std::fmt;

#[allow(
    dead_code,
    reason = "tabelas geradas dos cabeçalhos do NDK, usadas só em parte"
)]
mod tabelas {
    include!(concat!(env!("OUT_DIR"), "/teclas.rs"));
}

pub(crate) use tabelas::*;

/// O tipo de teclado, com os valores de KeyCharacterMap.NUMERIC e seguintes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum TipoDeTeclado {
    Numerico = 1,
    Preditivo = 2,
    Alfabetico = 3,
    Completo = 4,
    FuncaoEspecial = 5,
}

/// O que uma tecla faz numa combinação de modificadores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Comportamento {
    meta: i32,
    caractere: u16,
    reserva: Option<i32>,
}

#[derive(Debug, Default)]
struct Tecla {
    rotulo: u16,
    numero: u16,
    /// Na ordem em que aparecem no arquivo; a busca vai do último ao primeiro, como o libinput.
    comportamentos: Vec<Comportamento>,
}

/// Uma tecla que digita parte de um texto: o código, as modificadoras apertadas com ela e se ela é
/// apertada ou solta.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TeclaDoTexto {
    pub codigo: i32,
    pub modificadoras: i32,
    pub desce: bool,
}

/// As modificadoras que um mapa pede para dar um caractere: a tecla, o bit de qualquer das duas e o
/// da esquerda, que é a que se aperta.
const MODIFICADORAS_DO_TEXTO: &[(&str, i32, i32)] = &[
    ("SHIFT_LEFT", AMETA_SHIFT_ON, AMETA_SHIFT_LEFT_ON),
    ("ALT_LEFT", AMETA_ALT_ON, AMETA_ALT_LEFT_ON),
    ("CTRL_LEFT", AMETA_CTRL_ON, AMETA_CTRL_LEFT_ON),
    ("META_LEFT", AMETA_META_ON, AMETA_META_LEFT_ON),
];

#[derive(Debug)]
pub struct MapaDeTeclas {
    tipo: TipoDeTeclado,
    teclas: BTreeMap<i32, Tecla>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ErroDeLeitura {
    pub arquivo: String,
    pub linha: usize,
    pub mensagem: String,
}

impl fmt::Display for ErroDeLeitura {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.arquivo, self.linha, self.mensagem)
    }
}

impl std::error::Error for ErroDeLeitura {}

const MODIFICADORES: &[(&str, i32)] = &[
    ("shift", AMETA_SHIFT_ON),
    ("lshift", AMETA_SHIFT_LEFT_ON),
    ("rshift", AMETA_SHIFT_RIGHT_ON),
    ("alt", AMETA_ALT_ON),
    ("lalt", AMETA_ALT_LEFT_ON),
    ("ralt", AMETA_ALT_RIGHT_ON),
    ("ctrl", AMETA_CTRL_ON),
    ("lctrl", AMETA_CTRL_LEFT_ON),
    ("rctrl", AMETA_CTRL_RIGHT_ON),
    ("meta", AMETA_META_ON),
    ("lmeta", AMETA_META_LEFT_ON),
    ("rmeta", AMETA_META_RIGHT_ON),
    ("sym", AMETA_SYM_ON),
    ("fn", AMETA_FUNCTION_ON),
    ("capslock", AMETA_CAPS_LOCK_ON),
    ("numlock", AMETA_NUM_LOCK_ON),
    ("scrolllock", AMETA_SCROLL_LOCK_ON),
];

/// O código `AKEYCODE_*` do NDK, pelo nome sem o prefixo.
fn codigo_de_tecla(nome: &str) -> Option<i32> {
    CODIGOS_DE_TECLA
        .iter()
        .find(|(rotulo, _)| *rotulo == nome)
        .map(|(_, codigo)| *codigo)
}

/// O código de uma tecla que o NDK tem.
pub(crate) fn codigo_do_ndk(nome: &str) -> i32 {
    codigo_de_tecla(nome).unwrap_or_else(|| panic!("AKEYCODE_{nome} não existe no NDK"))
}

fn eh_espaco(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r')
}

/// O que falta ler de uma linha.
struct Linha<'a> {
    resto: &'a str,
}

impl<'a> Linha<'a> {
    fn pular_espacos(&mut self) {
        self.resto = self.resto.trim_start_matches(eh_espaco);
    }

    /// Fim da linha ou comentário.
    fn no_fim(&self) -> bool {
        self.resto.is_empty() || self.resto.starts_with('#')
    }

    fn palavra(&mut self, delimitadores: fn(char) -> bool) -> &'a str {
        let fim = self.resto.find(delimitadores).unwrap_or(self.resto.len());
        let (palavra, resto) = self.resto.split_at(fim);
        self.resto = resto;
        palavra
    }

    fn proximo(&mut self) -> Option<char> {
        let mut caracteres = self.resto.chars();
        let c = caracteres.next()?;
        self.resto = caracteres.as_str();
        Some(c)
    }
}

struct Leitor<'a> {
    arquivo: &'a str,
    linha: usize,
    tipo: Option<TipoDeTeclado>,
    teclas: BTreeMap<i32, Tecla>,
    tecla_aberta: Option<i32>,
}

impl Leitor<'_> {
    fn erro(&self, mensagem: impl Into<String>) -> ErroDeLeitura {
        ErroDeLeitura {
            arquivo: self.arquivo.to_owned(),
            linha: self.linha,
            mensagem: mensagem.into(),
        }
    }

    fn ler_linha(&mut self, linha: &mut Linha<'_>) -> Result<(), ErroDeLeitura> {
        match self.tecla_aberta {
            None => {
                let palavra = linha.palavra(eh_espaco);
                linha.pular_espacos();
                match palavra {
                    "type" => self.ler_tipo(linha)?,
                    "key" => self.abrir_tecla(linha)?,
                    "map" => {
                        return Err(self.erro("diretiva 'map' não atendida pelo Runtime"));
                    }
                    outra => {
                        return Err(self.erro(format!("esperava uma diretiva, veio '{outra}'")));
                    }
                }
            }
            Some(codigo) => self.ler_propriedade(codigo, linha)?,
        }
        linha.pular_espacos();
        if !linha.no_fim() {
            return Err(self.erro(format!("esperava o fim da linha, veio '{}'", linha.resto)));
        }
        Ok(())
    }

    fn ler_tipo(&mut self, linha: &mut Linha<'_>) -> Result<(), ErroDeLeitura> {
        if self.tipo.is_some() {
            return Err(self.erro("tipo de teclado declarado duas vezes"));
        }
        let tipo = match linha.palavra(eh_espaco) {
            "NUMERIC" => TipoDeTeclado::Numerico,
            "PREDICTIVE" => TipoDeTeclado::Preditivo,
            "ALPHA" => TipoDeTeclado::Alfabetico,
            "FULL" => TipoDeTeclado::Completo,
            "SPECIAL_FUNCTION" => TipoDeTeclado::FuncaoEspecial,
            "OVERLAY" => return Err(self.erro("um mapa base não pode ser do tipo OVERLAY")),
            outro => return Err(self.erro(format!("tipo de teclado desconhecido: '{outro}'"))),
        };
        self.tipo = Some(tipo);
        Ok(())
    }

    fn abrir_tecla(&mut self, linha: &mut Linha<'_>) -> Result<(), ErroDeLeitura> {
        let nome = linha.palavra(eh_espaco);
        let codigo = codigo_de_tecla(nome)
            .ok_or_else(|| self.erro(format!("tecla desconhecida: '{nome}'")))?;
        if self.teclas.contains_key(&codigo) {
            return Err(self.erro(format!("tecla '{nome}' descrita duas vezes")));
        }
        linha.pular_espacos();
        let chave = linha.palavra(eh_espaco);
        if chave != "{" {
            return Err(self.erro(format!("esperava '{{' depois de '{nome}', veio '{chave}'")));
        }
        self.teclas.insert(codigo, Tecla::default());
        self.tecla_aberta = Some(codigo);
        Ok(())
    }

    fn modificadores(&self, palavra: &str) -> Result<i32, ErroDeLeitura> {
        if palavra == "base" {
            return Ok(0);
        }
        let mut combinados = 0;
        for parte in palavra.split('+') {
            let bit = MODIFICADORES
                .iter()
                .find(|(nome, _)| *nome == parte)
                .map(|(_, bit)| *bit)
                .ok_or_else(|| {
                    self.erro(format!(
                        "esperava uma propriedade ou modificador, veio '{palavra}'"
                    ))
                })?;
            if combinados & bit != 0 {
                return Err(self.erro(format!("modificador repetido em '{palavra}'")));
            }
            combinados |= bit;
        }
        Ok(combinados)
    }

    fn ler_propriedade(&mut self, codigo: i32, linha: &mut Linha<'_>) -> Result<(), ErroDeLeitura> {
        let delimitador = |c: char| eh_espaco(c) || c == ',' || c == ':';
        let primeira = linha.palavra(delimitador);
        if primeira == "}" {
            self.tecla_aberta = None;
            self.completar(codigo);
            return Ok(());
        }
        // Os nomes das propriedades, separados por vírgula, até os dois-pontos.
        let mut rotulo = false;
        let mut metas = Vec::new();
        let mut palavra = primeira;
        loop {
            match palavra {
                "label" => rotulo = true,
                "number" => return Err(self.erro("propriedade 'number' não atendida pelo Runtime")),
                outra => metas.push(self.modificadores(outra)?),
            }
            linha.pular_espacos();
            match linha.proximo() {
                Some(':') => break,
                Some(',') => {
                    linha.pular_espacos();
                    palavra = linha.palavra(delimitador);
                }
                _ => return Err(self.erro("esperava ',' ou ':' depois do nome da propriedade")),
            }
        }
        let comportamento = self.ler_comportamento(linha)?;
        let tecla = self
            .teclas
            .get_mut(&codigo)
            .expect("tecla aberta registrada");
        if rotulo {
            if tecla.rotulo != 0 {
                return Err(self.erro("rótulo repetido na tecla"));
            }
            tecla.rotulo = comportamento.caractere;
        }
        for meta in metas {
            if tecla.comportamentos.iter().any(|c| c.meta == meta) {
                return Err(
                    self.erro("comportamento repetido para a mesma combinação de modificadores")
                );
            }
            tecla.comportamentos.push(Comportamento {
                meta,
                ..comportamento
            });
        }
        Ok(())
    }

    fn ler_comportamento(&self, linha: &mut Linha<'_>) -> Result<Comportamento, ErroDeLeitura> {
        let mut comportamento = Comportamento {
            meta: 0,
            caractere: 0,
            reserva: None,
        };
        let mut tem_caractere = false;
        loop {
            linha.pular_espacos();
            if linha.no_fim() {
                break;
            }
            if linha.resto.starts_with('\'') {
                let caractere = self.ler_literal(linha)?;
                if tem_caractere {
                    return Err(self.erro("mais de um caractere ou 'none' no mesmo comportamento"));
                }
                comportamento.caractere = caractere;
                tem_caractere = true;
                continue;
            }
            match linha.palavra(eh_espaco) {
                "none" => {
                    if tem_caractere {
                        return Err(
                            self.erro("mais de um caractere ou 'none' no mesmo comportamento")
                        );
                    }
                    tem_caractere = true;
                }
                "fallback" => {
                    linha.pular_espacos();
                    let nome = linha.palavra(eh_espaco);
                    let codigo = codigo_de_tecla(nome).ok_or_else(|| {
                        self.erro(format!("tecla desconhecida no fallback: '{nome}'"))
                    })?;
                    if comportamento.reserva.is_some() {
                        return Err(self.erro("mais de um fallback no mesmo comportamento"));
                    }
                    comportamento.reserva = Some(codigo);
                }
                "replace" => {
                    return Err(self.erro("comportamento 'replace' não atendido pelo Runtime"));
                }
                outra => {
                    return Err(self.erro(format!("esperava um comportamento, veio '{outra}'")));
                }
            }
        }
        if !tem_caractere && comportamento.reserva.is_none() {
            return Err(self.erro("esperava um comportamento depois de ':'"));
        }
        Ok(comportamento)
    }

    fn ler_literal(&self, linha: &mut Linha<'_>) -> Result<u16, ErroDeLeitura> {
        let malformado = || self.erro("caractere literal malformado");
        linha.proximo();
        let caractere = match linha.proximo().ok_or_else(malformado)? {
            '\\' => match linha.proximo().ok_or_else(malformado)? {
                'n' => u16::from(b'\n'),
                't' => u16::from(b'\t'),
                '\\' => u16::from(b'\\'),
                '\'' => u16::from(b'\''),
                '"' => u16::from(b'"'),
                'u' => {
                    let mut valor = 0u16;
                    for _ in 0..4 {
                        let digito = linha
                            .proximo()
                            .and_then(|c| c.to_digit(16))
                            .ok_or_else(malformado)?;
                        valor = (valor << 4) | digito as u16;
                    }
                    valor
                }
                _ => return Err(malformado()),
            },
            c @ ' '..='~' if c != '\'' => c as u16,
            _ => return Err(malformado()),
        };
        if linha.proximo() != Some('\'')
            || !(linha.resto.is_empty() || linha.resto.starts_with(eh_espaco))
        {
            return Err(malformado());
        }
        if caractere == 0 {
            return Err(self.erro("caractere literal nulo"));
        }
        Ok(caractere)
    }

    /// O número da tecla, quando o arquivo não o dá: o dígito, ou o símbolo de discagem, que a
    /// tecla produz em alguma combinação, como o libinput.
    fn completar(&mut self, codigo: i32) {
        let tecla = self
            .teclas
            .get_mut(&codigo)
            .expect("tecla aberta registrada");
        let mut digito = 0;
        let mut simbolo = 0;
        for comportamento in &tecla.comportamentos {
            let Ok(c) = u8::try_from(comportamento.caractere) else {
                continue;
            };
            match c {
                b'0'..=b'9' => digito = comportamento.caractere,
                b'(' | b')' | b'#' | b'*' | b'-' | b'+' | b',' | b'.' | b'\'' | b':' | b';'
                | b'/' => {
                    simbolo = comportamento.caractere;
                }
                _ => {}
            }
        }
        tecla.numero = if digito != 0 { digito } else { simbolo };
    }
}

impl MapaDeTeclas {
    /// Lê um mapa base; `arquivo` só nomeia o mapa nos erros.
    pub fn ler(arquivo: &str, texto: &str) -> Result<MapaDeTeclas, ErroDeLeitura> {
        let mut leitor = Leitor {
            arquivo,
            linha: 0,
            tipo: None,
            teclas: BTreeMap::new(),
            tecla_aberta: None,
        };
        for (indice, conteudo) in texto.lines().enumerate() {
            leitor.linha = indice + 1;
            let mut linha = Linha { resto: conteudo };
            linha.pular_espacos();
            if !linha.no_fim() {
                leitor.ler_linha(&mut linha)?;
            }
        }
        if leitor.tecla_aberta.is_some() {
            return Err(leitor.erro("descrição de tecla sem '}' no fim do arquivo"));
        }
        let tipo = leitor
            .tipo
            .ok_or_else(|| leitor.erro("falta a declaração 'type' do teclado"))?;
        Ok(MapaDeTeclas {
            tipo,
            teclas: leitor.teclas,
        })
    }

    pub fn tipo(&self) -> TipoDeTeclado {
        self.tipo
    }

    pub fn teclas(&self) -> usize {
        self.teclas.len()
    }

    /// O caractere que a tecla produz com o estado meta (já normalizado pelo Java), ou 0.
    pub fn caractere(&self, codigo: i32, meta: i32) -> u16 {
        self.comportamento(codigo, meta).map_or(0, |c| c.caractere)
    }

    pub fn rotulo(&self, codigo: i32) -> u16 {
        self.teclas.get(&codigo).map_or(0, |t| t.rotulo)
    }

    pub fn numero(&self, codigo: i32) -> u16 {
        self.teclas.get(&codigo).map_or(0, |t| t.numero)
    }

    /// As teclas, apertadas e soltas, que digitam o texto em UTF-16 neste teclado, com as
    /// modificadoras em volta de cada caractere, como o `KeyCharacterMap::getEvents` do Android; nulo
    /// se um caractere não tem tecla.
    pub fn teclas_do_texto(&self, texto: &[u16]) -> Option<Vec<TeclaDoTexto>> {
        let mut teclas = Vec::new();
        for &caractere in texto {
            let (codigo, meta) = self.tecla_do_caractere(caractere)?;
            let mut apertadas = 0;
            let mut por = |codigo, modificadoras, desce| {
                teclas.push(TeclaDoTexto {
                    codigo,
                    modificadoras,
                    desce,
                });
            };
            let modificadoras: Vec<(i32, i32)> = MODIFICADORAS_DO_TEXTO
                .iter()
                .filter(|(_, qualquer, _)| meta & qualquer != 0)
                .map(|&(nome, qualquer, esquerda)| (codigo_do_ndk(nome), qualquer | esquerda))
                .collect();
            for &(codigo, bits) in &modificadoras {
                apertadas |= bits;
                por(codigo, apertadas, true);
            }
            por(codigo, apertadas, true);
            por(codigo, apertadas, false);
            for &(codigo, bits) in modificadoras.iter().rev() {
                apertadas &= !bits;
                por(codigo, apertadas, false);
            }
        }
        Some(teclas)
    }

    /// A tecla de menor código que dá o caractere, e com que modificadoras: das combinações dela que
    /// o dão, a primeira do mapa, que é a mais geral.
    fn tecla_do_caractere(&self, caractere: u16) -> Option<(i32, i32)> {
        self.teclas.iter().find_map(|(codigo, tecla)| {
            tecla
                .comportamentos
                .iter()
                .find(|c| caractere != 0 && c.caractere == caractere)
                .map(|c| (*codigo, c.meta))
        })
    }

    fn comportamento(&self, codigo: i32, meta: i32) -> Option<&Comportamento> {
        self.teclas
            .get(&codigo)?
            .comportamentos
            .iter()
            .rev()
            .find(|c| combina(meta, c.meta))
    }
}

/// Se o estado meta do evento atende o do comportamento: tem todos os bits dele e, de CTRL, ALT e
/// META, nenhum além dos que o comportamento pede (o bit geral cobre o esquerdo e o direito).
fn combina(do_evento: i32, do_comportamento: i32) -> bool {
    if do_evento & do_comportamento != do_comportamento {
        return false;
    }
    const EXATOS: i32 = AMETA_CTRL_ON
        | AMETA_CTRL_LEFT_ON
        | AMETA_CTRL_RIGHT_ON
        | AMETA_ALT_ON
        | AMETA_ALT_LEFT_ON
        | AMETA_ALT_RIGHT_ON
        | AMETA_META_ON
        | AMETA_META_LEFT_ON
        | AMETA_META_RIGHT_ON;
    let mut sobra = do_evento & !do_comportamento & EXATOS;
    for (geral, lados) in [
        (AMETA_CTRL_ON, AMETA_CTRL_LEFT_ON | AMETA_CTRL_RIGHT_ON),
        (AMETA_ALT_ON, AMETA_ALT_LEFT_ON | AMETA_ALT_RIGHT_ON),
        (AMETA_META_ON, AMETA_META_LEFT_ON | AMETA_META_RIGHT_ON),
    ] {
        if do_comportamento & geral != 0 {
            sobra &= !lados;
        } else if do_comportamento & lados != 0 {
            sobra &= !geral;
        }
    }
    sobra == 0
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O mapa do teclado virtual do frameworks/base, pelos fontes do AOSP (FONTES, ou fontes/ na
    /// raiz do repositório).
    fn virtual_kcm() -> String {
        let fontes = std::env::var_os("FONTES").map_or_else(
            || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fontes"),
            std::path::PathBuf::from,
        );
        std::fs::read_to_string(fontes.join("aosp/frameworks/base/data/keyboards/Virtual.kcm"))
            .expect("Virtual.kcm; rode scripts/baixar-aosp")
    }

    fn codigo(nome: &str) -> i32 {
        codigo_de_tecla(nome).unwrap()
    }

    fn erro(texto: &str) -> ErroDeLeitura {
        MapaDeTeclas::ler("teste.kcm", texto).unwrap_err()
    }

    #[test]
    fn o_mapa_do_teclado_virtual_carrega_inteiro() {
        let virtual_kcm = virtual_kcm();
        let mapa = MapaDeTeclas::ler("Virtual.kcm", &virtual_kcm).unwrap();
        assert_eq!(mapa.tipo(), TipoDeTeclado::Completo);
        assert_eq!(
            mapa.teclas(),
            virtual_kcm
                .lines()
                .filter(|l| l.starts_with("key "))
                .count()
        );
        let a = codigo("A");
        assert_eq!(a, 29);
        assert_eq!(mapa.caractere(a, 0), u16::from(b'a'));
        assert_eq!(
            mapa.caractere(a, AMETA_SHIFT_ON | AMETA_SHIFT_LEFT_ON),
            u16::from(b'A')
        );
        assert_eq!(mapa.caractere(a, AMETA_CAPS_LOCK_ON), u16::from(b'A'));
        assert_eq!(
            mapa.caractere(a, AMETA_SHIFT_ON | AMETA_CAPS_LOCK_ON),
            u16::from(b'a')
        );
        assert_eq!(mapa.caractere(a, AMETA_CTRL_ON), 0);
        assert_eq!(mapa.rotulo(a), u16::from(b'A'));
        assert_eq!(mapa.caractere(codigo("C"), AMETA_ALT_ON), 0x00e7);
        assert_eq!(
            mapa.caractere(codigo("C"), AMETA_ALT_ON | AMETA_SHIFT_ON),
            0x00c7
        );
        assert_eq!(mapa.numero(codigo("2")), u16::from(b'2'));
        assert_eq!(mapa.caractere(codigo("ENTER"), 0), u16::from(b'\n'));
        assert_eq!(mapa.caractere(codigo("NUMPAD_ENTER"), 0), u16::from(b'\n'));
    }

    #[test]
    fn o_que_o_leitor_nao_conhece_da_erro_com_a_linha() {
        let e = erro("type FULL\n\nmapa A {\n}\n");
        assert_eq!(
            (e.linha, e.mensagem.as_str()),
            (3, "esperava uma diretiva, veio 'mapa'")
        );
        assert_eq!(
            e.to_string(),
            "teste.kcm:3: esperava uma diretiva, veio 'mapa'"
        );
        assert_eq!(erro("type FULL\nmap key 1 ESCAPE\n").linha, 2);
        let e = erro("type FULL\nkey TECLA_QUE_NAO_EXISTE {\n}\n");
        assert_eq!(
            (e.linha, e.mensagem.as_str()),
            (2, "tecla desconhecida: 'TECLA_QUE_NAO_EXISTE'")
        );
        let e = erro("type FULL\nkey A {\n    hyper: 'a'\n}\n");
        assert_eq!(e.linha, 3);
        let e = erro("type FULL\nkey A {\n    base: replace B\n}\n");
        assert_eq!(
            (e.linha, e.mensagem.as_str()),
            (3, "comportamento 'replace' não atendido pelo Runtime")
        );
        assert_eq!(erro("type FULL\nkey A {\n    base: 'ab'\n}\n").linha, 3);
        assert_eq!(erro("type FULL\nkey A {\n    base: 'a' 'b'\n}\n").linha, 3);
        assert_eq!(erro("type TECLADO\n").linha, 1);
        assert_eq!(erro("type FULL\ntype FULL\n").linha, 2);
        assert_eq!(
            erro("key A {\n}\n").mensagem,
            "falta a declaração 'type' do teclado"
        );
    }

    #[test]
    fn arquivo_truncado_da_erro_na_ultima_linha() {
        let inteiro = "type FULL\nkey A {\n    base: 'a'\n}\n";
        let e = erro(&inteiro[..inteiro.len() - 2]);
        assert_eq!(
            (e.linha, e.mensagem.as_str()),
            (3, "descrição de tecla sem '}' no fim do arquivo")
        );
        let virtual_kcm = virtual_kcm();
        let corte = virtual_kcm.find("key B {").unwrap() + "key B {\n    label:".len();
        let e = MapaDeTeclas::ler("Virtual.kcm", &virtual_kcm[..corte]).unwrap_err();
        assert_eq!(e.linha, virtual_kcm[..corte].lines().count());
    }

    #[test]
    fn as_teclas_de_um_texto_com_as_modificadoras_em_volta() {
        let mapa = MapaDeTeclas::ler("Virtual.kcm", &virtual_kcm()).unwrap();
        let texto: Vec<u16> = "a B".encode_utf16().collect();
        let tecla = |nome, modificadoras, desce| TeclaDoTexto {
            codigo: codigo(nome),
            modificadoras,
            desce,
        };
        let shift = AMETA_SHIFT_ON | AMETA_SHIFT_LEFT_ON;
        assert_eq!(
            mapa.teclas_do_texto(&texto).unwrap(),
            [
                tecla("A", 0, true),
                tecla("A", 0, false),
                tecla("SPACE", 0, true),
                tecla("SPACE", 0, false),
                tecla("SHIFT_LEFT", shift, true),
                tecla("B", shift, true),
                tecla("B", shift, false),
                tecla("SHIFT_LEFT", 0, false),
            ]
        );
        let sem_tecla: Vec<u16> = "aé".encode_utf16().collect();
        assert_eq!(mapa.teclas_do_texto(&sem_tecla), None);
    }

    #[test]
    fn modificadores_exatos_e_o_ultimo_comportamento_primeiro() {
        let mapa = MapaDeTeclas::ler(
            "teste.kcm",
            "type ALPHA\nkey Q {\n    base: 'q'\n    lalt: '1'\n    alt: '2' # comentário\n}\n",
        )
        .unwrap();
        let q = codigo("Q");
        assert_eq!(mapa.tipo(), TipoDeTeclado::Alfabetico);
        assert_eq!(
            mapa.caractere(q, AMETA_ALT_ON | AMETA_ALT_LEFT_ON),
            u16::from(b'2')
        );
        assert_eq!(mapa.caractere(q, AMETA_ALT_LEFT_ON), u16::from(b'1'));
        assert_eq!(mapa.caractere(q, AMETA_ALT_ON | AMETA_CTRL_ON), 0);
        assert_eq!(mapa.numero(q), u16::from(b'2'));
    }
}
