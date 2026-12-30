// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela com o Instalador e os Runtimes de verdade, a rede do sistema e um servidor deste computador no
//! lugar do GitHub.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Instant;

use super::*;
use crate::apk::testes::apk_da_versao;
use crate::assinatura::testes::Chave;
use crate::lugares::Opcoes;
use crate::origem::runtime::{CHAVES, PROJETO, arquivo_da_lista, arquivo_da_parte};
use crate::origem::testes::asset;
use crate::runtimes::lista::ChavePublica;
use crate::runtimes::lista::testes::empacotar;
use crate::runtimes::testes::{COMMIT_A, COMMIT_B, Cenario, com_numero};

const PRIVADA: [u8; 32] = [7; 32];
const APP: &str = "a.b";

/// O estado, os cabeçalhos a mais e o corpo.
type Resposta = (u16, String, Vec<u8>);

#[derive(Clone)]
struct Servidor {
    endereco: String,
    /// Por caminho. O que não está aqui é um 404.
    respostas: Arc<Mutex<HashMap<String, Resposta>>>,
    /// O que o GitHub diz de cada versão, pelo repositório e pela tag.
    versoes: Arc<Mutex<HashMap<String, String>>>,
    pedidos: Arc<Mutex<Vec<String>>>,
    /// O que fazer antes de responder ao primeiro pedido de um caminho que termina assim.
    antes_de: Arc<Mutex<Option<(String, Fazer)>>>,
}

type Fazer = Box<dyn FnOnce() + Send>;

impl Servidor {
    fn novo() -> Servidor {
        let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
        let servidor = Servidor {
            endereco: format!("http://{}", ouvinte.local_addr().unwrap()),
            respostas: Arc::default(),
            versoes: Arc::default(),
            pedidos: Arc::default(),
            antes_de: Arc::default(),
        };
        let atende = servidor.clone();
        thread::spawn(move || {
            for conexao in ouvinte.incoming().flatten() {
                let atende = atende.clone();
                thread::spawn(move || atende.atender(conexao));
            }
        });
        servidor
    }

    /// Quem cancela fecha a conexão no meio, e isso não é erro deste lado.
    fn atender(&self, mut conexao: TcpStream) {
        let linhas = BufReader::new(conexao.try_clone().unwrap()).lines();
        let pedido: Vec<String> = linhas
            .map_while(Result::ok)
            .take_while(|linha| !linha.is_empty())
            .collect();
        let Some(caminho) = pedido.first().and_then(|linha| linha.split(' ').nth(1)) else {
            return;
        };
        self.pedidos.lock().unwrap().push(caminho.to_owned());
        let mut antes_de = self.antes_de.lock().unwrap();
        let deste = antes_de.take_if(|(fim, _)| caminho.ends_with(fim.as_str()));
        drop(antes_de);
        if let Some((_, fazer)) = deste {
            fazer();
        }
        let resposta = self.respostas.lock().unwrap().get(caminho).cloned();
        let (estado, cabecalhos, corpo) =
            resposta.unwrap_or_else(|| (404, String::new(), b"{}".to_vec()));
        let tamanho = corpo.len();
        let inicio = format!(
            "HTTP/1.1 {estado} X\r\nContent-Length: {tamanho}\r\nConnection: close\r\n{cabecalhos}\r\n"
        );
        let _ = conexao
            .write_all(inicio.as_bytes())
            .and_then(|()| conexao.write_all(&corpo));
    }

    fn responder(&self, caminho: &str, estado: u16, cabecalhos: &str, corpo: &[u8]) {
        let resposta = (estado, cabecalhos.to_owned(), corpo.to_vec());
        self.respostas
            .lock()
            .unwrap()
            .insert(caminho.to_owned(), resposta);
    }

