// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O carregador do processo do app: as bibliotecas da Instalação, pela fachada do processo, e as de
//! sistema, pelos shims.

use host::fachada;

use crate::arquivos::{ArquivosDaInstalacao, PASTA_DO_SISTEMA};
use crate::carregador::Carregador;
use crate::libdl;
use crate::sistema::{BibliotecaDeSistema, Exportado};

/// Os primeiros bytes de um arquivo ELF.
const MAGICA: [u8; 4] = *b"\x7fELF";

/// As bibliotecas de sistema do Android que o Runtime tem. A `libz.so` existe sem símbolos: a
/// `libstatic-webp` do Fresco a pede no `DT_NEEDED` e não importa nada dela, e quem importar falha
/// com o nome do símbolo.
pub fn bibliotecas_de_sistema() -> Vec<BibliotecaDeSistema> {
    let dos_shims = shims::bibliotecas().iter().map(|nome| {
        let tabela = shims::exportacoes(nome).unwrap_or_default();
        BibliotecaDeSistema::nova(
            nome,
            tabela.iter().map(|e| Exportado {
                nome: e.nome,
                endereco: e.endereco,
            }),
        )
    });
    dos_shims
        .chain([
            libdl::biblioteca(),
            BibliotecaDeSistema::nova("libz.so", []),
        ])
        .collect()
}

/// O carregador do processo, criado no primeiro uso.
pub fn carregador() -> &'static Carregador {
    libdl::do_processo_ou(|| {
        Carregador::novo(
            Box::new(ArquivosDaInstalacao(fachada::do_processo())),
            bibliotecas_de_sistema(),
        )
        .com_codigo_pendente(shims::destrutores_de_thread_pendentes)
    })
}

/// Se o caminho é de uma biblioteca que o loader carrega: um ELF da Instalação ou o arquivo de
/// fachada de uma de sistema.
pub fn atende(caminho: &str) -> bool {
    if let Some((PASTA_DO_SISTEMA, nome)) = caminho.rsplit_once('/') {
        return carregador().sistema().iter().any(|s| s.nome == nome);
    }
    fachada::do_processo()
        .biblioteca_do_app(caminho)
        .is_ok_and(|(arquivo, _)| comeca_como_elf(&arquivo))
}

fn comeca_como_elf(arquivo: &std::path::Path) -> bool {
    let mut inicio = [0; 4];
    std::fs::File::open(arquivo)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut inicio))
        .is_ok_and(|()| inicio == MAGICA)
}
