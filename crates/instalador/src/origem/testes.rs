// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A origem de versões contra um GitHub de mentira, sem rede e igual em todos os sistemas. Contra um
//! servidor, com a rede do sistema e o comando de verdade, é o `scripts/teste_origem.py`.

use std::collections::HashMap;
use std::sync::Mutex;

use instalacao::Registro;
use instalacao::uso::travar;

use super::*;
use crate::apk::testes::apk_da_versao;
use crate::assinatura::testes::Chave;

const PACOTE: &str = "br.com.exemplo";
const MINHA: Chave = Chave(1);
const API: &str = "https://api.github.com/repos/dono/repo/";
const SITE: &str = "https://github.com/dono/repo/releases/download/";
const COLADO: &str = "https://github.com/dono/repo/releases/tag/app-v0.0.7";

/// O APK da versão 0.0.`versao`.
fn apk_de(pacote: &str, versao: u32, chave: &Chave) -> Vec<u8> {
    apk_da_versao(pacote, (versao, &format!("0.0.{versao}")), chave)
}

#[derive(Clone, Default)]
pub(crate) struct Dada {
    pub(crate) estado: u16,
    cabecalhos: Vec<(String, String)>,
    pub(crate) corpo: Vec<u8>,
}

/// As respostas por endereço. O que não está aqui é um 404.
#[derive(Default)]
pub(crate) struct DeMentira {
    pub(crate) respostas: Mutex<HashMap<String, Dada>>,
    pedidos: Mutex<Vec<String>>,
    /// O que fazer a cada pedaço de corpo entregue.
    pub(crate) a_cada_pedaco: Mutex<Option<Box<dyn Fn() + Send>>>,
}

impl Rede for &DeMentira {
    fn pedir(&self, pedido: &Pedido, receber: &mut Receber) -> Resultado<Resposta> {
        self.pedidos.lock().unwrap().push(pedido.endereco.into());
        let dada = self.respostas.lock().unwrap().get(pedido.endereco).cloned();
        let dada = dada.unwrap_or(Dada {
            estado: 404,
            ..Dada::default()
        });
        if dada.estado == 0 {
            return Err("sem rede".into());
        }
        let resposta = Resposta {
            estado: dada.estado,
            cabecalhos: dada.cabecalhos,
        };
        for pedaco in dada.corpo.chunks(1000) {
            if (pedido.cancelado)() {
                return Err("cancelado".into());
            }
            receber(&resposta, pedaco)?;
            if let Some(fazer) = &*self.a_cada_pedaco.lock().unwrap() {
                fazer();
            }
        }
        Ok(resposta)
    }
}

impl DeMentira {
    pub(crate) fn responder(
        &self,
        endereco: &str,
        estado: u16,
        cabecalhos: &[(&str, &str)],
        corpo: &[u8],
    ) {
        let texto = |(n, v): &(&str, &str)| ((*n).to_owned(), (*v).to_owned());
        let dada = Dada {
            estado,
            cabecalhos: cabecalhos.iter().map(texto).collect(),
            corpo: corpo.to_vec(),
        };
        self.respostas.lock().unwrap().insert(endereco.into(), dada);
    }

    fn tags(&self, tags: &[&str]) {
        let tags: Vec<String> = tags
            .iter()
            .map(|t| format!(r#"{{"ref": "refs/tags/{t}", "object": {{"sha": "0"}}}}"#))
            .collect();
        let corpo = format!("[{}]", tags.join(","));
        let endereco = format!("{API}git/matching-refs/tags/app-v");
        self.responder(&endereco, 200, &[], corpo.as_bytes());
    }

    /// Publica a versão com esses arquivos. O resumo de cada um é o do conteúdo.
    fn publicar(&self, tag: &str, arquivos: &[(&str, &[u8])]) {
        let assets: Vec<String> = arquivos
            .iter()
            .map(|(nome, conteudo)| {
                let endereco = format!("{SITE}{tag}/{nome}");
                self.responder(&endereco, 200, &[], conteudo);
                asset(nome, conteudo.len(), &resumo(conteudo), &endereco)
            })
            .collect();
        self.versao(tag, &assets.join(","));
    }

    fn versao(&self, tag: &str, assets: &str) {
        let corpo = format!(
            r#"{{"tag_name": "{tag}", "prerelease": true, "body": "\ud83d\ude00", "assets": [{assets}]}}"#
        );
        let endereco = format!("{API}releases/tags/{tag}");
        self.responder(&endereco, 200, &[], corpo.as_bytes());
    }

    /// Os endereços pedidos desde a última pergunta.
    pub(crate) fn pedidos(&self) -> Vec<String> {
        std::mem::take(&mut self.pedidos.lock().unwrap())
    }
}

fn resumo(conteudo: &[u8]) -> String {
    let digitos = Sha256::digest(conteudo);
    let digitos: String = digitos.iter().map(|b| format!("{b:02x}")).collect();
    format!("\"sha256:{digitos}\"")
}

pub(crate) fn asset(nome: &str, tamanho: usize, resumo: &str, endereco: &str) -> String {
    format!(
        r#"{{"name": "{nome}", "state": "uploaded", "size": {tamanho}, "digest": {resumo},
            "browser_download_url": "{endereco}"}}"#
    )
}

/// Um app na versão 7 instalado numa raiz própria, apagada no fim.
struct Cenario {
    pasta: PathBuf,
    instalador: Instalador,
    rede: DeMentira,
    cancelamento: Cancelamento,
}

impl Drop for Cenario {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.pasta);
    }
}

impl Cenario {
    fn novo() -> Cenario {
        static NUMERO: AtomicU32 = AtomicU32::new(0);
        let pasta = std::env::temp_dir().join(format!(
            "origem-{}-{}",
            std::process::id(),
            NUMERO.fetch_add(1, Memoria::Relaxed)
        ));
        fs::create_dir(&pasta).unwrap();
        let c = Cenario {
            instalador: Instalador::novo(pasta.join("Instalacoes")),
            pasta,
            rede: DeMentira::default(),
            cancelamento: Cancelamento::default(),
        };
        c.instalar(PACOTE);
        c
    }

    fn instalar(&self, pacote: &str) {
        let arquivo = self.pasta.join("a.apk");
        fs::write(&arquivo, apk_de(pacote, 7, &MINHA)).unwrap();
        self.instalador.instalar(&arquivo).unwrap();
    }

    fn espera(&self) -> PathBuf {
        self.pasta.join("espera")
    }

