// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que não pode depender de um Runtime estar inteiro: o maior número que já entrou neste computador, as
//! chaves que vieram com ele e, se a pessoa voltou de versão, de qual ela voltou.
//!
//! O arquivo é escrito na mesma troca que põe uma versão em vigor. Sem ele, ou com ele estragado, vale o que se
//! lê dos Runtimes que estão inteiros, e ele é refeito.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use instalacao::json;
use sha2::{Digest, Sha256};

use super::lista::{self, hexadecimal};
use super::{numero_do, ordem};
use crate::origem::Numero;
use crate::origem::runtime::CHAVES;

const FORMATO: &str = "apk-runtime estado 1";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Estado {
    /// A versão que estava em vigor quando isto foi escrito. Se é outra, quem a pôs não conhecia este arquivo.
    pub em_vigor: Option<String>,
    /// O número dela.
    pub numero: Option<String>,
    /// O maior número que já entrou.
    pub maior: Option<String>,
    /// As chaves que vieram com ele, como `ChavePublica` as escreve.
    pub chaves: Vec<String>,
    /// O número da versão de que a pessoa voltou para a em vigor.
    pub voltou_de: Option<String>,
    /// O número da versão que a pessoa tinha escolhido ao voltar, se um conserto pôs outra no lugar dela.
    pub escolhida: Option<String>,
    /// Quantas vezes algo entrou aqui, também a mesma versão refeita. Diz se o que se leu antes ainda vale.
    pub entradas: i64,
    /// Por versão, quais arquivos dela tinham a marca de executável quando ela entrou, como `marcas` diz. O nome da
    /// versão sai do conteúdo, e não cobre isso.
    pub marcas: BTreeMap<String, String>,
}

impl Estado {
    /// Nada se o arquivo falta ou não está como foi escrito: a primeira linha é o resumo do resto.
    pub fn ler(arquivo: &Path) -> Option<Estado> {
        let escrito = fs::read_to_string(arquivo).ok()?;
        let (resumo, texto) = escrito.split_once('\n')?;
        if resumo != hexadecimal(&Sha256::digest(texto)) {
            return None;
        }
        let lido = json::valor(texto).ok()?;
        let campo = |nome: &str| lido.campo(nome)?.como_texto().map(str::to_owned);
        if campo("formato")? != FORMATO {
            return None;
        }
        let chaves = lido.campo("chaves")?.como_lista()?.iter();
        let marcas = lido.campo("marcas")?.como_lista()?.iter();
        let marcas = marcas.filter_map(|m| m.como_texto()?.split_once(' '));
        Some(Estado {
            em_vigor: campo("em_vigor"),
            numero: campo("numero"),
            maior: campo("maior"),
            chaves: chaves
                .filter_map(|c| c.como_texto().map(str::to_owned))
                .collect(),
            voltou_de: campo("voltou_de"),
            escolhida: campo("escolhida"),
            entradas: lido.campo("entradas")?.como_inteiro()?,
            marcas: marcas
                .map(|(versao, marcas)| (versao.to_owned(), marcas.to_owned()))
                .collect(),
        })
    }

    pub fn escrever(&self) -> String {
        let campo = |nome: &str, valor: &Option<String>| {
            let valor = valor.as_ref()?;
            Some(format!("\"{nome}\": {}", json::texto(valor)))
        };
        let chaves: Vec<String> = self.chaves.iter().map(|c| json::texto(c)).collect();
        let marcas = self.marcas.iter();
        let marcas: Vec<String> = marcas
            .map(|(versao, marcas)| json::texto(&format!("{versao} {marcas}")))
            .collect();
        let campos = [
            Some(format!("\"formato\": \"{FORMATO}\"")),
            campo("em_vigor", &self.em_vigor),
            campo("numero", &self.numero),
            campo("maior", &self.maior),
            Some(format!("\"chaves\": [{}]", chaves.join(", "))),
            campo("voltou_de", &self.voltou_de),
            campo("escolhida", &self.escolhida),
            Some(format!("\"entradas\": {}", self.entradas)),
            Some(format!("\"marcas\": [{}]", marcas.join(", "))),
        ];
        let campos: Vec<String> = campos.into_iter().flatten().collect();
        let texto = format!("{{{}}}\n", campos.join(", "));
        format!("{}\n{texto}", hexadecimal(&Sha256::digest(&texto)))
    }

    /// Conta um Runtime inteiro, que entra ou que já está aqui. O número dele só sobe o que se sabia, e as chaves
    /// só mudam com as de um que não é mais velho.
    pub fn contar(&mut self, runtime: &Path) {
        let Some(numero) = numero_do(runtime).filter(|n| Numero::ler(n).is_some()) else {
            return;
        };
        if Numero::ler(&numero) < ordem(&self.maior) {
            return;
        }
        self.maior = Some(numero);
        if let Some(chaves) = chaves_do(runtime) {
            self.chaves = chaves;
        }
    }

    /// Abaixo deste número, nenhuma versão é baixada. Vem com o texto dele.
    pub fn piso(&self) -> Option<(Numero, &str)> {
        let numeros = [&self.maior, &self.numero].into_iter().flatten();
        let lidos = numeros.filter_map(|texto| Some((Numero::ler(texto)?, texto.as_str())));
        lidos.max()
    }
}

/// As chaves que um Runtime traz. O arquivo sem nada, nem uma linha que diga que ainda não há chave, é o de um
/// Runtime estragado, e não diz nada.
fn chaves_do(runtime: &Path) -> Option<Vec<String>> {
    let texto = fs::read_to_string(runtime.join(CHAVES)).ok()?;
    if texto.trim().is_empty() {
        return None;
    }
    let chaves = lista::chaves(&texto).ok()?;
    Some(chaves.iter().map(lista::ChavePublica::escrever).collect())
}
