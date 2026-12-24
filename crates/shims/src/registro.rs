// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O log dos shims e das bibliotecas do app, no mesmo destino do `android.util.Log`, e o fim do
//! processo por erro fatal.

use std::ffi::{CStr, CString};
use std::sync::Mutex;

use host::sistema::{arquivos, processo};

use crate::ligacoes;

pub const INFORMACAO: i32 = 4;
pub const AVISO: i32 = 5;
pub const ERRO: i32 = 6;
pub const FATAL: i32 = 7;

/// A mensagem que o app deixou para quando o processo abortar; a primeira vale.
static MENSAGEM_FINAL: Mutex<Option<CString>> = Mutex::new(None);

/// Escreve no log do Runtime. Antes de a cola o registrar, a linha vai para a saída de erro.
pub fn escrever(prioridade: i32, etiqueta: &CStr, texto: &CStr) -> i32 {
    if let Some(ligacoes) = ligacoes::atuais() {
        // SAFETY: duas strings C vivas durante a chamada.
        return unsafe { (ligacoes.escrever_log)(prioridade, etiqueta.as_ptr(), texto.as_ptr()) };
    }
    let letra = usize::try_from(prioridade)
        .ok()
        .and_then(|p| b"??VDIWEF".get(p))
        .copied()
        .unwrap_or(b'?');
    let linha = [
        &[letra, b'/'],
        etiqueta.to_bytes(),
        b": ",
        texto.to_bytes(),
        b"\n",
    ]
    .concat();
    // SAFETY: a fatia tem o tamanho passado. A saída de erro pode estar fechada, e aí não há a quem
    // avisar.
    let _ = unsafe { arquivos::escrever(2, linha.as_ptr().cast(), linha.len()) };
    1
}

/// Um texto do Rust como string C, cortado no primeiro NUL.
pub fn em_c(texto: impl Into<Vec<u8>>) -> CString {
    let mut bytes = texto.into();
    if let Some(fim) = bytes.iter().position(|b| *b == 0) {
        bytes.truncate(fim);
    }
    CString::new(bytes).unwrap_or_default()
}

/// Diz no log por que uma função dos shims falhou.
pub fn recusar(motivo: impl Into<Vec<u8>>) {
    escrever(ERRO, c"shims", &em_c(motivo));
}

/// Guarda a mensagem para o fim do processo, se não houver uma.
pub fn definir_mensagem_final(texto: &CStr) {
    MENSAGEM_FINAL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(|| texto.to_owned());
}

/// Aborta o processo com a mensagem deixada no log, como o relato de queda do Android faz.
pub fn abortar() -> ! {
    // Se outra thread tem a trava, o processo acaba do mesmo jeito, sem a mensagem.
    if let Ok(mensagem) = MENSAGEM_FINAL.try_lock()
        && let Some(mensagem) = mensagem.as_deref()
    {
        let linha = [b"Abort message: '", mensagem.to_bytes(), b"'"].concat();
        escrever(FATAL, c"DEBUG", &em_c(linha));
    }
    processo::abortar()
}

/// Um erro que o bionic trata como fatal.
pub fn fatal(texto: impl Into<Vec<u8>>) -> ! {
    let texto = em_c(texto);
    escrever(FATAL, c"libc", &texto);
    definir_mensagem_final(&texto);
    abortar()
}