    fn github(&self) -> GitHub<&DeMentira> {
        GitHub::novo(&self.rede, self.espera())
    }

    fn entender(&self, colado: &str, arquivo: Option<&str>) -> Result<Origem, Falha> {
        Origem::entender(&self.github(), colado, arquivo, &self.cancelamento)
    }

    /// O app ligado, na versão 0.0.7, que é a publicada.
    fn ligado() -> Cenario {
        let c = Cenario::novo();
        c.rede
            .publicar("app-v0.0.7", &[("app-0.0.7.apk", b"o da 7")]);
        let origem = c.entender(COLADO, None).unwrap();
        c.instalador
            .ligar(PACOTE, origem, &Cancelamento::default())
            .unwrap();
        c.rede.pedidos();
        c
    }

    fn registro(&self) -> Registro {
        self.instalador.instalacao(PACOTE).unwrap().0
    }

    fn ligada(&self) -> Ligada {
        ler_ligada(&self.pasta.join("Instalacoes").join(PACOTE))
            .unwrap()
            .unwrap()
    }

    fn mudar(&self, pacote: &str, mudanca: impl FnOnce(&mut Ligada)) {
        let raiz = Raiz::travar(&self.instalador.raiz).unwrap();
        let pasta = self.instalador.raiz.join(pacote);
        let mut ligada = ler_ligada(&pasta).unwrap().unwrap();
        mudanca(&mut ligada);
        guardar(&raiz, &pasta, &ligada).unwrap();
    }

    fn procurar(&self) -> Achada {
        self.instalador
            .procurar(PACOTE, &self.github(), &self.cancelamento)
    }

    fn baixar(&self) -> Result<Procurada<Baixada>, Falha> {
        let (github, cancelamento) = (self.github(), &self.cancelamento);
        self.instalador
            .baixar_da_origem(PACOTE, &github, cancelamento, &mut |_| {})
    }

    /// Baixa e atualiza, como o comando faz.
    fn atualizar(&self) -> Resultado<Option<Troca>> {
        let baixada = self.baixar()?;
        baixada
            .nova()
            .map(|baixada| {
                Ok(self
                    .instalador
                    .atualizar_baixada(&baixada, &Cancelamento::default())?
                    .feito)
            })
            .transpose()
    }

    /// Publica como 0.0.8 o que se quer ver recusado, e devolve o motivo. O app não pode ter mudado.
    fn recusa(&self, conteudo: &[u8]) -> String {
        self.rede.tags(&["app-v0.0.7", "app-v0.0.8"]);
        self.rede
            .publicar("app-v0.0.8", &[("app-0.0.8.apk", conteudo)]);
        self.falha_sem_mudar()
    }

    fn falha_sem_mudar(&self) -> String {
        let pasta = self.instalador.raiz.join(PACOTE);
        let estado = || (self.registro(), fs::read(pasta.join("base.apk")).unwrap());
        let antes = estado();
        let erro = self.atualizar().unwrap_err();
        assert_eq!(estado(), antes);
        assert!(!pasta.join("anterior.apk").exists());
        erro
    }
}

fn motivo<T: fmt::Debug>(resultado: Result<T, Falha>) -> String {
    match resultado.unwrap_err() {
        Falha::Outra(motivo) => motivo,
        outra => panic!("{outra:?}"),
    }
}

#[test]
fn entende_o_endereco_colado() {
    let certo = |tag: &str, arquivo: Option<&str>| {
        Ok(Endereco {
            dono: "stablyai".into(),
            repositorio: "orca".into(),
            tag: tag.into(),
            arquivo: arquivo.map(str::to_owned),
        })
    };
    for colado in [
        "https://github.com/stablyai/orca/releases/tag/android-v0.0.82",
        "http://github.com/stablyai/orca/releases/tag/android-v0.0.82",
        "github.com/stablyai/orca/releases/tag/android-v0.0.82",
        "  HTTPS://www.GitHub.com/stablyai/orca.git/releases/tag/android-v0.0.82/?a=b#c\n",
        "github.com//stablyai/orca/releases/tag/android%2Dv0.0.82",
    ] {
        assert_eq!(
            Endereco::ler(colado),
            certo("android-v0.0.82", None),
            "{colado}"
        );
    }
    for colado in [
        "github.com/stablyai/orca/releases/tag/android/v1.0",
        "github.com/stablyai/orca/releases/tag/android%2Fv1.0",
    ] {
        assert_eq!(Endereco::ler(colado), certo("android/v1.0", None));
    }
    let do_arquivo = "github.com/stablyai/orca/releases/download/v1.0/orca.apk";
    assert_eq!(
        Endereco::ler(do_arquivo),
        certo("v1.0", Some("orca.apk")),
        "o endereço do próprio APK"
    );
}

#[test]
fn o_endereco_que_nao_serve_diz_por_que() {
    for (colado, trecho) in [
        ("", "endereço do GitHub"),
        ("orca", "endereço do GitHub"),
        (
            "https://gitlab.com/a/b/releases/tag/v1",
            "endereço do GitHub",
        ),
        (
            "https://github.com.outro.com/a/b/releases/tag/v1",
            "endereço do GitHub",
        ),
        (
            "https://github.com@outro.com/a/b/releases/tag/v1",
            "endereço do GitHub",
        ),
        (
            "https://github.com:8080/a/b/releases/tag/v1",
            "endereço do GitHub",
        ),
        ("ftp://github.com/a/b/releases/tag/v1", "endereço do GitHub"),
        ("github.com", "não diz o repositório"),
        ("github.com/a", "não diz o repositório"),
        ("github.com/a/b", "não é o de uma versão"),
        ("github.com/a/b/releases", "não é o de uma versão"),
        ("github.com/a/b/releases/latest", "não é o de uma versão"),
        ("github.com/a/b/releases/tag/", "não é o de uma versão"),
        (
            "github.com/a/b/releases/download/v1.apk",
            "não é o de uma versão",
        ),
        ("github.com/a_b/c/releases/tag/v1", "não existe no GitHub"),
        ("github.com/a/../releases/tag/v1", "não existe no GitHub"),
        ("github.com/a/b%2Fc/releases/tag/v1", "não existe no GitHub"),
        ("github.com/a/b/releases/tag/v%zz", "um % que"),
        ("github.com/a/b/releases/tag/v%ff", "um % que"),
        ("github.com/a/b/releases/tag/v1%0a", "letras que uma tag"),
        (
            "github.com/a/b/releases/tag/v1%E2%80%AE",
            "letras que uma tag",
        ),
        ("github.com/a/b/releases/tag/..%2Fx", "letras que uma tag"),
        ("github.com/a/b/releases/tag/v1%20x", "letras que uma tag"),
        ("github.com/a/b/releases/tag/v1%3Fx", "letras que uma tag"),
        (
            "github.com/a/b/releases/download/v1/a.dmg",
            "não é um APK: a.dmg",
        ),
    ] {
        let erro = Endereco::ler(colado).unwrap_err();
        assert!(erro.contains(trecho), "{colado}: {erro}");
    }
}

