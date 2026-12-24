// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos fusos no Windows: as regras da base da IANA e o aviso de mudança.

use crate::falta::{falta, parar};

pub struct Regras(());

impl Regras {
    pub fn de_nome(_nome: &str) -> Option<Regras> {
        parar("fuso::zona::Regras::de_nome")
    }

    pub fn nome(&self) -> String {
        parar("fuso::zona::Regras::nome")
    }

    pub fn siglas(&self) -> [String; 2] {
        parar("fuso::zona::Regras::siglas")
    }

    pub fn diferenca_do_utc(&self, _segundos: i64) -> i64 {
        parar("fuso::zona::Regras::diferenca_do_utc")
    }

    pub fn de_verao(&self, _segundos: i64) -> bool {
        parar("fuso::zona::Regras::de_verao")
    }
}

falta! {
    "fuso::zona";
    pub fn acompanhar(mudou: impl Fn(Regras) + Clone + 'static);
    pub fn campos_do_utc(segundos: i64) -> Option<[i32; 8]>;
    pub fn utc_dos_campos(campos: [i32; 6]) -> Option<i64>;
}
