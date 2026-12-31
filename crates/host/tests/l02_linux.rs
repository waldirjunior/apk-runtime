// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Testes de integração da meta L0.2 no Linux (`constantes`, `imagem`, `sistema` e `espera`).
//!
//! Os testes internos do crate (`cargo test -p host --lib`) ainda não compilam no Linux por erros
//! em arquivos compartilhados de outras áreas (`codigo`, `idioma`, `rede`, `exportacoes_da_rede`)
//! e asserções exclusivas de macOS/arm64 em `constantes`, `sistema` e `imagem`. Este alvo valida
//! todos os contratos da L0.2 no Linux sem tocar em arquivos compartilhados ou de macOS.

#![cfg(target_os = "linux")]

use std::ffi::{CStr, c_void};
use std::fs::{self, File};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use host::constantes::{
    self, Categoria, Constante, Forma, Tabela, android_pelo_nome, errno_para_android,
    opcao_de_socket_para_hospedeiro, para_android, para_hospedeiro, tabela, texto_de_erro,
    texto_de_erro_de_endereco, texto_de_sinal, valor_de_opcao_para_android, valor_fixo_de_opcao,
};
use host::fachada::VARIAVEL_DA_CONFIGURACAO;
use host::fila::Fila;
use host::imagem::{self, PAGINA, Reserva};
use host::quadros::{RelogioDeQuadros, agora_ns};
use host::sistema::espera::{self, Fim};
use host::sistema::{arquivos, direto, erro, fluxos, memoria, processo, sinais, tempo, threads};

// ---------------------------------------------------------------------------
// constantes
// ---------------------------------------------------------------------------

fn valores_do_campo(tabela: &Tabela) -> &'static [Constante] {
    match &tabela.forma {
        Forma::Mascara {
            campo: Some(campo), ..
        } => campo.valores,
        _ => &[],
    }
}

