// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use Ajuste::{Confiar, ConfiarEmParte, NaoDiz, Recusar};
use Confianca::{DoSistema, DoUsuario, Recusado};
use Dominio::{Administrador, Sistema, Usuario};

fn item(marca: u8, conteudo: &[u8]) -> Vec<u8> {
    let tamanho = conteudo.len();
    let mut der = vec![marca];
    match tamanho {
        0..=0x7f => der.push(tamanho as u8),
        _ => der.extend([0x82, (tamanho >> 8) as u8, tamanho as u8]),
    }
    der.extend(conteudo);
    der
}

const DE_AUTORIDADE: &[u8] = &[0x30, 3, 1, 1, 0xff];
const DE_SERVIDOR: &[u8] = &[0x30, 0];

/// Uma extensão, crítica ou não: `basicConstraints` (19) ou `keyUsage` (15).
fn extensao(qual: u8, critica: bool, valor: &[u8]) -> Vec<u8> {
    let mut partes = item(6, &[0x55, 0x1d, qual]);
    if critica {
        partes.extend(item(1, &[0xff]));
    }
    partes.extend(item(4, valor));
    item(0x30, &partes)
}

/// Um certificado com o nome, a chave e as extensões, na forma que o leitor vê; o resto é enchimento.
fn com_extensoes(com_versao: bool, nome: &str, chave: &[u8], extensoes: &[Vec<u8>]) -> Vec<u8> {
    let mut campos = Vec::new();
    if com_versao {
        campos.extend(item(0xa0, &item(2, &[2])));
    }
    campos.extend(item(2, &[1]));
    for _ in 0..3 {
        campos.extend(item(0x30, &[]));
    }
    campos.extend(item(0x30, nome.as_bytes()));
    campos.extend(item(0x30, chave));
    if !extensoes.is_empty() {
        campos.extend(item(0xa3, &item(0x30, &extensoes.concat())));
    }
    item(0x30, &item(0x30, &campos))
}

/// O certificado de uma autoridade.
fn certificado(com_versao: bool, nome: &str, chave: &[u8]) -> Vec<u8> {
    let extensoes = [extensao(19, true, DE_AUTORIDADE)];
    com_extensoes(com_versao, nome, chave, &extensoes)
}

#[test]
fn a_confianca_segue_a_ordem_dos_dominios() {
    for (ajustes, esperada) in [
        (vec![], None),
        (vec![(Sistema, vec![])], Some(DoSistema)),
        (vec![(Administrador, vec![])], Some(DoSistema)),
        (vec![(Administrador, vec![Confiar])], Some(DoSistema)),
        (vec![(Usuario, vec![])], Some(DoUsuario)),
        (vec![(Usuario, vec![NaoDiz, Confiar])], Some(DoUsuario)),
        // O usuário recusa uma raiz da Apple, ou uma do administrador.
        (
            vec![(Usuario, vec![Recusar]), (Sistema, vec![])],
            Some(Recusado),
        ),
        (vec![(Usuario, vec![Confiar, Recusar])], Some(Recusado)),
        (
            vec![(Administrador, vec![Recusar]), (Sistema, vec![])],
            Some(Recusado),
        ),
        // O que o usuário também aceita continua sendo do sistema.
        (vec![(Usuario, vec![]), (Sistema, vec![])], Some(DoSistema)),
        // O usuário aceita o que o administrador recusou: vale o dele, e só para quem pede as dele.
        (
            vec![(Usuario, vec![]), (Administrador, vec![Recusar])],
            Some(DoUsuario),
        ),
        // Ajuste para outra coisa ou só em parte não decide.
        (vec![(Usuario, vec![NaoDiz])], None),
        (vec![(Usuario, vec![ConfiarEmParte])], None),
        (
            vec![(Usuario, vec![NaoDiz]), (Sistema, vec![])],
            Some(DoSistema),
        ),
    ] {
        assert_eq!(decidir(&ajustes), esperada, "{ajustes:?}");
    }
}

#[test]
fn nome_e_chave_de_um_certificado() {
    let chave = [7; 300];
    for com_versao in [true, false] {
        let der = certificado(com_versao, "nome", &chave);
        let partes = Partes::ler(&der).unwrap();
        assert_eq!(partes.nome, item(0x30, b"nome"));
        assert_eq!(partes.chave, item(0x30, &chave));
        for corte in [0, 1, 5, der.len() / 2, der.len() - 1] {
            assert_eq!(Partes::ler(&der[..corte]), None, "cortado em {corte}");
        }
    }
    assert_eq!(Partes::ler(&[0x30, 0x80, 0, 0]), None, "tamanho indefinido");
    assert_eq!(Partes::ler(&[0x30, 0x85, 1, 1, 1, 1, 1]), None);
}

