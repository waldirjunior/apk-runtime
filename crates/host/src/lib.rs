// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Camada de hospedeiro: a única parte do Runtime que conhece o sistema operacional.
//!
//! O código nativo do AOSP que roda sobre o hospedeiro (o libcore do ART) e a cola de JNI do
//! framework (glue/jni) chamam este crate pela interface em C de `include/host/`, exportada pela
//! biblioteca dinâmica `libhost` (crate `nativo`).
//!
//! Tudo é da feature `app`, ligada por padrão, menos o que o Instalador usa: a rede (`transferencia`), os
//! nomes dos apps do computador (`apps`), a troca e a remoção de pastas (`pastas`), as permissões de um
//! arquivo (`permissoes`), o programa que desenha um ícone (`grupo`) e a tela da janela dele, que é só dado
//! (`painel`). O comando `apk-runtime` fica sem ela: as funções em C que o crate exporta levam para qualquer
//! programa que o ligue o AppKit e o resto do que elas pedem ao sistema.

#[cfg(feature = "app")]
pub mod acompanhante;
pub mod apps;
#[cfg(feature = "app")]
mod aviso;
#[cfg(feature = "app")]
mod biblioteca;
#[cfg(feature = "app")]
pub mod certificados;
#[cfg(feature = "app")]
pub mod codigo;
#[cfg(feature = "app")]
pub mod cofre;
#[cfg(feature = "app")]
pub mod composicao;
#[cfg(feature = "app")]
pub mod constantes;
#[cfg(feature = "app")]
pub mod depuracao;
#[cfg(feature = "app")]
pub mod descritores;
#[cfg(feature = "app")]
pub mod entrada;
#[cfg(feature = "app")]
mod exportacoes;
#[cfg(feature = "app")]
mod exportacoes_da_composicao;
#[cfg(feature = "app")]
mod exportacoes_da_conectividade;
#[cfg(feature = "app")]
mod exportacoes_da_depuracao;
#[cfg(feature = "app")]
mod exportacoes_da_entrada;
#[cfg(feature = "app")]
mod exportacoes_da_fila;
#[cfg(all(feature = "app", unix))]
mod exportacoes_da_libc;
#[cfg(all(feature = "app", unix))]
mod exportacoes_da_rede;
#[cfg(feature = "app")]
mod exportacoes_das_paginas;
#[cfg(feature = "app")]
mod exportacoes_do_binder;
#[cfg(feature = "app")]
mod exportacoes_do_cofre;
#[cfg(feature = "app")]
mod exportacoes_do_fuso;
#[cfg(feature = "app")]
mod exportacoes_do_hospedeiro;
#[cfg(feature = "app")]
mod exportacoes_do_idioma;
#[cfg(feature = "app")]
mod exportacoes_do_lancamento;
#[cfg(feature = "app")]
mod exportacoes_dos_quadros;
#[cfg(feature = "app")]
pub mod fachada;
pub mod falta;
#[cfg(feature = "app")]
pub mod fila;
#[cfg(feature = "app")]
pub mod fontes;
#[cfg(feature = "app")]
pub mod fuso;
pub mod grupo;
#[cfg(feature = "app")]
pub mod hospedeiro;
#[cfg(feature = "app")]
pub mod idioma;
#[cfg(feature = "app")]
pub mod imagem;
#[cfg(feature = "app")]
pub mod lancamento;
#[cfg(feature = "app")]
pub mod mapa_de_teclas;
#[cfg(feature = "app")]
pub mod navegador;
pub mod painel;
#[cfg(feature = "app")]
pub mod parcel;
pub mod pastas;
pub mod permissoes;
#[cfg(feature = "app")]
pub mod processo;
#[cfg(feature = "app")]
pub mod quadros;
#[cfg(feature = "app")]
pub mod rede;
#[cfg(feature = "app")]
pub mod sandbox;
#[cfg(feature = "app")]
pub mod sistema;
pub mod transferencia;
#[cfg(feature = "app")]
mod vigia;
#[cfg(all(feature = "app", target_os = "macos"))]
pub mod zona_de_alocacao;
