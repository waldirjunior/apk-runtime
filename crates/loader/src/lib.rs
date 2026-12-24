// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O loader: carrega no processo do Runtime as bibliotecas nativas do APK, compiladas para Android
//! arm64, e as liga aos shims das bibliotecas de sistema.
//!
//! - [`elf`] lê e confere o arquivo; [`canario`] adapta as leituras do canário de pilha.
//! - [`modulo`] monta a imagem na memória; [`carregador`] resolve dependências e símbolos.
//! - [`arquivos`] diz de onde uma biblioteca pode vir (G6); [`sistema`], o que as de sistema
//!   exportam.
//! - [`fachada_elf`] gera os arquivos de `/system/lib64` que o app lê.
//! - [`libdl`] é a `libdl.so` que as bibliotecas do app veem.
//! - [`ponte`] é a entrada do ART (NativeBridge); [`jni`], a `JNIEnv` e a `JavaVM` do app;
//!   [`trampolim`], a chamada do ART a cada método nativo.
//! - [`processo`] junta tudo no carregador do processo do app.
//!
//! O código parte do carregador de `aglose/apksim` (`native/elfloader.c`, Apache-2.0,
//! `third_party/apksim`) como referência; a ordem de busca, a inicialização e as mensagens de erro
//! seguem o carregador do Android.

pub mod arquivos;
pub mod canario;
pub mod carregador;
pub mod elf;
pub mod fachada_elf;
pub mod jni;
pub mod libdl;
pub mod modulo;
pub mod ponte;
pub mod processo;
pub mod sistema;
pub mod trampolim;
mod trava;
