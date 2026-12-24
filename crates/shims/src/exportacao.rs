// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As tabelas de símbolos de cada biblioteca de sistema, o contrato com o loader.

use std::sync::OnceLock;

/// Um símbolo de uma biblioteca de sistema: função ou variável.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exportacao {
    pub nome: &'static str,
    /// O endereço da função (pela ABI do Android) ou da variável, neste processo.
    pub endereco: usize,
}

/// Uma lista de exportações, cada uma com o nome no Android e a função que o atende.
macro_rules! tabela {
    ($($nome:literal => $funcao:path),+ $(,)?) => {
        vec![$($crate::exportacao::Exportacao {
            nome: $nome,
            endereco: $funcao as *const () as usize,
        }),+]
    };
}
pub(crate) use tabela;

struct Biblioteca {
    nome: &'static str,
    familias: &'static [fn() -> Vec<Exportacao>],
    tabela: OnceLock<Vec<Exportacao>>,
}

impl Biblioteca {
    const fn nova(nome: &'static str, familias: &'static [fn() -> Vec<Exportacao>]) -> Biblioteca {
        Biblioteca {
            nome,
            familias,
            tabela: OnceLock::new(),
        }
    }
}

static BIBLIOTECAS: [Biblioteca; 5] = [
    Biblioteca::nova(
        "libc.so",
        &[
            crate::arquivos::exportacoes,
            crate::chamadas::exportacoes,
            crate::errno::exportacoes,
            crate::finais::exportacoes,
            crate::fluxos::exportacoes,
            crate::largos::exportacoes,
            crate::localidade::exportacoes,
            crate::memoria::exportacoes,
            crate::numeros::exportacoes,
            crate::processo::exportacoes,
            crate::saltos::exportacoes,
            crate::sinais::exportacoes,
            crate::sincronia::exportacoes,
            crate::tempo::exportacoes,
            crate::textos::exportacoes,
            crate::threads::exportacoes,
        ],
    ),
    Biblioteca::nova("libm.so", &[crate::matematica::exportacoes]),
    Biblioteca::nova("liblog.so", &[crate::liblog::exportacoes]),
    Biblioteca::nova("libandroid.so", &[crate::libandroid::exportacoes]),
    Biblioteca::nova("libjnigraphics.so", &[crate::libjnigraphics::exportacoes]),
];

/// Os nomes das bibliotecas de sistema que este crate implementa, como aparecem em `DT_NEEDED`.
pub fn bibliotecas() -> &'static [&'static str] {
    static NOMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NOMES.get_or_init(|| BIBLIOTECAS.iter().map(|b| b.nome).collect())
}

/// Os símbolos de uma biblioteca de sistema, em ordem de nome e sem repetição; `None` se ela não é
/// deste crate.
pub fn exportacoes(biblioteca: &str) -> Option<&'static [Exportacao]> {
    let biblioteca = BIBLIOTECAS.iter().find(|b| b.nome == biblioteca)?;
    Some(biblioteca.tabela.get_or_init(|| {
        let mut tabela: Vec<Exportacao> = biblioteca.familias.iter().flat_map(|f| f()).collect();
        tabela.sort_by_key(|e| e.nome);
        tabela
    }))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn as_bibliotecas_do_contrato() {
        assert_eq!(
            bibliotecas(),
            [
                "libc.so",
                "libm.so",
                "liblog.so",
                "libandroid.so",
                "libjnigraphics.so"
            ]
        );
        for biblioteca in bibliotecas() {
            assert!(exportacoes(biblioteca).is_some(), "{biblioteca}");
        }
        for alheia in ["libdl.so", "libc", "libEGL.so", ""] {
            assert!(exportacoes(alheia).is_none(), "{alheia}");
        }
    }

    #[test]
    fn tabelas_em_ordem_sem_repeticao_e_sem_endereco_nulo() {
        for biblioteca in bibliotecas() {
            let tabela = exportacoes(biblioteca).expect("biblioteca do contrato");
            assert!(
                tabela.windows(2).all(|p| p[0].nome < p[1].nome),
                "{biblioteca}"
            );
            assert!(tabela.iter().all(|e| e.endereco != 0), "{biblioteca}");
        }
    }
}
