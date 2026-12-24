// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A abertura de um app da Instalação dele: o próprio processo que o usuário abriu, pelo Lançador ou
//! por `apk-runtime executar`, vira o processo do app (ADR 0027), sob o sandbox dele (ADR 0029). Faz,
//! dentro do processo, o que o `executar` do pacote faz por fora para os programas da VM: as raízes
//! da fachada, o ambiente do Android e as opções da VM. Um teste daqui confere que os dois entregam
//! o mesmo.
//!
//! Só pode ser chamado no começo do processo, com uma thread só e antes de carregar a VM: troca o
//! ambiente e a entrada padrão.

use std::ffi::OsString;
use std::fs;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use instalacao::runtime::{self, BIBLIOTECA};
use instalacao::uso::{concluir_troca, recusar_links, travar};
use instalacao::{
    APK, CHAVES_DO_COFRE, PASTA_DO_COFRE, REGISTRO, Registro, identificador_do_lancador,
};

use crate::acompanhante::{self, SO_NO_LOG};
use crate::aviso;
use crate::certificados;
use crate::cofre::{self, Chaveiro};
use crate::fachada::VARIAVEL_DA_CONFIGURACAO;
use crate::idioma;
use crate::navegador;
use crate::sandbox::{self, Alcance};

/// A pasta temporária da execução, dentro da Instalação: some com ela, e cada abertura a esvazia.
const TEMPORARIA: &str = "temporaria";

/// O arquivo vazio que diz que a chave mestra que está no Keychain é a deste app.
const CHAVE_MESTRA_CRIADA: &str = "chave-mestra-criada";

const BOOT_CLASSPATH: [&str; 8] = [
    "/apex/com.android.art/javalib/core-oj.jar",
    "/apex/com.android.art/javalib/core-libart.jar",
    "/apex/com.android.art/javalib/okhttp.jar",
    "/apex/com.android.art/javalib/bouncycastle.jar",
    "/apex/com.android.art/javalib/apache-xml.jar",
    "/apex/com.android.i18n/javalib/core-icu4j.jar",
    "/apex/com.android.conscrypt/javalib/conscrypt.jar",
    "/system/framework/framework.jar",
];
const OPCOES_DA_VM: [&str; 5] = [
    // Sem o JIT, o ART roda no nterp. Um -Xint depois destas opções volta ao interpretador em C++.
    "-Xusejit:false",
    // O app não escreve na pasta do Runtime, de onde vêm as classes do sistema: só as de outro DEX são
    // verificadas.
    "-Xverify:app",
    // As bibliotecas nativas do app entram pelo loader da libhost (ADR 0017).
    "-XX:NativeBridge=libhost.dylib",
    "-Xforce-nb-testing",
    "-Xmx128m",
];
const SERVICOS: &str = "/system/framework/servicos.jar";
/// O modo de quem abre o app para usar.
const JANELA_DO_USUARIO: &str = "--janela";
const PROGRAMA: &str = "apkruntime.servicos.ProcessoDoApp";

/// O que a biblioteca do processo do app precisa para abri-lo.
pub struct Preparado {
    /// A pasta da versão do Runtime, sem link no caminho.
    pub runtime: PathBuf,
    pub argumentos: Vec<String>,
}

