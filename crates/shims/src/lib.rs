// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As funções de sistema do Android que as bibliotecas ELF do app importam (`libc`, `libm`,
//! `liblog`, `libandroid` e `libjnigraphics`), sobre a camada de hospedeiro ([ADR 0004]).
//!
//! O loader liga as importações pelas tabelas de [`exportacoes`]. O que não está numa tabela não
//! existe: a função que falta aqui faz o carregamento falhar com o nome dela (G6). A `libdl` é do
//! loader.
//!
//! O código que chama estas funções segue a ABI do Android para arm64; a do hospedeiro é outra. As
//! funções de argumentos variáveis entram por [`variadicas`].
//!
//! [ADR 0004]: ../../../docs/adr/0004-shims-de-host-em-vez-de-bionic-real.md

#[doc(hidden)]
pub use host::falta;

mod arquivos;
mod chamadas;
mod datas;
#[cfg(test)]
mod de_teste;
mod decimal;
mod errno;
mod exportacao;
mod finais;
mod fluxos;
mod formatacao;
mod futex;
mod largos;
mod leitura;
mod libandroid;
mod libjnigraphics;
mod liblog;
mod ligacoes;
mod localidade;
mod matematica;
mod memoria;
mod numeros;
mod processo;
pub mod registro;
mod saltos;
mod sinais;
mod sincronia;
mod tempo;
mod textos;
mod threads;
mod unicode;
mod unidade;
pub mod variadicas;

pub use exportacao::{Exportacao, bibliotecas, exportacoes};
pub use finais::destrutores_de_thread_pendentes;
pub use ligacoes::{Ligacoes, shims_ligar};
