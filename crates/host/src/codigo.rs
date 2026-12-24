// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O código de um Runtime recém-instalado, conferido pelo sistema antes de um app precisar dele.
//!
//! Na primeira vez que um arquivo com código é mapeado como executável, o macOS o examina à procura de
//! programas maliciosos, e quem espera é o app: de 5 a 10 s na abertura e mais 5 s no primeiro WebView. O
//! resultado vale enquanto o arquivo for o mesmo. Aqui cada um é mapeado como o carregador do sistema faz, e
//! nada dele roda.

use std::fs;
use std::io;
use std::path::Path;

#[cfg_attr(target_os = "macos", path = "codigo/macos.rs")]
#[cfg_attr(target_os = "linux", path = "codigo/linux.rs")]
#[cfg_attr(target_os = "windows", path = "codigo/windows.rs")]
mod do_sistema;

/// Prepara cada arquivo com código da pasta e das de dentro. Devolve quantos eram.
pub fn preparar(pasta: &Path) -> Result<usize, String> {
    let em = |caminho: &Path, erro: io::Error| format!("{}: {erro}", caminho.display());
    let mut quantos = 0;
    for item in fs::read_dir(pasta).map_err(|e| em(pasta, e))? {
        let item = item.map_err(|e| em(pasta, e))?;
        let caminho = item.path();
        let tipo = item.file_type().map_err(|e| em(&caminho, e))?;
        if tipo.is_dir() {
            quantos += preparar(&caminho)?;
        } else if tipo.is_file() && do_sistema::mapear(&caminho).map_err(|e| em(&caminho, e))? {
            quantos += 1;
        }
    }
    Ok(quantos)
}

#[cfg(test)]
mod testes {
    use std::fs::File;

    use super::do_sistema::assinatura;
    use super::*;

    #[test]
    fn so_o_que_tem_codigo_e_preparado() {
        let pasta = std::env::temp_dir().join(format!("codigo-{}", std::process::id()));
        fs::create_dir_all(pasta.join("dentro")).unwrap();
        let programa = std::env::current_exe().unwrap();
        fs::copy(&programa, pasta.join("dentro/programa")).unwrap();
        fs::write(pasta.join("curto"), "x").unwrap();
        fs::write(pasta.join("texto"), "x".repeat(100)).unwrap();
        assert_eq!(preparar(&pasta), Ok(1));

        // Com o código mudado depois de assinado, o arquivo ainda é mapeado: quem recusa é a execução. A
        // assinatura ilegível não é, e o motivo diz qual arquivo.
        let quebrado = pasta.join("quebrado");
        let mut bytes = fs::read(&programa).unwrap();
        let (inicio, _) = assinatura(&File::open(&programa).unwrap())
            .unwrap()
            .unwrap();
        bytes[inicio as usize..][..64].fill(0);
        fs::write(&quebrado, bytes).unwrap();
        let erro = preparar(&pasta).unwrap_err();
        assert!(erro.starts_with(&quebrado.display().to_string()), "{erro}");
        fs::remove_dir_all(&pasta).unwrap();
    }
}
