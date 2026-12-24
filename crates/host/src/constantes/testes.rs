// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::ffi::CStr;

use super::*;

fn valores_do_campo(tabela: &Tabela) -> &'static [Constante] {
    match &tabela.forma {
        Forma::Mascara {
            campo: Some(campo), ..
        } => campo.valores,
        _ => &[],
    }
}

/// Outra constante da mesma categoria com o mesmo valor do Android (ENOTSUP e EOPNOTSUPP,
/// ENODATA e ENOATTR, F_GETLK e F_GETLK64).
fn hospedeiros_do_mesmo_android(tabela: &Tabela, android: i32) -> Vec<i32> {
    tabela
        .constantes
        .iter()
        .chain(valores_do_campo(tabela))
        .filter(|c| c.android == android)
        .filter_map(|c| c.hospedeiro)
        .collect()
}

/// Outra constante da mesma categoria com o mesmo valor do hospedeiro (_SC_PAGESIZE e
/// _SC_PAGE_SIZE no macOS).
fn androids_do_mesmo_hospedeiro(tabela: &Tabela, hospedeiro: i32) -> Vec<i32> {
    tabela
        .constantes
        .iter()
        .chain(valores_do_campo(tabela))
        .filter(|c| c.hospedeiro == Some(hospedeiro))
        .map(|c| c.android)
        .collect()
}

#[test]
fn ida_e_volta_por_categoria() {
    for categoria in Categoria::TODAS {
        let tabela = tabela(categoria);
        for constante in tabela.constantes.iter().chain(valores_do_campo(tabela)) {
            let Some(hospedeiro) = constante.hospedeiro else {
                continue;
            };
            let ida = para_hospedeiro(categoria, constante.android)
                .unwrap_or_else(|e| panic!("{}: ida falhou com {e}", constante.nome));
            assert!(
                hospedeiros_do_mesmo_android(tabela, constante.android).contains(&ida),
                "{}: ida deu {ida}",
                constante.nome
            );
            let volta = para_android(categoria, hospedeiro)
                .unwrap_or_else(|| panic!("{}: sem volta", constante.nome));
            match tabela.forma {
                Forma::Valor { .. } => assert!(
                    androids_do_mesmo_hospedeiro(tabela, hospedeiro).contains(&volta),
                    "{}: volta deu {volta}",
                    constante.nome
                ),
                Forma::Mascara { .. } => {
                    assert_eq!(
                        volta & constante.android,
                        constante.android,
                        "{}",
                        constante.nome
                    );
                    assert_eq!(
                        para_hospedeiro(categoria, volta),
                        Ok(hospedeiro),
                        "{}",
                        constante.nome
                    );
                }
            }
        }
    }
}

#[test]
fn mascara_combinada_vai_e_volta() {
    for categoria in Categoria::TODAS {
        let tabela = tabela(categoria);
        let Forma::Mascara { campo, .. } = &tabela.forma else {
            continue;
        };
        let todos = tabela
            .constantes
            .iter()
            .filter(|c| c.hospedeiro.is_some())
            .fold(0, |bits, c| bits | c.android);
        let valores_do_campo: Vec<i32> = match campo {
            Some(campo) => campo.valores.iter().map(|c| c.android).collect(),
            None => vec![0],
        };
        for valor in valores_do_campo {
            let android = todos | valor;
            let hospedeiro =
                para_hospedeiro(categoria, android).expect("todos os bits têm equivalente");
            let volta = para_android(categoria, hospedeiro).expect("máscara sempre volta");
            assert_eq!(volta & android, android, "{categoria:?}");
            assert_eq!(
                para_hospedeiro(categoria, volta),
                Ok(hospedeiro),
                "{categoria:?}"
            );
        }
    }
}

#[test]
fn sem_equivalente_falha_com_o_erro_da_categoria() {
    for categoria in Categoria::TODAS {
        let tabela = tabela(categoria);
        let erro = match tabela.forma {
            Forma::Valor { erro, .. } => Some(erro),
            Forma::Mascara { erro, .. } => erro,
        };
        for constante in tabela.constantes.iter().filter(|c| c.hospedeiro.is_none()) {
            match erro {
                Some(erro) => assert_eq!(
                    para_hospedeiro(categoria, constante.android),
                    Err(erro),
                    "{}",
                    constante.nome
                ),
                None => assert_eq!(para_hospedeiro(categoria, constante.android), Ok(0)),
            }
        }
    }
}

