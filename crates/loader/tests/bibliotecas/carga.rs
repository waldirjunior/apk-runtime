// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O carregador com bibliotecas de verdade, compiladas com o NDK, e tabelas de sistema próprias.

use std::cell::RefCell;
use std::ffi::c_char;
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use crate::comum::{Instalacao, PACOTE, abrir, carregador, chamar};
use host::fachada::ler_configuracao;
use loader::arquivos::{Arquivos, ArquivosDaInstalacao, Biblioteca};
use loader::carregador::{Aberta, Carregador, Modo};
use loader::modulo::Modulo;
use loader::sistema::{BibliotecaDeSistema, Exportado};

type AoAnotar = Rc<dyn Fn(i64)>;

thread_local! {
    static ANOTADOS: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
    static AO_ANOTAR: RefCell<Option<AoAnotar>> = const { RefCell::new(None) };
}

/// As bibliotecas chamam no começo e no fim delas: o que o teste pedir roda dentro do inicializador
/// ou do destrutor.
extern "C" fn anotar(valor: i64) {
    ANOTADOS.with(|a| a.borrow_mut().push(valor));
    let fazer = AO_ANOTAR.with(|f| f.borrow().clone());
    if let Some(fazer) = fazer {
        fazer(valor);
    }
}

/// Roda `fazer` quando uma biblioteca anotar `valor`, e anota `FEITO` logo depois.
fn quando_anotar(valor: i64, fazer: impl Fn() + 'static) {
    let fazer = move |anotado| {
        if anotado == valor {
            fazer();
            ANOTADOS.with(|a| a.borrow_mut().push(FEITO));
        }
    };
    AO_ANOTAR.with(|f| *f.borrow_mut() = Some(Rc::new(fazer)));
}

const FEITO: i64 = 100;

fn anotados() -> Vec<i64> {
    ANOTADOS.with(RefCell::take)
}

extern "C" fn do_sistema(x: i64) -> i64 {
    x * 10
}

/// Preenche `texto` até a posição pedida, com o índice de cada byte.
extern "C" fn encher(texto: *mut c_char, ate: i64) {
    for i in 0..=ate {
        // SAFETY: o teste pede posições dentro do vetor de com_canario.
        unsafe { *texto.offset(i as isize) = i as c_char };
    }
}

extern "C" fn falha_da_pilha() -> ! {
    eprintln!("canário de pilha trocado");
    std::process::abort();
}

static DADOS: [AtomicI64; 2] = [AtomicI64::new(100), AtomicI64::new(200)];

fn exportado(nome: &'static str, endereco: *const ()) -> Exportado {
    Exportado {
        nome,
        endereco: endereco as usize,
    }
}

fn sistema() -> Vec<BibliotecaDeSistema> {
    vec![
        BibliotecaDeSistema::nova(
            "libc.so",
            [
                exportado("anotar", anotar as *const ()),
                exportado("do_sistema", do_sistema as *const ()),
                exportado("encher", encher as *const ()),
                exportado("__stack_chk_fail", falha_da_pilha as *const ()),
                exportado("dado_do_sistema", DADOS.as_ptr().cast()),
            ],
        ),
        loader::libdl::biblioteca(),
    ]
}

/// A Instalação com uma `libc.so` de ligação, que dá o `DT_NEEDED`, e o carregador dela.
fn cenario() -> (Instalacao, Carregador) {
    let i = Instalacao::nova();
    let c = carregador(&i.app(), sistema());
    (i, c)
}

/// A pasta das bibliotecas do app no Android.
fn pasta() -> String {
    format!("/data/app/{PACOTE}/lib/arm64")
}

fn recusa(carregador: &Carregador, nome: &str) -> String {
    match carregador.abrir(nome, Modo::default()) {
        Ok(_) => panic!("{nome} carregou"),
        Err(erro) => erro,
    }
}

/// As opções de uma biblioteca que usa a `libc.so` do teste.
const COM_LIBC: [&str; 3] = [
    "-Wl,--unresolved-symbols=ignore-all",
    "-Wl,--no-as-needed",
    "-l:libc.so",
];

