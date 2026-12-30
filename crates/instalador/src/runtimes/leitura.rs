// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os Runtimes como uma procura os vê: o que eles são não muda no meio dela, e cada um é lido inteiro no
//! máximo uma vez.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::estado::Estado;
use super::{Runtimes, numero_do, ordem, tem_tudo};
use crate::Resultado;
use crate::origem::Numero;

pub(crate) struct Leitura<'a> {
    runtimes: &'a Runtimes,
    estado: Estado,
    /// Se a pessoa desistiu, também no meio da leitura de um Runtime.
    cancelado: &'a dyn Fn() -> bool,
    /// As versões já lidas, e se estavam inteiras.
    lidas: RefCell<BTreeMap<String, bool>>,
}

impl Leitura<'_> {
    pub fn nova<'a>(runtimes: &'a Runtimes, cancelado: &'a dyn Fn() -> bool) -> Leitura<'a> {
        Leitura {
            runtimes,
            estado: runtimes.estado(),
            cancelado,
            lidas: RefCell::default(),
        }
    }

    /// Se a versão está como foi instalada. Lê-la leva perto de um segundo. Erro se a pessoa desistiu.
    fn inteira(&self, nome: &str) -> Resultado<bool> {
        if let Some(inteira) = self.lidas.borrow().get(nome) {
            return Ok(*inteira);
        }
        let inteira = self.runtimes.confere_ou_para(nome, self.cancelado)?;
        self.lidas.borrow_mut().insert(nome.to_owned(), inteira);
        Ok(inteira)
    }

    /// Se o que esta leitura achou ainda é novidade agora: outro comando pode ter posto algo em vigor enquanto a
    /// procura esperava a rede.
    pub fn ainda_vale(&self, numero: &str) -> bool {
        let agora = Leitura::nova(self.runtimes, self.cancelado);
        let (antes, depois) = (&self.estado, &agora.estado);
        (antes.entradas, &antes.em_vigor) == (depois.entradas, &depois.em_vigor)
            || Numero::ler(numero) > ordem(&depois.numero) && agora.e_novidade(numero)
    }

    /// Se a versão com este número é a em vigor. Quem a acha numa procura viu que ela não está inteira.
    pub fn e_a_em_vigor(&self, numero: &str) -> bool {
        Numero::ler(numero) == ordem(&self.estado.numero)
    }

    /// Se a versão com este número é a que a pessoa tinha escolhido, e que um conserto trocou por outra.
    pub fn e_a_escolhida(&self, numero: &str) -> bool {
        self.estado.escolhida.is_some() && Numero::ler(numero) == ordem(&self.estado.escolhida)
    }

    /// Se é uma das que um conserto repõe antes de procurar outra: a em vigor, ou a que a pessoa tinha escolhido.
    pub fn e_a_da_pessoa(&self, numero: &str) -> bool {
        self.e_a_em_vigor(numero) || self.e_a_escolhida(numero)
    }

    /// Se a pessoa voltou de versão para a em vigor.
    pub fn voltou(&self) -> bool {
        self.estado.voltou_de.is_some()
    }

    /// Por que não baixar a versão com este número, se há um motivo. Uma mais velha que a maior que já entrou
    /// aqui, bem assinada quando saiu, traria de volta os defeitos dela. A própria maior serve, se nenhum dos
    /// Runtimes a tem inteira: só para saber isso eles são lidos.
    pub fn por_que_nao(&self, numero: &str) -> Resultado<Option<String>> {
        let novo = Some(Numero::ler(numero).ok_or("a versão não tem número")?);
        let (piso, maior) = self.estado.piso().unzip();
        let mut segura = novo < piso;
        if novo == piso {
            let instaladas = [self.runtimes.atual(), self.runtimes.anterior()];
            for nome in instaladas.into_iter().flatten() {
                let outro = ordem(&numero_do(&self.runtimes.caminho(&nome)));
                segura = segura || outro == novo && self.inteira(&nome)?;
            }
        }
        Ok(segura.then(|| {
            format!(
                "a versão {numero} não é mais nova que a {}, que já entrou neste computador",
                maior.unwrap_or_default()
            )
        }))
    }

    /// Se a versão com este número é novidade para quem não pediu nada, pelo que se vê sem ler os Runtimes. A de
    /// que a pessoa voltou não é.
    pub fn e_novidade(&self, numero: &str) -> bool {
        let (novo, estado) = (Numero::ler(numero), &self.estado);
        let em_vigor = ordem(&estado.numero);
        let falta_um_pedaco = || {
            let atual = self.runtimes.em_vigor();
            atual.is_some_and(|atual| !tem_tudo(&atual))
        };
        novo >= estado.piso().map(|(piso, _)| piso)
            && novo > ordem(&estado.voltou_de)
            && (novo > em_vigor || novo == em_vigor && falta_um_pedaco())
    }

    /// O nome e o número da versão guardada, se ela é melhor que a em vigor: mais nova, ou a mesma e só ela
    /// inteira. Voltar a ela não baixa nada.
    pub fn guardada_melhor(&self) -> Resultado<Option<(String, String)>> {
        let runtimes = self.runtimes;
        let (Some(atual), Some(anterior)) = (runtimes.atual(), runtimes.anterior()) else {
            return Ok(None);
        };
        let numero = numero_do(&runtimes.caminho(&anterior));
        let (da_atual, da_anterior) = (ordem(&self.estado.numero), ordem(&numero));
        let melhor = da_anterior > da_atual || da_anterior == da_atual && !self.inteira(&atual)?;
        let serve = melhor && self.inteira(&anterior)?;
        Ok(numero.filter(|_| serve).map(|numero| (anterior, numero)))
    }
}