#[test]
fn a_ordem_e_a_do_numero() {
    let ordenadas = [
        "0.0.9-alpha",
        "0.0.9-beta.2",
        "0.0.9-beta10",
        "0.0.9-rc.1",
        "0.0.9",
        "0.0.75",
        "0.0.100",
        "0.1",
        "1",
        "1.0.1",
        "2025.12.31",
        "20260101",
    ];
    let numero = |texto: &str| Numero::ler(texto).unwrap();
    for par in ordenadas.windows(2) {
        assert!(numero(par[0]) < numero(par[1]), "{par:?}");
    }
    for (um, outro) in [
        ("1", "1.0.0"),
        ("1.2+abc", "1.2+def"),
        ("1.0-RC1", "1.0-rc.1"),
    ] {
        assert_eq!(numero(um), numero(outro));
    }
    for sem in ["", "v1", "-1", ".1", "99999999999999999999999.1"] {
        assert!(Numero::ler(sem).is_none(), "{sem}");
    }
    for (texto, inicio) in [
        ("android-v0.0.82", Some(9)),
        ("app2-v1.0", Some(6)),
        ("release-2025-10-31", Some(8)),
        ("1.2.3-rc.1.2", Some(0)),
        ("v7", Some(1)),
        ("versão", None),
    ] {
        assert_eq!(inicio_do_numero(texto), inicio, "{texto}");
    }
}

#[test]
fn o_nome_do_arquivo_troca_so_a_versao() {
    for (nome, versao, esperado) in [
        ("orca-0.0.82.apk", "0.0.82", "orca-{versao}.apk"),
        (
            "orca-v0.0.82-arm64.apk",
            "0.0.82",
            "orca-v{versao}-arm64.apk",
        ),
        ("a-1.0-rc.1.apk", "1.0-rc.1", "a-{versao}.apk"),
        ("a-1.0.apk", "1.0-rc.1", "a-{versao}.apk"),
        ("a-0.0.82.apk", "0.0.8", "a-0.0.82.apk"),
        ("a-10.0.8.apk", "0.0.8", "a-10.0.8.apk"),
        ("app-armeabi-v7a.apk", "7", "app-armeabi-v7a.apk"),
        ("app-release.apk", "0.0.82", "app-release.apk"),
    ] {
        assert_eq!(modelo(nome, versao), esperado);
    }
}

#[test]
fn escolhe_o_apk_da_versao() {
    let escolhido = |nomes: &[&str], esperado: Option<&str>| {
        let apks = nomes.iter().map(|nome| Arquivo {
            nome: (*nome).into(),
            tamanho: 1,
            resumo: None,
            endereco: String::new(),
        });
        let versao = Versao {
            tag: "v2.0".into(),
            previa: false,
            apks: apks.collect(),
        };
        escolher(&versao, "v", esperado).map(|a| a.map(|a| a.nome.clone()))
    };
    let um = |nome: &str| Ok(Some(nome.to_owned()));
    assert_eq!(escolhido(&[], None), Ok(None));
    assert_eq!(escolhido(&["a.apk"], Some("b.apk")), um("a.apk"));
    let por_processador = [
        "a-arm64-v8a.apk",
        "a-armeabi-v7a.apk",
        "a-x86_64.apk",
        "a.apk",
    ];
    assert_eq!(escolhido(&por_processador, None), um("a-arm64-v8a.apk"));
    assert_eq!(escolhido(&por_processador[1..], None), um("a.apk"));
    let dois = ["livre-2.0.apk", "loja-2.0.apk"];
    assert_eq!(
        escolhido(&dois, Some("loja-{versao}.apk")),
        um("loja-2.0.apk")
    );
    let erro = escolhido(&dois, None).unwrap_err();
    assert!(erro.ends_with("(livre-2.0.apk, loja-2.0.apk)"), "{erro}");
    assert!(escolhido(&por_processador[1..3], None).is_err());
}

#[test]
fn so_se_pede_ao_github() {
    let rede = DeMentira::default();
    let novo = || GitHub::novo(&rede, PathBuf::new());
    let github = novo();
    for vale in [
        "https://github.com/a",
        "https://api.github.com/repos/a",
        "https://release-assets.githubusercontent.com/a?b=c",
    ] {
        assert!(github.permite(vale), "{vale}");
    }
    for nao_vale in [
        "http://github.com/a",
        "https://github.com.outro.com/a",
        "https://outro.com/github.com",
        "https://github.com@outro.com/",
        "https://outro.com\\.githubusercontent.com/",
        "https://outro.com?.githubusercontent.com/",
        "https://outro.com#.githubusercontent.com/",
        "https://github.com:444/a",
        "https://xgithubusercontent.com/",
        "//github.com/a",
        "/a",
        "file:///etc/passwd",
    ] {
        assert!(!github.permite(nao_vale), "{nao_vale}");
    }
    let local = novo().no_servidor("http://127.0.0.1:81").unwrap();
    assert!(local.permite("http://127.0.0.1:81/a"));
    for nao_vale in ["http://127.0.0.1:812/a", "https://github.com/a"] {
        assert!(!local.permite(nao_vale), "{nao_vale}");
    }
    for errado in [
        "http://outro.com:81",
        "http://127.0.0.1:81/",
        "https://127.0.0.1:81",
    ] {
        assert!(novo().no_servidor(errado).is_err(), "{errado}");
    }
}