fn com<'a>(opcoes: &[&'a str]) -> Vec<&'a str> {
    [opcoes, &COM_LIBC[..]].concat()
}

fn basica(i: &Instalacao, opcoes: &[&str]) {
    i.compilar("libbasica.so", "basica.c", &com(opcoes));
}

fn no(i: &Instalacao, numero: &str, dependencias: &[&str]) {
    let definicao = format!("-DNUMERO={numero}");
    let pedidas: Vec<String> = dependencias
        .iter()
        .map(|d| format!("-l:libno{d}.so"))
        .collect();
    let mut opcoes = vec![definicao.as_str(), "-Wl,--unresolved-symbols=ignore-all"];
    opcoes.push("-Wl,--no-as-needed");
    opcoes.extend(pedidas.iter().map(String::as_str));
    opcoes.push("-l:libc.so");
    i.compilar(&format!("libno{numero}.so"), "no.c", &opcoes);
}

#[test]
fn cada_relocacao_atendida() {
    let (i, c) = cenario();
    basica(&i, &["-fstack-protector-all"]);
    let b = abrir(&c, "libbasica.so");
    assert_eq!(anotados(), [1, 2], "inicializadores na ordem");
    assert_eq!(chamar(&c, &b, "somar", 2), 42);
    assert_eq!(chamar(&c, &b, "pelo_absoluto", 2), 7);
    assert_eq!(chamar(&c, &b, "pelo_adendo", 2), 202);
    assert_eq!(chamar(&c, &b, "pelo_got", 2), 102);
    DADOS[0].store(300, Ordering::Relaxed);
    assert_eq!(chamar(&c, &b, "pelo_got", 2), 302);
    assert_eq!(chamar(&c, &b, "pela_plt", 7), 71);
    assert_eq!(chamar(&c, &b, "tem_opcional", 7), -1, "símbolo fraco");
    assert_eq!(chamar(&c, &b, "zerados", 9), 0);
    assert_eq!(chamar(&c, &b, "zerados", 0), 9);
    assert_eq!(c.procurar(&b, "nenhuma"), None);
    c.fechar(b.alca()).unwrap();
    assert_eq!(anotados(), [-2, -1], "finalizadores ao contrário");
    assert!(c.lista().is_empty());
}

#[test]
fn canario_de_pilha_e_o_mesmo_em_todas_as_threads() {
    let (i, c) = cenario();
    basica(&i, &["-fstack-protector-all"]);
    let b = abrir(&c, "libbasica.so");
    let aqui = chamar(&c, &b, "canario", 0);
    assert_ne!(aqui, 0);
    assert_eq!(chamar(&c, &b, "com_canario", 31), 31);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                assert_eq!(chamar(&c, &b, "canario", 0), aqui);
                assert_eq!(chamar(&c, &b, "com_canario", 30), 30);
            });
        }
    });
}

#[test]
fn tabela_de_simbolos_so_com_o_hash_antigo() {
    let (i, c) = cenario();
    basica(&i, &["-Wl,--hash-style=sysv"]);
    let b = abrir(&c, "libbasica.so");
    assert_eq!(chamar(&c, &b, "somar", 1), 41);
    assert_eq!(chamar(&c, &b, "pela_plt", 1), 11);
    assert_eq!(c.procurar(&b, "nenhuma"), None);
}

#[test]
fn relocacoes_empacotadas_do_android() {
    let (i, c) = cenario();
    // O lld só empacota quando o resultado fica menor: a tabela grande garante.
    basica(&i, &["-Wl,--pack-dyn-relocs=android", "-DMUITAS"]);
    let arquivo = std::fs::read(i.bibliotecas().join("libbasica.so")).unwrap();
    assert!(arquivo.windows(4).any(|j| j == b"APS2"));
    let b = abrir(&c, "libbasica.so");
    assert_eq!(chamar(&c, &b, "somar", 2), 42);
    assert_eq!(chamar(&c, &b, "pelo_adendo", 2), 202);
    assert_eq!(chamar(&c, &b, "pela_tabela", 63), 40);
}

