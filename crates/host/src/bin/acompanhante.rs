// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O processo que acompanha um app aberto, fora do sandbox dele (ADRs 0031 e 0047). Quem o cria é
//! `host::acompanhante`, no Lançador; pela linha de comando ele não serve para nada.

use std::process::ExitCode;

fn main() -> ExitCode {
    host::acompanhante::executar(std::env::args().skip(1).collect())
}