#[test]
fn ligar_mostra_o_que_entendeu_e_guarda_na_instalacao() {
    let c = Cenario::novo();
    assert_eq!(c.instalador.origem(PACOTE), Ok(None));
    let arquivos: [(&str, &[u8]); 3] =
        [("app-0.0.7.apk", b"a"), ("b.apk", b"b"), ("app.dmg", b"c")];
    c.rede.publicar("app-v0.0.7", &arquivos);
    let erro = motivo(c.entender(COLADO, None));
    assert!(erro.contains("mais de um APK"), "{erro}");
    let erro = motivo(c.entender(COLADO, Some("c.apk")));
    assert!(erro.contains("não tem o arquivo c.apk"), "{erro}");
    let origem = c.entender(COLADO, Some("app-0.0.7.apk")).unwrap();
    let do_arquivo = COLADO.replace("/tag/", "/download/") + "/app-0.0.7.apk";
    assert_eq!(c.entender(&do_arquivo, None), Ok(origem.clone()));
    assert_eq!(
        origem,
        Origem {
            dono: "dono".into(),
            repositorio: "repo".into(),
            comeco: "app-v".into(),
            arquivo: "app-{versao}.apk".into(),
        }
    );
    c.rede.pedidos();
    c.instalador
        .ligar(PACOTE, origem.clone(), &Cancelamento::default())
        .unwrap();
    assert_eq!(c.instalador.origem(PACOTE), Ok(Some(origem.clone())));
    let pasta = c.instalador.raiz.join(PACOTE);
    assert!(pasta.join("origem.json").is_file(), "ao lado do registro");
    assert!(!pasta.join("dados/origem.json").exists());
    assert!(
        c.instalador
            .ligar("a.b", origem.clone(), &Cancelamento::default())
            .is_err()
    );

    let desistiu = Cancelamento::default();
    desistiu.cancelar();
    let outra = Origem {
        dono: "outro".into(),
        ..origem.clone()
    };
    for feito in [
        c.instalador.ligar(PACOTE, outra, &desistiu),
        c.instalador.desligar(PACOTE, &desistiu).map(drop),
    ] {
        assert_eq!(feito, Err("cancelado".into()));
        assert_eq!(c.instalador.origem(PACOTE), Ok(Some(origem.clone())));
    }

    assert_eq!(
        c.instalador.desligar(PACOTE, &Cancelamento::default()),
        Ok(origem)
    );
    assert_eq!(c.instalador.origem(PACOTE), Ok(None));
    assert!(
        c.instalador
            .desligar(PACOTE, &Cancelamento::default())
            .unwrap_err()
            .contains("não está ligado")
    );
    assert!(motivo(c.procurar()).contains("não está ligado"));
    assert_eq!(c.rede.pedidos(), Vec::<String>::new());

    // O que não se lê é erro, e ainda assim dá para desligar.
    fs::write(pasta.join("origem.json"), "{}").unwrap();
    assert!(c.instalador.origem(PACOTE).is_err());
    assert!(
        c.instalador
            .desligar(PACOTE, &Cancelamento::default())
            .is_err()
    );
    assert_eq!(c.instalador.origem(PACOTE), Ok(None));
}

#[test]
fn a_versao_que_nao_serve_para_ligar_diz_por_que() {
    let c = Cenario::novo();
    assert!(motivo(c.entender(COLADO, None)).contains("não tem a versão app-v0.0.7"));
    c.rede.publicar("app-v0.0.7", &[("app.dmg", b"a")]);
    assert!(motivo(c.entender(COLADO, None)).contains("não tem um APK"));
    let sem_numero = "github.com/dono/repo/releases/tag/estavel";
    assert!(motivo(c.entender(sem_numero, None)).contains("não tem número"));
}

#[test]
fn acha_a_mais_nova_pelo_numero_entre_as_tags_do_app() {
    let c = Cenario::ligado();
    c.rede.tags(&[
        "app-v0.0.100",
        "app-v0.0.7",
        "app-v0.0.75",
        "app-valores-9.0",
        "app-v",
        "outro-v9.0",
    ]);
    c.rede
        .publicar("app-v0.0.100", &[("app-0.0.100.apk", b"a 100")]);
    let nova = c.procurar().unwrap().nova().unwrap();
    assert_eq!(
        (nova.tag.as_str(), nova.versao.as_str(), nova.previa),
        ("app-v0.0.100", "0.0.100", true)
    );
    assert_eq!(
        (nova.arquivo.nome.as_str(), nova.arquivo.tamanho),
        ("app-0.0.100.apk", 5)
    );
    // Uma chamada pelas tags, uma pela versão, e o APK não é pedido.
    assert_eq!(
        c.rede.pedidos(),
        [
            format!("{API}git/matching-refs/tags/app-v"),
            format!("{API}releases/tags/app-v0.0.100"),
        ]
    );
    assert_eq!(
        c.instalador.versao_achada(PACOTE),
        Ok(Some("0.0.100".into()))
    );
    // Com ela instalada, também de um arquivo, o sinal some sem procurar de novo.
    let cem = c.pasta.join("100.apk");
    fs::write(&cem, apk_de(PACOTE, 100, &MINHA)).unwrap();
    c.instalador.atualizar(PACOTE, &cem).unwrap();
    assert_eq!(c.instalador.versao_achada(PACOTE), Ok(None));
    assert_eq!(c.procurar(), Ok(Procurada::Nenhuma));
}

#[test]
fn a_tag_sem_apk_da_lugar_a_anterior() {
    let c = Cenario::ligado();
    c.rede
        .tags(&["app-v0.0.7", "app-v0.0.8", "app-v0.0.9", "app-v0.0.10"]);
    // A 10 ainda não foi publicada, e a 9 está sendo enviada.
    let endereco = format!("{SITE}app-v0.0.9/app-0.0.9.apk");
    let enviando = asset("app-0.0.9.apk", 5, "null", &endereco).replace("uploaded", "open");
    c.rede.versao("app-v0.0.9", &enviando);
    let versao = "0.0.9".into();
    assert_eq!(c.procurar(), Ok(Procurada::SemArquivo { versao }));
    c.rede.publicar("app-v0.0.8", &[("app-0.0.8.apk", b"a 8")]);
    assert_eq!(c.procurar().unwrap().nova().unwrap().tag, "app-v0.0.8");
    // Com muitas sem APK, não se diz que não há nada novo sem ter olhado todas.
    let muitas: Vec<String> = (20..30).map(|n| format!("app-v0.0.{n}")).collect();
    c.rede
        .tags(&muitas.iter().map(String::as_str).collect::<Vec<_>>());
    c.rede.pedidos();
    assert!(motivo(c.procurar()).contains("nenhuma das 5"));
    assert_eq!(c.rede.pedidos().len(), 1 + VERSOES_CONFERIDAS);
}