/// 1 depende de 2 e 3; 2 e 3 dependem de 4.
fn losango(i: &Instalacao) {
    no(i, "4", &[]);
    no(i, "3", &["4"]);
    no(i, "2", &["4"]);
    no(i, "1", &["2", "3"]);
}

#[test]
fn dependencias_iniciam_antes_e_saem_depois() {
    let (i, c) = cenario();
    losango(&i);
    let b = abrir(&c, "libno1.so");
    assert_eq!(anotados(), [4, 2, 3, 1]);
    let nomes: Vec<String> = c.lista().iter().map(|m| m.nome.clone()).collect();
    assert_eq!(nomes, ["libno1.so", "libno2.so", "libno3.so", "libno4.so"]);
    assert_eq!(chamar(&c, &b, "numero_4", 1), 5, "acha nas dependências");
    c.fechar(b.alca()).unwrap();
    assert_eq!(anotados(), [-1, -3, -2, -4]);
    assert!(c.lista().is_empty());
}

#[test]
fn a_definicao_da_primeira_na_ordem_de_busca_vale_para_todas() {
    let (i, c) = cenario();
    losango(&i);
    let quatro = abrir(&c, "libno4.so");
    assert_eq!(chamar(&c, &quatro, "comum_em_4", 0), 4);
    let um = abrir(&c, "libno1.so");
    for (funcao, esperado) in [("comum_em_1", 1), ("comum_em_2", 1), ("comum_em_3", 1)] {
        assert_eq!(chamar(&c, &um, funcao, 0), esperado, "{funcao}");
    }
    assert_eq!(
        chamar(&c, &um, "comum_em_4", 0),
        4,
        "a que já estava ligada não muda"
    );
}

#[test]
fn biblioteca_global_vem_antes_na_ordem_de_busca() {
    let (i, c) = cenario();
    no(&i, "7", &[]);
    no(&i, "8", &[]);
    no(&i, "9", &[]);
    abrir(&c, "libno7.so");
    let global = Modo {
        global: true,
        ..Modo::default()
    };
    c.abrir("libno8.so", global).unwrap();
    let nove = abrir(&c, "libno9.so");
    assert_eq!(chamar(&c, &nove, "comum_em_9", 0), 8);
    let em_nove = c.procurar(&nove, "numero_9").unwrap();
    assert_eq!(
        c.procurar_em_todas(0, "comum"),
        c.procurar(&abrir(&c, "libno8.so"), "comum")
    );
    assert_eq!(c.procurar_em_todas(0, "numero_7"), None, "é local");
    assert_eq!(
        c.procurar_depois(em_nove, "anotar"),
        Some(anotar as *const () as usize)
    );
}

#[test]
fn ciclo_de_dependencias_carrega_e_descarrega() {
    let (i, c) = cenario();
    no(&i, "6", &[]);
    no(&i, "5", &["6"]);
    no(&i, "6", &["5"]);
    let b = abrir(&c, "libno5.so");
    assert_eq!(anotados(), [6, 5]);
    c.fechar(b.alca()).unwrap();
    assert_eq!(anotados(), [-5, -6]);
    assert!(c.lista().is_empty());
}

#[test]
fn a_biblioteca_fica_enquanto_alguem_a_usa() {
    let (i, c) = cenario();
    losango(&i);
    let dois = abrir(&c, "libno2.so");
    let de_novo = abrir(&c, "libno2.so");
    assert_eq!(dois.alca(), de_novo.alca());
    let um = abrir(&c, "libno1.so");
    anotados();
    c.fechar(dois.alca()).unwrap();
    c.fechar(dois.alca()).unwrap();
    assert_eq!(anotados(), [], "a libno1 ainda usa a libno2");
    assert!(
        c.fechar(dois.alca()).is_err(),
        "fechada mais vezes que aberta"
    );
    c.fechar(um.alca()).unwrap();
    assert_eq!(anotados(), [-1, -3, -2, -4]);
    assert!(c.fechar(um.alca()).unwrap_err().contains("invalid handle"));
    assert_eq!(c.contagem(), (4, 4));
}

