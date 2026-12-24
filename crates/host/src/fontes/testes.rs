// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

/// Um arquivo temporário, apagado no fim.
struct Arquivo(PathBuf);

impl Arquivo {
    fn novo(conteudo: &[u8]) -> Arquivo {
        static NUMERO: AtomicU32 = AtomicU32::new(0);
        let nome = format!(
            "fontes-{}-{}",
            std::process::id(),
            NUMERO.fetch_add(1, Ordering::Relaxed)
        );
        let caminho = std::env::temp_dir().join(nome);
        fs::write(&caminho, conteudo).unwrap();
        Arquivo(caminho)
    }
}

impl Drop for Arquivo {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Um TTC só com as tabelas de nomes: o nome PostScript de cada fonte, em UTF-16 ou em bytes, e a
/// tabela dos glifos dela, vazia.
fn ttc(nomes: &[(&str, bool, &[u8; 4])]) -> Vec<u8> {
    let mut dados = b"ttcf\0\x01\0\0".to_vec();
    dados.extend((nomes.len() as u32).to_be_bytes());
    let mut inicio = (12 + 4 * nomes.len()) as u32;
    let mut fontes = Vec::new();
    for (nome, utf16, glifos) in nomes {
        dados.extend(inicio.to_be_bytes());
        let texto: Vec<u8> = if *utf16 {
            nome.encode_utf16().flat_map(u16::to_be_bytes).collect()
        } else {
            nome.as_bytes().to_vec()
        };
        let tabela = inicio + 12 + 2 * 16;
        fontes.extend([0, 1, 0, 0]);
        fontes.extend([2u16, 0, 0, 0].iter().flat_map(|v| v.to_be_bytes()));
        fontes.extend(b"name");
        fontes.extend(
            [0, tabela, 30 + texto.len() as u32]
                .iter()
                .flat_map(|v| v.to_be_bytes()),
        );
        fontes.extend(*glifos);
        fontes.extend([0; 12]);
        // Dois nomes: a família (1), vazia, e o PostScript (6).
        fontes.extend([0u16, 2, 30].iter().flat_map(|v| v.to_be_bytes()));
        for (id, tamanho) in [(1u16, 0), (6, texto.len() as u16)] {
            fontes.extend(
                [3, 1, 0x409, id, tamanho, 0]
                    .iter()
                    .flat_map(|v| v.to_be_bytes()),
            );
        }
        fontes.extend(&texto);
        inicio += 12 + 2 * 16 + 30 + texto.len() as u32;
    }
    dados.extend(fontes);
    dados
}

#[test]
fn a_posicao_da_fonte_no_arquivo_pelo_nome_postscript() {
    let arquivo = Arquivo::novo(&ttc(&[
        ("Uma-Regular", true, b"glyf"),
        ("Outra-W3", false, b"CFF "),
        ("DaApple", true, b"hvgl"),
    ]));
    let aberto = File::open(&arquivo.0).unwrap();
    let indice = |nome| indice_da_fonte(&aberto, nome).unwrap();
    assert_eq!(indice("Uma-Regular"), Some(0));
    assert_eq!(indice("Outra-W3"), Some(1));
    assert_eq!(indice("DaApple"), None, "contorno que o FreeType não lê");
    assert_eq!(indice("Terceira"), None);
    let simples = Arquivo::novo(b"\0\x01\0\0\0\x01\0\0\0\0\0\0glyf\0\0\0\0\0\0\0\0\0\0\0\0");
    let aberto = File::open(&simples.0).unwrap();
    assert_eq!(indice_da_fonte(&aberto, "Qualquer").unwrap(), Some(0));
}

#[test]
fn as_familias_entram_no_fim_do_mapa() {
    let fonte = Fonte {
        arquivo: "/fontes/Nome no Sistema.ttc".into(),
        nome: "Uma-W3".into(),
        indice: 2,
    };
    let mapa = mapa_com("<familyset>\n  <x/>\n</familyset>\n", &[("a,b", fonte)]).unwrap();
    assert_eq!(
        mapa,
        "<familyset>\n  <x/>\n  <family lang=\"a b\">\n    <font weight=\"400\" style=\"normal\" \
         index=\"2\" postScriptName=\"Uma-W3\">reserva/Uma-W3.ttc</font>\n  </family>\n\
         </familyset>\n"
    );
    assert!(mapa_com("<outro/>", &[]).is_err());
}

#[test]
#[should_panic(expected = "fontes::fonte_do_sistema: não existe")]
fn sem_as_fontes_do_sistema_a_falta_delas_tem_nome() {
    let _ = no_linux::fonte_do_sistema("ア", "ja");
}

#[test]
#[should_panic(expected = "fontes::fonte_de_nome: não existe")]
fn sem_a_procura_pelo_nome_a_falta_dela_tem_nome() {
    let _ = no_linux::fonte_de_nome("Uma-W3");
}

#[cfg(target_os = "macos")]
#[test]
fn o_macos_tem_fonte_para_o_japones_e_o_emoji() {
    let base = Arquivo::novo(b"<familyset>\n</familyset>\n");
    let destino = Arquivo::novo(b"");
    let raizes = preparar(&base.0, &destino.0).unwrap();
    assert!(raizes.len() > 20, "{} raízes", raizes.len());
    let mapa = fs::read_to_string(&destino.0).unwrap();
    for lang in ["ja", "ko", "zh-Hans", "und-Arab", "und-Zsye"] {
        assert!(
            mapa.contains(&format!("<family lang=\"{lang}\">")),
            "{lang}"
        );
    }
    assert!(mapa.contains("AppleColorEmoji.ttc"));
    assert!(!mapa.contains("PingFang"), "sem contorno legível");
}