#[test]
fn baixa_confere_e_atualiza() {
    let c = Cenario::ligado();
    let oito = apk_de(PACOTE, 8, &MINHA);
    c.rede.tags(&["app-v0.0.7", "app-v0.0.8"]);
    c.rede.publicar("app-v0.0.8", &[("app-0.0.8.apk", &oito)]);
    let mut passos = Vec::new();
    let github = c.github();
    let baixada = c
        .instalador
        .baixar_da_origem(PACOTE, &github, &c.cancelamento, &mut |p| passos.push(p))
        .unwrap()
        .nova()
        .unwrap();
    assert!(matches!(
        baixada.exame().situacao,
        crate::Situacao::MaisNovo(_)
    ));
    assert_eq!(
        c.registro().codigo_da_versao & 0xffff,
        7,
        "o exame não muda o app"
    );
    let total = oito.len() as u64;
    let baixando = |recebidos| Passo::Baixando {
        versao: "0.0.8".into(),
        recebidos,
        total,
    };
    assert_eq!(passos[..2], [Passo::Procurando, baixando(0)]);
    assert_eq!(
        passos[passos.len() - 2..],
        [baixando(total), Passo::Conferindo]
    );

    let (antes, depois) = c
        .instalador
        .atualizar_baixada(&baixada, &Cancelamento::default())
        .unwrap()
        .feito;
    assert_eq!(
        (
            antes.codigo_da_versao & 0xffff,
            depois.codigo_da_versao & 0xffff
        ),
        (7, 8)
    );
    assert_eq!(
        fs::read(c.instalador.raiz.join(PACOTE).join("base.apk")).unwrap(),
        oito
    );
    c.rede.pedidos();
    assert_eq!(c.atualizar(), Ok(None));
    assert_eq!(c.rede.pedidos().len(), 1);
    // Depois de voltar, a 8 é oferecida outra vez.
    c.instalador
        .voltar(PACOTE, &Cancelamento::default())
        .unwrap();
    assert!(c.procurar().unwrap().nova().is_some());
}

#[test]
fn quem_manda_e_a_assinatura() {
    let c = Cenario::ligado();
    let erro = c.recusa(&apk_de(PACOTE, 8, &Chave(2)));
    assert!(erro.contains("assinado por outra chave"), "{erro}");
    let erro = c.recusa(&apk_de("br.com.outro", 8, &MINHA));
    assert!(erro.contains("é o APK de br.com.outro"), "{erro}");
    assert!(erro.ends_with("não é oferecida de novo"), "{erro}");
    assert!(c.baixar().unwrap().nova().is_none());
    let erro = c.recusa(&apk_de(PACOTE, 6, &MINHA));
    assert!(erro.contains("mais antiga que a instalada"), "{erro}");
    let erro = c.recusa(b"nada");
    assert!(
        erro.contains("app-0.0.8.apk: não é um arquivo ZIP"),
        "{erro}"
    );

    // Nem o APK de outro app instalado é atualizado pela origem deste.
    c.instalar("br.com.outro");
    let erro = c.recusa(&apk_de("br.com.outro", 8, &MINHA));
    assert!(erro.contains("é o APK de br.com.outro"), "{erro}");
    let outro = c.instalador.instalacao("br.com.outro").unwrap().0;
    assert_eq!(outro.codigo_da_versao & 0xffff, 7);
}

#[test]
fn o_download_errado_e_dito_como_errado() {
    let c = Cenario::ligado();
    let oito = apk_de(PACOTE, 8, &MINHA);
    c.rede.tags(&["app-v0.0.8"]);
    let endereco = format!("{SITE}app-v0.0.8/app-0.0.8.apk");
    let publicar = |tamanho: usize, resumo: &str| {
        c.rede.versao(
            "app-v0.0.8",
            &asset("app-0.0.8.apk", tamanho, resumo, &endereco),
        );
    };
    c.rede.responder(&endereco, 200, &[], &oito);
    publicar(oito.len(), &resumo(b"outro"));
    let erro = c.falha_sem_mudar();
    assert!(erro.contains("veio errado"), "{erro}");
    publicar(oito.len() + 1, "null");
    let erro = c.falha_sem_mudar();
    assert!(erro.contains("veio errado"), "{erro}");
    // Maior que o anunciado, é cortado ali.
    publicar(100, "null");
    let erro = c.falha_sem_mudar();
    assert!(erro.contains("passou de 100 bytes"), "{erro}");
    c.rede.responder(&endereco, 500, &[], b"");
    publicar(oito.len(), "null");
    let erro = c.falha_sem_mudar();
    assert!(erro.contains("erro 500"), "{erro}");
    publicar(MAIOR_APK as usize + 1, "null");
    let erro = c.falha_sem_mudar();
    assert!(erro.contains("grande demais"), "{erro}");
    // O GitHub não tem o resumo dos arquivos antigos.
    c.rede.responder(&endereco, 200, &[], &oito);
    publicar(oito.len(), "null");
    assert!(c.atualizar().unwrap().is_some());
}

#[test]
fn o_redirecionamento_so_vale_dentro_do_github() {
    let c = Cenario::ligado();
    let oito = apk_de(PACOTE, 8, &MINHA);
    c.rede.tags(&["app-v0.0.8"]);
    c.rede.publicar("app-v0.0.8", &[("app-0.0.8.apk", &oito)]);
    let endereco = format!("{SITE}app-v0.0.8/app-0.0.8.apk");
    let fora = "https://outro.com/app.apk";
    c.rede.responder(fora, 200, &[], &oito);
    c.rede.responder(&endereco, 302, &[("location", fora)], b"");
    c.rede.pedidos();
    let erro = c.falha_sem_mudar();
    assert!(erro.contains("não é dele") && erro.contains(fora), "{erro}");
    assert!(!c.rede.pedidos().contains(&fora.to_owned()));
    c.rede
        .responder(&endereco, 302, &[("Location", &endereco)], b"");
    assert!(c.falha_sem_mudar().contains("vezes demais"));
    c.rede.responder(&endereco, 302, &[], b"");
    assert!(c.falha_sem_mudar().contains("sem dizer para onde"));
    let guardado = "https://release-assets.githubusercontent.com/x?assinado=sim";
    c.rede.responder(guardado, 200, &[], &oito);
    c.rede
        .responder(&endereco, 302, &[("Location", guardado)], b"");
    assert!(c.atualizar().unwrap().is_some());
}