#[test]
fn fechar_outra_no_destrutor_nao_finaliza_o_que_quem_sai_ainda_usa() {
    let (i, c) = cenario();
    let c = Rc::new(c);
    no(&i, "4", &[]);
    no(&i, "2", &["4"]);
    no(&i, "1", &["4"]);
    let um = abrir(&c, "libno1.so").alca();
    let dois = abrir(&c, "libno2.so").alca();
    anotados();
    quando_anotar(-1, {
        let c = c.clone();
        move || c.fechar(dois).unwrap()
    });
    c.fechar(um).unwrap();
    assert_eq!(anotados(), [-1, -2, FEITO, -4]);
    assert!(c.lista().is_empty());
    assert_eq!(c.contagem(), (3, 3));
}

#[test]
fn dependencia_fechada_no_destrutor_sai_com_a_biblioteca() {
    let (i, c) = cenario();
    let c = Rc::new(c);
    no(&i, "4", &[]);
    no(&i, "1", &["4"]);
    let quatro = abrir(&c, "libno4.so").alca();
    let um = abrir(&c, "libno1.so").alca();
    anotados();
    quando_anotar(-1, {
        let c = c.clone();
        move || c.fechar(quatro).unwrap()
    });
    c.fechar(um).unwrap();
    assert_eq!(anotados(), [-1, FEITO, -4]);
    assert!(c.lista().is_empty());
}

#[test]
fn dependencia_aberta_no_destrutor_fica_e_continua_valendo() {
    let (i, c) = cenario();
    let c = Rc::new(c);
    no(&i, "4", &[]);
    no(&i, "1", &["4"]);
    let um = abrir(&c, "libno1.so").alca();
    anotados();
    quando_anotar(-1, {
        let c = c.clone();
        move || drop(abrir(&c, "libno4.so"))
    });
    c.fechar(um).unwrap();
    assert_eq!(anotados(), [-1, FEITO], "aberta de novo antes de sair");
    let quatro = abrir(&c, "libno4.so");
    assert_eq!(chamar(&c, &quatro, "numero_4", 1), 5);
    assert_eq!(c.lista().len(), 1);
    c.fechar(quatro.alca()).unwrap();
    assert!(c.lista().len() == 1 && anotados().is_empty());
    c.fechar(quatro.alca()).unwrap();
    assert_eq!(anotados(), [-4]);
    assert!(c.lista().is_empty());
}

#[test]
fn quem_ja_esta_saindo_nao_abre_de_novo() {
    let (i, c) = cenario();
    let c = Rc::new(c);
    no(&i, "4", &[]);
    no(&i, "2", &["4"]);
    let quatro = abrir(&c, "libno4.so").alca();
    anotados();
    quando_anotar(-4, {
        let c = c.clone();
        let caminho = format!("{}/libno4.so", pasta());
        move || {
            for pedido in ["libno4.so", &caminho, "libno2.so"] {
                let erro = recusa(&c, pedido);
                assert!(erro.contains("is being unloaded"), "{pedido}: {erro}");
            }
        }
    });
    c.fechar(quatro).unwrap();
    assert_eq!(anotados(), [-4, FEITO]);
    assert!(c.lista().is_empty());
    assert_eq!(c.contagem(), (1, 1));
    AO_ANOTAR.take();
    abrir(&c, "libno2.so");
    assert_eq!(anotados(), [4, 2], "depois de sair, abre outra vez");
}

