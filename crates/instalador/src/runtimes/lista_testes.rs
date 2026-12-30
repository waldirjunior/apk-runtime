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

/// Empacota, com cada parte num arquivo da pasta com o nome dela.
pub(crate) fn empacotar(pacote: &Path, pasta: &Path) -> Resultado<Lista> {
    fs::create_dir_all(pasta).unwrap();
    Lista::empacotar(pacote, &mut |parte| {
        Ok(Box::new(File::create(pasta.join(parte)).unwrap()))
    })
}

/// Todas as partes, como se tivessem sido baixadas.
pub(crate) fn baixadas(lista: &Lista, pasta: &Path) -> Vec<Fonte> {
    let partes = lista.partes.iter();
    partes
        .map(|p| Fonte::Baixada(File::open(pasta.join(&p.nome)).unwrap()))
        .collect()
}

/// A lista de um pacote de mentira na versão 0.2.0, e a pasta com as partes.
fn publicada(c: &Cenario) -> (Lista, PathBuf) {
    let pasta = c.pasta.join("partes");
    let lista = empacotar(&com_numero(c, COMMIT_A, "0.2.0"), &pasta).unwrap();
    (lista, pasta)
}

fn montar(c: &Cenario, lista: &Lista, fontes: Vec<Fonte>) -> Resultado<PathBuf> {
    let destino = c.pasta.join("montado");
    let _ = fs::remove_dir_all(&destino);
    lista.montar(fontes, &destino, &mut |_| Ok(()))?;
    Ok(destino)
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

    let pasta = c.pasta.join("partes");
    let lista = empacotar(&pacote, &pasta).unwrap();
    assert_eq!(lista.numero, "0.2.0");
    for parte in &lista.partes {
        let guardada = fs::metadata(pasta.join(&parte.nome)).unwrap();
        assert_eq!(parte.tamanho, guardada.len());
    }
    let assinada = lista.assinar(&PRIVADA).unwrap();
    let lida = Lista::conferir(&assinada, &[publica(&RESERVA), publica(&PRIVADA)]).unwrap();
    assert_eq!(lida, lista);

    let mut andou = 0;
    let destino = c.pasta.join("montado");
    lida.montar(baixadas(&lida, &pasta), &destino, &mut |bytes| {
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
        assert!(erro.contains("não foi assinada por uma chave"), "{erro}");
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
    assert!(outro("\"commit\"", "\"VERSAO\"").contains("o mesmo arquivo duas vezes"));
    assert!(outro("\"android\"", "\"art\"").contains("a mesma parte duas vezes"));
    for parte in [
        "",
        "../art",
        "Art",
        "a b",
        &"a".repeat(MAIOR_NOME_DE_PARTE + 1),
    ] {
        let erro = outro("\"android\"", &format!("\"{parte}\""));
        assert!(erro.contains("uma parte com um nome"), "{parte}: {erro}");
    }
    assert!(outro("\"guardado\": ", "\"guardado\": 1").contains("não conferem"));
    assert!(outro("\"tamanho\": ", "\"tamanho\": -").contains("tamanho"));
    assert!(outro("\"sha256\": \"", "\"sha256\": \"0").contains("SHA-256"));
}

#[test]
fn arquivo_que_nao_e_o_da_lista_para_tudo() {
    let c = Cenario::novo();
    let (lista, pasta) = publicada(&c);
    assert!(montar(&c, &lista, baixadas(&lista, &pasta)).is_ok());
    let primeira = pasta.join(&lista.partes[0].nome);
    let guardada = fs::read(&primeira).unwrap();
    let meio = guardada.len() / 2;
    let mut mudada = guardada.clone();
    mudada[meio] ^= 0xff;
    for errada in [&mudada[..], &guardada[..meio], &[]] {
        fs::write(&primeira, errada).unwrap();
        assert!(montar(&c, &lista, baixadas(&lista, &pasta)).is_err());
    }
    fs::write(&primeira, &guardada).unwrap();
    let mut trocada = lista.clone();
    trocada.partes[0].arquivos[0].resumo[0] ^= 1;
    let erro = montar(&c, &trocada, baixadas(&lista, &pasta)).unwrap_err();
    assert_eq!(erro, trocada.partes[0].arquivos[0].errado());
    // O arquivo que se expandisse além do que a lista diz pararia ali.
    let mut menor = lista.clone();
    menor.partes[0].arquivos[0].tamanho -= 1;
    assert!(montar(&c, &menor, baixadas(&lista, &pasta)).is_err());
    let escrito = c
        .pasta
        .join("montado")
        .join(&menor.partes[0].arquivos[0].nome);
    assert_eq!(fs::metadata(escrito).unwrap().len(), 0);
    // A pasta que não se grava no disco diz o mesmo que um arquivo.
    let (destino, mut andou) = (c.pasta.join("some"), 0);
    let sumiu = lista.montar(baixadas(&lista, &pasta), &destino, &mut |bytes| {
        andou += bytes;
        if andou == lista.tamanho_instalado() {
            fs::remove_dir_all(destino.join("system")).unwrap();
        }
        Ok(())
    });
    let sumiu = sumiu.unwrap_err();
    assert!(sumiu.starts_with("não deu para gravar "), "{sumiu}");
    let parou = c.pasta.join("parou");
    let parou = lista.montar(baixadas(&lista, &pasta), &parou, &mut |_| {
        Err("cancelado".into())
    });
    assert_eq!(parou, Err("cancelado".into()));
}

#[test]
fn a_parte_que_ja_esta_no_disco_e_copiada_e_a_mexida_nao_serve() {
    let c = Cenario::novo();
    let (lista, pasta) = publicada(&c);
    let runtime = montar(&c, &lista, baixadas(&lista, &pasta)).unwrap();
    let instalado = c.pasta.join("instalado");
    fs::rename(runtime, &instalado).unwrap();
    assert!(
        lista
            .partes
            .iter()
            .all(|p| p.esta_em(&instalado, &|| false))
    );
    let do_disco = || {
        let partes = lista.partes.iter();
        partes.map(|_| Fonte::Pasta(instalado.clone())).collect()
    };
    let copia = montar(&c, &lista, do_disco()).unwrap();
    assert_eq!(arquivos(&copia), arquivos(&instalado));

    let android = lista.partes.iter().find(|p| p.nome == "android").unwrap();
    let jar = instalado.join("system/framework/framework.jar");
    let original = fs::read(&jar).unwrap();
    let mut mexido = original.clone();
    mexido[0] ^= 1;
    for conteudo in [&mexido[..], b"", &[&original[..], b"x"].concat()] {
        fs::write(&jar, conteudo).unwrap();
        let servem: Vec<_> = lista
            .partes
            .iter()
            .filter(|p| p.esta_em(&instalado, &|| false))
            .collect();
        assert_eq!(servem.len(), lista.partes.len() - 1);
        assert!(!android.esta_em(&instalado, &|| false));
        // Se mudou depois de escolhida, a cópia também não passa.
        let erro = montar(&c, &lista, do_disco()).unwrap_err();
        assert!(
            erro.contains("framework.jar\u{201d} não é o da lista"),
            "{erro}"
        );
    }
    fs::remove_file(&jar).unwrap();
    assert!(!android.esta_em(&instalado, &|| false));
}

#[test]
fn cada_arquivo_tem_a_parte_do_que_muda_com_ele() {
    for (nome, parte) in [
        (
            "system/bin/cef/Chromium Embedded Framework.framework/Resources/a.pak",
            "chromium",
        ),
        ("system/bin/cef/auxiliar-do-cef", DO_PROJETO),
        ("system/bin/cef/Info.plist", DO_PROJETO),
        ("system/framework/framework.jar", "android"),
        ("system/framework/framework-res.apk", "android"),
        ("system/framework/servicos.jar", DO_PROJETO),
        ("apex/com.android.i18n/etc/icu/icudt76l.dat", "android"),
        ("apex/com.android.i18n/javalib/core-icu4j.jar", "art"),
        ("system/lib64/libart.dylib", DO_PROJETO),
        ("system/lib64/libartbase.dylib", "art"),
        ("system/lib64/libandroid_runtime.dylib", DO_PROJETO),
        ("system/lib64/libhost.dylib", DO_PROJETO),
        ("versao", DO_PROJETO),
    ] {
        assert_eq!(parte_de(nome), parte, "{nome}");
    }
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
    let erro = empacotar(&com_numero(&c, COMMIT_A, "0.2"), &c.pasta.join("partes")).unwrap_err();
    assert!(erro.contains("não é um número como 0.1.0"), "{erro}");
}
