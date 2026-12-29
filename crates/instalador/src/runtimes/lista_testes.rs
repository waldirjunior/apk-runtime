// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use crate::runtimes::testes::{COMMIT_A, Cenario, com_numero};

const PRIVADA: [u8; 32] = [7; 32];
const RESERVA: [u8; 32] = [9; 32];

fn publica(privada: &[u8; 32]) -> ChavePublica {
    ChavePublica::da_privada(privada).unwrap()
}

/// A lista e o arquivo de um pacote de mentira na versão 0.2.0.
fn publicada(c: &Cenario) -> (Lista, Vec<u8>) {
    let mut guardados = Vec::new();
    let lista = Lista::empacotar(&com_numero(c, COMMIT_A, "0.2.0"), &mut guardados).unwrap();
    (lista, guardados)
}

fn extrair(c: &Cenario, lista: &Lista, mut guardados: &[u8]) -> Resultado<()> {
    let destino = c.pasta.join("extraido");
    let _ = fs::remove_dir_all(&destino);
    lista.extrair(&mut guardados, &destino, &mut |_| Ok(()))
}

#[test]
fn o_que_se_empacota_e_o_que_se_extrai() {
    let c = Cenario::novo();
    let pacote = com_numero(&c, COMMIT_A, "0.2.0");
    // Vazio, sem compressão que ajude e maior que um pedaço.
    fs::write(pacote.join("vazio"), "").unwrap();
    let mut semente = 1u32;
    let ruido: Vec<u8> = (0..3 * PEDACO + 7)
        .map(|_| {
            semente = semente.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (semente >> 24) as u8
        })
        .collect();
    fs::write(pacote.join("ruido"), &ruido).unwrap();
    fs::write(pacote.join("zeros"), vec![0; 5 * PEDACO]).unwrap();

    let mut guardados = Vec::new();
    let lista = Lista::empacotar(&pacote, &mut guardados).unwrap();
    assert_eq!(lista.numero, "0.2.0");
    assert_eq!(lista.tamanho, guardados.len() as u64);
    let assinada = lista.assinar(&PRIVADA).unwrap();
    let lida = Lista::conferir(&assinada, &[publica(&RESERVA), publica(&PRIVADA)]).unwrap();
    assert_eq!(lida, lista);

    let mut andou = 0;
    let destino = c.pasta.join("extraido");
    lida.extrair(&mut &guardados[..], &destino, &mut |bytes| {
        andou += bytes;
        Ok(())
    })
    .unwrap();
    assert_eq!(andou, lista.tamanho_instalado());
    assert_eq!(arquivos(&destino), arquivos(&pacote));
    for arquivo in arquivos(&pacote).unwrap() {
        let ler = |pasta: &Path| fs::read(pasta.join(&arquivo)).unwrap();
        assert!(ler(&destino) == ler(&pacote), "{}", arquivo.display());
        let modo = |pasta: &Path| executavel(&pasta.join(&arquivo)).unwrap();
        assert_eq!(modo(&destino), modo(&pacote), "{}", arquivo.display());
    }
}

#[test]
fn a_lista_so_vale_como_foi_assinada_e_por_quem_o_runtime_conhece() {
    let c = Cenario::novo();
    let assinada = publicada(&c).0.assinar(&PRIVADA).unwrap();
    let chaves = [publica(&PRIVADA)];
    assert!(Lista::conferir(&assinada, &chaves).is_ok());
    for outras in [&[publica(&RESERVA)][..], &[]] {
        let erro = Lista::conferir(&assinada, outras).unwrap_err();
        assert!(erro.contains("não foi assinada por quem"), "{erro}");
    }
    for posicao in 0..assinada.len() {
        let mut mudada = assinada.clone();
        mudada[posicao] ^= 1;
        assert!(Lista::conferir(&mudada, &chaves).is_err(), "byte {posicao}");
    }
    for corte in [0, 1, 128, 129, assinada.len() - 1] {
        assert!(Lista::conferir(&assinada[..corte], &chaves).is_err());
    }
    let mut a_mais = assinada;
    a_mais.push(b' ');
    assert!(Lista::conferir(&a_mais, &chaves).is_err());
}