#[test]
fn nome_interno_diferente_do_nome_do_arquivo_e_a_mesma_biblioteca() {
    let (i, c) = cenario();
    no(&i, "4", &[]);
    no(&i, "3", &["4"]);
    i.compilar(
        "libno4.so",
        "no.c",
        &com(&["-DNUMERO=4", "-Wl,-soname,libinterna.so"]),
    );
    let pelo_arquivo = abrir(&c, "libno4.so");
    let so_carregada = Modo {
        so_carregada: true,
        ..Modo::default()
    };
    for pedido in ["libno4.so", "libinterna.so"] {
        let de_novo = c.abrir(pedido, so_carregada).unwrap();
        assert_eq!(de_novo.alca(), pelo_arquivo.alca(), "{pedido}");
    }
    assert_eq!(abrir(&c, "libno4.so").alca(), pelo_arquivo.alca());
    abrir(&c, "libno3.so");
    assert_eq!(anotados(), [4, 3], "uma carga de cada");
    assert_eq!(c.lista().len(), 2);
}

/// O carregador do Android só olha a marca da raiz do grupo (`soinfo::can_unload`).
#[test]
fn permanente_ou_global_fica_e_a_marca_na_dependencia_nao_segura_o_grupo() {
    let (i, c) = cenario();
    let permanente = "-Wl,-z,nodelete";
    i.compilar("libno4.so", "no.c", &com(&["-DNUMERO=4", permanente]));
    no(&i, "1", &["4"]);
    let um = abrir(&c, "libno1.so");
    c.fechar(um.alca()).unwrap();
    assert_eq!(anotados(), [4, 1, -1, -4]);
    let quatro = abrir(&c, "libno4.so");
    c.fechar(quatro.alca()).unwrap();
    assert_eq!(anotados(), [4]);
    no(&i, "7", &[]);
    let global = Modo {
        global: true,
        ..Modo::default()
    };
    let sete = c.abrir("libno7.so", global).unwrap();
    no(&i, "8", &[]);
    let oito = abrir(&c, "libno8.so");
    c.fechar(sete.alca()).unwrap();
    assert_eq!(anotados(), [7, 8]);
    assert_eq!(
        chamar(&c, &oito, "comum_em_8", 0),
        7,
        "ligada à que foi fechada, sem depender dela"
    );
}

#[test]
fn busca_sem_alca_ve_o_grupo_com_que_a_biblioteca_carregou() {
    let (i, c) = cenario();
    losango(&i);
    let um = abrir(&c, "libno1.so");
    let lista = c.lista();
    let em =
        |numero: usize, nome: &str| c.procurar(&Aberta::DoApp(lista[numero - 1].clone()), nome);
    let em_tres = em(3, "numero_3").unwrap();
    assert_eq!(
        c.procurar_em_todas(em_tres, "numero_2"),
        em(2, "numero_2"),
        "a irmã, que a libno3 não pede"
    );
    assert_eq!(c.procurar_em_todas(em_tres, "comum"), em(1, "comum"));
    let em_dois = em(2, "numero_2").unwrap();
    assert_eq!(c.procurar_depois(em_dois, "comum"), em(3, "comum"));
    assert_eq!(c.procurar_depois(em_dois, "numero_1"), None);
    let quatro = abrir(&c, "libno4.so");
    c.fechar(um.alca()).unwrap();
    let em_quatro = c.procurar(&quatro, "numero_4").unwrap();
    assert_eq!(
        c.procurar_em_todas(em_quatro, "comum"),
        c.procurar(&quatro, "comum"),
        "sem a raiz, vale ela mesma"
    );
}

#[test]
fn pelo_caminho_ou_pelo_nome_e_a_mesma() {
    let (i, c) = cenario();
    no(&i, "4", &[]);
    let caminho = format!("{}/libno4.so", pasta());
    let pelo_caminho = abrir(&c, &caminho);
    assert!(matches!(&pelo_caminho, Aberta::DoApp(m) if m.caminho == caminho));
    let rodeio = format!("{}/../arm64/./libno4.so", pasta());
    for pedido in ["libno4.so", &rodeio] {
        assert_eq!(abrir(&c, pedido).alca(), pelo_caminho.alca(), "{pedido}");
    }
    let so_carregada = Modo {
        so_carregada: true,
        ..Modo::default()
    };
    assert!(c.abrir("libno4.so", so_carregada).is_ok());
    no(&i, "3", &[]);
    assert!(c.abrir("libno3.so", so_carregada).is_err());
}