/// O ambiente e os argumentos do processo do app.
#[derive(Debug, PartialEq, Eq)]
pub struct Lancamento {
    pub ambiente: Vec<(&'static str, OsString)>,
    pub argumentos: Vec<String>,
    /// As pastas do hospedeiro que as opções dos testes mostram ao app.
    pub leitura: Vec<PathBuf>,
    /// O chaveiro que as opções dos testes dizem.
    pub chaveiro: Option<Chaveiro>,
    /// As autoridades certificadoras são as de um teste, e não as do Mac.
    pub certificados_de_teste: bool,
    /// O programa que acompanha o app, se ele tem um.
    pub acompanhante: Option<PathBuf>,
    /// O acompanhante só diz na saída de erro o que faria.
    pub so_no_log: bool,
    /// Quem abriu o app foi o usuário, e não um teste: o idioma e o formato de hora são os do Mac.
    pub do_usuario: bool,
    /// A janela é lida e acionada por outros programas do Mac, o que só um teste pede.
    pub acessibilidade: bool,
}

/// Prende a Instalação a este processo, até ele terminar, põe nele o ambiente do app, o fecha no
/// sandbox e devolve os argumentos do processo do app. Daqui em diante o processo só alcança o que o
/// perfil deixa. `opcoes` são o modo da janela (o padrão é a janela nativa) e, para os testes, a
/// rede, as autoridades certificadoras, o chaveiro do cofre, o acompanhante só no log ou outro programa no
/// lugar dele, a acessibilidade da janela, raízes a mais e outro programa depois de `--`.
///
/// Só com um `chaveiro`, daqui ou das opções, o app tem cofre. Se ele não abre, o app abre do mesmo
/// jeito, e quem usa o cofre recebe o motivo.
///
/// # Safety
///
/// Nenhuma outra thread pode existir no processo: o ambiente é trocado.
pub unsafe fn preparar(
    runtime: &Path,
    instalacao: &Path,
    opcoes: &[String],
    chaveiro: Option<Chaveiro>,
) -> Result<Preparado, String> {
    let em = |caminho: &Path| {
        let caminho = caminho.display().to_string();
        move |e: std::io::Error| format!("{caminho}: {e}")
    };
    let runtime = &versao_carregada(runtime.canonicalize().map_err(em(runtime))?);
    runtime::conferir(runtime)?;
    // Enquanto este processo viver, ninguém apaga esta versão, nem depois de outra entrar em vigor.
    std::mem::forget(runtime::usar(runtime)?);
    let instalacao = &instalacao.canonicalize().map_err(em(instalacao))?;
    let arquivo = instalacao.join(REGISTRO);
    let registro = fs::read_to_string(&arquivo).map_err(em(&arquivo))?;
    let registro = Registro::ler(&registro).map_err(|e| format!("{}: {e}", arquivo.display()))?;
    let app = &registro.app;
    let trava = travar(instalacao, &app.pacote)?;
    recusar_links(instalacao)?;
    concluir_troca(instalacao)?;
    let temporaria = instalacao.join(TEMPORARIA);
    if temporaria.exists() {
        fs::remove_dir_all(&temporaria).map_err(em(&temporaria))?;
    }
    for pasta in PASTAS_TEMPORARIAS {
        let pasta = temporaria.join(pasta);
        fs::create_dir_all(&pasta).map_err(em(&pasta))?;
    }
    let pacote_do_cef = temporaria.join("pacote-do-cef");
    escrever_pacote_do_cef(&pacote_do_cef, &app.pacote).map_err(em(&pacote_do_cef))?;
    let guarda = instalacao.join(PASTA_DO_COFRE);
    fs::create_dir_all(&guarda).map_err(em(&guarda))?;
    let lancamento = descrever(runtime, instalacao, &temporaria, &app.pacote, opcoes)?;
    // Lida antes do perfil, porque lá dentro o app não alcança a confiança do macOS (ADR 0043).
    if !lancamento.certificados_de_teste {
        certificados::preparar(instalacao)?;
    }
    // A entrada padrão do app é o arquivo da trava, vazio, como a de um app no Android: a trava fica
    // presa enquanto o processo viver.
    // SAFETY: os dois descritores são válidos; o 0 passa a ser uma cópia do da trava.
    if unsafe { libc::dup2(trava.as_raw_fd(), 0) } < 0 {
        return Err(format!(
            "a entrada padrão: {}",
            std::io::Error::last_os_error()
        ));
    }
    if let Some(chaveiro) = chaveiro.or(lancamento.chaveiro) {
        abrir_cofre(instalacao, &app.pacote, &chaveiro);
    }
    // Fora do perfil, que não deixa o app ler as preferências do Mac (ADR 0041).
    if lancamento.do_usuario
        && let Err(motivo) = idioma::seguir_o_mac(runtime)
    {
        eprintln!("lançador: o app abre em inglês: {motivo}");
    }
    // Fora do perfil e com o ambiente do usuário (ADRs 0031 e 0047). Sem ele o app abre do mesmo jeito.
    if let Some(programa) = &lancamento.acompanhante
        && let Err(motivo) =
            acompanhante::criar(programa, runtime, &registro.rotulo, lancamento.so_no_log)
                .and_then(navegador::ligar)
    {
        eprintln!("lançador: {}: {motivo}", programa.display());
    }
    let nomes: Vec<OsString> = std::env::vars_os().map(|(nome, _)| nome).collect();
    // SAFETY: pelo contrato da função, não há outra thread do Runtime. As que a Security possa ter
    // criado são do macOS, em que getenv e setenv se excluem.
    unsafe {
        for nome in nomes {
            std::env::remove_var(nome);
        }
        for (nome, valor) in &lancamento.ambiente {
            std::env::set_var(nome, valor);
        }
        // Para o motor do WebView, que roda com os processos auxiliares dentro do perfil (ADR 0022).
        std::env::set_var("APKRUNTIME_PACOTE_DO_SANDBOX", &pacote_do_cef);
        std::env::set_var("MAC_CHROMIUM_TMPDIR", &temporaria);
    }
    sandbox::aplicar(&Alcance {
        runtime,
        instalacao,
        temporaria: &temporaria,
        lancador: pacote_do_executavel().as_deref().unwrap_or(runtime),
        pacote: &app.pacote,
        leitura: &lancamento.leitura,
        acessibilidade: lancamento.acessibilidade,
    })?;
    Ok(Preparado {
        runtime: runtime.clone(),
        argumentos: lancamento.argumentos,
    })
}

/// A versão do Runtime de que a libhost deste processo veio, que é a que o resto dele tem de usar. É a do
/// caminho dado, a não ser que outra tenha entrado em vigor entre o Lançador carregar a libhost e chegar
/// aqui.
fn versao_carregada(dada: PathBuf) -> PathBuf {
    let carregada = biblioteca_carregada().and_then(|libhost| {
        let raiz = libhost
            .ancestors()
            .nth(Path::new(BIBLIOTECA).iter().count())?;
        libhost.ends_with(BIBLIOTECA).then(|| raiz.to_owned())
    });
    carregada
        .filter(|c| c.parent() == dada.parent())
        .unwrap_or(dada)
}

/// O arquivo da biblioteca que tem este código.
fn biblioteca_carregada() -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;

