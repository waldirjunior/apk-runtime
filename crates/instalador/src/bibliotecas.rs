// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As bibliotecas nativas do APK, extraídas para a pasta da Instalação que o app vê como
//! `nativeLibraryDir`. O Runtime sempre extrai, mesmo que o manifesto diga que o app as lê de dentro
//! do APK (`extractNativeLibs="false"`): o carregador do app procura primeiro na pasta.

use std::fs;
use std::path::Path;

use instalacao::PASTA_DE_BIBLIOTECAS;

use crate::leitura::Resultado;
use crate::zip::Zip;
use crate::{em, gravar};
use instalacao::de_fora::lista;

/// A arquitetura das bibliotecas que o Runtime carrega.
const ABI: &str = "arm64-v8a";

const MB: usize = 1024 * 1024;
const MAIOR_BIBLIOTECA: usize = 512 * MB;
/// Quantas bibliotecas um app pode ter. Os maiores têm algumas centenas.
const MAIS_BIBLIOTECAS: usize = 2000;
/// Quanto as bibliotecas podem ocupar por byte do APK, e o que qualquer APK pode. Código comprimido fica com
/// um terço do tamanho; passar disto é ter muitas entradas apontando para o mesmo trecho, ou uma feita para
/// encher o disco.
const EXTRAIDO_POR_BYTE: usize = 32;
const SEMPRE_CABE: usize = 64 * MB;

/// A ABI e o nome do arquivo de uma entrada `lib/<abi>/<nome>.so`, pela regra do Android
/// (`NativeLibraryHelper` e `isFilenameSafe`): sem subpasta, começa com `lib`, termina com `.so`, só
/// com letras, dígitos e `+`, `,`, `-`, `.`, `=` e `_`. As outras entradas de `lib/` não são bibliotecas do app.
fn biblioteca(entrada: &str) -> Option<(&str, &str)> {
    let (abi, nome) = entrada.strip_prefix("lib/")?.split_once('/')?;
    let valido = nome.starts_with("lib")
        && nome.ends_with(".so")
        && nome
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+,-.=_".contains(c));
    valido.then_some((abi, nome))
}

/// Cada biblioteca do APK: a entrada, a ABI e o nome do arquivo.
fn todas<'a>(apk: &'a Zip) -> Vec<(&'a str, &'a str, &'a str)> {
    apk.nomes()
        .filter_map(|entrada| biblioteca(entrada).map(|(abi, nome)| (entrada, abi, nome)))
        .collect()
}

/// Por que as bibliotecas do APK não servem aqui: ele só tem as de outra arquitetura, o que o Android
/// também recusa. APK sem nenhuma serve.
pub fn impedimento(apk: &Zip) -> Option<String> {
    let mut abis: Vec<&str> = todas(apk).into_iter().map(|(_, abi, _)| abi).collect();
    if abis.is_empty() || abis.contains(&ABI) {
        return None;
    }
    abis.sort_unstable();
    abis.dedup();
    Some(format!(
        "as bibliotecas nativas dele são para {}, e neste computador só rodam as de {ABI}: procure o APK \
         para {ABI} ou o universal",
        lista(abis)
    ))
}