    /// Põe no ar as versões destas tags, e só elas.
    fn tags(&self, repositorio: &str, tags: &[&str]) {
        let versoes = self.versoes.lock().unwrap();
        let no_ar: Vec<&str> = tags
            .iter()
            .filter_map(|tag| versoes.get(&format!("{repositorio} {tag}")))
            .map(String::as_str)
            .collect();
        let caminho = format!("/repos/{repositorio}/releases?per_page=100&page=1");
        let corpo = format!("[{}]", no_ar.join(","));
        self.responder(&caminho, 200, "", corpo.as_bytes());
        let tags = tags
            .iter()
            .map(|tag| format!(r#"{{"ref": "refs/tags/{tag}"}}"#));
        let corpo = format!("[{}]", tags.collect::<Vec<_>>().join(","));
        let caminho = format!("/repos/{repositorio}/git/matching-refs/tags/v");
        self.responder(&caminho, 200, "", corpo.as_bytes());
    }

    fn versao(&self, repositorio: &str, tag: &str, anexos: &[(String, Vec<u8>)]) {
        let anexos = anexos.iter().map(|(nome, conteudo)| {
            let caminho = format!("/baixar/{repositorio}/{tag}/{nome}");
            self.responder(&caminho, 200, "", conteudo);
            let endereco = format!("{}{caminho}", self.endereco);
            asset(nome, conteudo.len(), "null", &endereco)
        });
        let corpo = format!(
            r#"{{"tag_name": "{tag}", "prerelease": false, "assets": [{}]}}"#,
            anexos.collect::<Vec<_>>().join(",")
        );
        let caminho = format!("/repos/{repositorio}/releases/tags/{tag}");
        self.responder(&caminho, 200, "", corpo.as_bytes());
        let mut versoes = self.versoes.lock().unwrap();
        versoes.insert(format!("{repositorio} {tag}"), corpo);
    }

    fn antes_de(&self, fim: &str, fazer: impl FnOnce() + Send + 'static) {
        *self.antes_de.lock().unwrap() = Some((fim.to_owned(), Box::new(fazer)));
    }

    /// Os caminhos pedidos desde a última pergunta.
    fn pedidos(&self) -> Vec<String> {
        std::mem::take(&mut self.pedidos.lock().unwrap())
    }
}

/// O dono e o nome do repositório do projeto.
fn do_projeto() -> &'static str {
    PROJETO.trim_start_matches("https://github.com/")
}

/// O Runtime 0.1.0, que sabe conferir as versões novas, e o app `a.b` na versão 1.0.
struct Mesa {
    c: Cenario,
    servidor: Servidor,
}

type Abrir = fn(&Path) -> Resultado<()>;

impl Mesa {
    fn nova() -> Mesa {
        let mesa = Mesa {
            c: Cenario::novo(),
            servidor: Servidor::novo(),
        };
        mesa.c.runtimes.instalar(&mesa.pacote("0.1.0")).unwrap();
        let apk = mesa.c.pasta.join("app.apk");
        fs::write(&apk, apk_da_versao(APP, (1, "1.0"), &Chave(1))).unwrap();
        mesa.instalador().instalar(&apk).unwrap();
        mesa
    }

    fn pacote(&self, numero: &str) -> PathBuf {
        let commit = if numero == "0.1.0" {
            COMMIT_A
        } else {
            COMMIT_B
        };
        let pacote = com_numero(&self.c, commit, numero);
        let publica = ChavePublica::da_privada(&PRIVADA).unwrap().escrever();
        fs::write(pacote.join(CHAVES), publica).unwrap();
        pacote
    }

    fn instalador(&self) -> Instalador {
        Instalador::novo(self.c.pasta.join("Instalacoes"))
    }

    fn painel(&self) -> Painel<ComInstalador<Abrir>> {
        self.painel_com(None)
    }

    /// A janela de um app que traz este Runtime.
    fn painel_com(&self, do_programa: Option<PathBuf>) -> Painel<ComInstalador<Abrir>> {
        let caminho = |nome: &str| self.c.pasta.join(nome).display().to_string();
        let mut opcoes = vec![
            "--raiz".into(),
            caminho("Instalacoes"),
            "--runtimes".into(),
            caminho("APK Runtime/Runtime"),
            "--github".into(),
            self.servidor.endereco.clone(),
        ];
        let lugares = Opcoes::tirar_de(&mut opcoes).unwrap().lugares().unwrap();
        let motor = ComInstalador::novo(lugares, do_programa, (|_| Ok(())) as Abrir).unwrap();
        Painel::novo(motor, None, || ())
    }