#[test]
fn mascaras_nao_tem_constante_zero_nem_bit_desconhecido() {
    for categoria in Categoria::TODAS {
        let tabela = tabela(categoria);
        let Forma::Mascara { campo, erro } = &tabela.forma else {
            continue;
        };
        let mut conhecidos = campo.as_ref().map_or(0, |c| c.android);
        for constante in tabela.constantes {
            assert_ne!(constante.android, 0, "{}", constante.nome);
            conhecidos |= constante.android;
        }
        let desconhecido = 1 << (!conhecidos).trailing_zeros();
        let esperado = match erro {
            Some(erro) => Err(*erro),
            None => Ok(0),
        };
        assert_eq!(
            para_hospedeiro(categoria, desconhecido),
            esperado,
            "{categoria:?}"
        );
    }
}

#[test]
fn errno_do_hospedeiro_sem_equivalente_vira_eio() {
    assert_eq!(errno_para_android(libc::EBADARCH), 5);
    assert_eq!(errno_para_android(libc::ENOATTR), 61);
    assert_eq!(para_hospedeiro(Categoria::Errno, 95), Ok(libc::ENOTSUP));
}

#[test]
fn sinal_nulo_passa_direto() {
    assert_eq!(para_hospedeiro(Categoria::Sinal, 0), Ok(0));
    assert_eq!(para_android(Categoria::Sinal, 0), Some(0));
    assert_eq!(para_hospedeiro(Categoria::Sinal, 34), Err(libc::EINVAL));
}

#[test]
fn opcoes_de_socket_vao_ao_hospedeiro() {
    for nivel in do_sistema::niveis() {
        for opcao in nivel.opcoes {
            let esperado = match (nivel.nivel.hospedeiro, opcao.hospedeiro) {
                (Some(n), Some(o)) => Ok((n, o)),
                _ => Err(libc::ENOPROTOOPT),
            };
            assert_eq!(
                opcao_de_socket_para_hospedeiro(nivel.nivel.android, opcao.android),
                esperado,
                "{}",
                opcao.nome
            );
        }
    }
    assert_eq!(
        opcao_de_socket_para_hospedeiro(1, 4),
        Ok((libc::SOL_SOCKET, libc::SO_ERROR))
    );
    assert_eq!(
        opcao_de_socket_para_hospedeiro(1, 39),
        Err(libc::ENOPROTOOPT)
    );
    assert_eq!(
        opcao_de_socket_para_hospedeiro(255, 1),
        Err(libc::ENOPROTOOPT)
    );
}

#[test]
fn opcao_fixa_e_uma_opcao_sem_equivalente() {
    for fixa in do_sistema::opcoes_fixas() {
        assert_eq!(
            opcao_de_socket_para_hospedeiro(fixa.nivel, fixa.opcao),
            Err(libc::ENOPROTOOPT)
        );
        assert_eq!(
            valor_fixo_de_opcao(fixa.nivel, fixa.opcao),
            Some(fixa.valor)
        );
    }
    assert_eq!(valor_fixo_de_opcao(0, 49), Some(0));
    assert_eq!(valor_fixo_de_opcao(1, 4), None);
}

#[test]
fn valor_de_so_error_e_de_so_type_volta_ao_android() {
    assert_eq!(valor_de_opcao_para_android(1, 4, libc::ECONNREFUSED), 111);
    assert_eq!(valor_de_opcao_para_android(1, 4, 0), 0);
    assert_eq!(valor_de_opcao_para_android(1, 3, libc::SOCK_DGRAM), 2);
    assert_eq!(valor_de_opcao_para_android(1, 8, 65536), 65536);
    assert_eq!(valor_de_opcao_para_android(6, 1, 1), 1);
}

#[test]
fn nomes_dao_o_valor_do_android() {
    assert_eq!(android_pelo_nome("O_DIRECT"), Some(0o200000));
    assert_eq!(android_pelo_nome("O_RDWR"), Some(2));
    assert_eq!(android_pelo_nome("AI_NUMERICSERV"), Some(8));
    assert_eq!(android_pelo_nome("F_SETLKW64"), Some(7));
    assert_eq!(android_pelo_nome("SO_LINGER"), Some(13));
    assert_eq!(android_pelo_nome("O_INEXISTENTE"), None);
}

#[test]
fn textos_vem_do_hospedeiro_pelo_numero_do_android() {
    assert_eq!(texto_de_erro(2), "No such file or directory");
    assert_eq!(texto_de_erro(111), "Connection refused");
    assert_eq!(texto_de_erro(64), "Unknown error 64");
    assert_eq!(texto_de_sinal(9), "Killed: 9");
    assert_eq!(
        texto_de_sinal(10),
        texto_de_sinal_do_hospedeiro(libc::SIGUSR1)
    );
    assert_eq!(texto_de_sinal(16), "Unknown signal 16");
    assert_eq!(
        texto_de_erro_de_endereco(8),
        texto_de_erro_de_endereco_do_hospedeiro(libc::EAI_NONAME)
    );
}