#[test]
fn biblioteca_de_sistema_vem_da_tabela() {
    let (_i, c) = cenario();
    let libc = abrir(&c, "libc.so");
    assert!(matches!(&libc, Aberta::DoSistema(s) if s.nome == "libc.so"));
    assert_eq!(abrir(&c, "/system/lib64/libc.so").alca(), libc.alca());
    assert_eq!(
        c.procurar(&libc, "do_sistema"),
        Some(do_sistema as *const () as usize)
    );
    assert!(
        c.procurar(&libc, "dlopen").is_some(),
        "a libdl vem com a libc"
    );
    c.fechar(libc.alca()).unwrap();
}

#[test]
fn recusas_dizem_o_nome_e_o_motivo() {
    let (i, c) = cenario();
    let caminho = |nome: &str| format!("{}/{nome}", pasta());
    let casos: [(&str, &[&str], &str); 5] = [
        (
            "libfaltando.so",
            &["-DFALTANDO"],
            "cannot locate symbol \"simbolo_que_ninguem_tem\" referenced by",
        ),
        (
            "libtls.so",
            &["-DPOR_THREAD", "-fno-emulated-tls"],
            "PT_TLS",
        ),
        ("libifunc.so", &["-DINDIRETA"], "STT_GNU_IFUNC"),
        (
            "lib4k.so",
            &["-Wl,-z,max-page-size=4096"],
            "alinhado a 0x1000",
        ),
        ("librelr.so", &["-Wl,--pack-dyn-relocs=relr"], "DT_RELR"),
    ];
    for (nome, opcoes, motivo) in casos {
        i.compilar(nome, "recusada.c", &com(opcoes));
        let erro = recusa(&c, nome);
        assert!(erro.contains(motivo), "{nome}: {erro}");
        assert!(erro.contains(&caminho(nome)), "{nome}: {erro}");
    }
    assert!(c.lista().is_empty());
    assert_eq!(anotados(), []);
}

#[test]
fn dependencia_ausente_ou_que_falha_nao_deixa_nada_carregado() {
    let (i, c) = cenario();
    no(&i, "4", &[]);
    no(&i, "3", &["4"]);
    std::fs::remove_file(i.bibliotecas().join("libno4.so")).unwrap();
    let erro = recusa(&c, "libno3.so");
    assert!(erro.contains("library \"libno4.so\" not found"), "{erro}");
    assert!(
        erro.contains(&format!("needed by \"{}/libno3.so\"", pasta())),
        "{erro}"
    );
    i.compilar("libno4.so", "recusada.c", &com(&["-DFALTANDO"]));
    let erro = recusa(&c, "libno3.so");
    assert!(erro.contains("simbolo_que_ninguem_tem"), "{erro}");
    assert!(erro.contains("libno4.so"), "{erro}");
    assert!(c.lista().is_empty());
    assert_eq!(anotados(), []);
}

/// Guardrail G6.
#[test]
fn so_abre_da_instalacao_e_da_fachada_de_sistema() {
    let (i, c) = cenario();
    no(&i, "4", &[]);
    let fora = i.base.join("fora.so");
    std::fs::copy(i.bibliotecas().join("libno4.so"), &fora).unwrap();
    let dados = i.base.join("app/dados");
    std::fs::create_dir_all(&dados).unwrap();
    let ligada = Command::new("ln")
        .arg("-s")
        .args([&fora, &dados.join("libligada.so")])
        .status();
    assert!(ligada.unwrap().success());
    std::fs::copy(&fora, dados.join("libbaixada.so")).unwrap();
    for pedido in [
        fora.display().to_string(),
        "/usr/lib/libSystem.B.dylib".to_owned(),
        "/system/lib64/libart.dylib".to_owned(),
        "/system/lib64/../lib64/libc.so".to_owned(),
        "../../../fora.so".to_owned(),
        format!("{}/../../../../fora.so", pasta()),
        format!("/data/data/{PACOTE}/../../../fora.so"),
        format!("/data/data/{PACOTE}/libligada.so"),
        "libausente.so".to_owned(),
        String::new(),
        "/".to_owned(),
    ] {
        let erro = recusa(&c, &pedido);
        assert!(erro.contains("not found"), "{pedido}: {erro}");
        assert!(
            !erro.contains(&*i.base.to_string_lossy())
                || pedido.starts_with(&*i.base.to_string_lossy()),
            "caminho do hospedeiro na mensagem: {erro}"
        );
    }
    assert!(c.lista().is_empty());
    abrir(&c, &format!("/data/data/{PACOTE}/libbaixada.so"));
}

