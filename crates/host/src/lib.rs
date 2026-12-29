// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Camada de hospedeiro: a única parte do Runtime que conhece o sistema operacional.
//!
//! O código nativo do AOSP que roda sobre o hospedeiro (o libcore do ART) e a cola de JNI do
//! framework (glue/jni) chamam este crate pela interface em C de `include/host/`, exportada pela
//! biblioteca dinâmica `libhost` (crate `nativo`).

pub mod acompanhante;
mod aviso;
mod biblioteca;
pub mod certificados;
pub mod codigo;
pub mod cofre;
pub mod composicao;
pub mod constantes;
pub mod depuracao;
pub mod descritores;
pub mod entrada;
mod exportacoes;
mod exportacoes_da_composicao;
mod exportacoes_da_conectividade;
mod exportacoes_da_depuracao;
mod exportacoes_da_entrada;
mod exportacoes_da_fila;
#[cfg(unix)]
mod exportacoes_da_libc;
#[cfg(unix)]
mod exportacoes_da_rede;
mod exportacoes_das_paginas;
mod exportacoes_do_binder;
mod exportacoes_do_cofre;
mod exportacoes_do_fuso;
mod exportacoes_do_hospedeiro;
mod exportacoes_do_idioma;
mod exportacoes_do_lancamento;
mod exportacoes_dos_quadros;
pub mod fachada;
pub mod falta;
pub mod fila;
pub mod fontes;
pub mod fuso;
pub mod hospedeiro;
pub mod idioma;
pub mod imagem;
pub mod lancamento;
pub mod mapa_de_teclas;
pub mod navegador;
pub mod painel;
pub mod parcel;
pub mod processo;
pub mod quadros;
pub mod rede;
pub mod sandbox;
pub mod sistema;
pub mod transferencia;
mod vigia;
#[cfg(target_os = "macos")]
pub mod zona_de_alocacao;