fn texto_de_sinal_do_hospedeiro(sinal: i32) -> String {
    // SAFETY: sinal do hospedeiro, para o qual strsignal devolve um texto fixo.
    unsafe { CStr::from_ptr(libc::strsignal(sinal)) }
        .to_string_lossy()
        .into_owned()
}

fn texto_de_erro_de_endereco_do_hospedeiro(erro: i32) -> String {
    // SAFETY: gai_strerror devolve um texto estático para qualquer código.
    unsafe { CStr::from_ptr(libc::gai_strerror(erro)) }
        .to_string_lossy()
        .into_owned()
}

/// Constantes que cruzam a fronteira sem tradução porque o hospedeiro usa os mesmos valores do
/// Android. Se um hospedeiro divergir, a categoria entra na tabela.
#[test]
fn constantes_iguais_no_hospedeiro_passam_sem_traducao() {
    let iguais: &[(&str, i64, i64)] = &[
        ("S_IFMT", 0o170000, i64::from(libc::S_IFMT)),
        ("S_IFSOCK", 0o140000, i64::from(libc::S_IFSOCK)),
        ("S_IFLNK", 0o120000, i64::from(libc::S_IFLNK)),
        ("S_IFREG", 0o100000, i64::from(libc::S_IFREG)),
        ("S_IFBLK", 0o60000, i64::from(libc::S_IFBLK)),
        ("S_IFDIR", 0o40000, i64::from(libc::S_IFDIR)),
        ("S_IFCHR", 0o20000, i64::from(libc::S_IFCHR)),
        ("S_IFIFO", 0o10000, i64::from(libc::S_IFIFO)),
        ("S_ISUID", 0o4000, i64::from(libc::S_ISUID)),
        ("S_ISGID", 0o2000, i64::from(libc::S_ISGID)),
        ("S_ISVTX", 0o1000, i64::from(libc::S_ISVTX)),
        ("S_IRWXU", 0o700, i64::from(libc::S_IRWXU)),
        ("S_IRWXG", 0o70, i64::from(libc::S_IRWXG)),
        ("S_IRWXO", 0o7, i64::from(libc::S_IRWXO)),
        ("R_OK", 4, i64::from(libc::R_OK)),
        ("W_OK", 2, i64::from(libc::W_OK)),
        ("X_OK", 1, i64::from(libc::X_OK)),
        ("F_OK", 0, i64::from(libc::F_OK)),
        ("SEEK_SET", 0, i64::from(libc::SEEK_SET)),
        ("SEEK_CUR", 1, i64::from(libc::SEEK_CUR)),
        ("SEEK_END", 2, i64::from(libc::SEEK_END)),
        ("SHUT_RD", 0, i64::from(libc::SHUT_RD)),
        ("SHUT_WR", 1, i64::from(libc::SHUT_WR)),
        ("SHUT_RDWR", 2, i64::from(libc::SHUT_RDWR)),
        ("FD_CLOEXEC", 1, i64::from(libc::FD_CLOEXEC)),
        ("IPPROTO_IP", 0, i64::from(libc::IPPROTO_IP)),
        ("IPPROTO_ICMP", 1, i64::from(libc::IPPROTO_ICMP)),
        ("IPPROTO_TCP", 6, i64::from(libc::IPPROTO_TCP)),
        ("IPPROTO_UDP", 17, i64::from(libc::IPPROTO_UDP)),
        ("IPPROTO_IPV6", 41, i64::from(libc::IPPROTO_IPV6)),
        ("IPPROTO_ESP", 50, i64::from(libc::IPPROTO_ESP)),
        ("IPPROTO_ICMPV6", 58, i64::from(libc::IPPROTO_ICMPV6)),
        ("IPPROTO_RAW", 255, i64::from(libc::IPPROTO_RAW)),
        ("O_ACCMODE", 0o3, i64::from(libc::O_ACCMODE)),
    ];
    for (nome, android, hospedeiro) in iguais {
        assert_eq!(android, hospedeiro, "{nome}");
    }
}

#[test]
fn categorias_vem_do_numero_da_interface_em_c() {
    for categoria in Categoria::TODAS {
        assert_eq!(Categoria::de_numero(categoria as u32), Some(categoria));
    }
    assert_eq!(Categoria::de_numero(0), None);
    assert_eq!(Categoria::de_numero(14), None);
}
