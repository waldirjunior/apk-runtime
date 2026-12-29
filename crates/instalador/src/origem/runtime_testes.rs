// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A atualização do Runtime contra um GitHub de mentira. Com a rede do sistema e o comando de verdade, é o
//! `scripts/teste_versoes.py`.

use instalacao::runtime::usar;

use super::*;
use crate::origem::testes::{DeMentira, asset};
use crate::runtimes::testes::{COMMIT_A, COMMIT_B, Cenario, com_numero};
use crate::runtimes::{Papel, numero_do};

const SITE: &str = "https://github.com/waldirjunior/apk-runtime/releases/download/";
const PRIVADA: [u8; 32] = [7; 32];
const OUTRA: [u8; 32] = [8; 32];

/// O endereço na API do GitHub.
fn api(caminho: &str) -> String {
    let projeto = "https://github.com/waldirjunior/apk-runtime";
    let na_api = projeto.replace("github.com/", "api.github.com/repos/");
    format!("{na_api}/{caminho}")
}

/// Um Runtime 0.1.0 em vigor, que aceita a chave dos testes, e o repositório do projeto.
struct Mundo {
    c: Cenario,
    rede: DeMentira,
}

impl Mundo {
    fn novo() -> Mundo {
        let m = Mundo {
            c: Cenario::novo(),
            rede: DeMentira::default(),
        };
        m.c.runtimes.instalar(&m.pacote("0.1.0")).unwrap();
        m
    }