#[test]
fn arquivo_malformado_e_erro_e_nunca_queda() {
    let (i, _) = cenario();
    basica(&i, &["-fstack-protector-all"]);
    let original = std::fs::read(i.bibliotecas().join("libbasica.so")).unwrap();
    let ler = |bytes: &[u8]| loader::elf::Elf::ler(bytes);
    assert!(ler(&original).is_ok());
    for tamanho in (0..original.len()).step_by(7) {
        assert!(ler(&original[..tamanho]).is_err(), "{tamanho} bytes");
    }
    // Cada byte dos cabeçalhos, da .dynamic e das tabelas com três valores trocados: ou é erro, ou
    // as consultas que o carregador faz continuam dentro dos limites.
    let nome = loader::elf::NomeDeSimbolo::novo(b"somar");
    let mut bytes = original.clone();
    for em in 0..original.len() {
        for valor in [0, 0x7f, 0xff] {
            bytes[em] = valor;
            if let Ok(elf) = ler(&bytes) {
                let s = elf.segmento_das_tabelas();
                let tabelas =
                    &bytes[s.deslocamento as usize..(s.deslocamento + s.no_arquivo) as usize];
                let _ = elf.procurar(tabelas, &nome);
                let _ = elf.simbolo_no_endereco(tabelas, 0x4000);
                assert!(elf.relocacoes(tabelas).map_or(0, |r| r.len()) < bytes.len());
            }
        }
        bytes[em] = original[em];
    }
}

/// Os bytes que o carregador usa e que não são instrução: os cabeçalhos, as tabelas e os dados.
fn fora_do_codigo(arquivo: &[u8]) -> Vec<usize> {
    let elf = loader::elf::Elf::ler(arquivo).unwrap();
    elf.segmentos()
        .filter(|s| !s.executavel())
        .flat_map(|s| s.deslocamento as usize..(s.deslocamento + s.no_arquivo) as usize)
        .collect()
}

/// Uma biblioteca com cada tipo de relocação e outra com as relocações empacotadas.
fn originais(i: &Instalacao) -> [Vec<u8>; 2] {
    [
        &["-fstack-protector-all"][..],
        &["-Wl,--pack-dyn-relocs=android", "-DMUITAS"],
    ]
    .map(|opcoes| {
        basica(i, opcoes);
        std::fs::read(i.bibliotecas().join("libbasica.so")).unwrap()
    })
}

#[test]
fn arquivo_malformado_monta_e_reloca_dentro_da_imagem_ou_e_erro() {
    let (i, _) = cenario();
    let nome = loader::elf::NomeDeSimbolo::novo(b"somar");
    for original in originais(&i) {
        let mut bytes = original.clone();
        let (mut relocadas, mut recusadas) = (0, 0);
        for em in fora_do_codigo(&original) {
            for valor in [0, 0x7f, 0xff] {
                bytes[em] = valor;
                let relocada =
                    Modulo::montar("/libbasica.so".to_owned(), &bytes).and_then(|mut modulo| {
                        let relocacoes = modulo.relocacoes()?;
                        assert!(relocacoes.len() < bytes.len(), "byte {em} em {valor:#x}");
                        let palavras: Vec<(u64, u64)> = relocacoes
                            .iter()
                            .map(|r| (r.onde, r.adendo as u64))
                            .collect();
                        modulo.relocar(&palavras)?;
                        let _ = modulo.procurar(&nome);
                        let _ = modulo.simbolo_no_endereco(modulo.base() + 0x4000);
                        Ok(())
                    });
                if relocada.is_ok() {
                    relocadas += 1;
                } else {
                    recusadas += 1;
                }
            }
            bytes[em] = original[em];
        }
        assert!(
            relocadas > 100 && recusadas > 100,
            "{relocadas}, {recusadas}"
        );
    }
}