/// Extrai as bibliotecas do APK para a pasta delas em `instalacao`, que só nasce se houver alguma.
pub fn extrair(apk: &Zip, instalacao: &Path) -> Resultado<()> {
    if let Some(motivo) = impedimento(apk) {
        return Err(motivo);
    }
    let todas = todas(apk);
    if todas.is_empty() {
        return Ok(());
    }
    let daqui: Vec<_> = todas.iter().filter(|(_, abi, _)| *abi == ABI).collect();
    if daqui.len() > MAIS_BIBLIOTECAS {
        return Err(format!(
            "tem mais de {MAIS_BIBLIOTECAS} bibliotecas nativas"
        ));
    }
    let tamanhos = daqui
        .iter()
        .filter_map(|(entrada, ..)| apk.tamanho_de(entrada));
    let soma: usize = tamanhos.sum();
    if soma > SEMPRE_CABE.max(EXTRAIDO_POR_BYTE * apk.tamanho()) {
        return Err(format!(
            "as bibliotecas nativas dele ocupariam {} MB, demais para um APK deste tamanho",
            soma / MB
        ));
    }
    let pasta = instalacao.join(PASTA_DE_BIBLIOTECAS);
    fs::create_dir_all(&pasta).map_err(em(&pasta))?;
    for (entrada, _, nome) in daqui {
        let conteudo = apk
            .conteudo(entrada, MAIOR_BIBLIOTECA)?
            .ok_or_else(|| format!("{entrada}: entrada ausente"))?;
        gravar(&pasta.join(nome), &conteudo)?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::zip::testes::zip;

    #[test]
    fn so_entradas_de_biblioteca_contam() {
        for nome in ["libc++_shared.so", "liba-1.2_b.so"] {
            assert_eq!(
                biblioteca(&format!("lib/arm64-v8a/{nome}")),
                Some(("arm64-v8a", nome))
            );
        }
        for outra in [
            "lib/arm64-v8a/a.so",
            "lib/arm64-v8a/liba.txt",
            "lib/arm64-v8a/sub/liba.so",
            "lib/arm64-v8a/lib../../../a.so",
            "lib/arm64-v8a/lib a.so",
            "lib/liba.so",
            "assets/lib/arm64-v8a/liba.so",
        ] {
            assert_eq!(biblioteca(outra), None, "{outra}");
        }
    }

    /// Um APK em que todas as bibliotecas são o mesmo trecho do arquivo.
    fn apontando_para_a_mesma(quantas: usize, tamanho: usize) -> Vec<u8> {
        let nomes: Vec<String> = (0..quantas)
            .map(|n| format!("lib/arm64-v8a/lib{n:05}.so+"))
            .collect();
        let conteudo = vec![0; tamanho];
        let mut entradas: Vec<(&str, &[u8])> = vec![(&nomes[0], &conteudo)];
        entradas.extend(
            nomes[1..]
                .iter()
                .map(|n| (n.trim_end_matches('+'), &b""[..])),
        );
        let mut dados = zip(&entradas);
        // No diretório, cada entrada leva 46 bytes e o nome. Da primeira, o método, o CRC, os tamanhos e o
        // lugar vão para as outras.
        let diretorio = Zip::ler(&dados).unwrap().diretorio;
        let passo = 46 + nomes[0].len() - 1;
        for campo in [10..12, 16..28, 42..46] {
            let primeira = dados[diretorio + campo.start..diretorio + campo.end].to_vec();
            for i in 1..quantas {
                let p = diretorio + i * passo;
                dados[p + campo.start..p + campo.end].copy_from_slice(&primeira);
            }
        }
        dados
    }

    #[test]
    fn o_que_sai_do_apk_tem_limite_na_soma() {
        let pasta = std::env::temp_dir().join(format!("bibliotecas-{}", std::process::id()));
        fs::create_dir(&pasta).unwrap();
        let na_pasta = || fs::read_dir(pasta.join(PASTA_DE_BIBLIOTECAS)).map_or(0, |i| i.count());
        let extrair = |dados: &[u8]| extrair(&Zip::ler(dados).unwrap(), &pasta);

        let muito = apontando_para_a_mesma(1000, 1_000_000);
        assert!(muito.len() < 200_000, "{}", muito.len());
        let erro = extrair(&muito).unwrap_err();
        assert!(erro.contains("ocupariam 953 MB"), "{erro}");
        let muitas = apontando_para_a_mesma(MAIS_BIBLIOTECAS + 1, 1);
        let erro = extrair(&muitas).unwrap_err();
        assert!(erro.contains("mais de 2000 bibliotecas"), "{erro}");
        assert_eq!(na_pasta(), 0, "nada saiu");
        extrair(&apontando_para_a_mesma(3, 1_000_000)).unwrap();
        assert_eq!(na_pasta(), 3);
        fs::remove_dir_all(&pasta).unwrap();
    }

    #[test]
    fn apk_so_de_outra_arquitetura_e_recusado() {
        let pasta = std::env::temp_dir();
        let dados = zip(&[
            ("lib/x86_64/liba.so", b"x"),
            ("lib/armeabi-v7a/liba.so", b"y"),
        ]);
        let erro = extrair(&Zip::ler(&dados).unwrap(), &pasta).unwrap_err();
        assert!(erro.contains("armeabi-v7a, x86_64"), "{erro}");
    }
}
