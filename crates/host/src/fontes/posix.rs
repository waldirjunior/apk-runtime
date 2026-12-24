// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A leitura de um pedaço do arquivo da fonte no POSIX.

use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;

/// Preenche `bytes` com o que está em `posicao`; erro se o arquivo acabar antes.
pub fn ler_em(arquivo: &File, bytes: &mut [u8], posicao: u64) -> io::Result<()> {
    arquivo.read_exact_at(bytes, posicao)
}