/// As bibliotecas da Instalação, com os bytes de uma trocados na hora.
struct Trocada<A> {
    outras: A,
    nome: &'static str,
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl<A: Arquivos> Arquivos for Trocada<A> {
    fn canonico(&self, caminho: &str) -> Result<String, String> {
        self.outras.canonico(caminho)
    }

    fn ler(&self, caminho: &str) -> Result<Biblioteca, String> {
        let mut lida = self.outras.ler(caminho)?;
        if lida.caminho.ends_with(self.nome) {
            lida.bytes = self.bytes.lock().unwrap().clone();
        }
        Ok(lida)
    }

    fn pastas(&self) -> Vec<String> {
        self.outras.pastas()
    }
}

/// A que falta um símbolo vem depois na leva: a malformada é ligada, e nenhuma chega a rodar.
#[test]
fn arquivo_malformado_liga_ou_e_erro() {
    let (i, _) = cenario();
    let originais = originais(&i);
    i.compilar("libfaltando.so", "recusada.c", &com(&["-DFALTANDO"]));
    i.compilar(
        "libno1.so",
        "no.c",
        &com(&["-DNUMERO=1", "-l:libbasica.so", "-l:libfaltando.so"]),
    );
    let texto = format!("instalacao\t{}", i.app().display());
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let c = Carregador::novo(
        Box::new(Trocada {
            outras: ArquivosDaInstalacao(ler_configuracao(&texto).unwrap()),
            nome: "/libbasica.so",
            bytes: bytes.clone(),
        }),
        sistema(),
    );
    let mut ligadas = 0;
    for original in originais {
        *bytes.lock().unwrap() = original.clone();
        for em in fora_do_codigo(&original) {
            for valor in [0, 0xff] {
                bytes.lock().unwrap()[em] = valor;
                let erro = recusa(&c, "libno1.so");
                ligadas += usize::from(erro.contains("simbolo_que_ninguem_tem"));
            }
            bytes.lock().unwrap()[em] = original[em];
        }
    }
    assert!(ligadas > 100, "{ligadas}");
    assert!(c.lista().is_empty());
    assert_eq!(anotados(), []);
}

/// Um grupo de relocações iguais diz quantas são em poucos bytes.
#[test]
fn mais_relocacoes_empacotadas_do_que_os_dados_do_arquivo_e_erro() {
    let (i, _) = cenario();
    let [_, mut bytes] = originais(&i);
    let em = bytes.windows(4).position(|j| j == b"APS2").unwrap() + 4;
    let elf = loader::elf::Elf::ler(&bytes).unwrap();
    // 4096 relocações: cabem na imagem, que tem 32 KiB zerados, e não nos dados do arquivo.
    assert!(elf.tamanho / 8 > 4096);
    let grupo = [
        &[0x80, 0xa0, 0x00, 0x00][..],   // quantas, e a partir de zero
        &[0x80, 0xa0, 0x00, 0x03, 0x08], // todas no grupo, com o mesmo info e a mesma distância
        &[0x83, 0x08],                   // R_AARCH64_RELATIVE
    ]
    .concat();
    bytes[em..em + grupo.len()].copy_from_slice(&grupo);
    let s = elf.segmento_das_tabelas();
    let tabelas = &bytes[s.deslocamento as usize..][..s.no_arquivo as usize];
    assert_eq!(
        elf.relocacoes(tabelas),
        Err("relocações empacotadas inválidas".to_owned())
    );
}