    let mut onde = std::mem::MaybeUninit::<libc::Dl_info>::uninit();
    let aqui = biblioteca_carregada as fn() -> Option<PathBuf>;
    // SAFETY: o endereço é o de uma função desta biblioteca, e `onde` é gravável.
    let achada = unsafe { libc::dladdr(aqui as *const libc::c_void, onde.as_mut_ptr()) };
    if achada == 0 {
        return None;
    }
    // SAFETY: a chamada acima deu certo e preencheu `onde`, com um texto que vive com a biblioteca.
    let nome = unsafe { std::ffi::CStr::from_ptr(onde.assume_init().dli_fname) };
    Path::new(std::ffi::OsStr::from_bytes(nome.to_bytes()))
        .canonicalize()
        .ok()
}

/// O pacote do macOS de que o Chromium tira o identificador das portas em que encontra os processos
/// auxiliares: o do Lançador do app, o único que o perfil deixa.
fn escrever_pacote_do_cef(pasta: &Path, pacote: &str) -> std::io::Result<()> {
    let identificador = instalacao::identificador_do_lancador(pacote);
    fs::create_dir_all(pasta)?;
    fs::write(
        pasta.join("Info.plist"),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <plist version=\"1.0\">\n\
             <dict>\n\
             <key>CFBundleIdentifier</key><string>{identificador}</string>\n\
             <key>CFBundlePackageType</key><string>APPL</string>\n\
             <key>LSUIElement</key><true/>\n\
             </dict>\n\
             </plist>\n"
        ),
    )
}

