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
use std::path::{Path, PathBuf};

#[cfg_attr(target_os = "macos", path = "codigo/macos.rs")]
#[cfg_attr(target_os = "linux", path = "codigo/linux.rs")]
#[cfg_attr(target_os = "windows", path = "codigo/windows.rs")]
mod do_sistema;

/// Prepara cada arquivo com código da pasta e das de dentro, e diz depois de cada um quantos bytes já foram e
/// o total. Para se quem ouve não pôde ouvir. Devolve quantos eram.
pub fn preparar(
    pasta: &Path,
    dizer: &mut dyn FnMut(u64, u64) -> io::Result<()>,
) -> Result<usize, String> {
    let mut arquivos = Vec::new();
    listar(pasta, &mut arquivos)?;
    let total = arquivos.iter().map(|(_, tamanho)| tamanho).sum();
    let (mut quantos, mut feitos) = (0, 0);
    for (caminho, tamanho) in arquivos {
        feitos += tamanho;
        if do_sistema::mapear(&caminho).map_err(|e| em(&caminho, e))? {
            quantos += 1;
            dizer(feitos, total).map_err(|e| format!("o andamento: {e}"))?;
        }
    }
    Ok(quantos)
}

fn listar(pasta: &Path, arquivos: &mut Vec<(PathBuf, u64)>) -> Result<(), String> {
    for item in fs::read_dir(pasta).map_err(|e| em(pasta, e))? {
        let item = item.map_err(|e| em(pasta, e))?;
        let caminho = item.path();
        let tipo = item.file_type().map_err(|e| em(&caminho, e))?;
        if tipo.is_dir() {
            listar(&caminho, arquivos)?;
        } else if tipo.is_file() {
            let tamanho = item.metadata().map_err(|e| em(&caminho, e))?.len();
            arquivos.push((caminho, tamanho));
        }
    }
    Ok(())
}

fn em(caminho: &Path, erro: io::Error) -> String {
    format!("{}: {erro}", caminho.display())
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
        let mut ditos = Vec::new();
        let mut dizer = |feitos, total| {
            ditos.push((feitos, total));
            Ok(())
        };
        assert_eq!(preparar(&pasta, &mut dizer), Ok(1));
        let total = fs::metadata(&programa).unwrap().len() + 101;
        let [(feitos, dito)] = ditos[..] else {
            panic!("{ditos:?}")
        };
        assert!(dito == total && feitos > 101, "{feitos} de {dito}");
        // Quem ouvia foi embora.
        let surdo = preparar(&pasta, &mut |_, _| Err(io::ErrorKind::BrokenPipe.into()));
        assert!(surdo.unwrap_err().starts_with("o andamento: "));

        // Com o código mudado depois de assinado, o arquivo ainda é mapeado: quem recusa é a execução. A
        // assinatura ilegível não é, e o motivo diz qual arquivo.
        let quebrado = pasta.join("quebrado");
        let mut bytes = fs::read(&programa).unwrap();
        let (inicio, _) = assinatura(&File::open(&programa).unwrap())
            .unwrap()
            .unwrap();
        bytes[inicio as usize..][..64].fill(0);
        fs::write(&quebrado, bytes).unwrap();
        let erro = preparar(&pasta, &mut |_, _| Ok(())).unwrap_err();
        assert!(erro.starts_with(&quebrado.display().to_string()), "{erro}");
        fs::remove_dir_all(&pasta).unwrap();
    }
}