    fn publicar_o_runtime(&self, numero: &str) {
        let pasta = self.c.pasta.join("partes");
        let lista = empacotar(&self.pacote(numero), &pasta).unwrap();
        let mut anexos = vec![(arquivo_da_lista(numero), lista.assinar(&PRIVADA).unwrap())];
        anexos.extend(lista.partes.iter().map(|parte| {
            let conteudo = fs::read(pasta.join(&parte.nome)).unwrap();
            (arquivo_da_parte(numero, &parte.nome), conteudo)
        }));
        let tag = format!("v{numero}");
        self.servidor.versao(do_projeto(), &tag, &anexos);
        self.servidor.tags(do_projeto(), &[&tag]);
    }
}

fn esperar<M: Motor>(painel: &Painel<M>, certa: impl Fn(&Tela) -> bool) -> Tela {
    let prazo = Instant::now() + PRAZO;
    loop {
        let tela = painel.tela();
        if certa(&tela) {
            return tela;
        }
        assert!(Instant::now() < prazo, "{tela:#?}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_faixa_some_quando_a_versao_anunciada_sai_do_ar() {
    let mesa = Mesa::nova();
    mesa.publicar_o_runtime("0.2.0");
    let painel = mesa.painel();
    esperar(&painel, |t| t.novidade.is_some());
    mesa.servidor.tags(do_projeto(), &[]);
    mesa.servidor.pedidos();
    // Um dia depois, a janela procura de novo.
    let ontem = r#"{"formato": "apk-runtime procura 1", "em": 1000, "achada": "0.2.0"}"#;
    fs::write(mesa.c.runtimes.caminho("procura.json"), ontem).unwrap();
    assert!(painel.fazer(Acao::Recarregar));
    esperar(&painel, |t| t.novidade.is_none());
    assert_eq!(mesa.servidor.pedidos().len(), 1);
}

impl Mesa {
    /// Uma versão do app, assinada por esta chave.
    fn publicar_o_app(&self, repositorio: &str, tag: &str, (codigo, nome): (u32, &str), chave: u8) {
        let apk = apk_da_versao(APP, (codigo, nome), &Chave(chave));
        let arquivo = format!("app-{}.apk", &tag[1..]);
        self.servidor.versao(repositorio, tag, &[(arquivo, apk)]);
    }

    fn ligar(&self, repositorio: &str) {
        let desistir = Cancelamento::default();
        let espera = self.c.pasta.join("espera");
        let github = GitHub::do_sistema(Some(&self.servidor.endereco), espera).unwrap();
        let endereco = format!("github.com/{repositorio}/releases/tag/v1.0");
        let origem = Origem::entender(&github, &endereco, None, &desistir).unwrap();
        self.instalador().ligar(APP, origem, &desistir).unwrap();
    }

    fn origem(&self) -> Option<String> {
        let origem = self.instalador().origem(APP).unwrap();
        origem.map(|o| o.repositorio)
    }
}

fn clicar<M: Motor>(painel: &Painel<M>, texto: &str) {
    let Comando::Fazer(acao) = achar(&painel.tela(), texto).comando else {
        panic!("{texto} pede um arquivo");
    };
    assert!(painel.fazer(acao), "{texto} não estava ligado");
}

/// O aviso com que o trabalho em curso termina.
fn fim<M: Motor>(painel: &Painel<M>) -> Option<String> {
    let tela = esperar(painel, |t| t.trabalho.is_none());
    tela.aviso.map(|aviso| aviso.texto)
}

/// Outro comando está mexendo nas Instalações, e a pessoa desiste enquanto a janela espera por ele.
#[test]
fn cancelar_ligar_e_desligar_na_espera_nao_muda_nada() {
    let mesa = Mesa::nova();
    mesa.publicar_o_app("dono/um", "v1.0", (1, "1.0"), 1);
    mesa.servidor.tags("dono/um", &["v1.0"]);
    let painel = mesa.painel();
    esperar(&painel, |t| t.apps.len() == 1);
    let pedir_e_desistir = |botao: &str| {
        let outro = File::open(mesa.c.pasta.join("Instalacoes")).unwrap();
        outro.lock().unwrap();
        clicar(&painel, botao);
        esperar(&painel, |t| {
            dito(t).is_some_and(|d| d.starts_with("Esperando"))
        });
        clicar(&painel, "Cancelar");
        // Sem esperar o outro terminar.
        assert_eq!(fim(&painel), None);
        assert_eq!(painel.tela().folha, None);
    };
    let entender = || {
        clicar(&painel, "Ligar a um endereço do GitHub…");
        let Comando::EnviarCampo(folha) = achar(&painel.tela(), "Continuar").comando else {
            panic!();
        };
        let endereco = "github.com/dono/um/releases/tag/v1.0".into();
        assert!(painel.fazer(Acao::Entender { folha, endereco }));
        esperar(&painel, |t| t.trabalho.is_none());
    };
    entender();
    pedir_e_desistir("Ligar");
    assert_eq!(mesa.origem(), None);
    entender();
    clicar(&painel, "Ligar");
    let ligado = fim(&painel).unwrap();
    assert!(ligado.contains("ligado a github.com/dono/um."), "{ligado}");
    clicar(&painel, "Desligar do endereço do GitHub…");
    pedir_e_desistir("Desligar");
    assert_eq!(mesa.origem(), Some("um".into()));
}

/// A 2.0 é de outra chave. O clique diz por que ela não entrou, e a procura seguinte também.
#[test]
fn a_versao_de_outra_chave_continua_a_ser_dita() {
    let mesa = Mesa::nova();
    mesa.publicar_o_app("dono/um", "v1.0", (1, "1.0"), 1);
    mesa.publicar_o_app("dono/um", "v2.0", (2, "2.0"), 2);
    mesa.servidor.tags("dono/um", &["v1.0", "v2.0"]);
    mesa.ligar("dono/um");
    let painel = mesa.painel();
    esperar(&painel, |t| t.apps.iter().any(|a| a.novidade.is_some()));
    clicar(&painel, "Baixar a versão 2.0");
    let recusa = fim(&painel).unwrap();
    assert!(recusa.contains("outra chave"), "{recusa}");
    for _ in 0..2 {
        clicar(&painel, "Procurar versão nova");
        let dito = fim(&painel).unwrap();
        assert!(
            dito.starts_with("Saiu a versão 2.0 de “Olá”, e ela não serve aqui")
                && dito.contains("outra chave"),
            "{dito}"
        );
    }
    mesa.servidor.versao("dono/um", "v3.0", &[]);
    mesa.servidor.tags("dono/um", &["v1.0", "v2.0", "v3.0"]);
    clicar(&painel, "Procurar versão nova");
    let dito = fim(&painel).unwrap();
    assert!(
        dito.starts_with("A versão 3.0 de “Olá” foi publicada"),
        "{dito}"
    );
}

/// Com a janela aberta, outro comando liga o app a outro endereço.
#[test]
fn a_folha_diz_de_onde_o_apk_veio_de_fato() {
    let mesa = Mesa::nova();
    for repositorio in ["dono/um", "dono/dois"] {
        mesa.publicar_o_app(repositorio, "v1.0", (1, "1.0"), 1);
        mesa.publicar_o_app(repositorio, "v2.0", (2, "2.0"), 1);
        mesa.servidor.tags(repositorio, &["v1.0", "v2.0"]);
    }
    mesa.ligar("dono/um");
    let painel = mesa.painel();
    esperar(&painel, |t| t.apps.iter().any(|a| a.novidade.is_some()));
    mesa.ligar("dono/dois");
    mesa.servidor.pedidos();
    clicar(&painel, "Baixar a versão 2.0");
    let folha = esperar(&painel, |t| t.trabalho.is_none()).folha.unwrap();
    let ultima = &folha.linhas.last().unwrap().1;
    assert_eq!(ultima, "Baixado de github.com/dono/dois.");
    let pedidos = mesa.servidor.pedidos();
    assert_eq!(
        pedidos.last().unwrap(),
        "/baixar/dono/dois/v2.0/app-2.0.apk"
    );
}

impl Mesa {
    /// O pacote de uma versão, numa pasta que o próximo pacote não apaga.
    fn guardado(&self, numero: &str) -> PathBuf {
        let destino = self.c.pasta.join(format!("pacote-{numero}"));
        let _ = fs::remove_dir_all(&destino);
        fs::rename(self.pacote(numero), &destino).unwrap();
        destino
    }

    /// Os Runtimes, como outro comando os abre.
    fn de_outro(&self) -> Runtimes {
        Runtimes::novo(self.c.runtimes.caminho(""))
    }
}

/// A janela roda o código da versão de que foi carregada até fechar, também depois de trocar a em vigor.
#[test]
fn ninguem_apaga_a_versao_de_que_a_janela_foi_carregada() {
    let mesa = Mesa::nova();
    mesa.publicar_o_runtime("0.2.0");
    let painel = mesa.painel();
    let dela = mesa.c.runtimes.em_vigor().unwrap().canonicalize().unwrap();
    esperar(&painel, |t| t.novidade.is_some());
    let instalar = |numeros: [&str; 2]| {
        let (outro, pacotes) = (mesa.de_outro(), numeros.map(|n| mesa.guardado(n)));
        move || {
            for pacote in pacotes {
                outro.instalar(&pacote).unwrap();
            }
        }
    };
    let existe = Arc::new(Mutex::new(None));
    let (no_meio, instalar_no_meio) = (existe.clone(), instalar(["0.1.5", "0.1.6"]));
    let pasta = dela.clone();
    mesa.servidor.antes_de(".parte", move || {
        instalar_no_meio();
        *no_meio.lock().unwrap() = Some(pasta.exists());
    });
    clicar(&painel, "Atualizar");
    let dito = fim(&painel).unwrap();
    assert!(dito.contains("atualizado para a versão 0.2.0"), "{dito}");
    assert_eq!(*existe.lock().unwrap(), Some(true), "durante o download");
    instalar(["0.3.0", "0.4.0"])();
    assert!(dela.exists(), "depois de atualizar");
    drop(painel);
    mesa.de_outro().instalar(&mesa.pacote("0.4.0")).unwrap();
    assert!(!dela.exists(), "sai quando a janela fecha");
}

/// Da volta ao conserto sem rede, e dele à versão que a pessoa usava, sem o Terminal. A lista da versão mais nova dá
/// erro, e isso não esconde o botão.
#[test]
fn quem_voltou_e_consertou_sem_rede_volta_a_versao_que_usava_pela_janela() {
    let mesa = Mesa::nova();
    let runtimes = &mesa.c.runtimes;
    for numero in ["0.2.0", "0.3.0"] {
        mesa.publicar_o_runtime(numero);
        runtimes.instalar(&mesa.pacote(numero)).unwrap();
    }
    mesa.c.voltar().unwrap();
    let em_uso = || crate::runtimes::numero_do(&runtimes.em_vigor().unwrap()).unwrap();
    let jar = runtimes.em_vigor().unwrap();
    fs::write(jar.join("system/framework/framework.jar"), "").unwrap();

    // O que não está no servidor é um 404: não há nada no GitHub.
    let publicadas = std::mem::take(&mut *mesa.servidor.respostas.lock().unwrap());
    let painel = mesa.painel_com(Some(mesa.guardado("0.1.1")));
    esperar(&painel, |t| t.apps.len() == 1 && t.trabalho.is_none());
    assert!(painel.fazer(Acao::ConsertarRuntime));
    let dito = fim(&painel).unwrap();
    assert!(
        dito.contains("Para voltar à 0.2.0, abra o app do DMG dela"),
        "{dito}"
    );
    assert_eq!(em_uso(), "0.1.1");
    assert_eq!(painel.tela().novidade, None);

    *mesa.servidor.respostas.lock().unwrap() = publicadas;
    mesa.publicar_o_runtime("0.4.0");
    let lista = arquivo_da_lista("0.4.0");
    let lista = format!("/baixar/{}/v0.4.0/{lista}", do_projeto());
    mesa.servidor.responder(&lista, 503, "", b"");
    mesa.servidor
        .tags(do_projeto(), &["v0.2.0", "v0.3.0", "v0.4.0"]);
    let _ = fs::remove_file(runtimes.caminho("procura.json"));
    assert!(painel.fazer(Acao::Recarregar));
    let faixa = esperar(&painel, |t| t.novidade.is_some()).novidade.unwrap();
    assert_eq!(faixa.botao.texto, "Voltar à 0.2.0");
    assert_eq!(em_uso(), "0.1.1");
    clicar(&painel, "Voltar à 0.2.0");
    let dito = fim(&painel).unwrap();
    assert!(
        dito.starts_with("APK Runtime de volta à versão 0.2.0"),
        "{dito}"
    );
    assert_eq!(em_uso(), "0.2.0");
}

/// Um conserto trocou a versão que a pessoa usava, e depois sai uma mais nova que todas: ela não fica escondida atrás
/// da que pode voltar, mesmo com os arquivos dela fora do ar, e as duas seguem ao alcance de um clique.
#[test]
fn a_versao_mais_nova_vem_antes_da_que_a_pessoa_usava() {
    let mesa = Mesa::nova();
    let runtimes = &mesa.c.runtimes;
    for numero in ["0.2.0", "0.3.0", "0.4.0"] {
        mesa.publicar_o_runtime(numero);
    }
    let no_ar = |tags: &[&str]| mesa.servidor.tags(do_projeto(), tags);
    for numero in ["0.2.0", "0.3.0"] {
        runtimes.instalar(&mesa.pacote(numero)).unwrap();
    }
    mesa.c.voltar().unwrap();
    let em_uso = || runtimes.em_vigor().unwrap();
    fs::write(em_uso().join("system/framework/framework.jar"), "").unwrap();
    no_ar(&["v0.3.0"]);
    let painel = mesa.painel_com(Some(mesa.guardado("0.1.1")));
    esperar(&painel, |t| t.apps.len() == 1 && t.trabalho.is_none());
    assert!(painel.fazer(Acao::ConsertarRuntime));
    let dito = fim(&painel).unwrap();
    assert!(
        dito.contains("com a versão 0.3.0, a de que você tinha voltado"),
        "{dito}"
    );

    let faixa = || painel.tela().novidade.map(|n| n.botao.texto);
    let no_menu = || painel.tela().repor.map(|b| b.texto);
    let voltar = Some("Voltar à 0.2.0".to_owned());
    no_ar(&["v0.2.0", "v0.3.0"]);
    assert!(painel.fazer(Acao::ProcurarRuntime));
    fim(&painel);
    assert_eq!((faixa(), no_menu()), (voltar.clone(), voltar.clone()));

    no_ar(&["v0.2.0", "v0.3.0", "v0.4.0"]);
    let _ = fs::remove_file(runtimes.caminho("procura.json"));
    assert!(painel.fazer(Acao::Recarregar));
    esperar(&painel, |t| {
        let novidade = t.novidade.as_ref();
        novidade.is_some_and(|n| n.texto == "Saiu a versão 0.4.0 do APK Runtime.")
    });
    let atualizar = Some("Atualizar".to_owned());
    assert_eq!((faixa(), no_menu()), (atualizar.clone(), voltar.clone()));

    let parte = arquivo_da_parte("0.2.0", "android");
    let parte = format!("/baixar/{}/v0.2.0/{parte}", do_projeto());
    mesa.servidor.responder(&parte, 404, "", b"");
    clicar(&painel, "Voltar à 0.2.0");
    let dito = fim(&painel).unwrap();
    assert!(
        dito.starts_with("A versão 0.2.0 do APK Runtime não voltou: "),
        "{dito}"
    );
    assert_eq!((faixa(), no_menu()), (atualizar, voltar));

    clicar(&painel, "Atualizar");
    let dito = fim(&painel).unwrap();
    assert!(dito.contains("atualizado para a versão 0.4.0"), "{dito}");
    assert_eq!((faixa(), no_menu()), (None, None));
}