/// Põe a chave mestra do app à espera do serviço do cofre.
///
/// O app que já tem chaves só serve com a mestra que as fez. Sem ela, o que ele guardou parece perdido:
/// quem o abriu pelo Finder ou pelo Dock é avisado de que não está, e por quê. Sem chaves, um item que
/// este Lançador não criou não vale: ninguém escolhe a chave de um app antes dele.
fn abrir_cofre(instalacao: &Path, pacote: &str, chaveiro: &Chaveiro) {
    let servico = identificador_do_lancador(pacote);
    let ha_chaves =
        fs::symlink_metadata(instalacao.join(PASTA_DO_COFRE).join(CHAVES_DO_COFRE)).is_ok();
    // Fora de `cofre/`, onde o app escreve: um link dele levaria esta gravação para outro lugar.
    let criada = instalacao.join(CHAVE_MESTRA_CRIADA);
    let criar = || {
        let chave = cofre::criar(&servico, chaveiro)?;
        fs::write(&criada, "").map_err(|e| format!("{}: {e}", criada.display()))?;
        Ok(chave)
    };
    let lida = if ha_chaves {
        cofre::ler(&servico, chaveiro)
    } else if criada.exists() {
        cofre::ler(&servico, chaveiro).or_else(|_| criar())
    } else {
        criar()
    };
    if let Err(motivo) = &lida {
        eprintln!("lançador: cofre de chaves de {pacote}: {motivo}");
        // SAFETY: só lê o pid de quem criou o processo, que é o launchd nesses casos.
        if ha_chaves && unsafe { libc::getppid() } == 1 {
            aviso::mostrar(
                "As credenciais deste app não abriram",
                &format!("{motivo}. O que o app guardou continua no lugar."),
            );
        }
    }
    cofre::guardar(lida);
}

/// O `.app` de que este processo é o executável, se há um.
fn pacote_do_executavel() -> Option<PathBuf> {
    let executavel = std::env::current_exe().ok()?.canonicalize().ok()?;
    let app = executavel.ancestors().nth(3)?;
    app.extension()
        .is_some_and(|e| e == "app")
        .then(|| app.to_owned())
}

/// Os modos da janela, a única opção que o Lançador aceita.
pub const MODOS: [&str; 3] = [JANELA_DO_USUARIO, "--janela-de-teste", "--sem-janela"];

const PASTAS_TEMPORARIAS: [&str; 3] = ["local-tmp", "dalvik-cache", "dalvik-cache-do-art"];