#[test]
fn a_lista_bem_assinada_tambem_tem_limite() {
    let c = Cenario::novo();
    let texto = publicada(&c).0.escrever();
    assert!(Lista::ler(&texto).is_ok());
    let outro = |de: &str, para: &str| {
        assert!(texto.contains(de), "{de}");
        Lista::ler(&texto.replacen(de, para, 1)).unwrap_err()
    };
    assert!(outro(FORMATO, "outro 1").contains("formato"));
    assert!(outro(&sistema(), "outro-x86").contains("outro sistema"));
    for numero in [
        "0.2",
        "0.2.0.1",
        "00.2.0",
        "0.2.0-rc1",
        "v0.2.0",
        "0.2.1234567",
        "",
    ] {
        let erro = outro(
            "\"numero\": \"0.2.0\"",
            &format!("\"numero\": \"{numero}\""),
        );
        assert!(erro.contains("número"), "{numero}: {erro}");
    }
    let nomes = [
        "",
        "/etc/hosts",
        "../fora",
        "a/../../b",
        "a//b",
        "a/.",
        "a/",
        "c:x",
        "a\\\\b",
        "a\u{202e}b",
        "a\\nb",
        "a /b",
        " a",
        "a.",
        "-\u{e9}",
    ];
    for nome in nomes {
        let erro = outro("\"nome\": \"commit\"", &format!("\"nome\": \"{nome}\""));
        assert!(erro.contains("um nome que não serve"), "{nome:?}: {erro}");
    }
    let comprido = "a".repeat(MAIOR_NOME + 1);
    assert!(outro("\"commit\"", &format!("\"{comprido}\"")).contains("nome"));
    assert!(outro("\"commit\"", "\"VERSAO\"").contains("duas vezes"));
    assert!(outro("\"guardado\": ", "\"guardado\": 1").contains("não conferem"));
    assert!(outro("\"tamanho\": ", "\"tamanho\": -").contains("tamanho"));
    assert!(outro("\"sha256\": \"", "\"sha256\": \"0").contains("SHA-256"));
}

#[test]
fn arquivo_que_nao_e_o_da_lista_para_a_extracao() {
    let c = Cenario::novo();
    let (lista, guardados) = publicada(&c);
    assert_eq!(extrair(&c, &lista, &guardados), Ok(()));
    let meio = guardados.len() / 2;
    let mut mudado = guardados.clone();
    mudado[meio] ^= 0xff;
    for errado in [&mudado[..], &guardados[..meio], &[]] {
        assert!(extrair(&c, &lista, errado).is_err());
    }
    let mut trocada = lista.clone();
    trocada.arquivos[0].resumo[0] ^= 1;
    let erro = extrair(&c, &trocada, &guardados).unwrap_err();
    assert_eq!(erro, trocada.arquivos[0].errado());
    // O arquivo que se expandisse além do que a lista diz pararia ali.
    let mut menor = lista.clone();
    menor.arquivos[0].tamanho -= 1;
    assert!(extrair(&c, &menor, &guardados).is_err());
    let escrito = c.pasta.join("extraido").join(&menor.arquivos[0].nome);
    assert_eq!(fs::metadata(escrito).unwrap().len(), 0);
    let parou = lista.extrair(&mut &guardados[..], &c.pasta.join("parou"), &mut |_| {
        Err("cancelado".into())
    });
    assert_eq!(parou, Err("cancelado".into()));
}

#[test]
fn o_arquivo_de_chaves_aceita_mais_de_uma_e_comentarios() {
    let [uma, outra] = [&PRIVADA, &RESERVA].map(publica);
    let texto = format!(
        "# as chaves\n\n{}\n{} # guardada fora\n",
        uma.escrever(),
        outra.escrever()
    );
    assert_eq!(chaves(&texto), Ok(vec![uma.clone(), outra]));
    assert_eq!(chaves("# nenhuma\n"), Ok(Vec::new()));
    let cortada = &uma.escrever()[2..];
    for errada in ["zz", cortada, "\u{e9}\u{e9}"] {
        assert!(chaves(errada).is_err(), "{errada}");
    }
    assert!(ChavePublica::da_privada(&[0; 32]).is_err());
}

#[test]
fn pacote_sem_um_numero_certo_nao_vira_versao() {
    let c = Cenario::novo();
    let erro = Lista::empacotar(&com_numero(&c, COMMIT_A, "0.2"), &mut Vec::new()).unwrap_err();
    assert!(erro.contains("não é um número como 0.1.0"), "{erro}");
}