#[test]
fn a_resposta_enorme_ou_malformada_e_erro() {
    let c = Cenario::ligado();
    let lista = format!("{API}git/matching-refs/tags/app-v");
    let resposta_a = |endereco: &str, corpo: &[u8]| {
        c.rede.responder(endereco, 200, &[], corpo);
        motivo(c.procurar())
    };
    let erro = resposta_a(&lista, &vec![b' '; MAIOR_RESPOSTA as usize + 1]);
    assert!(erro.contains("passou de"), "{erro}");
    for corpo in ["", "[", "{}", "[{}]", "[{\"ref\": 1}]", "\u{feff}[]"] {
        let erro = resposta_a(&lista, corpo.as_bytes());
        assert!(erro.contains("não foi entendida"), "{corpo}: {erro}");
    }
    assert!(resposta_a(&lista, b"\xff").contains("não é texto"));
    let aninhada = resposta_a(&lista, "[".repeat(1_000_000).as_bytes());
    assert!(aninhada.contains("um dentro do outro"), "{aninhada}");

    c.rede.tags(&["app-v0.0.8"]);
    let versao = format!("{API}releases/tags/app-v0.0.8");
    let com = |asset: &str| format!(r#"{{"tag_name": "app-v0.0.8", "assets": [{asset}]}}"#);
    let bom = asset("a.apk", 5, "null", "https://github.com/a");
    for corpo in [
        "[]".to_owned(),
        r#"{"tag_name": "app-v0.0.9", "assets": []}"#.into(),
        r#"{"tag_name": "app-v0.0.8"}"#.into(),
        com("1"),
        com(&bom.replace("\"size\": 5", "\"size\": -5")),
        com(&bom.replace("\"size\": 5", "\"size\": 0")),
        com(&bom.replace("null", "\"sha256:12\"")),
        com(&bom.replace("null", "\"md5:12\"")),
        com(&bom.replace("browser_download_url", "outro")),
    ] {
        let erro = resposta_a(&versao, corpo.as_bytes());
        assert!(erro.contains("não foi entendida"), "{corpo}: {erro}");
    }
    let em_partes = [("Link", "<https://api.github.com/x?page=2>; rel=\"next\"")];
    c.rede.responder(&lista, 200, &em_partes, b"[]");
    assert!(motivo(c.procurar()).contains("em partes"));
}

#[test]
fn a_tag_com_letras_invisiveis_nao_e_oferecida() {
    let c = Cenario::ligado();
    let enganosa = "app-v9.0\u{202e}";
    c.rede.tags(&[enganosa]);
    c.rede
        .versao(enganosa, &asset("a.apk", 1, "null", "https://github.com/a"));
    let versao = {
        let respostas = c.rede.respostas.lock().unwrap();
        respostas[&format!("{API}releases/tags/{enganosa}")]
            .corpo
            .clone()
    };
    let endereco = format!("{API}releases/tags/app-v9.0%E2%80%AE");
    c.rede.responder(&endereco, 200, &[], &versao);
    assert_eq!(c.procurar(), Ok(Procurada::Nenhuma));
    assert_eq!(c.rede.pedidos().len(), 1);
}

#[test]
fn o_limite_de_pedidos_vale_para_todos_os_apps_ate_passar() {
    let c = Cenario::ligado();
    let lista = format!("{API}git/matching-refs/tags/app-v");
    let em_dez_minutos = (agora() + 600).to_string();
    let esgotado = [
        ("X-RateLimit-Remaining", "0"),
        ("X-RateLimit-Reset", &*em_dez_minutos),
    ];
    c.rede.responder(&lista, 403, &esgotado, b"{}");
    let Err(Falha::Limite { segundos }) = c.procurar() else {
        panic!()
    };
    assert!((590..=600).contains(&segundos), "{segundos}");
    let dito = Falha::Limite { segundos }.to_string();
    assert!(dito.ends_with("em 10 minutos"), "{dito}");
    // Até lá, nem a pessoa pedindo, nem por outro app, o GitHub é procurado.
    c.rede.pedidos();
    c.instalar("br.com.outro");
    c.instalador
        .ligar("br.com.outro", c.ligada().origem, &Cancelamento::default())
        .unwrap();
    for pacote in [PACOTE, "br.com.outro"] {
        let achada = c.instalador.procurar(pacote, &c.github(), &c.cancelamento);
        assert!(matches!(achada, Err(Falha::Limite { .. })));
    }
    let do_dia = c
        .instalador
        .procurar_as_do_dia(&c.github(), &c.cancelamento);
    assert_eq!(do_dia, Ok(vec![]));
    assert_eq!(c.rede.pedidos(), Vec::<String>::new());
    assert_eq!(
        c.entender(COLADO, None).unwrap_err().to_string(),
        Falha::Limite { segundos }.to_string()
    );
    fs::write(c.espera(), agora().to_string()).unwrap();
    c.rede.tags(&[]);
    assert_eq!(c.procurar(), Ok(Procurada::Nenhuma));
    // Uma espera de quando o relógio estava errado não prende para sempre.
    fs::write(c.espera(), (agora() + 10 * UM_DIA).to_string()).unwrap();
    assert_eq!(c.procurar(), Ok(Procurada::Nenhuma));
}

#[test]
fn quanto_esperar_sai_da_resposta() {
    let com = |estado, cabecalhos: &[(&str, &str)]| {
        let texto = |(n, v): &(&str, &str)| ((*n).to_owned(), (*v).to_owned());
        limite(&Resposta {
            estado,
            cabecalhos: cabecalhos.iter().map(texto).collect(),
        })
    };
    let espera = Some;
    assert_eq!(com(429, &[]), espera(60));
    assert_eq!(com(403, &[("retry-after", "90")]), espera(90));
    assert_eq!(com(403, &[("x-ratelimit-remaining", "0")]), espera(60));
    let passado = [("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "1")];
    assert_eq!(com(403, &passado), espera(1));
    assert_eq!(com(429, &[("retry-after", "999999")]), espera(MAIOR_ESPERA));
    // Uma recusa por outro motivo, e a última resposta antes do limite.
    assert_eq!(com(403, &[("x-ratelimit-remaining", "9")]), None);
    assert_eq!(com(200, &[("x-ratelimit-remaining", "0")]), None);
    assert!(
        Falha::Limite { segundos: 1 }
            .to_string()
            .ends_with("em 1 minuto")
    );
}

#[test]
fn sem_pedido_procura_uma_vez_por_dia_e_nunca_baixa() {
    let c = Cenario::ligado();
    c.instalar("br.com.sem.origem");
    c.rede.tags(&["app-v0.0.8"]);
    c.rede.publicar(
        "app-v0.0.8",
        &[("app-0.0.8.apk", &apk_de(PACOTE, 8, &MINHA))],
    );
    let do_dia = || {
        c.instalador
            .procurar_as_do_dia(&c.github(), &c.cancelamento)
            .unwrap()
    };
    let procurados = do_dia();
    assert_eq!(procurados.len(), 1);
    assert_eq!(procurados[0].0, PACOTE);
    assert_eq!(
        procurados[0].1.clone().unwrap().nova().unwrap().tag,
        "app-v0.0.8"
    );
    let pedidos = c.rede.pedidos();
    assert!(pedidos.iter().all(|p| p.starts_with(API)), "{pedidos:?}");
    assert_eq!(c.instalador.versao_achada(PACOTE), Ok(Some("0.0.8".into())));
    assert_eq!(do_dia(), []);
    assert_eq!(c.rede.pedidos(), Vec::<String>::new());
    // A pedido, a qualquer hora.
    assert!(c.procurar().unwrap().nova().is_some());
    c.mudar(PACOTE, |ligada| {
        ligada.procurada_em = Some(agora() - UM_DIA)
    });
    assert_eq!(do_dia().len(), 1);
    c.mudar(PACOTE, |ligada| {
        ligada.procurada_em = Some(agora() + UM_DIA)
    });
    assert_eq!(do_dia().len(), 1, "o relógio estava adiantado");
    // Sem rede também conta: a janela não insiste.
    c.mudar(PACOTE, |ligada| ligada.procurada_em = None);
    let lista = format!("{API}git/matching-refs/tags/app-v");
    c.rede.responder(&lista, 0, &[], b"");
    assert!(do_dia()[0].1.is_err());
    assert_eq!(do_dia(), []);
    // E o sinal de antes fica.
    assert_eq!(c.instalador.versao_achada(PACOTE), Ok(Some("0.0.8".into())));
}

#[test]
fn cancelar_para_no_meio_e_nao_muda_o_app() {
    let c = Cenario::ligado();
    c.rede.tags(&["app-v0.0.8"]);
    c.rede.publicar(
        "app-v0.0.8",
        &[("app-0.0.8.apk", &apk_de(PACOTE, 8, &MINHA))],
    );
    let mut baixados = 0;
    let (github, cancelamento) = (c.github(), &c.cancelamento);
    let exame = c
        .instalador
        .baixar_da_origem(PACOTE, &github, cancelamento, &mut |passo| {
            if matches!(passo, Passo::Baixando { recebidos: 1.., .. }) {
                baixados += 1;
                cancelamento.cancelar();
            }
        });
    assert!(matches!(exame, Err(Falha::Cancelada)));
    assert_eq!(baixados, 1);
    assert_eq!(c.registro().codigo_da_versao & 0xffff, 7);
    // O pedido de parar que chega depois do último byte também vale.
    let outro = Cancelamento::default();
    let exame = c
        .instalador
        .baixar_da_origem(PACOTE, &github, &outro, &mut |passo| {
            if passo == Passo::Conferindo {
                outro.cancelar();
            }
        });
    assert!(matches!(exame, Err(Falha::Cancelada)));
}

#[test]
fn com_o_app_aberto_nada_e_baixado() {
    let c = Cenario::ligado();
    let aberto = travar(&c.instalador.raiz.join(PACOTE), PACOTE).unwrap();
    assert!(motivo(c.baixar().map(|_| ())).contains("está aberto"));
    assert_eq!(c.rede.pedidos(), Vec::<String>::new());
    drop(aberto);
}

#[test]
fn a_ligacao_trocada_durante_a_procura_nao_recebe_a_resposta() {
    let c = Cenario::ligado();
    c.rede.tags(&["app-v0.0.8"]);
    c.rede.publicar("app-v0.0.8", &[("app-0.0.8.apk", b"a 8")]);
    let nova = Origem {
        comeco: "outro-v".into(),
        ..c.ligada().origem
    };
    let (raiz, origem) = (c.instalador.raiz.clone(), nova.clone());
    *c.rede.a_cada_pedaco.lock().unwrap() = Some(Box::new(move || {
        Instalador::novo(raiz.clone())
            .ligar(PACOTE, origem.clone(), &Cancelamento::default())
            .unwrap();
    }));
    assert!(c.procurar().unwrap().nova().is_some());
    assert_eq!((c.ligada().origem, c.ligada().achada), (nova, None));
}

#[test]
fn a_origem_guardada_e_lida_de_volta() {
    let cheia = Ligada {
        origem: Origem {
            dono: "a".into(),
            repositorio: "b".into(),
            comeco: String::new(),
            arquivo: "\"{versao}\".apk".into(),
        },
        recusadas: vec![Recusada {
            tag: "\"1.0\"".into(),
            arquivo: "ab12".into(),
            motivo: "de \"outra\" chave".into(),
        }],
        procurada_em: Some(7),
        achada: Some("1.1".into()),
        dispensada: Some("1.2".into()),
    };
    assert_eq!(Ligada::ler(&cheia.escrever()), Ok(cheia.clone()));
    let vazia = Ligada {
        recusadas: Vec::new(),
        procurada_em: None,
        achada: None,
        dispensada: None,
        ..cheia
    };
    assert_eq!(Ligada::ler(&vazia.escrever()), Ok(vazia));
}

#[test]
fn o_arquivo_temporario_nao_tem_nome() {
    let nosso = format!("apk-runtime-{}-", std::process::id());
    let mut arquivo = arquivo_temporario().unwrap();
    arquivo.write_all(b"abc").unwrap();
    // O de outro teste também está na pasta por um instante, mas perde o nome antes de ter conteúdo.
    let com_nome = fs::read_dir(std::env::temp_dir())
        .unwrap()
        .flatten()
        .filter(|i| i.file_name().to_string_lossy().starts_with(&nosso))
        .any(|i| fs::read(i.path()).is_ok_and(|lido| lido == b"abc"));
    assert!(!com_nome);
    arquivo.rewind().unwrap();
    let mut lido = String::new();
    arquivo.read_to_string(&mut lido).unwrap();
    assert_eq!(lido, "abc");
}

#[test]
fn a_instalada_se_compara_pelo_nome_da_versao() {
    let c = Cenario::ligado();
    c.rede.tags(&["app-v0.0.6", "app-v0.0.7.0"]);
    assert_eq!(c.procurar(), Ok(Procurada::Nenhuma));
    c.rede.tags(&["app-v0.0.7", "app-v0.0.10"]);
    c.rede
        .publicar("app-v0.0.10", &[("app-0.0.10.apk", b"a 10")]);
    assert_eq!(c.procurar().unwrap().nova().unwrap().versao, "0.0.10");
    // Acima de todas, não se diz que não há nada novo: o app pode se numerar de outro jeito.
    c.rede.tags(&["app-v0.0.5", "app-v0.0.3"]);
    let erro = motivo(c.procurar());
    assert!(
        erro.contains("0.0.7, está acima de todas") && erro.contains("app-v0.0.5"),
        "{erro}"
    );
}

/// Quem toma o repositório não tem a chave do app, mas tem os APKs que o autor já publicou. Com um número
/// inventado, o instalado seria trocado por ele mesmo ou por um que não se quis, no lugar da volta guardada, e
/// a próxima versão de verdade nunca passaria do número inventado.
#[test]
fn o_apk_do_autor_com_o_numero_de_outra_versao_nao_e_oferecido_nem_esconde_a_proxima() {
    let c = Cenario::ligado();
    let oito = c.pasta.join("8.apk");
    fs::write(&oito, apk_de(PACOTE, 8, &MINHA)).unwrap();
    c.instalador.atualizar(PACOTE, &oito).unwrap();
    let pasta = c.instalador.raiz.join(PACOTE);
    let como_esta = || ["base.apk", "anterior.apk"].map(|nome| fs::read(pasta.join(nome)).unwrap());
    let antes = como_esta();
    let versoes: Vec<String> = (900..907).map(|n| format!("app-v{n}.0")).collect();
    let mut tags: Vec<&str> = versoes.iter().map(String::as_str).collect();
    tags.push("app-v0.0.9");
    c.rede.tags(&tags);
    // O instalado, com cada número inventado.
    for tag in &versoes {
        let nome = format!("app-{}.apk", &tag["app-v".len()..]);
        c.rede.publicar(tag, &[(&nome, &antes[0])]);
    }
    c.rede.publicar(
        "app-v0.0.9",
        &[("app-0.0.9.apk", &apk_de(PACOTE, 9, &MINHA))],
    );
    for tag in versoes.iter().rev() {
        assert_eq!(&c.procurar().unwrap().nova().unwrap().tag, tag);
        let erro = motivo(c.baixar().map(|_| ()));
        assert!(
            erro.contains("diz ser a 0.0.8") && erro.contains("se numera de outro jeito"),
            "{erro}"
        );
        assert_eq!(como_esta(), antes);
        assert_eq!(c.instalador.versao_achada(PACOTE), Ok(None));
    }
    // A de verdade passa, e quem publica outro arquivo na recusada é ouvido de novo.
    assert_eq!(c.procurar().unwrap().nova().unwrap().tag, "app-v0.0.9");
    let certo = apk_da_versao(PACOTE, (10, "906.0"), &MINHA);
    c.rede.publicar("app-v906.0", &[("app-906.0.apk", &certo)]);
    let (_, depois) = c.atualizar().unwrap().unwrap();
    assert_eq!(depois.nome_da_versao, "906.0");
}

#[test]
fn a_tag_com_a_mesma_versao_escrita_de_outro_jeito_nao_volta_para_sempre() {
    let c = Cenario::novo();
    let previa = c.pasta.join("previa.apk");
    fs::write(&previa, apk_da_versao(PACOTE, (8, "0.0.8-rc1"), &MINHA)).unwrap();
    c.instalador.atualizar(PACOTE, &previa).unwrap();
    c.rede
        .publicar("app-v0.0.7", &[("app-0.0.7.apk", b"o da 7")]);
    let origem = c.entender(COLADO, None).unwrap();
    c.instalador
        .ligar(PACOTE, origem, &Cancelamento::default())
        .unwrap();
    c.rede.tags(&["app-v0.0.8"]);
    c.rede.publicar(
        "app-v0.0.8",
        &[("app-0.0.8.apk", &fs::read(&previa).unwrap())],
    );
    assert!(c.procurar().unwrap().nova().is_some());
    let erro = motivo(c.baixar().map(|_| ()));
    assert!(erro.contains("não é mais nova que a instalada"), "{erro}");
    // A procura seguinte não a oferece, e diz que ela está lá e por que não serve.
    let recusada = Procurada::Recusada {
        versao: "0.0.8".into(),
        motivo: erro
            .strip_suffix(". Ela não é oferecida de novo")
            .unwrap()
            .into(),
    };
    assert_eq!(c.procurar(), Ok(recusada));
    assert_eq!(c.instalador.versao_achada(PACOTE), Ok(None));
}

/// Quem voltou de uma versão saiu dela de propósito, e o sinal na lista seria um convite a refazer o erro.
#[test]
fn a_versao_de_que_a_pessoa_voltou_so_e_oferecida_a_quem_procura() {
    let c = Cenario::ligado();
    let publicar = |versao: u32| {
        let (tag, nome) = (
            format!("app-v0.0.{versao}"),
            format!("app-0.0.{versao}.apk"),
        );
        c.rede
            .publicar(&tag, &[(&nome, &apk_de(PACOTE, versao, &MINHA))]);
    };
    publicar(8);
    c.rede.tags(&["app-v0.0.7", "app-v0.0.8"]);
    c.atualizar().unwrap();
    // A volta apaga o sinal também de uma procura que já a tinha achado.
    c.mudar(PACOTE, |ligada| ligada.achada = Some("app-v0.0.8".into()));
    c.instalador
        .voltar(PACOTE, &Cancelamento::default())
        .unwrap();
    let sinal = || c.instalador.versao_achada(PACOTE).unwrap();
    let no_dia_seguinte = || {
        c.mudar(PACOTE, |ligada| ligada.procurada_em = None);
        let feitas = c
            .instalador
            .procurar_as_do_dia(&c.github(), &c.cancelamento);
        assert_eq!(feitas.unwrap().len(), 1);
    };
    assert_eq!(sinal(), None);
    no_dia_seguinte();
    assert_eq!(sinal(), None);
    assert_eq!(c.procurar().unwrap().nova().unwrap().versao, "0.0.8");
    assert_eq!(sinal(), Some("0.0.8".into()));
    no_dia_seguinte();
    assert_eq!(sinal(), None);

    publicar(9);
    c.rede.tags(&["app-v0.0.8", "app-v0.0.9"]);
    no_dia_seguinte();
    assert_eq!(sinal(), Some("0.0.9".into()));
    // Voltar para a frente não dispensa a que ficou para trás nem as seguintes.
    c.instalador
        .voltar(PACOTE, &Cancelamento::default())
        .unwrap();
    assert_eq!(c.registro().nome_da_versao, "0.0.8");
    assert_eq!(sinal(), Some("0.0.9".into()));
}