/// O ambiente e os argumentos, sem mudar nada no processo nem no disco.
fn descrever(
    runtime: &Path,
    instalacao: &Path,
    temporaria: &Path,
    pacote: &str,
    opcoes: &[String],
) -> Result<Lancamento, String> {
    let [local_tmp, dalvik_cache, dalvik_cache_do_art] =
        PASTAS_TEMPORARIAS.map(|pasta| temporaria.join(pasta));
    let do_sistema = |caminho: &str| PathBuf::from(caminho);
    let mut raizes = vec![
        ("leitura", "/system".to_owned(), runtime.join("system")),
        ("leitura", "/apex".to_owned(), runtime.join("apex")),
        ("escrita", "/dev/null".to_owned(), do_sistema("/dev/null")),
        ("leitura", "/dev/zero".to_owned(), do_sistema("/dev/zero")),
        (
            "leitura",
            "/dev/random".to_owned(),
            do_sistema("/dev/random"),
        ),
        (
            "leitura",
            "/dev/urandom".to_owned(),
            do_sistema("/dev/urandom"),
        ),
        ("escrita", "/data/local/tmp".to_owned(), local_tmp),
        ("escrita", "/data/dalvik-cache".to_owned(), dalvik_cache),
        (
            "leitura",
            "/data/misc/apexdata/com.android.art/dalvik-cache".to_owned(),
            dalvik_cache_do_art,
        ),
    ];
    let mut modo = JANELA_DO_USUARIO.to_owned();
    let mut rede = None;
    let mut certificados = None;
    let mut opcoes = opcoes.iter();
    let mut programa = Vec::new();
    let mut leitura = Vec::new();
    let mut chaveiro = None;
    let mut acompanhante = None;
    let mut so_no_log = false;
    let mut acessibilidade = false;
    while let Some(opcao) = opcoes.next() {
        match opcao.as_str() {
            modo_da_janela if MODOS.contains(&modo_da_janela) => modo.clone_from(opcao),
            "--rede-de-teste" => rede = Some("teste"),
            "--acessibilidade" => acessibilidade = true,
            "--certificados" => {
                let pasta = existente(opcoes.next().ok_or("--certificados pede PASTA")?)?;
                leitura.push(pasta.clone());
                certificados = Some(pasta);
            }
            "--raiz-leitura" => {
                let (prefixo, pasta) = opcoes
                    .next()
                    .and_then(|raiz| raiz.split_once('='))
                    .ok_or("--raiz-leitura pede PREFIXO=PASTA")?;
                let pasta = existente(pasta)?;
                raizes.push(("leitura", prefixo.to_owned(), pasta.clone()));
                leitura.push(pasta);
            }
            "--chaveiro" => {
                let arquivo = opcoes.next().ok_or("--chaveiro pede ARQUIVO")?;
                chaveiro = Some(Chaveiro::Arquivo(PathBuf::from(arquivo)));
            }
            SO_NO_LOG => so_no_log = true,
            "--acompanhante" => {
                acompanhante = Some(existente(
                    opcoes.next().ok_or("--acompanhante pede PROGRAMA")?,
                )?);
            }
            "--" => programa = opcoes.by_ref().cloned().collect(),
            outra => return Err(format!("opção desconhecida: {outra}")),
        }
    }
    let certificados_de_teste = certificados.is_some();
    let certificados = certificados.unwrap_or_else(|| instalacao.join(certificados::PASTA));
    for (pasta, prefixo) in certificados::RAIZES {
        raizes.push(("leitura", prefixo.to_owned(), certificados.join(pasta)));
    }
    // Só o app que o usuário abriu tem a rede do Mac: um teste, que nunca abre a janela dele, não sai
    // do computador nem por esquecimento. Também é o único com o fuso do Mac, para um teste ver o mesmo
    // em qualquer um.
    let do_usuario = modo == JANELA_DO_USUARIO;
    let (rede_do_modo, fuso) = if do_usuario {
        ("mac", "mac")
    } else {
        ("nenhuma", "teste")
    };
    let rede = rede.unwrap_or(rede_do_modo);
    let do_runtime = so_no_log || do_usuario;
    let acompanhante =
        acompanhante.or_else(|| do_runtime.then(|| runtime.join(acompanhante::PROGRAMA)));
    let mut fachada = OsString::new();
    for (acesso, prefixo, pasta) in &raizes {
        fachada.push(format!("raiz\t{acesso}\t{prefixo}\t"));
        fachada.push(pasta);
        fachada.push("\n");
    }
    fachada.push(format!("rede\t{rede}\n"));
    fachada.push(format!("fuso\t{fuso}\n"));
    fachada.push("instalacao\t");
    fachada.push(instalacao);

    let mut ambiente = vec![
        (VARIAVEL_DA_CONFIGURACAO, fachada),
        ("ANDROID_ROOT", "/system".into()),
        ("ANDROID_ART_ROOT", "/apex/com.android.art".into()),
        ("ANDROID_I18N_ROOT", "/apex/com.android.i18n".into()),
        ("ANDROID_TZDATA_ROOT", "/apex/com.android.tzdata".into()),
        ("ANDROID_DATA", "/data".into()),
        ("LD_LIBRARY_PATH", "/system/lib64".into()),
        ("PATH", "/system/bin".into()),
        ("TMPDIR", "/data/local/tmp".into()),
        ("HOME", "/data/local/tmp".into()),
    ];
    if let Some(etiquetas) = std::env::var_os("ANDROID_LOG_TAGS") {
        ambiente.push(("ANDROID_LOG_TAGS", etiquetas));
    }
    let boot_classpath = BOOT_CLASSPATH.join(":");
    let mut argumentos = vec![
        "processo-do-app".to_owned(),
        modo,
        format!("-Xbootclasspath:{boot_classpath}"),
        format!("-Xbootclasspath-locations:{boot_classpath}"),
    ];
    argumentos.extend(OPCOES_DA_VM.map(str::to_owned));
    if programa.is_empty() {
        programa = ["-cp", SERVICOS, PROGRAMA].map(str::to_owned).to_vec();
        programa.push(format!("/data/app/{pacote}/{APK}"));
    }
    argumentos.extend(programa);
    Ok(Lancamento {
        ambiente,
        argumentos,
        leitura,
        chaveiro,
        certificados_de_teste,
        acompanhante,
        so_no_log,
        do_usuario,
        acessibilidade,
    })
}

