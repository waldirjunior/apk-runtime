// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Um pedido HTTP do Instalador, pela rede do sistema: um GET, sem conta, sem cookies, sem cache e sem
//! nada que diga quem é a pessoa ou qual é o computador ([ADR 0049]).
//!
//! O que cada sistema entrega em [`pedir`]:
//!
//! - confere o certificado do servidor como o resto do sistema, e passa pelo proxy que ele tiver;
//! - **não segue redirecionamento**: o 3xx volta como qualquer resposta, e quem chama decide se o outro
//!   endereço serve. É o que mantém essa regra num lugar só, igual em todos os sistemas;
//! - manda só os cabeçalhos do pedido e os de [`FIXOS`], além dos que o HTTP exige, e não deixa nada em
//!   disco;
//! - entrega os bytes na ordem em que chegam, na thread de quem chamou, e não junta a resposta inteira
//!   na memória;
//! - termina com erro se a conexão cai antes do fim que o servidor anunciou, se ele para de mandar por
//!   [`PARADA`], se o prazo acaba ou se quem recebe devolve erro.
//!
//! [ADR 0049]: ../../../docs/adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md

use std::time::Duration;

#[cfg_attr(target_os = "macos", path = "transferencia/macos.rs")]
#[cfg_attr(target_os = "linux", path = "transferencia/linux.rs")]
#[cfg_attr(target_os = "windows", path = "transferencia/windows.rs")]
mod do_sistema;
#[cfg(test)]
#[path = "transferencia/linux.rs"]
mod no_linux;
#[cfg(all(test, target_os = "macos"))]
mod testes;

pub use do_sistema::pedir;

/// Os cabeçalhos iguais em todo pedido. Sem eles, o sistema poria a versão dele e os idiomas da pessoa; e
/// comprimida, a resposta não teria o tamanho anunciado.
pub const FIXOS: [(&str, &str); 3] = [
    ("User-Agent", "APK-Runtime"),
    ("Accept-Language", "*"),
    ("Accept-Encoding", "identity"),
];

/// Quanto tempo o servidor pode ficar sem mandar nada.
pub const PARADA: Duration = Duration::from_secs(30);

/// De quanto em quanto tempo se confere se o pedido foi cancelado.
pub const CONFERENCIA: Duration = Duration::from_millis(100);

pub struct Pedido<'a> {
    pub endereco: &'a str,
    pub cabecalhos: &'a [(&'a str, &'a str)],
    /// Quanto o pedido inteiro pode durar.
    pub prazo: Duration,
    /// Se quem pediu desistiu. É perguntado mais de uma vez por segundo, também com a rede parada.
    pub cancelado: &'a dyn Fn() -> bool,
}

/// O começo da resposta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resposta {
    pub estado: u16,
    pub cabecalhos: Vec<(String, String)>,
}

impl Resposta {
    /// O valor do cabeçalho, sem contar maiúsculas no nome.
    pub fn cabecalho(&self, nome: &str) -> Option<&str> {
        let mut cabecalhos = self.cabecalhos.iter();
        cabecalhos
            .find(|(n, _)| n.eq_ignore_ascii_case(nome))
            .map(|(_, valor)| valor.as_str())
    }
}

/// Quem recebe cada pedaço do corpo, com a resposta a que ele pertence. Um erro encerra o pedido.
pub type Receber<'a> = dyn FnMut(&Resposta, &[u8]) -> Result<(), String> + 'a;

#[cfg(test)]
mod testes_comuns {
    use super::*;

    #[test]
    fn sem_a_rede_do_sistema_a_falta_dela_tem_nome() {
        let pedido = Pedido {
            endereco: "http://127.0.0.1/",
            cabecalhos: &[],
            prazo: Duration::from_secs(1),
            cancelado: &|| false,
        };
        let erro = no_linux::pedir(&pedido, &mut |_, _| Ok(())).unwrap_err();
        assert!(
            erro.starts_with("transferencia::pedir: não existe"),
            "{erro}"
        );
    }

    #[test]
    fn o_nome_do_cabecalho_vale_com_qualquer_maiuscula() {
        let resposta = Resposta {
            estado: 200,
            cabecalhos: vec![("X-RateLimit-Reset".into(), "7".into())],
        };
        assert_eq!(resposta.cabecalho("x-ratelimit-reset"), Some("7"));
        assert_eq!(resposta.cabecalho("location"), None);
    }
}