#[test]
fn so_quem_assina_outros_e_autoridade() {
    const ASSINA_CERTIFICADOS: &[u8] = &[3, 2, 1, 0x06];
    const SO_ASSINA_DADOS: &[u8] = &[3, 2, 7, 0x80];
    for (extensoes, esperado) in [
        (vec![], false),
        (vec![extensao(19, true, DE_AUTORIDADE)], true),
        (vec![extensao(19, false, DE_AUTORIDADE)], true),
        (vec![extensao(19, true, DE_SERVIDOR)], false),
        (vec![extensao(19, true, &[0x30, 3, 1, 1, 0])], false),
        (vec![extensao(19, true, &[0x30, 3, 2, 1, 0])], false),
        (vec![extensao(15, true, ASSINA_CERTIFICADOS)], false),
        (
            vec![
                extensao(15, true, ASSINA_CERTIFICADOS),
                extensao(19, true, DE_AUTORIDADE),
            ],
            true,
        ),
        (
            vec![
                extensao(19, true, DE_AUTORIDADE),
                extensao(15, true, SO_ASSINA_DADOS),
            ],
            false,
        ),
    ] {
        let der = com_extensoes(true, "nome", b"1", &extensoes);
        let autoridade = Partes::ler(&der).unwrap().autoridade;
        assert_eq!(autoridade, esperado, "{extensoes:02x?}");
    }
}

#[test]
fn os_arquivos_que_o_android_procura() {
    let de = |nome: &str, chave: &[u8], ajustes: Vec<(Dominio, Vec<Ajuste>)>| Certificado {
        der: certificado(true, nome, chave),
        ajustes,
    };
    let certificados = [
        de("a", b"1", vec![(Sistema, vec![])]),
        de("a", b"2", vec![(Administrador, vec![])]),
        de("b", b"3", vec![(Usuario, vec![])]),
        de("c", b"4", vec![(Usuario, vec![Recusar]), (Sistema, vec![])]),
        de("d", b"5", vec![(Usuario, vec![NaoDiz])]),
        // O autoassinado de um servidor, aceito pelo usuário ou pelo administrador, não é autoridade; o
        // que uma raiz da Apple não diz não a tira.
        Certificado {
            der: com_extensoes(true, "e", b"6", &[extensao(19, true, DE_SERVIDOR)]),
            ajustes: vec![(Usuario, vec![Confiar])],
        },
        Certificado {
            der: com_extensoes(true, "e", b"7", &[]),
            ajustes: vec![(Administrador, vec![])],
        },
        Certificado {
            der: com_extensoes(false, "f", b"8", &[]),
            ajustes: vec![(Sistema, vec![])],
        },
        // O recusado é recusado, seja quem for.
        Certificado {
            der: com_extensoes(true, "g", b"9", &[]),
            ajustes: vec![(Usuario, vec![Recusar])],
        },
        Certificado {
            der: b"nada".to_vec(),
            ajustes: vec![(Sistema, vec![])],
        },
    ];
    let arquivos = arrumar::<do_sistema::DoSistema>(&certificados);
    let nome = |n: &str| nome_do_arquivo(&do_sistema::DoSistema::md5(&item(0x30, n.as_bytes())));
    let mut recusadas =
        [b"4", b"9"].map(|chave| hexadecimal(&do_sistema::DoSistema::sha256(&item(0x30, chave))));
    recusadas.sort();
    let esperados = BTreeMap::from([
        (
            format!("sistema/{}.0", nome("a")),
            certificados[0].der.clone(),
        ),
        (
            format!("sistema/{}.1", nome("a")),
            certificados[1].der.clone(),
        ),
        (
            format!("usuario/{}.0", nome("b")),
            certificados[2].der.clone(),
        ),
        (
            format!("sistema/{}.0", nome("f")),
            certificados[7].der.clone(),
        ),
        (
            "recusados/pubkey_sha256_blocklist.txt".to_owned(),
            recusadas.join(",").into_bytes(),
        ),
    ]);
    assert_eq!(arquivos, esperados);
}

#[test]
fn a_pasta_so_muda_quando_a_confianca_muda() {
    let base = std::env::temp_dir().join(format!("certificados-{}", std::process::id()));
    fs::create_dir_all(&base).unwrap();
    let pasta = base.join(PASTA);
    let mut arquivos = BTreeMap::from([("sistema/a.0".to_owned(), b"1".to_vec())]);
    escrever(&pasta, &arquivos).unwrap();
    assert_eq!(ler(&pasta).unwrap(), arquivos);
    let antes = fs::metadata(&pasta).unwrap().created().unwrap();
    escrever(&pasta, &arquivos).unwrap();
    assert_eq!(fs::metadata(&pasta).unwrap().created().unwrap(), antes);
    // Uma autoridade que deixou de valer sai, e um resto de uma troca interrompida não atrapalha.
    fs::create_dir_all(pasta.with_extension("novos").join("resto")).unwrap();
    arquivos = BTreeMap::from([("usuario/b.0".to_owned(), b"2".to_vec())]);
    escrever(&pasta, &arquivos).unwrap();
    assert_eq!(ler(&pasta).unwrap(), arquivos);
    assert_eq!(fs::read_dir(&base).unwrap().count(), 1);
    fs::remove_dir_all(&base).unwrap();
}

/// A confiança deste Mac, só lida: as raízes da Apple estão lá, com o nome que o Android procura.
#[test]
fn as_autoridades_deste_mac() {
    let certificados = do_sistema::ler().unwrap();
    let arquivos = arrumar::<do_sistema::DoSistema>(&certificados);
    let do_sistema = arquivos
        .keys()
        .filter(|n| n.starts_with("sistema/"))
        .count();
    assert!(do_sistema > 100, "{do_sistema} autoridades do sistema");
    // O nome da Apple Root CA, o mesmo de `openssl x509 -subject_hash_old`.
    assert!(arquivos.contains_key("sistema/d278c9fa.0"), "Apple Root CA");
}