fn existente(pasta: &str) -> Result<PathBuf, String> {
    PathBuf::from(pasta)
        .canonicalize()
        .map_err(|e| format!("{pasta}: {e}"))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn descrito(opcoes: &[&str]) -> Result<Lancamento, String> {
        let opcoes: Vec<String> = opcoes.iter().map(|o| (*o).to_owned()).collect();
        descrever(
            Path::new("/r"),
            Path::new("/i/a.b"),
            Path::new("/i/a.b/temporaria"),
            "a.b",
            &opcoes,
        )
    }

    fn fachada(lancamento: &Lancamento) -> &str {
        lancamento.ambiente[0].1.to_str().unwrap()
    }

    #[test]
    fn o_app_da_instalacao_em_janela_nativa() {
        let lancamento = descrito(&[]).unwrap();
        assert_eq!(lancamento.argumentos[1], "--janela");
        let fim = lancamento.argumentos.len() - 4;
        assert_eq!(
            lancamento.argumentos[fim..],
            ["-cp", SERVICOS, PROGRAMA, "/data/app/a.b/base.apk"]
        );
        let linhas: Vec<&str> = fachada(&lancamento).lines().collect();
        assert_eq!(linhas[0], "raiz\tleitura\t/system\t/r/system");
        assert!(linhas.contains(&"raiz\tescrita\t/data/local/tmp\t/i/a.b/temporaria/local-tmp"));
        assert_eq!(linhas.last(), Some(&"instalacao\t/i/a.b"));
        assert!(linhas.contains(
            &"raiz\tleitura\t/apex/com.android.conscrypt/cacerts\t/i/a.b/certificados/sistema"
        ));
        assert!(!lancamento.certificados_de_teste);
    }

    #[test]
    fn so_a_janela_do_usuario_tem_a_rede_o_fuso_e_o_idioma_do_mac() {
        for (opcoes, rede, fuso) in [
            (&[][..], "mac", "mac"),
            (&["--janela"], "mac", "mac"),
            (&["--janela-de-teste"], "nenhuma", "teste"),
            (&["--sem-janela"], "nenhuma", "teste"),
            (&["--sem-janela", "--rede-de-teste"], "teste", "teste"),
            (&["--rede-de-teste"], "teste", "mac"),
        ] {
            let lancamento = descrito(opcoes).unwrap();
            let linhas: Vec<&str> = fachada(&lancamento)
                .lines()
                .filter(|l| l.starts_with("rede\t") || l.starts_with("fuso\t"))
                .collect();
            let esperado = [format!("rede\t{rede}"), format!("fuso\t{fuso}")];
            assert_eq!(linhas, esperado, "{opcoes:?}");
            assert_eq!(lancamento.do_usuario, fuso == "mac", "{opcoes:?}");
        }
    }

    #[test]
    fn so_o_acompanhante_da_janela_do_usuario_abre_e_mostra() {
        let acompanhante = |opcoes: &[&str]| {
            let lancamento = descrito(opcoes).unwrap();
            let programa = lancamento.acompanhante;
            programa.map(|p| (p.display().to_string(), lancamento.so_no_log))
        };
        let do_runtime = "/r/system/bin/acompanhante".to_owned();
        assert_eq!(acompanhante(&[]), Some((do_runtime.clone(), false)));
        assert_eq!(acompanhante(&["--janela-de-teste"]), None);
        assert_eq!(acompanhante(&["--sem-janela"]), None);
        let no_log = acompanhante(&["--sem-janela", SO_NO_LOG]);
        assert_eq!(no_log, Some((do_runtime, true)));
        let outro = acompanhante(&["--sem-janela", "--acompanhante", "/bin/cat"]);
        assert_eq!(outro, Some(("/bin/cat".to_owned(), false)));
        assert!(descrito(&["--acompanhante"]).is_err());
    }

    #[test]
    fn a_acessibilidade_da_janela_so_por_opcao() {
        for modo in MODOS {
            assert!(!descrito(&[modo]).unwrap().acessibilidade, "{modo}");
        }
        assert!(!descrito(&[]).unwrap().acessibilidade);
        assert!(descrito(&["--acessibilidade"]).unwrap().acessibilidade);
    }

    #[test]
    fn autoridades_certificadoras_de_um_teste() {
        let lancamento = descrito(&["--sem-janela", "--certificados", "/private/etc"]).unwrap();
        assert!(lancamento.certificados_de_teste);
        assert_eq!(lancamento.leitura, [Path::new("/private/etc")]);
        assert!(fachada(&lancamento).contains("\t/data/misc/keychain\t/private/etc/recusados\n"));
        assert!(descrito(&["--certificados"]).is_err());
    }

    #[test]
    fn o_pacote_do_cef_tem_o_identificador_do_lancador() {
        let pasta = std::env::temp_dir().join(format!("pacote-do-cef-{}", std::process::id()));
        escrever_pacote_do_cef(&pasta, "a.b_c").unwrap();
        let info = fs::read_to_string(pasta.join("Info.plist")).unwrap();
        fs::remove_dir_all(&pasta).unwrap();
        assert!(
            info.contains("<key>CFBundleIdentifier</key><string>apkruntime.app.a.b-c</string>")
        );
    }

    /// O `executar` do pacote, com um processo do app que só mostra o ambiente e os argumentos que
    /// recebeu, contra o que o Lançador faz com o mesmo Runtime e a mesma Instalação.
    #[test]
    fn o_mesmo_ambiente_e_os_mesmos_argumentos_do_executar() {
        use std::os::unix::fs::PermissionsExt;
        use std::process::Command;

        let pasta = std::env::temp_dir().join(format!("lancamento-{}", std::process::id()));
        let runtime = pasta.join("runtime");
        let instalacao = pasta.join("a.b");
        fs::create_dir_all(runtime.join("system/bin")).unwrap();
        fs::create_dir_all(&instalacao).unwrap();
        let runtime = runtime.canonicalize().unwrap();
        let origem = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../compilacao/pacote/executar");
        fs::copy(origem, runtime.join("executar")).unwrap();
        let processo = runtime.join("system/bin/processo-do-app");
        let mostrar = "#!/bin/bash\n/usr/bin/env\nprintf 'argumento %s\\n' \"$@\"\n";
        fs::write(&processo, mostrar).unwrap();
        fs::set_permissions(&processo, fs::Permissions::from_mode(0o755)).unwrap();
        let saida = Command::new(runtime.join("executar"))
            .arg("--instalacao")
            .arg(&instalacao)
            .arg("--certificados")
            .arg(instalacao.join(certificados::PASTA))
            .args([
                "--rede-do-mac",
                "--framework",
                "--janela",
                "-Xmx128m",
                "-cp",
                SERVICOS,
                PROGRAMA,
            ])
            .arg("/data/app/a.b/base.apk")
            .env_remove("ANDROID_LOG_TAGS")
            .output()
            .unwrap();
        assert!(saida.status.success(), "{saida:?}");
        let texto = String::from_utf8(saida.stdout).unwrap();
        // O bash do processo de teste acrescenta estas três ao ambiente que recebe.
        let do_bash = ["PWD=", "SHLVL=", "_="];
        let do_executar: Vec<&str> = texto
            .lines()
            .filter(|l| !do_bash.iter().any(|v| l.starts_with(v)))
            .collect();

        // A pasta temporária do executar tem um nome novo a cada vez; a de verdade sai da tabela.
        let linha = do_executar
            .iter()
            .find_map(|l| l.strip_prefix("raiz\tescrita\t/data/local/tmp\t"));
        let temporaria = Path::new(linha.unwrap()).parent().unwrap();
        let lancamento = descrever(&runtime, &instalacao, temporaria, "a.b", &[]).unwrap();
        let mut do_lancador: Vec<String> = lancamento
            .ambiente
            .iter()
            .filter(|(nome, _)| *nome != "ANDROID_LOG_TAGS")
            .flat_map(|(nome, valor)| {
                let item = format!("{nome}={}", valor.to_str().unwrap());
                item.lines().map(str::to_owned).collect::<Vec<_>>()
            })
            .collect();
        let argumentos = &lancamento.argumentos[1..];
        do_lancador.extend(argumentos.iter().map(|a| format!("argumento {a}")));
        fs::remove_dir_all(&pasta).unwrap();
        let ordenar = |mut linhas: Vec<String>| {
            linhas.sort();
            linhas
        };
        let do_executar = do_executar.into_iter().map(str::to_owned).collect();
        assert_eq!(ordenar(do_lancador), ordenar(do_executar));
    }

    #[test]
    fn opcoes_dos_testes() {
        let opcoes = [
            "--sem-janela",
            "--raiz-leitura",
            "/data/local/x=/private/etc",
            "--",
            "-cp",
            "/a.jar",
            "Classe",
            "--argumento",
        ];
        let lancamento = descrito(&opcoes).unwrap();
        assert_eq!(lancamento.argumentos[1], "--sem-janela");
        let fim = lancamento.argumentos.len() - 4;
        assert_eq!(lancamento.argumentos[fim..], opcoes[4..]);
        assert!(fachada(&lancamento).contains("raiz\tleitura\t/data/local/x\t/private/etc\n"));
        assert_eq!(lancamento.leitura, [Path::new("/private/etc")]);
        assert_eq!(lancamento.chaveiro, None);
        let arquivo = Chaveiro::Arquivo("/c.keychain-db".into());
        let com_chaveiro = descrito(&["--chaveiro", "/c.keychain-db"]).unwrap();
        assert_eq!(com_chaveiro.chaveiro, Some(arquivo));
        assert!(descrito(&["--chaveiro"]).is_err());
        assert!(descrito(&["--outra"]).is_err());
        assert!(descrito(&["--raiz-leitura"]).is_err());
        assert!(descrito(&["--raiz-leitura", "/x"]).is_err());
        assert!(descrito(&["--raiz-leitura", "/x=/nao/existe"]).is_err());
    }
}