    fn pacote(&self, numero: &str) -> std::path::PathBuf {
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

    fn tags(&self, numeros: &[&str]) {
        let tags = numeros
            .iter()
            .map(|n| format!(r#"{{"ref": "refs/tags/{n}", "object": {{"sha": "0"}}}}"#));
        let corpo = format!("[{}]", tags.collect::<Vec<_>>().join(","));
        let endereco = api("git/matching-refs/tags/v");
        self.rede.responder(&endereco, 200, &[], corpo.as_bytes());
    }

    fn publicar_com(&self, numero: &str, previa: bool, anexos: [&[u8]; 2]) {
        let nomes = arquivos_da_versao(numero);
        let assets = nomes.iter().zip(anexos).map(|(nome, conteudo)| {
            let endereco = format!("{SITE}v{numero}/{nome}");
            self.rede.responder(&endereco, 200, &[], conteudo);
            asset(nome, conteudo.len(), "null", &endereco)
        });
        let assets = assets.collect::<Vec<_>>().join(",");
        let corpo = format!(r#"{{"prerelease": {previa}, "assets": [{assets}]}}"#);
        let endereco = api(&format!("releases/tags/v{numero}"));
        self.rede.responder(&endereco, 200, &[], corpo.as_bytes());
    }

    /// A lista e os arquivos de uma versão, como o projeto os assina.
    fn versao(&self, numero: &str, privada: &[u8; 32]) -> [Vec<u8>; 2] {
        let mut arquivos = Vec::new();
        let lista = Lista::empacotar(&self.pacote(numero), &mut arquivos).unwrap();
        [lista.assinar(privada).unwrap(), arquivos]
    }

    /// Só esta versão no repositório.
    fn publicar(&self, numero: &str) -> [Vec<u8>; 2] {
        let versao = self.versao(numero, &PRIVADA);
        self.publicar_com(numero, false, [&versao[0], &versao[1]]);
        self.tags(&[&format!("v{numero}")]);
        versao
    }

    fn github(&self) -> GitHub<&DeMentira> {
        GitHub::novo(&self.rede)
    }

    fn procurar(&self) -> Result<Option<String>, Falha> {
        let achada = self
            .c
            .runtimes
            .procurar(&self.github(), &Cancelamento::default())?;
        Ok(achada.map(|a| a.numero))
    }

    fn atualizar(&self) -> Result<Option<String>, Falha> {
        let cancelamento = Cancelamento::default();
        self.c
            .runtimes
            .atualizar(&self.github(), &cancelamento, &mut |_| ())
    }

    fn numero(&self) -> String {
        numero_do(&self.c.runtimes.em_vigor().unwrap()).unwrap()
    }

    /// O motivo de a atualização falhar, com o Runtime como estava e nada pela metade.
    fn recusa(&self) -> String {
        let antes = self.c.papeis();
        let motivo = match self.atualizar() {
            Err(falha) => falha.to_string(),
            outro => panic!("{outro:?}"),
        };
        assert_eq!((self.numero(), self.c.papeis()), ("0.1.0".into(), antes));
        let itens = fs::read_dir(self.c.runtimes.caminho("")).unwrap();
        let nomes = itens.map(|i| i.unwrap().file_name().into_string().unwrap());
        let restos: Vec<String> = nomes.filter(|n| n.starts_with('.')).collect();
        assert_eq!(restos, Vec::<String>::new());
        motivo
    }
}

#[test]
fn a_versao_nova_e_achada_sem_baixar_e_entra_no_clique() {
    let m = Mundo::novo();
    m.publicar("0.10.0");
    m.tags(&[
        "v0.9.0",
        "v0.10.0",
        "v0.1.0",
        "v1.0",
        "v9.0.0-rc1",
        "vitrine",
        "outra",
    ]);
    assert_eq!(m.c.runtimes.versao_achada(), None);
    assert_eq!(m.procurar(), Ok(Some("0.10.0".into())));
    let pedidos = [
        api("git/matching-refs/tags/v"),
        api("releases/tags/v0.10.0"),
    ];
    assert_eq!(m.rede.pedidos(), pedidos, "procurar não baixa nada");
    assert_eq!(m.c.runtimes.versao_achada(), Some("0.10.0".into()));

    // Com um app aberto, ele segue no Runtime dele.
    let do_app = m.c.runtimes.em_vigor().unwrap().canonicalize().unwrap();
    let aberto = usar(&do_app).unwrap();
    let passos = std::cell::RefCell::new(Vec::new());
    let entrou =
        m.c.runtimes
            .atualizar(&m.github(), &Cancelamento::default(), &mut |passo| {
                passos.borrow_mut().push(passo)
            });
    assert_eq!(entrou, Ok(Some("0.10.0".into())));
    assert_eq!(m.numero(), "0.10.0");
    assert_eq!(numero_do(&do_app).unwrap(), "0.1.0");
    assert_eq!(m.c.papeis()[1].1, Papel::Anterior);
    drop(aberto);
    let passos = passos.into_inner();
    assert_eq!(passos[0], Passo::Procurando);
    assert!(matches!(&passos[1], Passo::Baixando { versao, .. } if versao == "0.10.0"));
    let instalando = |p: &Passo| matches!(p, Passo::Instalando(..));
    assert!(passos.iter().any(instalando));

    assert_eq!(m.c.runtimes.versao_achada(), None);
    assert_eq!(m.atualizar(), Ok(None));
}

#[test]
fn nunca_entra_uma_versao_que_nao_e_mais_nova() {
    let m = Mundo::novo();
    // Bem assinada, e com outra tag: o número que vale é o da lista.
    let velha = m.versao("0.0.9", &PRIVADA);
    m.publicar_com("0.2.0", false, [&velha[0], &velha[1]]);
    m.tags(&["v0.2.0"]);
    assert!(
        m.recusa()
            .contains("a lista de arquivos da versão 0.2.0 é a da 0.0.9")
    );
    for numero in ["0.0.9", "0.1.0"] {
        m.publicar(numero);
        assert_eq!(m.atualizar(), Ok(None), "{numero}");
        let lista = m.versao(numero, &PRIVADA);
        let chaves = [ChavePublica::da_privada(&PRIVADA).unwrap()];
        let lida = Lista::conferir(&lista[0], &chaves).unwrap();
        let instalar =
            m.c.runtimes
                .instalar_publicada(&lida, &mut &lista[1][..], &|| false, &|_, _| ());
        assert!(
            instalar
                .unwrap_err()
                .contains("não é mais nova que a 0.1.0")
        );
        assert_eq!(m.numero(), "0.1.0");
    }

    // Quem voltou continua a salvo de tudo o que é mais velho que a versão de que voltou.
    m.publicar("0.5.0");
    assert_eq!(m.atualizar(), Ok(Some("0.5.0".into())));
    m.c.runtimes.voltar().unwrap();
    assert_eq!(m.numero(), "0.1.0");
    for numero in ["0.3.0", "0.5.0"] {
        m.publicar(numero);
        assert_eq!(m.procurar(), Ok(None), "{numero}");
    }
    m.publicar("0.6.0");
    assert_eq!(m.atualizar(), Ok(Some("0.6.0".into())));
}

#[test]
fn o_que_nao_confere_nao_entra() {
    let m = Mundo::novo();
    let [lista, arquivos] = m.publicar("0.2.0");
    let trocar = |lista: &[u8], arquivos: &[u8]| {
        m.publicar_com("0.2.0", false, [lista, arquivos]);
        m.recusa()
    };
    let mut adulterada = lista.clone();
    let numero = adulterada.windows(5).position(|j| j == b"0.2.0").unwrap();
    adulterada[numero] = b'9';
    assert!(trocar(&adulterada, &arquivos).contains("ou mudou depois"));
    let de_outra = m.versao("0.2.0", &OUTRA);
    assert!(trocar(&de_outra[0], &arquivos).contains("não foi assinada por quem"));
    assert!(trocar(b"<html>", &arquivos).contains("não é uma lista assinada"));

    let mut mudado = arquivos.clone();
    mudado[10] ^= 1;
    assert!(trocar(&lista, &mudado).contains("o download veio errado"));
    assert!(trocar(&lista, &arquivos[1..]).contains("o download veio errado"));
    let maior = [&arquivos[..], b"x"].concat();
    assert!(trocar(&lista, &maior).contains("passou de"));

    // A chave de reserva serve, se o Runtime em vigor a traz.
    let em_vigor = m.c.runtimes.em_vigor().unwrap();
    let duas = [PRIVADA, OUTRA].map(|p| ChavePublica::da_privada(&p).unwrap().escrever());
    fs::write(em_vigor.join(CHAVES), duas.join("\n")).unwrap();
    m.publicar_com("0.2.0", false, [&de_outra[0], &de_outra[1]]);
    assert_eq!(m.atualizar(), Ok(Some("0.2.0".into())));
}

#[test]
fn a_versao_sem_o_que_ela_promete_nao_entra() {
    let m = Mundo::novo();
    let pacote = m.pacote("0.2.0");
    fs::remove_file(pacote.join("system/framework/framework.jar")).unwrap();
    let mut arquivos = Vec::new();
    let lista = Lista::empacotar(&pacote, &mut arquivos).unwrap();
    let assinada = lista.assinar(&PRIVADA).unwrap();
    m.publicar_com("0.2.0", false, [&assinada, &arquivos]);
    m.tags(&["v0.2.0"]);
    assert!(m.recusa().contains("está incompleto"));
}

#[test]
fn a_rede_que_cai_e_quem_desiste_deixam_tudo_como_estava() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    let endereco = format!("{SITE}v0.2.0/{}", arquivos_da_versao("0.2.0")[1]);
    let guardada = m.rede.respostas.lock().unwrap()[&endereco].corpo.clone();
    m.rede
        .respostas
        .lock()
        .unwrap()
        .get_mut(&endereco)
        .unwrap()
        .estado = 0;
    assert!(m.recusa().contains("o GitHub não foi alcançado"));
    m.rede.responder(&endereco, 503, &[], b"");
    assert!(m.recusa().contains("respondeu com o erro 503"));
    m.rede.responder(&endereco, 200, &[], &guardada);

    // Desistir durante o download e durante a instalação.
    for quando in ["baixando", "instalando"] {
        let cancelamento = Cancelamento::default();
        let mut depois = 0;
        let resposta =
            m.c.runtimes
                .atualizar(&m.github(), &cancelamento, &mut |passo| {
                    depois += usize::from(cancelamento.cancelado());
                    let agora = match passo {
                        Passo::Procurando => "",
                        Passo::Baixando { .. } => "baixando",
                        Passo::Instalando(..) => "instalando",
                    };
                    if agora == quando {
                        cancelamento.cancelar();
                    }
                });
        assert_eq!(depois, 0, "{quando}: seguiu depois de a pessoa desistir");
        assert_eq!(resposta, Err(Falha::Cancelada), "{quando}");
        assert_eq!(m.numero(), "0.1.0");
    }
    assert_eq!(m.atualizar(), Ok(Some("0.2.0".into())));
}

#[test]
fn a_janela_procura_sozinha_uma_vez_por_dia() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    let do_dia = || {
        let github = m.github();
        let achada =
            m.c.runtimes
                .procurar_a_do_dia(&github, &Cancelamento::default());
        achada.map(|a| a.map(|a| a.numero))
    };
    assert_eq!(do_dia(), Ok(Some("0.2.0".into())));
    m.rede.pedidos();
    assert_eq!((do_dia(), m.rede.pedidos()), (Ok(None), Vec::new()));
    // A pessoa pode pedir quando quiser.
    assert_eq!(m.procurar(), Ok(Some("0.2.0".into())));

    let mudar = |procura: Procura| {
        let texto = procura.escrever();
        m.c.runtimes.guardar(PROCURA, &texto).unwrap();
    };
    let ontem = Some(agora() - UM_DIA);
    mudar(Procura {
        em: ontem,
        ..Procura::default()
    });
    assert!(do_dia().unwrap().is_some());
    // O limite do GitHub vale até para o pedido da pessoa.
    let limite = [("X-RateLimit-Remaining", "0"), ("Retry-After", "600")];
    let tags = api("git/matching-refs/tags/v");
    m.rede.responder(&tags, 403, &limite, b"{}");
    assert_eq!(m.procurar(), Err(Falha::Limite { segundos: 600 }));
    m.rede.pedidos();
    assert!(matches!(m.procurar(), Err(Falha::Limite { .. })));
    assert_eq!(m.rede.pedidos(), Vec::<String>::new());
    // O arquivo estragado conta como nenhum.
    m.c.runtimes.guardar(PROCURA, "{").unwrap();
    m.publicar("0.2.0");
    assert!(do_dia().unwrap().is_some());
}

#[test]
fn a_previa_e_a_que_ainda_esta_sendo_enviada_nao_sao_oferecidas() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    m.publicar_com("0.4.0", true, [b"x", b"x"]);
    let endereco = api("releases/tags/v0.3.0");
    let sem_nada = br#"{"prerelease": false, "assets": []}"#;
    m.rede.responder(&endereco, 200, &[], sem_nada);
    m.tags(&["v0.2.0", "v0.3.0", "v0.4.0", "v0.5.0"]);
    assert_eq!(m.procurar(), Ok(Some("0.2.0".into())));
}

#[test]
fn sem_chave_no_runtime_ninguem_procura() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    let em_vigor = m.c.runtimes.em_vigor().unwrap();
    fs::write(em_vigor.join(CHAVES), "# nenhuma ainda\n").unwrap();
    assert!(!m.c.runtimes.sabe_atualizar());
    let github = m.github();
    let do_dia =
        m.c.runtimes
            .procurar_a_do_dia(&github, &Cancelamento::default());
    assert_eq!(do_dia, Ok(None));
    assert!(m.recusa().contains("ainda não tem a chave"));
    assert_eq!(m.rede.pedidos(), Vec::<String>::new());
}