fn hospedeiros_do_mesmo_android(tabela: &Tabela, android: i32) -> Vec<i32> {
    tabela
        .constantes
        .iter()
        .chain(valores_do_campo(tabela))
        .filter(|c| c.android == android)
        .filter_map(|c| c.hospedeiro)
        .collect()
}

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
fn constantes_ida_e_volta_por_categoria() {
    for categoria in Categoria::TODAS {
        let tabela = tabela(categoria);
        let base_do_campo = match &tabela.forma {
            Forma::Mascara {
                campo: Some(campo), ..
            } if !campo.valores.iter().any(|c| c.android == 0) => campo
                .valores
                .first()
                .map(|c| (c.android, c.hospedeiro.unwrap())),
            _ => None,
        };
        for constante in tabela.constantes {
            let Some(hospedeiro) = constante.hospedeiro else {
                continue;
            };
            let (android, hosp_esperado) = match base_do_campo {
                Some((base_a, base_h)) => (constante.android | base_a, hospedeiro | base_h),
                None => (constante.android, hospedeiro),
            };
            let ida = para_hospedeiro(categoria, android)
                .unwrap_or_else(|e| panic!("{}: ida falhou com {e}", constante.nome));
            if base_do_campo.is_some() {
                assert_eq!(ida, hosp_esperado, "{}", constante.nome);
            } else {
                assert!(
                    hospedeiros_do_mesmo_android(tabela, constante.android).contains(&ida),
                    "{}: ida deu {ida}",
                    constante.nome
                );
            }
            let volta = para_android(categoria, hosp_esperado)
                .unwrap_or_else(|| panic!("{}: sem volta", constante.nome));
            match tabela.forma {
                Forma::Valor { .. } => assert!(
                    androids_do_mesmo_hospedeiro(tabela, hospedeiro).contains(&volta),
                    "{}: volta deu {volta}",
                    constante.nome
                ),
                Forma::Mascara { .. } => {
                    assert_eq!(volta & android, android, "{}", constante.nome);
                    assert_eq!(
                        para_hospedeiro(categoria, volta),
                        Ok(hosp_esperado),
                        "{}",
                        constante.nome
                    );
                }
            }
        }
        for constante in valores_do_campo(tabela) {
            let Some(hospedeiro) = constante.hospedeiro else {
                continue;
            };
            let ida = para_hospedeiro(categoria, constante.android)
                .unwrap_or_else(|e| panic!("{}: ida falhou com {e}", constante.nome));
            assert_eq!(ida, hospedeiro, "{}", constante.nome);
            let volta = para_android(categoria, hospedeiro)
                .unwrap_or_else(|| panic!("{}: sem volta", constante.nome));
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

#[test]
fn constantes_mascara_combinada_vai_e_volta() {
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
        let valores: Vec<i32> = match campo {
            Some(campo) => campo.valores.iter().map(|c| c.android).collect(),
            None => vec![0],
        };
        for valor in valores {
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
fn constantes_sem_equivalente_e_bits_desconhecidos_falham() {
    for categoria in Categoria::TODAS {
        let tabela = tabela(categoria);
        let erro_cat = match tabela.forma {
            Forma::Valor { erro, .. } => Some(erro),
            Forma::Mascara { erro, .. } => erro,
        };
        for constante in tabela.constantes.iter().filter(|c| c.hospedeiro.is_none()) {
            match erro_cat {
                Some(codigo) => assert_eq!(
                    para_hospedeiro(categoria, constante.android),
                    Err(codigo),
                    "{}",
                    constante.nome
                ),
                None => assert_eq!(para_hospedeiro(categoria, constante.android), Ok(0)),
            }
        }
        if let Forma::Mascara { campo, erro } = &tabela.forma {
            let mut conhecidos = campo.as_ref().map_or(0, |c| c.android);
            for constante in tabela.constantes {
                assert_ne!(constante.android, 0, "{}", constante.nome);
                conhecidos |= constante.android;
            }
            let desconhecido = 1 << (!conhecidos).trailing_zeros();
            let esperado = match erro {
                Some(codigo) => Err(*codigo),
                None => Ok(0),
            };
            assert_eq!(
                para_hospedeiro(categoria, desconhecido),
                esperado,
                "{categoria:?}"
            );
        }
    }
}

#[test]
fn constantes_diferencas_entre_android_arm64_e_linux_x86_64() {
    // O_DIRECTORY, O_NOFOLLOW e O_DIRECT mudam entre arm64 (Android) e x86_64 (Linux).
    assert_eq!(
        para_hospedeiro(Categoria::Abertura, 0o40000),
        Ok(libc::O_DIRECTORY)
    );
    assert_eq!(
        para_hospedeiro(Categoria::Abertura, 0o100000),
        Ok(libc::O_NOFOLLOW)
    );
    assert_eq!(
        para_hospedeiro(Categoria::Abertura, 0o200000),
        Ok(libc::O_DIRECT)
    );
    assert_eq!(
        para_hospedeiro(Categoria::Abertura, 0o4010000),
        Ok(libc::O_SYNC)
    );
    assert_eq!(
        para_hospedeiro(Categoria::Abertura, 0o10000),
        Ok(libc::O_DSYNC)
    );

    // EAI_* são positivos no bionic e negativos na glibc; EAI_PROTOCOL não existe na glibc.
    assert_eq!(
        para_hospedeiro(Categoria::ErroDeEndereco, 8),
        Ok(libc::EAI_NONAME)
    );
    assert_eq!(para_hospedeiro(Categoria::ErroDeEndereco, 1), Ok(-9));
    assert_eq!(
        para_hospedeiro(Categoria::ErroDeEndereco, 13),
        Err(libc::EAI_FAIL)
    );

    // AI_* e _SC_* têm números próprios na glibc.
    assert_eq!(
        para_hospedeiro(Categoria::OpcaoDeGetaddrinfo, 0x8),
        Ok(libc::AI_NUMERICSERV)
    );
    assert_eq!(
        para_hospedeiro(Categoria::OpcaoDeGetaddrinfo, 0x800),
        Ok(libc::AI_V4MAPPED)
    );
    assert_eq!(
        para_hospedeiro(Categoria::NomeDeSysconf, 39),
        Ok(libc::_SC_PAGESIZE)
    );
    assert_eq!(
        para_hospedeiro(Categoria::NomeDeSysconf, 97),
        Ok(libc::_SC_NPROCESSORS_ONLN)
    );
    assert_eq!(
        para_hospedeiro(Categoria::NomeDeSysconf, 99),
        Ok(libc::_SC_AVPHYS_PAGES)
    );

    // Errno do Linux sem equivalente na tabela do Android volta como EIO (5).
    assert_eq!(errno_para_android(libc::EBFONT), 5);
    assert_eq!(errno_para_android(libc::ENODATA), 61);
    assert_eq!(para_hospedeiro(Categoria::Errno, 95), Ok(libc::ENOTSUP));
    assert_eq!(para_hospedeiro(Categoria::Sinal, 0), Ok(0));
    assert_eq!(para_android(Categoria::Sinal, 0), Some(0));
    assert_eq!(para_hospedeiro(Categoria::Sinal, 34), Err(libc::EINVAL));
    assert_eq!(para_hospedeiro(Categoria::Sinal, 64), Err(libc::EINVAL));
}

#[test]
fn constantes_opcoes_de_socket_nomes_e_textos() {
    assert_eq!(
        opcao_de_socket_para_hospedeiro(1, 4),
        Ok((libc::SOL_SOCKET, libc::SO_ERROR))
    );
    assert_eq!(
        opcao_de_socket_para_hospedeiro(1, 39),
        Ok((libc::SOL_SOCKET, libc::SO_DOMAIN))
    );
    assert_eq!(
        opcao_de_socket_para_hospedeiro(0, 49),
        Ok((libc::IPPROTO_IP, libc::IP_MULTICAST_ALL))
    );
    assert_eq!(
        opcao_de_socket_para_hospedeiro(6, 18),
        Ok((libc::IPPROTO_TCP, libc::TCP_USER_TIMEOUT))
    );
    assert_eq!(
        opcao_de_socket_para_hospedeiro(17, 104),
        Ok((libc::IPPROTO_UDP, libc::UDP_GRO))
    );
    assert_eq!(
        opcao_de_socket_para_hospedeiro(255, 1),
        Err(libc::ENOPROTOOPT)
    );
    assert_eq!(valor_fixo_de_opcao(0, 49), None);
    assert_eq!(valor_de_opcao_para_android(1, 4, libc::ECONNREFUSED), 111);
    assert_eq!(valor_de_opcao_para_android(1, 4, 0), 0);
    assert_eq!(valor_de_opcao_para_android(1, 3, libc::SOCK_DGRAM), 2);
    assert_eq!(valor_de_opcao_para_android(1, 8, 65536), 65536);

    assert_eq!(android_pelo_nome("O_DIRECT"), Some(0o200000));
    assert_eq!(android_pelo_nome("O_RDWR"), Some(2));
    assert_eq!(android_pelo_nome("AI_NUMERICSERV"), Some(8));
    assert_eq!(android_pelo_nome("F_SETLKW64"), Some(7));
    assert_eq!(android_pelo_nome("SO_LINGER"), Some(13));
    assert_eq!(android_pelo_nome("O_INEXISTENTE"), None);

    assert_eq!(texto_de_erro(2), "No such file or directory");
    assert_eq!(texto_de_erro(111), "Connection refused");
    assert_eq!(texto_de_erro(999), "Unknown error 999");

    // SAFETY: strsignal e gai_strerror devolvem texto estático terminado em NUL.
    let esperado_kill = unsafe { CStr::from_ptr(libc::strsignal(libc::SIGKILL)) }
        .to_string_lossy()
        .into_owned();
    assert_eq!(texto_de_sinal(9), esperado_kill);
    // SAFETY: idem.
    let esperado_usr1 = unsafe { CStr::from_ptr(libc::strsignal(libc::SIGUSR1)) }
        .to_string_lossy()
        .into_owned();
    assert_eq!(texto_de_sinal(10), esperado_usr1);
    assert_eq!(texto_de_sinal(64), "Unknown signal 64");
    // SAFETY: idem.
    let esperado_noname = unsafe { CStr::from_ptr(libc::gai_strerror(libc::EAI_NONAME)) }
        .to_string_lossy()
        .into_owned();
    assert_eq!(texto_de_erro_de_endereco(8), esperado_noname);
    assert_eq!(texto_de_erro_de_endereco(13), "Unknown error");

    for categoria in Categoria::TODAS {
        assert_eq!(Categoria::de_numero(categoria as u32), Some(categoria));
    }
    assert_eq!(Categoria::de_numero(0), None);
    assert_eq!(Categoria::de_numero(14), None);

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

// ---------------------------------------------------------------------------
// imagem
// ---------------------------------------------------------------------------

#[cfg(target_arch = "x86_64")]
/// `mov eax, valor; ret`
fn devolve(valor: u16) -> Vec<u8> {
    let [lo, hi] = valor.to_le_bytes();
    vec![0xb8, lo, hi, 0x00, 0x00, 0xc3]
}

#[cfg(target_arch = "aarch64")]
/// `mov w0, #valor; ret`
fn devolve(valor: u16) -> Vec<u8> {
    [0x5280_0000 | u32::from(valor) << 5, 0xd65f_03c0]
        .iter()
        .flat_map(|i: &u32| i.to_le_bytes())
        .collect()
}

fn chamar(reserva: &Reserva, inicio: usize) -> i32 {
    // SAFETY: o teste gravou ali uma função sem argumentos que devolve um inteiro.
    let funcao: extern "C" fn() -> i32 = unsafe { std::mem::transmute(reserva.base() + inicio) };
    funcao()
}

#[test]
fn imagem_codigo_e_dados_na_mesma_reserva() {
    let mut reserva = Reserva::nova(3 * PAGINA).unwrap();
    assert_eq!(
        reserva.base() % PAGINA,
        0,
        "reserva alinhada a 16 KB mesmo com página de 4 KB"
    );
    let regiao_codigo = memoria::regiao(reserva.base()).unwrap();
    assert_eq!(
        regiao_codigo.protecao,
        libc::PROT_READ | libc::PROT_EXEC,
        "página de código nunca nasce gravável e executável"
    );
    reserva.trocar_por_dados(PAGINA, PAGINA).unwrap();
    reserva.trocar_por_vazio(2 * PAGINA, PAGINA).unwrap();
    // SAFETY: a primeira página é de código e a segunda, de dados.
    unsafe {
        reserva.gravar_codigo(0, &devolve(42)).unwrap();
        reserva.gravar_dados(PAGINA, &[7; 8]).unwrap();
    }
    reserva.proteger_dados(PAGINA, PAGINA).unwrap();
    assert_eq!(
        memoria::regiao(reserva.base()).unwrap().protecao,
        libc::PROT_READ | libc::PROT_EXEC
    );
    assert_eq!(
        memoria::regiao(reserva.base() + PAGINA).unwrap().protecao,
        libc::PROT_READ
    );
    assert_eq!(chamar(&reserva, 0), 42);
    // SAFETY: página de dados, legível.
    assert_eq!(unsafe { *((reserva.base() + PAGINA) as *const u8) }, 7);
    // SAFETY: como a primeira gravação.
    unsafe { reserva.gravar_codigo(64, &devolve(43)).unwrap() };
    assert_eq!(chamar(&reserva, 64), 43);
    assert_eq!(chamar(&reserva, 0), 42);
}

#[test]
fn imagem_o_codigo_gravado_executa_em_outra_thread() {
    let mut reserva = Reserva::nova(1).unwrap();
    assert_eq!(reserva.tamanho(), PAGINA);
    // SAFETY: a página é de código.
    unsafe { reserva.gravar_codigo(0, &devolve(9)).unwrap() };
    let obtido = std::thread::scope(|s| s.spawn(|| chamar(&reserva, 0)).join().unwrap());
    assert_eq!(obtido, 9);
}

#[test]
fn imagem_trecho_fora_da_reserva_ou_da_pagina_e_recusado() {
    let mut reserva = Reserva::nova(PAGINA).unwrap();
    assert!(reserva.trocar_por_dados(0, PAGINA + 1).is_err());
    assert!(reserva.trocar_por_dados(usize::MAX, 2).is_err());
    assert!(reserva.trocar_por_dados(8, 16).is_err());
    assert!(reserva.proteger_dados(0, PAGINA).is_err(), "é de código");
    assert!(Reserva::nova(0).is_err());
    assert!(Reserva::nova(usize::MAX).is_err());
}

#[test]
fn imagem_aleatorio_preenche_tudo() {
    let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
    imagem::aleatorio(&mut a);
    imagem::aleatorio(&mut b);
    assert_ne!(a, b);
    assert_ne!(a, [0u8; 32]);
}

// ---------------------------------------------------------------------------
// sistema::espera
// ---------------------------------------------------------------------------

#[test]
fn sistema_espera_por_endereco() {
    let palavra = AtomicU32::new(1);
    let prazo = Some(Duration::from_millis(10));
    assert_eq!(espera::esperar(&palavra, 0, None), Fim::OutroValor);
    let inicio = Instant::now();
    assert_eq!(espera::esperar(&palavra, 1, prazo), Fim::TempoEsgotado);
    assert!(inicio.elapsed() >= Duration::from_millis(9));
    let ja = Some(Duration::ZERO);
    assert_eq!(espera::esperar(&palavra, 1, ja), Fim::TempoEsgotado);
    let voltaram = AtomicU32::new(0);
    std::thread::scope(|s| {
        let dormindo: Vec<_> = (0..3)
            .map(|_| {
                s.spawn(|| {
                    let fim = espera::esperar(&palavra, 1, None);
                    voltaram.fetch_add(1, Ordering::Relaxed);
                    fim
                })
            })
            .collect();
        while voltaram.load(Ordering::Relaxed) < 2 {
            espera::acordar(&palavra);
            std::thread::yield_now();
        }
        palavra.store(2, Ordering::Relaxed);
        espera::acordar_todas(&palavra);
        for thread in dormindo {
            assert!([Fim::Acordada, Fim::OutroValor].contains(&thread.join().unwrap()));
        }
    });
}

// ---------------------------------------------------------------------------
// sistema::memoria
// ---------------------------------------------------------------------------

#[test]
fn sistema_regioes_leitura_segura_e_descarte() {
    let pagina = memoria::tamanho_da_pagina();
    let pedido = memoria::Pedido {
        endereco: 0,
        tamanho: 2 * pagina,
        protecao: memoria::LEITURA | memoria::ESCRITA,
        compartilhado: false,
        fixo: false,
        sem_reserva: false,
        descritor: None,
        deslocamento: 0,
    };
    // SAFETY: os mapas são do teste, e nada os usa depois de soltos.
    unsafe {
        let base = memoria::mapear(&pedido).unwrap();
        memoria::proteger(base + pagina, pagina, 0).unwrap();
        let primeira = memoria::regiao(base).unwrap();
        assert_eq!((primeira.protecao, primeira.anonima), (3, true));
        assert_eq!(primeira.fim, base + pagina);
        assert_eq!(memoria::regiao(base + pagina).unwrap().protecao, 0);
        *(base as *mut u8) = 9;
        let mut lido = [0u8; 2];
        assert_eq!(memoria::ler(base, &mut lido), Ok(()));
        assert_eq!(lido, [9, 0]);
        assert_eq!(memoria::ler(base + pagina, &mut lido), Err(erro::EFAULT));

        // MADV_DONTNEED (4) em memória anônima devolve páginas zeradas.
        memoria::aconselhar_como_no_linux(base, pagina, 4).unwrap();
        assert_eq!(*(base as *const u8), 0);
        memoria::aconselhar_como_no_linux(base, pagina, 0).unwrap();
        assert_eq!(
            memoria::aconselhar_como_no_linux(base, pagina, 99),
            Err(erro::EINVAL)
        );

        memoria::desmapear(base, 2 * pagina).unwrap();
        assert_eq!(memoria::ler(base, &mut lido), Err(erro::EFAULT));

        let compartilhado = memoria::mapear(&memoria::Pedido {
            compartilhado: true,
            ..pedido
        })
        .unwrap();
        *(compartilhado as *mut u8) = 1;
        assert!(!memoria::regiao(compartilhado).unwrap().anonima);
        memoria::desmapear(compartilhado, 2 * pagina).unwrap();
    }
}

// ---------------------------------------------------------------------------
// sistema::sinais
// ---------------------------------------------------------------------------

static SINAL: AtomicU32 = AtomicU32::new(0);
static PILHA: AtomicU64 = AtomicU64::new(0);

fn anotar(recebido: &sinais::Recebido) {
    SINAL.store(recebido.sinal as u32, Ordering::Relaxed);
    PILHA.store(recebido.sp, Ordering::Relaxed);
}

#[test]
fn sistema_sinal_tratado_e_mascara_com_os_numeros_do_android() {
    const SIGCHLD: i32 = 17;
    let bit = 1u64 << (SIGCHLD - 1);
    std::thread::spawn(move || {
        let entrega = sinais::Entrega::default();
        sinais::tratar(SIGCHLD, sinais::Acao::Tratar(anotar), 0, entrega).unwrap();
        sinais::mudar_mascara(Some((sinais::Mudanca::Bloquear, bit))).unwrap();
        assert_eq!(sinais::mudar_mascara(None).unwrap() & bit, bit);
        sinais::levantar(SIGCHLD).unwrap();
        assert_eq!(SINAL.load(Ordering::Relaxed), 0);
        sinais::mudar_mascara(Some((sinais::Mudanca::Liberar, bit))).unwrap();
        assert_eq!(SINAL.load(Ordering::Relaxed), SIGCHLD as u32);
        assert_ne!(PILHA.load(Ordering::Relaxed), 0);
        sinais::tratar(SIGCHLD, sinais::Acao::Padrao, 0, entrega).unwrap();
    })
    .join()
    .unwrap();
    assert_eq!(sinais::levantar(0), Ok(()));
    let ignorar =
        |sinal| sinais::tratar(sinal, sinais::Acao::Ignorar, 0, sinais::Entrega::default());
    assert_eq!(ignorar(0), Err(erro::EINVAL));
    assert_eq!(ignorar(64), Err(erro::EINVAL));
}

#[test]
fn sistema_falhas_de_memoria_nao_ficam_bloqueadas() {
    const FALHAS: u64 = 1 << 6 | 1 << 10;
    const SIGUSR1: u64 = 1 << 9;
    std::thread::spawn(|| {
        for mudanca in [sinais::Mudanca::Bloquear, sinais::Mudanca::Trocar] {
            sinais::mudar_mascara(Some((mudanca, u64::MAX))).unwrap();
            let valendo = sinais::mudar_mascara(None).unwrap();
            assert_eq!(valendo & (FALHAS | SIGUSR1), SIGUSR1, "{mudanca:?}");
        }
    })
    .join()
    .unwrap();
}

// ---------------------------------------------------------------------------
// sistema::tempo
// ---------------------------------------------------------------------------

fn relogio_ns(relogio: libc::clockid_t) -> i64 {
    let mut instante = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `instante` é local e o relógio é válido no Linux.
    unsafe { libc::clock_gettime(relogio, &mut instante) };
    instante.tv_sec * 1_000_000_000 + instante.tv_nsec
}

#[test]
fn sistema_relogios_pelos_numeros_do_android() {
    for (android, hospedeiro) in [
        (0, libc::CLOCK_REALTIME),
        (1, libc::CLOCK_MONOTONIC),
        (4, libc::CLOCK_MONOTONIC_RAW),
        (5, libc::CLOCK_REALTIME_COARSE),
        (6, libc::CLOCK_MONOTONIC_COARSE),
        (7, libc::CLOCK_BOOTTIME),
    ] {
        let antes = relogio_ns(hospedeiro);
        let (segundos, nanos) = tempo::ler(android).unwrap();
        let lido = segundos * 1_000_000_000 + nanos;
        let faixa = antes..=relogio_ns(hospedeiro);
        assert!(faixa.contains(&lido), "{android}: {lido} fora de {faixa:?}");
    }
    let antes = relogio_ns(libc::CLOCK_MONOTONIC);
    let do_quadro = agora_ns();
    assert!((antes..=relogio_ns(libc::CLOCK_MONOTONIC)).contains(&do_quadro));
    let da_thread = std::thread::spawn(|| tempo::ler(3).unwrap())
        .join()
        .unwrap();
    assert!(da_thread < (1, 0));
    assert_eq!(tempo::ler(8), Err(erro::EINVAL));
    tempo::dormir(Duration::from_millis(5)).unwrap();
}

// ---------------------------------------------------------------------------
// sistema::threads
// ---------------------------------------------------------------------------

#[test]
fn sistema_thread_pilha_id_nome_cpu_e_chaves() {
    extern "C" fn tamanho(_: *mut c_void) -> *mut c_void {
        // SAFETY: a thread é a própria.
        let (_, tamanho) = unsafe { threads::pilha(threads::atual()) };
        tamanho as *mut c_void
    }
    // Em glibc, `get_cached_stack` reaproveita pilhas em cache de threads encerradas (como as de
    // 2 MiB do executor de testes) quando `cache <= 4 * pedido`. Com 250 KiB (4x < 2 MiB), a glibc
    // aloca uma pilha nova no tamanho pedido; com 700 KiB, garante ao menos o pedido.
    let opcoes_250k = threads::Opcoes {
        pilha: None,
        tamanho_da_pilha: 250_000,
        guarda: 1,
        destacada: false,
    };
    // SAFETY: a função aceita qualquer argumento, e a thread é esperada uma vez.
    let tamanho_250k = unsafe {
        let thread = threads::criar(&opcoes_250k, tamanho, std::ptr::null_mut()).unwrap();
        threads::esperar_fim(thread).unwrap() as usize
    };
    assert!((250_000..300_000).contains(&tamanho_250k), "{tamanho_250k}");

    let opcoes_700k = threads::Opcoes {
        pilha: None,
        tamanho_da_pilha: 700_000,
        guarda: 1,
        destacada: false,
    };
    // SAFETY: a função aceita qualquer argumento, e a thread é esperada uma vez.
    let tamanho_700k = unsafe {
        let thread = threads::criar(&opcoes_700k, tamanho, std::ptr::null_mut()).unwrap();
        threads::esperar_fim(thread).unwrap() as usize
    };
    assert!(tamanho_700k >= 700_000, "{tamanho_700k}");

    // Pilha da thread atual contém variável local.
    let local = 0u64;
    let endereco_local = std::ptr::from_ref(&local) as usize;
    // SAFETY: a thread atual existe.
    let (base, tam_atual) = unsafe { threads::pilha(threads::atual()) };
    assert!(
        (base..base + tam_atual).contains(&endereco_local),
        "{endereco_local:#x} fora de {base:#x}..{:#x}",
        base + tam_atual
    );

    let tid_pai = threads::id();
    assert!(tid_pai > 0);
    let _ = threads::cpu();

    // Nome de 15 bytes e destrutor de chave por thread.
    static DESTRUIDO: AtomicU32 = AtomicU32::new(0);
    unsafe extern "C" fn destrutor(valor: *mut c_void) {
        DESTRUIDO.store(valor as usize as u32, Ordering::Relaxed);
    }
    let chave = threads::criar_chave(Some(destrutor)).unwrap();
    assert!(chave < threads::CHAVES);
    std::thread::spawn(move || {
        assert_ne!(threads::id(), tid_pai);
        threads::definir_nome(c"thread_l02_test").unwrap();
        assert_eq!(threads::nome(), b"thread_l02_test");
        assert_eq!(
            threads::definir_nome(c"nome_com_dezesseis"),
            Err(erro::ERANGE)
        );
        // SAFETY: chave válida; o destrutor lê o ponteiro como inteiro.
        unsafe {
            threads::definir_valor(chave, 77usize as *const c_void).unwrap();
            assert_eq!(threads::valor(chave) as usize, 77);
        }
    })
    .join()
    .unwrap();
    assert_eq!(DESTRUIDO.load(Ordering::Relaxed), 77);
    // SAFETY: chave criada acima e ainda não apagada.
    unsafe { threads::apagar_chave(chave).unwrap() };
}

// ---------------------------------------------------------------------------
// sistema::processo, fluxos, arquivos e direto
// ---------------------------------------------------------------------------

#[test]
fn sistema_processo_fluxos_direto_e_erros_de_arquivos() {
    assert!(processo::id() > 0);
    let proprio = processo::consumo(false).unwrap();
    assert!(proprio.maior_memoria >= 4096, "maior_memoria em bytes");
    let _ = processo::consumo(true).unwrap();
    let _ = processo::consumo_da_thread().unwrap();
    assert!(!processo::cpu_tem("FEAT_AES"));
    assert_eq!(
        processo::limite_do_sistema(39),
        Ok(memoria::tamanho_da_pagina() as i64)
    );

    // Fluxos padrão da glibc correspondem aos descritores 0, 1 e 2.
    for esperado in 0..=2 {
        let fluxo = fluxos::padrao(esperado);
        assert!(!fluxo.is_null());
        // SAFETY: fluxo padrão da libc permanece aberto durante o processo.
        assert_eq!(unsafe { fluxos::descritor(fluxo) }, Ok(esperado as i32));
    }

    // Erros de descritor sem depender da fachada.
    assert_eq!(arquivos::fechar(-1), Err(erro::EBADF));
    assert_eq!(arquivos::duplicar(-1), Err(erro::EBADF));
    assert_eq!(arquivos::posicionar(0, 0, 3), Err(erro::EINVAL));
    assert_eq!(arquivos::abrir(-1, c"relativo", 0, 0), Err(erro::EBADF));

    // Funções diretas da libc e libm sem repetição.
    let mut nomes: Vec<_> = direto::da_libc::funcoes()
        .into_iter()
        .chain(direto::da_libm::funcoes())
        .collect();
    assert!(nomes.iter().all(|(_, endereco)| *endereco != 0));
    let quantas = nomes.len();
    nomes.sort_unstable();
    nomes.dedup_by_key(|(nome, _)| *nome);
    assert_eq!(nomes.len(), quantas);
}

const FILHO_FACHADA: &str = "L02_FILHO_FACHADA";

#[test]
fn sistema_arquivos_com_fachada_no_linux() {
    if std::env::var_os(FILHO_FACHADA).is_some() {
        let fd_dir = arquivos::abrir(
            arquivos::DIRETORIO_ATUAL,
            c"/data/local/tmp",
            0o40000, // O_DIRECTORY do Android arm64
            0,
        )
        .unwrap();
        let fd_arq = arquivos::abrir(
            fd_dir,
            c"amostra.txt",
            2 | 0o100 | 0o1000, // O_RDWR | O_CREAT | O_TRUNC
            0o644,
        )
        .unwrap();
        let dados = b"ola-linux";
        // SAFETY: `dados` é legível pelo seu tamanho.
        let escritos =
            unsafe { arquivos::escrever(fd_arq, dados.as_ptr().cast(), dados.len()) }.unwrap();
        assert_eq!(escritos, dados.len());

        let estado_fd = arquivos::estado_do_descritor(fd_arq).unwrap();
        let estado_cam = arquivos::estado_do_caminho(c"/data/local/tmp/amostra.txt", true).unwrap();
        assert_eq!(estado_fd.inode, estado_cam.inode);
        assert_eq!(estado_fd.tamanho, dados.len() as i64);
        assert_eq!(estado_fd.uid, 10_000);

        // `caminho_do_descritor` recusa abrir relativo a partir de arquivo comum (ENOTDIR).
        assert_eq!(
            arquivos::abrir(fd_arq, c"filho", 0, 0),
            Err(constantes::errno_para_android(libc::ENOTDIR))
        );

        let vol = arquivos::volume(c"/data/local/tmp").unwrap();
        assert!(vol.bloco > 0);
        assert!(vol.maior_nome > 0);

        arquivos::fechar(fd_arq).unwrap();
        arquivos::fechar(fd_dir).unwrap();
        return;
    }

    let pasta: PathBuf =
        std::env::temp_dir().join(format!("apk-runtime-l02-{}", std::process::id()));
    let _ = fs::remove_dir_all(&pasta);
    fs::create_dir_all(&pasta).unwrap();
    let _guarda = RemoverNoFim(pasta.clone());
    // Verifica também caminho_do_descritor com um arquivo aberto fora da fachada.
    let arquivo_local = File::create(pasta.join("fora.txt")).unwrap();
    assert_eq!(
        arquivos::abrir(arquivo_local.as_raw_fd(), c"relativo", 0, 0),
        Err(constantes::errno_para_android(libc::ENOTDIR))
    );
    drop(arquivo_local);

    let configuracao = format!(
        "raiz\tescrita\t/data/local/tmp\t{}\nuid\t10000\n",
        pasta.display()
    );
    let saida = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "sistema_arquivos_com_fachada_no_linux",
            "--nocapture",
        ])
        .env(FILHO_FACHADA, "1")
        .env(VARIAVEL_DA_CONFIGURACAO, configuracao)
        .output()
        .unwrap();
    assert!(
        saida.status.success(),
        "filho falhou: stdout={} stderr={}",
        String::from_utf8_lossy(&saida.stdout),
        String::from_utf8_lossy(&saida.stderr),
    );
}

struct RemoverNoFim(PathBuf);

impl Drop for RemoverNoFim {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// O que está fora de L0.2 continua a falhar pelo nome
// ---------------------------------------------------------------------------

#[test]
fn areas_fora_de_l02_continuam_a_falhar_pelo_nome() {
    let erro_fila = Fila::nova().err().expect("fila ainda falta no Linux");
    assert!(
        erro_fila
            .to_string()
            .contains("fila::Fila::nova: não existe no Linux"),
        "{erro_fila}"
    );
    let erro_quadros = RelogioDeQuadros::novo(16_666_667)
        .err()
        .expect("quadros ainda falta no Linux");
    assert!(
        erro_quadros
            .to_string()
            .contains("quadros::Temporizador::novo: não existe no Linux"),
        "{erro_quadros}"
    );
}
