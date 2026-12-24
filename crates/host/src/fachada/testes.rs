// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use instalacao::{PASTA_DE_DADOS, PASTA_DE_DADOS_DE_APARELHO};
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicU32, Ordering};

const PACOTE: &str = "apkruntime.hello";

struct Cenario {
    base: PathBuf,
    fachada: Fachada,
}

fn pasta_nova() -> PathBuf {
    static PROXIMO: AtomicU32 = AtomicU32::new(0);
    let base = std::env::temp_dir().join(format!(
        "fachada-{}-{}",
        std::process::id(),
        PROXIMO.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&base).unwrap();
    base.canonicalize().unwrap()
}

impl Cenario {
    /// Uma Instalação do hello-kotlin, a raiz do sistema, a pasta temporária de teste e uma pasta
    /// fora de tudo.
    fn novo() -> Self {
        let base = pasta_nova();
        let sistema = base.join("sistema");
        std::fs::create_dir_all(sistema.join("etc")).unwrap();
        std::fs::write(sistema.join("build.prop"), "ro.build.version.sdk=36\n").unwrap();
        std::fs::create_dir_all(base.join("bibliotecas")).unwrap();
        std::fs::create_dir_all(base.join("tmp")).unwrap();
        std::fs::create_dir_all(base.join("fora")).unwrap();
        std::fs::write(base.join("fora/segredo"), "não").unwrap();
        let instalacao = base.join("instalacao");
        std::fs::create_dir_all(&instalacao).unwrap();
        std::fs::write(instalacao.join("base.apk"), "PK").unwrap();
        std::fs::write(
            instalacao.join("instalacao.json"),
            format!(
                "{{\"pacote\": \"{PACOTE}\", \"uid\": 10042, \"versao\": [1, {{\"a\": null}}]}}"
            ),
        )
        .unwrap();
        let texto = [
            format!("raiz\tleitura\t/system\t{}", sistema.display()),
            format!(
                "raiz\tleitura\t/system/lib64\t{}",
                base.join("bibliotecas").display()
            ),
            format!(
                "raiz\tescrita\t/data/local/tmp\t{}",
                base.join("tmp").display()
            ),
            format!("instalacao\t{}", instalacao.display()),
        ]
        .join("\n");
        let fachada = ler_configuracao(&texto).unwrap();
        Self { base, fachada }
    }

    fn dados(&self) -> PathBuf {
        self.base.join("instalacao").join(PASTA_DE_DADOS)
    }

    fn traduz(&self, caminho: &str, modo: Modo) -> Result<PathBuf, Recusa> {
        self.fachada.para_hospedeiro(caminho, modo)
    }
}

impl Drop for Cenario {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

#[test]
fn cada_raiz_vai_para_a_pasta_dela_e_a_mais_longa_vale() {
    let c = Cenario::novo();
    let casos = [
        (
            format!("/data/data/{PACOTE}/shared_prefs/p.xml"),
            c.dados().join("shared_prefs/p.xml"),
        ),
        (
            format!("/data/user/0/{PACOTE}/files/a"),
            c.dados().join("files/a"),
        ),
        (
            format!("/data/user_de/0/{PACOTE}/code_cache"),
            c.base.join("instalacao/dados-de-aparelho/code_cache"),
        ),
        (
            format!("/data/app/{PACOTE}/base.apk"),
            c.base.join("instalacao/base.apk"),
        ),
        (
            "/system/build.prop".to_owned(),
            c.base.join("sistema/build.prop"),
        ),
        (
            "/system/lib64/libart.dylib".to_owned(),
            c.base.join("bibliotecas/libart.dylib"),
        ),
        ("/data/local/tmp/x.jar".to_owned(), c.base.join("tmp/x.jar")),
    ];
    for (android, esperado) in casos {
        assert_eq!(c.traduz(&android, Modo::LEITURA), Ok(esperado), "{android}");
    }
    assert!(c.dados().is_dir() && c.base.join("instalacao/dados-de-aparelho").is_dir());
    assert_eq!(c.fachada.uid(), 10042);
}

#[test]
fn raiz_que_e_arquivo() {
    let c = Cenario::novo();
    let apk = format!("/data/app/{PACOTE}/base.apk");
    assert_eq!(
        c.traduz(&format!("{apk}/x"), Modo::LEITURA),
        Err(Recusa::NaoEDiretorio)
    );
    assert_eq!(c.traduz(&apk, Modo::ESCRITA), Err(Recusa::SomenteLeitura));
    assert_eq!(
        c.traduz(&format!("/data/app/{PACOTE}/outro.apk"), Modo::LEITURA),
        Err(Recusa::ForaDasRaizes)
    );
}

#[test]
fn volta_para_o_caminho_do_android() {
    let c = Cenario::novo();
    assert_eq!(
        c.fachada
            .para_android(&c.dados().join("files/a"))
            .as_deref(),
        Some(format!("/data/user/0/{PACOTE}/files/a").as_str()),
        "o caminho canônico dos dados é o de /data/user/0, como no Android"
    );
    assert_eq!(
        c.fachada
            .para_android(&c.base.join("sistema/etc"))
            .as_deref(),
        Some("/system/etc")
    );
    assert_eq!(
        c.fachada
            .para_android(&c.base.join("bibliotecas/libart.dylib"))
            .as_deref(),
        Some("/system/lib64/libart.dylib")
    );
    assert_eq!(c.fachada.para_android(&c.base.join("fora/segredo")), None);
}

#[test]
fn ponto_ponto_nao_sai_da_raiz() {
    let c = Cenario::novo();
    assert_eq!(
        c.traduz(
            &format!("/data/data/{PACOTE}/files/../cache/./x"),
            Modo::ESCRITA
        ),
        Ok(c.dados().join("cache/x"))
    );
    for fuga in [
        format!("/data/data/{PACOTE}/../outro.app/files/x"),
        format!("/data/data/{PACOTE}/../../../fora/segredo"),
        "/system/../data/data/outro.app".to_owned(),
        "/../../../../etc/passwd".to_owned(),
    ] {
        assert_eq!(
            c.traduz(&fuga, Modo::LEITURA),
            Err(Recusa::ForaDasRaizes),
            "{fuga}"
        );
    }
    assert_eq!(
        c.traduz(&format!("/../../data/data/{PACOTE}/a"), Modo::LEITURA),
        Ok(c.dados().join("a")),
        "`..` na raiz fica na raiz, como no kernel"
    );
}

#[test]
fn link_simbolico_para_fora_e_recusado() {
    let c = Cenario::novo();
    symlink(c.base.join("fora"), c.dados().join("atalho")).unwrap();
    symlink(c.base.join("fora/segredo"), c.dados().join("segredo")).unwrap();
    symlink("files", c.dados().join("relativo")).unwrap();
    std::fs::create_dir_all(c.dados().join("files")).unwrap();
    let dados = format!("/data/data/{PACOTE}");
    for fuga in [
        format!("{dados}/atalho/segredo"),
        format!("{dados}/segredo"),
    ] {
        assert_eq!(
            c.traduz(&fuga, Modo::LEITURA),
            Err(Recusa::ForaDasRaizes),
            "{fuga}"
        );
    }
    assert_eq!(
        c.traduz(&format!("{dados}/atalho/novo"), Modo::ESCRITA),
        Err(Recusa::ForaDasRaizes)
    );
    assert_eq!(
        c.traduz(&format!("{dados}/segredo"), Modo::ESCRITA_SEM_SEGUIR),
        Ok(c.dados().join("segredo")),
        "o próprio link, sem segui-lo (lstat, unlink), está dentro"
    );
    assert_eq!(
        c.traduz(&format!("{dados}/relativo/x"), Modo::ESCRITA),
        Ok(c.dados().join("relativo/x"))
    );
}

#[test]
fn caminho_do_hospedeiro_e_recusado() {
    let c = Cenario::novo();
    let segredo = c.base.join("fora/segredo");
    let proprio = c.dados().join("files/a");
    for caminho in [
        segredo.to_str().unwrap(),
        proprio.to_str().unwrap(),
        "/Users",
        "/tmp/x",
        "/etc/hosts",
        "/data",
        "/data/data",
        "/",
    ] {
        assert_eq!(
            c.traduz(caminho, Modo::LEITURA),
            Err(Recusa::ForaDasRaizes),
            "{caminho}"
        );
    }
}

#[test]
fn maiusculas_e_minusculas_no_prefixo_contam() {
    let c = Cenario::novo();
    for caminho in [
        format!("/Data/data/{PACOTE}/a"),
        format!("/data/Data/{PACOTE}/a"),
        "/data/data/ApkRuntime.Hello/a".to_owned(),
        "/SYSTEM/build.prop".to_owned(),
    ] {
        assert_eq!(
            c.traduz(&caminho, Modo::LEITURA),
            Err(Recusa::ForaDasRaizes),
            "{caminho}"
        );
    }
}

#[test]
fn so_leitura_e_pasta_da_raiz_nao_e_trocada() {
    let c = Cenario::novo();
    assert_eq!(
        c.traduz("/system/build.prop", Modo::ESCRITA),
        Err(Recusa::SomenteLeitura)
    );
    assert_eq!(
        c.traduz("/system/novo", Modo::ESCRITA),
        Err(Recusa::SomenteLeitura)
    );
    assert_eq!(
        c.traduz(&format!("/data/data/{PACOTE}"), Modo::ESCRITA),
        Err(Recusa::ForaDasRaizes)
    );
    assert_eq!(
        c.traduz("/data/local/tmp", Modo::ESCRITA),
        Err(Recusa::ForaDasRaizes)
    );
    assert_eq!(
        c.traduz(&format!("/data/data/{PACOTE}"), Modo::LEITURA),
        Ok(c.dados())
    );
    // Os atributos da pasta da raiz mudam (ContextImpl grava user.inode_cache na pasta de dados).
    assert_eq!(
        c.traduz(&format!("/data/data/{PACOTE}"), Modo::ATRIBUTOS),
        Ok(c.dados())
    );
    assert_eq!(
        c.traduz("/system", Modo::ATRIBUTOS),
        Err(Recusa::SomenteLeitura)
    );
}

#[test]
fn relativo_parte_do_diretorio_de_trabalho() {
    let c = Cenario::novo();
    assert_eq!(c.fachada.diretorio_atual(), "/");
    assert_eq!(
        c.traduz("system/build.prop", Modo::LEITURA),
        Ok(c.base.join("sistema/build.prop"))
    );
    assert_eq!(c.fachada.mudar_de_diretorio("/system/etc"), Ok(()));
    assert_eq!(c.fachada.diretorio_atual(), "/system/etc");
    assert_eq!(
        c.traduz("../build.prop", Modo::LEITURA),
        Ok(c.base.join("sistema/build.prop"))
    );
    assert_eq!(
        c.fachada.mudar_de_diretorio("/system/build.prop"),
        Err(libc::ENOTDIR)
    );
    assert_eq!(c.fachada.mudar_de_diretorio("/data"), Err(libc::EACCES));
    assert_eq!(c.fachada.diretorio_atual(), "/system/etc");
    for caminho in ["/", "../../.."] {
        assert_eq!(c.fachada.mudar_de_diretorio("/system/etc"), Ok(()));
        assert_eq!(c.fachada.mudar_de_diretorio(caminho), Ok(()), "{caminho}");
        assert_eq!(c.fachada.diretorio_atual(), "/");
    }
    assert_eq!(c.traduz(".", Modo::LEITURA), Err(Recusa::ForaDasRaizes));
}

#[test]
fn dono_dos_arquivos_e_o_app() {
    let c = Cenario::novo();
    // SAFETY: getuid não tem pré-condição.
    let usuario = unsafe { libc::getuid() };
    assert_eq!(c.fachada.uid_para_android(usuario), 10042);
    assert_eq!(c.fachada.uid_para_android(0), 0);
    assert_eq!(c.fachada.uid_para_hospedeiro(10042), usuario);
    assert_eq!(c.fachada.uid_para_hospedeiro(0), 0);
    // SAFETY: getgid não tem pré-condição.
    let grupo = unsafe { libc::getgid() };
    assert_eq!(c.fachada.gid_para_hospedeiro(10042), grupo);
    assert_eq!(
        c.fachada.gid_para_hospedeiro(20042),
        grupo,
        "gid de cache do app"
    );
    assert_eq!(c.fachada.gid_para_hospedeiro(20043), 20043);
    assert_eq!(c.fachada.gid_para_hospedeiro(0), 0);
}

#[test]
fn pastas_de_dados_no_grupo_do_processo() {
    // O /tmp do macOS é do grupo wheel, e a pasta nova herda o grupo da pasta-mãe.
    let base = PathBuf::from(format!("/tmp/fachada-grupo-{}", std::process::id()));
    let instalacao = base.join("instalacao");
    std::fs::create_dir_all(&instalacao).unwrap();
    std::fs::write(instalacao.join("base.apk"), "PK").unwrap();
    std::fs::write(
        instalacao.join("instalacao.json"),
        format!("{{\"pacote\": \"{PACOTE}\", \"uid\": 10042}}"),
    )
    .unwrap();
    let resultado = ler_configuracao(&format!("instalacao\t{}", instalacao.display()));
    let grupos: Vec<u32> = [PASTA_DE_DADOS, PASTA_DE_DADOS_DE_APARELHO]
        .iter()
        .map(|nome| {
            std::os::unix::fs::MetadataExt::gid(&std::fs::metadata(instalacao.join(nome)).unwrap())
        })
        .collect();
    let mae = std::os::unix::fs::MetadataExt::gid(&std::fs::metadata(&instalacao).unwrap());
    std::fs::remove_dir_all(&base).unwrap();
    resultado.unwrap();
    // SAFETY: getgid não tem pré-condição.
    let grupo = unsafe { libc::getgid() };
    assert_ne!(
        mae, grupo,
        "a pasta da Instalação precisa estar noutro grupo"
    );
    assert_eq!(grupos, [grupo, grupo]);
}

#[test]
fn configuracao_invalida() {
    let base = pasta_nova();
    let pasta = base.display();
    for (texto, erro) in [
        (String::new(), "sem Instalação nem uid"),
        (
            format!("raiz\tleitura\tsystem\t{pasta}\nuid\t2000"),
            "prefixo não absoluto",
        ),
        (
            format!("raiz\tleitura\t/\t{pasta}\nuid\t2000"),
            "a raiz / não é mapeada",
        ),
        (
            format!("raiz\tleitura\t/a\t{pasta}\nraiz\tescrita\t/a/\t{pasta}\nuid\t2000"),
            "raiz repetida",
        ),
        (
            format!("raiz\ttalvez\t/a\t{pasta}\nuid\t2000"),
            "acesso desconhecido",
        ),
        (
            format!("raiz\tleitura\t/a\t{pasta}/nao-existe\nuid\t2000"),
            "nao-existe",
        ),
        ("uid\tdois mil".to_owned(), "uid inválido"),
        ("outra\tcoisa".to_owned(), "linha inválida"),
    ] {
        let Err(ErroDeConfiguracao(mensagem)) = ler_configuracao(&texto) else {
            panic!("{texto:?} foi aceita");
        };
        assert!(mensagem.contains(erro), "{texto:?}: {mensagem}");
    }
    assert_eq!(ler_configuracao("uid\t2000").map(|f| f.uid()), Ok(2000));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn raizes_tardias_esperam_so_quem_pede_um_caminho_delas() {
    let c = Cenario::novo();
    let fonte = c.base.join("fonte.ttc");
    std::fs::write(&fonte, "fonte").unwrap();
    let (soltar, espera) = std::sync::mpsc::channel::<()>();
    let da_tarefa = fonte.clone();
    let tarefa = std::thread::spawn(move || {
        espera.recv().unwrap();
        vec![Raiz::nova("/system/fonts/reserva/x.ttc", &da_tarefa, false).unwrap()]
    });
    c.fachada.esperar_raizes(&["/system/fonts/reserva"], tarefa);
    let ler = |caminho| c.fachada.para_hospedeiro(caminho, Modo::LEITURA);
    assert!(ler("/system/build.prop").is_ok(), "sem esperar a tarefa");
    soltar.send(()).unwrap();
    let real = fonte.canonicalize().unwrap();
    assert_eq!(ler("/system/fonts/reserva/x.ttc"), Ok(real.clone()));
    assert_eq!(
        c.fachada
            .para_hospedeiro("/system/fonts/reserva/x.ttc", Modo::ESCRITA),
        Err(Recusa::SomenteLeitura)
    );
    assert_eq!(
        c.fachada.para_android(&real).as_deref(),
        Some("/system/fonts/reserva/x.ttc")
    );
    let outra = ler("/system/fonts/reserva/y.ttc").unwrap();
    assert!(outra.ends_with("fonts/reserva/y.ttc"), "a pasta do pacote");
}

#[test]
fn biblioteca_so_da_instalacao_do_app() {
    let mut c = Cenario::novo();
    assert_eq!(c.fachada.pasta_de_bibliotecas(), None, "APK sem nativas");
    let instalacao = c.base.join("instalacao");
    let bibliotecas = instalacao.join("lib/arm64");
    std::fs::create_dir_all(&bibliotecas).unwrap();
    std::fs::write(bibliotecas.join("libapp.so"), "elf").unwrap();
    std::fs::write(c.dados().join("libbaixada.so"), "elf").unwrap();
    std::fs::write(c.base.join("tmp/libx.so"), "elf").unwrap();
    std::fs::write(c.base.join("bibliotecas/libart.dylib"), "mach-o").unwrap();
    std::fs::write(instalacao.join("instalacao-libx.so"), "elf").unwrap();
    symlink(c.base.join("fora/segredo"), c.dados().join("libfora.so")).unwrap();
    symlink("libbaixada.so", c.dados().join("libligada.so")).unwrap();
    let texto = format!(
        "raiz\tleitura\t/system/lib64\t{}\nraiz\tescrita\t/data/local/tmp\t{}\ninstalacao\t{}",
        c.base.join("bibliotecas").display(),
        c.base.join("tmp").display(),
        instalacao.display()
    );
    c.fachada = ler_configuracao(&texto).unwrap();
    let pasta = format!("/data/app/{PACOTE}/lib/arm64");
    assert_eq!(c.fachada.pasta_de_bibliotecas(), Some(pasta.as_str()));

    let aceitas = [
        (
            format!("{pasta}/libapp.so"),
            bibliotecas.join("libapp.so"),
            format!("{pasta}/libapp.so"),
        ),
        (
            format!("{pasta}/../arm64/./libapp.so"),
            bibliotecas.join("libapp.so"),
            format!("{pasta}/libapp.so"),
        ),
        (
            format!("/data/data/{PACOTE}/libligada.so"),
            c.dados().join("libbaixada.so"),
            format!("/data/user/0/{PACOTE}/libbaixada.so"),
        ),
    ];
    for (pedida, hospedeiro, android) in aceitas {
        assert_eq!(
            c.fachada.biblioteca_do_app(&pedida).unwrap(),
            (hospedeiro, android),
            "{pedida}"
        );
    }
    let recusadas = [
        ("/system/lib64/libart.dylib".to_owned(), libc::EACCES),
        ("/data/local/tmp/libx.so".to_owned(), libc::EACCES),
        (
            c.base.join("fora/segredo").display().to_string(),
            libc::EACCES,
        ),
        (format!("/data/data/{PACOTE}/libfora.so"), libc::EACCES),
        (
            format!("/data/data/{PACOTE}/../../../data/local/tmp/libx.so"),
            libc::EACCES,
        ),
        (format!("{pasta}/../../../../../etc/passwd"), libc::EACCES),
        (format!("{pasta}/../../instalacao-libx.so"), libc::EACCES),
        (format!("{pasta}/libausente.so"), libc::ENOENT),
    ];
    for (pedida, erro) in recusadas {
        let recusa = c.fachada.biblioteca_do_app(&pedida).unwrap_err();
        assert_eq!(recusa.raw_os_error(), Some(erro), "{pedida}");
    }
    assert_eq!(
        c.traduz(&format!("{pasta}/libnova.so"), Modo::ESCRITA),
        Err(Recusa::SomenteLeitura)
    );
}

#[test]
fn as_pastas_acima_das_raizes_existem_e_continuam_fechadas() {
    let c = Cenario::novo();
    for caminho in [
        "/",
        "/data",
        "/data/",
        "/data/user",
        "/data/user/0",
        "/data/data",
        "/data/app",
        "/data/local",
        "/data/../data/user",
    ] {
        assert!(c.fachada.raiz_abaixo(caminho).is_some(), "{caminho}");
        assert_eq!(
            c.traduz(caminho, Modo::LEITURA),
            Err(Recusa::ForaDasRaizes),
            "{caminho}"
        );
        assert_eq!(
            c.traduz(caminho, Modo::ESCRITA),
            Err(Recusa::ForaDasRaizes),
            "{caminho}"
        );
    }
    let abaixo = c.fachada.raiz_abaixo("/data").unwrap();
    assert!(
        abaixo.starts_with(c.base.join("instalacao/"))
            && abaixo != c.base.join("instalacao/base.apk"),
        "o volume de /data é o dos dados do app: {}",
        abaixo.display()
    );
    let dados = format!("/data/user/0/{PACOTE}");
    for caminho in [
        dados.as_str(),
        "/system",
        "/data/user/1",
        "/data/user/0/outro.app",
        "/dat",
        "/Users",
        "/etc",
    ] {
        assert!(c.fachada.raiz_abaixo(caminho).is_none(), "{caminho}");
    }
}

/// O limite é em bytes, como nos sistemas de arquivos do Android; o do APFS é em caracteres.
#[test]
fn nome_com_mais_de_255_bytes_e_recusado() {
    let c = Cenario::novo();
    let no_limite = "ç".repeat(127) + "x";
    let traduz = |nome: &str| c.traduz(&format!("/system/{nome}/a"), Modo::LEITURA);
    assert_eq!(no_limite.len(), 255);
    assert!(traduz(&no_limite).is_ok());
    assert_eq!(traduz(&format!("{no_limite}x")), Err(Recusa::LongoDemais));
}
