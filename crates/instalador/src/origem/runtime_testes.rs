// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A atualização do Runtime contra um GitHub de mentira. Com a rede do sistema e o comando de verdade, é o
//! `scripts/teste_versoes.py`.

use std::collections::HashMap;
use std::sync::Mutex;

use instalacao::runtime::usar;

use super::*;
use crate::origem::testes::{DeMentira, asset};
use crate::runtimes::Papel;
use crate::runtimes::lista::testes::{baixadas, empacotar};
use crate::runtimes::testes::{COMMIT_A, COMMIT_B, Cenario, com_numero};

const SITE: &str = "https://github.com/waldirjunior/apk-runtime/releases/download/";
const PRIVADA: [u8; 32] = [7; 32];
const OUTRA: [u8; 32] = [8; 32];

/// O endereço na API do GitHub.
fn api(caminho: &str) -> String {
    let projeto = "https://github.com/waldirjunior/apk-runtime";
    let na_api = projeto.replace("github.com/", "api.github.com/repos/");
    format!("{na_api}/{caminho}")
}

fn sem_ressalva(entrou: Feito<String>) -> String {
    assert_eq!(entrou.ressalva, None);
    entrou.feito
}

/// Um Runtime 0.1.0 em vigor, que aceita a chave dos testes, e o repositório do projeto.
struct Mundo {
    c: Cenario,
    rede: DeMentira,
    /// O que o GitHub diz de cada versão, pela tag. No ar estão só as da última chamada de `tags`.
    versoes: Mutex<HashMap<String, String>>,
}

/// Onde a API lista as versões publicadas.
const VERSOES: &str = "releases?per_page=100&page=1";

impl Mundo {
    fn novo() -> Mundo {
        Mundo::que_aceita(&Mundo::chaves(&[&PRIVADA]))
    }

    /// O mesmo, com este arquivo de chaves no Runtime em vigor.
    fn que_aceita(chaves: &str) -> Mundo {
        let m = Mundo {
            c: Cenario::novo(),
            rede: DeMentira::default(),
            versoes: Mutex::default(),
        };
        let pacote = m.pacote("0.1.0");
        fs::write(pacote.join(CHAVES), chaves).unwrap();
        m.c.runtimes.instalar(&pacote).unwrap();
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
        let versoes = self.versoes.lock().unwrap();
        let no_ar: Vec<&str> = numeros
            .iter()
            .filter_map(|tag| versoes.get(*tag).map(String::as_str))
            .collect();
        let corpo = format!("[{}]", no_ar.join(","));
        self.rede
            .responder(&api(VERSOES), 200, &[], corpo.as_bytes());
    }

    /// Envia esses arquivos, pelo nome, à versão dada, que ainda não está no ar.
    fn anexar(&self, numero: &str, previa: bool, anexos: &[(String, Vec<u8>)]) {
        let assets = anexos.iter().map(|(nome, conteudo)| {
            let endereco = format!("{SITE}v{numero}/{nome}");
            self.rede.responder(&endereco, 200, &[], conteudo);
            asset(nome, conteudo.len(), "null", &endereco)
        });
        let assets = assets.collect::<Vec<_>>().join(",");
        let corpo = format!(
            r#"{{"tag_name": "v{numero}", "draft": false, "prerelease": {previa}, "assets": [{assets}]}}"#
        );
        let mut versoes = self.versoes.lock().unwrap();
        versoes.insert(format!("v{numero}"), corpo);
    }

    /// A lista assinada de um pacote e, com o nome de cada uma, as partes, publicadas como as da versão dada.
    fn assinar(&self, pacote: &Path, privada: &[u8; 32], como: &str) -> Vec<(String, Vec<u8>)> {
        let pasta = self.c.pasta.join("partes");
        let lista = empacotar(pacote, &pasta).unwrap();
        let assinada = lista.assinar(privada).unwrap();
        let partes = lista.partes.iter().map(|parte| {
            let conteudo = fs::read(pasta.join(&parte.nome)).unwrap();
            (arquivo_da_parte(como, &parte.nome), conteudo)
        });
        [(arquivo_da_lista(como), assinada)]
            .into_iter()
            .chain(partes)
            .collect()
    }

    /// Só esta versão no repositório.
    fn publicar(&self, numero: &str) -> Vec<(String, Vec<u8>)> {
        let versao = self.assinar(&self.pacote(numero), &PRIVADA, numero);
        self.anexar(numero, false, &versao);
        self.tags(&[&format!("v{numero}")]);
        versao
    }

    fn espera(&self) -> std::path::PathBuf {
        self.c.pasta.join("Instalacoes/espera")
    }

    fn github(&self) -> GitHub<&DeMentira> {
        GitHub::novo(&self.rede, self.espera())
    }

    fn procurar(&self) -> Result<Procurada<String>, Falha> {
        let achada = self
            .c
            .runtimes
            .procurar(&self.github(), &Cancelamento::default())?;
        achada.seguir(|a| Ok(a.numero().to_owned()))
    }

    /// O que a procura que a janela faz sozinha achou; nada se não era a hora.
    fn procurar_a_do_dia(&self) -> Result<Option<Procurada<String>>, Falha> {
        let (github, desistir) = (self.github(), Cancelamento::default());
        let achada = self.c.runtimes.procurar_a_do_dia(&github, &desistir)?;
        achada
            .map(|a| a.seguir(|a| Ok(a.numero().to_owned())))
            .transpose()
    }

    fn atualizar(&self) -> Result<Procurada<String>, Falha> {
        let cancelamento = Cancelamento::default();
        let entrou = self
            .c
            .runtimes
            .atualizar(&self.github(), &cancelamento, &mut |_| ())?;
        entrou.seguir(|entrou| Ok(sem_ressalva(entrou)))
    }

    fn numero(&self) -> String {
        numero_do(&self.c.runtimes.em_vigor().unwrap()).unwrap()
    }

    /// O motivo de a atualização falhar ou de a versão nova ser recusada, com o Runtime como estava e nada
    /// pela metade.
    fn recusa(&self) -> String {
        let antes = self.c.papeis();
        let motivo = match self.atualizar() {
            Err(falha) => falha.to_string(),
            Ok(Procurada::Recusada { motivo, .. }) => motivo,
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
    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.10.0".into())));
    let pedidos = [
        api(VERSOES),
        format!("{SITE}v0.10.0/{}", arquivo_da_lista("0.10.0")),
    ];
    assert_eq!(m.rede.pedidos(), pedidos, "procurar só baixa a lista");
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
    assert_eq!(
        entrou.unwrap().nova().map(sem_ressalva),
        Some("0.10.0".into())
    );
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
    assert_eq!(m.atualizar(), Ok(Procurada::Nenhuma));
}

#[test]
fn nunca_entra_uma_versao_que_nao_e_mais_nova() {
    let m = Mundo::novo();
    // Bem assinada, e com outra tag: o número que vale é o da lista.
    let velha = m.assinar(&m.pacote("0.0.9"), &PRIVADA, "0.2.0");
    m.anexar("0.2.0", false, &velha);
    m.tags(&["v0.2.0"]);
    assert!(m.recusa().contains("a lista de arquivos dela é a da 0.0.9"));
    for numero in ["0.0.9", "0.1.0"] {
        m.publicar(numero);
        assert_eq!(m.atualizar(), Ok(Procurada::Nenhuma), "{numero}");
        let pasta = m.c.pasta.join("partes");
        let lista = empacotar(&m.pacote(numero), &pasta).unwrap();
        let fontes = baixadas(&lista, &pasta);
        let instalar =
            m.c.runtimes
                .instalar_publicada(&lista, fontes, Para::Atualizar, &|| false, &|_, _| ());
        match numero {
            "0.1.0" => assert_eq!(instalar, Ok(None), "já está em vigor"),
            _ => assert!(
                instalar
                    .unwrap_err()
                    .contains("não é mais nova que a 0.1.0")
            ),
        }
        assert_eq!(m.numero(), "0.1.0");
    }

    // Quem voltou continua a salvo de tudo o que é mais velho que a versão de que voltou.
    m.publicar("0.5.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.5.0".into())));
    m.c.voltar().unwrap();
    assert_eq!(m.numero(), "0.1.0");
    for numero in ["0.3.0", "0.5.0"] {
        m.publicar(numero);
        assert_eq!(
            m.procurar(),
            Ok(Procurada::Nova("0.5.0".into())),
            "{numero}"
        );
    }
    m.publicar("0.6.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.6.0".into())));
}

#[test]
fn o_que_nao_confere_nao_entra() {
    let m = Mundo::novo();
    let certa = m.publicar("0.2.0");
    // O anexo 0 é a lista, e o último, a parte com o nosso código, que mudou.
    let trocar = |qual: usize, conteudo: &[u8]| {
        let mut anexos = certa.clone();
        anexos[qual].1 = conteudo.to_vec();
        m.anexar("0.2.0", false, &anexos);
        m.tags(&["v0.2.0"]);
        m.recusa()
    };
    let lista = &certa[0].1;
    let mut adulterada = lista.clone();
    let numero = adulterada.windows(5).position(|j| j == b"0.2.0").unwrap();
    adulterada[numero] = b'9';
    assert!(trocar(0, &adulterada).contains("ou mudou depois"));
    let de_outra = m.assinar(&m.pacote("0.2.0"), &OUTRA, "0.2.0");
    assert!(trocar(0, &de_outra[0].1).contains("não foi assinada por uma chave"));
    assert!(trocar(0, b"<html>").contains("não é uma lista assinada"));

    let ultima = certa.len() - 1;
    let parte = &certa[ultima].1;
    let mut mudada = parte.clone();
    mudada[10] ^= 1;
    assert!(trocar(ultima, &mudada).contains("o download veio errado"));
    assert!(trocar(ultima, &parte[1..]).contains("o download veio errado"));
    let maior = [&parte[..], b"x"].concat();
    assert!(trocar(ultima, &maior).contains("passou de"));
    m.anexar("0.2.0", false, &certa[..ultima]);
    m.tags(&["v0.2.0"]);
    assert!(m.recusa().contains("não tem o arquivo APK-Runtime-0.2.0-"));

    // Uma segunda chave serve, se o Runtime em vigor a traz.
    drop(m);
    let m = Mundo::que_aceita(&Mundo::chaves(&[&PRIVADA, &OUTRA]));
    m.anexar("0.2.0", false, &de_outra);
    m.tags(&["v0.2.0"]);
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
}

#[test]
fn so_se_baixa_a_parte_que_nao_esta_no_disco() {
    let m = Mundo::novo();
    // O pacote de mentira tem o número em todo arquivo; aqui só muda o que é nosso.
    let nova = |numero: &str, jar: &str| {
        let pacote = m.pacote(numero);
        let em_vigor = m.c.runtimes.em_vigor().unwrap();
        for igual in [
            "system/lib64/libart.dylib",
            "apex/com.android.art/javalib/core-oj.jar",
        ] {
            fs::copy(em_vigor.join(igual), pacote.join(igual)).unwrap();
        }
        fs::write(pacote.join("system/framework/framework.jar"), jar).unwrap();
        m.anexar(numero, false, &m.assinar(&pacote, &PRIVADA, numero));
        m.tags(&[&format!("v{numero}")]);
    };
    let baixadas = || {
        let pedidos = m.rede.pedidos();
        let partes = pedidos.iter().filter_map(|p| p.strip_suffix(".parte"));
        let nomes = partes.map(|p| p.rsplit_once(std::env::consts::ARCH).unwrap().1);
        nomes.map(|n| n[1..].to_owned()).collect::<Vec<_>>()
    };
    nova("0.2.0", "0.1.0");
    let total = std::cell::Cell::new(0);
    let entrou =
        m.c.runtimes
            .atualizar(&m.github(), &Cancelamento::default(), &mut |passo| {
                if let Passo::Baixando { total: t, .. } = passo {
                    total.set(t);
                }
            });
    assert_eq!(
        entrou.unwrap().nova().map(sem_ressalva),
        Some("0.2.0".into())
    );
    assert_eq!(baixadas(), ["apk-runtime"]);
    let parte = m.c.pasta.join("partes/apk-runtime");
    assert_eq!(total.get(), fs::metadata(parte).unwrap().len());

    // A parte mexida é baixada, e a versão nova sai inteira.
    let jar = "system/framework/framework.jar";
    let em_vigor = m.c.runtimes.em_vigor().unwrap().canonicalize().unwrap();
    let anterior = m.c.papeis()[1].0.clone();
    for pasta in [em_vigor, m.c.runtimes.caminho(&anterior)] {
        fs::write(pasta.join(jar), "mexido").unwrap();
    }
    nova("0.3.0", "0.1.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.3.0".into())));
    assert_eq!(baixadas(), ["android", "apk-runtime"]);
    let entregue = m.c.runtimes.em_vigor().unwrap().join(jar);
    assert_eq!(fs::read_to_string(entregue).unwrap(), "0.1.0");

    // A que está só na guardada para voltar também serve.
    nova("0.4.0", "outro");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.4.0".into())));
    assert_eq!(baixadas(), ["android", "apk-runtime"]);
    nova("0.5.0", "0.1.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.5.0".into())));
    assert_eq!(baixadas(), ["apk-runtime"]);
}

#[test]
fn a_versao_sem_o_que_ela_promete_nao_entra() {
    let m = Mundo::novo();
    let pacote = m.pacote("0.2.0");
    fs::remove_file(pacote.join("system/framework/framework.jar")).unwrap();
    m.anexar("0.2.0", false, &m.assinar(&pacote, &PRIVADA, "0.2.0"));
    m.tags(&["v0.2.0"]);
    assert!(m.recusa().contains("está incompleto"));
}

#[test]
fn a_rede_que_cai_e_quem_desiste_deixam_tudo_como_estava() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    let endereco = format!("{SITE}v0.2.0/{}", arquivo_da_parte("0.2.0", "apk-runtime"));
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
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
}

#[test]
fn a_janela_procura_sozinha_uma_vez_por_dia() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    let do_dia = || m.procurar_a_do_dia();
    assert_eq!(do_dia(), Ok(Some(Procurada::Nova("0.2.0".into()))));
    m.rede.pedidos();
    assert_eq!((do_dia(), m.rede.pedidos()), (Ok(None), Vec::new()));
    // A pessoa pode pedir quando quiser.
    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.2.0".into())));

    let mudar = |procura: Procura| {
        let texto = || Some(procura.escrever());
        m.c.runtimes.guardar(PROCURA, texto).unwrap();
    };
    let ontem = Some(agora() - UM_DIA);
    mudar(Procura {
        em: ontem,
        ..Procura::default()
    });
    assert!(do_dia().unwrap().is_some());
    // O limite do GitHub vale até para o pedido da pessoa.
    let limite = [("X-RateLimit-Remaining", "0"), ("Retry-After", "600")];
    m.rede.responder(&api(VERSOES), 403, &limite, b"{}");
    assert_eq!(m.procurar(), Err(Falha::Limite { segundos: 600 }));
    m.rede.pedidos();
    assert!(matches!(m.procurar(), Err(Falha::Limite { .. })));
    assert_eq!(m.rede.pedidos(), Vec::<String>::new());
    // O arquivo estragado conta como nenhum.
    fs::write(m.espera(), "x").unwrap();
    fs::write(m.c.runtimes.caminho(PROCURA), "{").unwrap();
    m.publicar("0.2.0");
    assert!(do_dia().unwrap().is_some());
}

#[test]
fn a_previa_e_a_que_ainda_esta_sendo_enviada_nao_sao_oferecidas() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    m.anexar("0.4.0", true, &[(arquivo_da_lista("0.4.0"), b"x".to_vec())]);
    m.anexar("0.3.0", false, &[]);
    m.tags(&["v0.2.0", "v0.3.0", "v0.4.0", "v0.5.0"]);
    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.2.0".into())));
}

#[test]
fn sem_chave_no_runtime_ninguem_procura() {
    let m = Mundo::que_aceita("# nenhuma ainda\n");
    m.publicar("0.2.0");
    assert!(!m.c.runtimes.sabe_atualizar());
    assert_eq!(m.procurar_a_do_dia(), Ok(None));
    assert!(m.recusa().contains("ainda não tem a chave"));
    assert_eq!(m.rede.pedidos(), Vec::<String>::new());
}

const TERCEIRA: [u8; 32] = [9; 32];

impl Mundo {
    fn chaves(privadas: &[&[u8; 32]]) -> String {
        let publicas = privadas
            .iter()
            .map(|p| ChavePublica::da_privada(p).unwrap().escrever());
        publicas.collect::<Vec<_>>().join("\n")
    }

    /// Publica uma versão com estas chaves dentro, assinada por esta. As tags ficam para o teste.
    fn com_chaves(&self, numero: &str, dentro: &[&[u8; 32]], por: &[u8; 32]) {
        let pacote = self.pacote(numero);
        fs::write(pacote.join(CHAVES), Mundo::chaves(dentro)).unwrap();
        self.anexar(numero, false, &self.assinar(&pacote, por, numero));
    }
}

/// Uma troca de chave: a 0.2.0, assinada por uma das que o Runtime tem, trouxe uma nova, que assina as
/// seguintes.
#[test]
fn quem_pulou_a_troca_de_chave_chega_a_mais_nova_em_dois_passos() {
    let m = Mundo::que_aceita(&Mundo::chaves(&[&PRIVADA, &OUTRA]));
    m.com_chaves("0.2.0", &[&OUTRA, &TERCEIRA], &OUTRA);
    let depois: Vec<String> = (3..=VERSOES_DO_RUNTIME + 1)
        .map(|n| format!("0.{n}.0"))
        .collect();
    let ultima = depois.last().unwrap();
    for numero in &depois {
        m.com_chaves(numero, &[&OUTRA, &TERCEIRA], &TERCEIRA);
    }
    let mut tags = vec!["v0.2.0".to_owned()];
    tags.extend(depois.iter().map(|n| format!("v{n}")));
    m.tags(&tags.iter().map(String::as_str).collect::<Vec<_>>());

    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.2.0".into())));
    assert_eq!(m.c.runtimes.versao_achada(), Some("0.2.0".into()));
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
    // A janela não espera um dia para saber da que ela passou a reconhecer.
    let ultima = Procurada::Nova(ultima.clone());
    assert_eq!(m.procurar_a_do_dia(), Ok(Some(ultima.clone())));
    assert_eq!(m.atualizar(), Ok(ultima));
}

/// Além do limite, a pessoa fica sabendo que há uma nova e o que fazer.
#[test]
fn sem_nenhuma_que_a_chave_reconheca_a_mais_nova_e_dita_como_recusada() {
    let m = Mundo::novo();
    m.com_chaves("0.2.0", &[&OUTRA], &PRIVADA);
    let depois: Vec<String> = (3..=VERSOES_DO_RUNTIME + 2)
        .map(|n| format!("0.{n}.0"))
        .collect();
    for numero in &depois {
        m.com_chaves(numero, &[&OUTRA], &OUTRA);
    }
    let mut tags = vec!["v0.2.0".to_owned()];
    tags.extend(depois.iter().map(|n| format!("v{n}")));
    m.tags(&tags.iter().map(String::as_str).collect::<Vec<_>>());
    let Ok(Procurada::Recusada { versao, motivo }) = m.procurar() else {
        panic!("{:?}", m.procurar());
    };
    assert_eq!(Some(&versao), depois.last());
    let texto = recusada(&versao, &motivo);
    assert!(
        texto.contains("uma chave que o APK Runtime reconhece")
            && texto.contains(PROJETO.trim_start_matches("https://")),
        "{texto}"
    );
    assert_eq!(m.c.runtimes.versao_achada(), None, "não vira sinal");
    assert_eq!(m.recusa(), motivo);
}

/// A 0.2.0 tirou a chave que vazou. Voltar para a 0.1.0 não a traz de novo.
#[test]
fn a_chave_retirada_nao_volta_com_a_versao_anterior() {
    let m = Mundo::novo();
    m.com_chaves("0.2.0", &[&OUTRA], &PRIVADA);
    m.tags(&["v0.2.0"]);
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
    m.com_chaves("0.9.0", &[&PRIVADA], &PRIVADA);
    m.tags(&["v0.9.0"]);
    assert!(matches!(m.atualizar(), Ok(Procurada::Recusada { .. })));
    m.c.voltar().unwrap();
    assert_eq!(m.numero(), "0.1.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
    m.c.voltar().unwrap();
    m.com_chaves("0.10.0", &[&OUTRA], &OUTRA);
    m.tags(&["v0.9.0", "v0.10.0"]);
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.10.0".into())));
}

/// O limite é por endereço de internet: o que um app recebeu vale para o Runtime, e o contrário.
#[test]
fn a_espera_do_github_e_uma_so_para_os_apps_e_para_o_runtime() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    let instalador = crate::Instalador::novo(m.c.pasta.join("Instalacoes"));
    let apk = m.c.pasta.join("a.apk");
    let de_quem = crate::assinatura::testes::Chave(1);
    fs::write(&apk, crate::apk::testes::apk_de("a.b", 1, &de_quem)).unwrap();
    instalador.instalar(&apk).unwrap();
    let origem = crate::origem::Origem {
        dono: "dono".into(),
        repositorio: "repo".into(),
        comeco: "v".into(),
        arquivo: "a.apk".into(),
    };
    instalador
        .ligar("a.b", origem, &Cancelamento::default())
        .unwrap();
    let do_app = "https://api.github.com/repos/dono/repo/git/matching-refs/tags/v";
    let limite = [("Retry-After", "600")];
    m.rede.responder(do_app, 429, &limite, b"{}");
    let (github, desistir) = (m.github(), Cancelamento::default());
    let limitada = Err(Falha::Limite { segundos: 600 });
    assert_eq!(instalador.procurar("a.b", &github, &desistir), limitada);
    m.rede.pedidos();
    assert!(matches!(m.procurar(), Err(Falha::Limite { .. })));
    assert_eq!(m.procurar_a_do_dia(), Ok(None));
    assert_eq!(m.rede.pedidos(), Vec::<String>::new());

    fs::remove_file(m.espera()).unwrap();
    m.rede.responder(&api(VERSOES), 429, &limite, b"{}");
    assert!(matches!(m.procurar(), Err(Falha::Limite { .. })));
    m.rede.pedidos();
    assert_eq!(
        instalador.procurar_as_do_dia(&github, &desistir),
        Ok(vec![])
    );
    assert_eq!(m.rede.pedidos(), Vec::<String>::new());
}

const FRAMEWORK: &str = "system/framework/framework.jar";

/// Um arquivo que falta, um vazio e um trocado: a versão em uso é refeita, sem baixar o que o disco tem.
#[test]
fn a_versao_em_uso_que_mudou_e_refeita_a_pedido() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
    let framework = m.c.runtimes.em_vigor().unwrap().join(FRAMEWORK);
    let mudar = [|| None, || Some(""), || Some("0.2.1")];
    for conteudo in mudar.map(|m| m()) {
        assert!(m.c.runtimes.em_vigor_confere(&|| false).unwrap());
        assert_eq!(m.procurar(), Ok(Procurada::Nenhuma));
        match conteudo {
            None => fs::remove_file(&framework).unwrap(),
            Some(conteudo) => fs::write(&framework, conteudo).unwrap(),
        }
        assert!(!m.c.runtimes.em_vigor_confere(&|| false).unwrap());
        assert_eq!(m.procurar(), Ok(Procurada::Nova("0.2.0".into())));
        assert_eq!(m.c.runtimes.versao_achada(), Some("0.2.0".into()));
        // Com um app aberto nela, isso é dito antes de baixar.
        let em_vigor = m.c.runtimes.em_vigor().unwrap().canonicalize().unwrap();
        let app = usar(&em_vigor).unwrap();
        m.rede.pedidos();
        let motivo = m.atualizar().unwrap_err().to_string();
        assert!(motivo.contains("feche os apps"), "{motivo}");
        let pedidos = m.rede.pedidos();
        assert!(
            !pedidos.iter().any(|p| p.ends_with(".parte")),
            "{pedidos:?}"
        );
        drop(app);

        assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
        assert_eq!(fs::read_to_string(&framework).unwrap(), "0.2.0");
        assert_eq!(m.c.runtimes.versao_achada(), None);
        assert_eq!(m.c.papeis().len(), 2);
    }
    // Uma mais velha não entra nem no lugar da que mudou.
    fs::write(&framework, "").unwrap();
    m.publicar("0.1.5");
    assert_eq!(m.procurar(), Ok(Procurada::Nenhuma));
}

/// O Runtime que vem com o programa conserta na hora, e é mais velho. A versão de antes pode voltar.
#[test]
fn quem_foi_consertado_com_uma_versao_velha_nao_fica_preso_nela() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
    let framework = m.c.runtimes.em_vigor().unwrap().join(FRAMEWORK);
    for faltando in [true, false] {
        if faltando {
            fs::remove_file(&framework).unwrap();
        } else {
            fs::write(&framework, "").unwrap();
        }
        let do_programa = m.pacote("0.1.0");
        let falta = m.c.runtimes.falta(&do_programa);
        assert_eq!(
            falta,
            faltando.then_some(crate::runtimes::Falta::Incompleto)
        );
        m.c.runtimes.instalar(&do_programa).unwrap();
        assert_eq!(m.numero(), "0.1.0");
        m.publicar("0.2.0");
        if faltando {
            let sozinha = Ok(Some(Procurada::Nova("0.2.0".into())));
            assert_eq!(m.procurar_a_do_dia(), sozinha);
        }
        assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
        assert_eq!(fs::read_to_string(&framework).unwrap(), "0.2.0");
    }
}

/// A 0.3.0 está no ar e no disco, e em uso está a 0.1.0: a procura a pedido não diz que ela é a mais nova.
#[test]
fn quem_voltou_acha_a_versao_guardada_so_quando_pede_e_nao_a_baixa() {
    let m = Mundo::novo();
    m.publicar("0.3.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.3.0".into())));
    m.c.voltar().unwrap();
    assert_eq!(m.numero(), "0.1.0");
    assert_eq!(m.procurar_a_do_dia(), Ok(Some(Procurada::Nenhuma)));
    assert_eq!(m.c.runtimes.versao_achada(), None);

    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.3.0".into())));
    assert_eq!(m.c.runtimes.versao_achada(), Some("0.3.0".into()));
    m.rede.pedidos();
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.3.0".into())));
    let pedidos = m.rede.pedidos();
    assert!(
        !pedidos.iter().any(|p| p.ends_with(".parte")),
        "{pedidos:?}"
    );
    assert_eq!(
        (m.numero(), m.c.runtimes.versao_achada()),
        ("0.3.0".into(), None)
    );

    // A guardada que mudou não serve: a mesma é baixada, e uma mais velha que ela continua a não entrar.
    m.c.voltar().unwrap();
    let guardada = m.c.runtimes.caminho(&m.c.papeis()[1].0);
    fs::write(guardada.join(FRAMEWORK), "").unwrap();
    // Sozinha, a janela não lê os Runtimes, e para ela a pessoa só voltou.
    assert_eq!(m.procurar_a_do_dia(), Ok(Some(Procurada::Nenhuma)));
    m.publicar("0.2.0");
    assert_eq!(m.procurar(), Ok(Procurada::Nenhuma));
    m.publicar("0.3.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.3.0".into())));
    assert!(m.c.runtimes.em_vigor_confere(&|| false).unwrap());
}

/// Um arquivo do Runtime mais novo que se estragou não diz que ele não tem chave nem que não tem número.
#[test]
fn as_chaves_e_o_numero_nao_dependem_do_runtime_que_se_estragou() {
    let m = Mundo::novo();
    m.publicar("0.3.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.3.0".into())));
    let estragos = [None, Some(""), Some("lixo")];
    for (arquivo, conteudo) in [CHAVES, "versao"]
        .into_iter()
        .flat_map(|a| estragos.map(|c| (a, c)))
    {
        let arquivo = m.c.runtimes.em_vigor().unwrap().join(arquivo);
        match conteudo {
            None => fs::remove_file(&arquivo).unwrap(),
            Some(conteudo) => fs::write(&arquivo, conteudo).unwrap(),
        }
        let caso = format!("{} com {conteudo:?}", arquivo.display());
        assert_eq!(m.c.runtimes.numero_em_vigor(), Some("0.3.0".into()));
        assert_eq!(m.c.runtimes.falta(&m.pacote("0.1.5")), None, "{caso}");
        m.publicar("0.1.5");
        assert_eq!(m.atualizar(), Ok(Procurada::Nenhuma), "{caso}");
        m.publicar("0.3.0");
        assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.3.0".into())), "{caso}");
        assert!(m.c.runtimes.em_vigor_confere(&|| false).unwrap(), "{caso}");
    }
}

/// A 0.2.0 tirou a chave que vazou. O estrago dela, com a 0.1.0 inteira ao lado, não a traz de novo.
#[test]
fn a_chave_retirada_nao_volta_com_um_estrago() {
    let m = Mundo::novo();
    m.com_chaves("0.2.0", &[&OUTRA], &PRIVADA);
    m.tags(&["v0.2.0"]);
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
    m.com_chaves("0.9.0", &[&PRIVADA], &PRIVADA);
    m.tags(&["v0.9.0"]);
    let da_nova = m.c.runtimes.em_vigor().unwrap().join(CHAVES);
    fs::remove_file(&da_nova).unwrap();
    assert!(matches!(m.atualizar(), Ok(Procurada::Recusada { .. })));
    // Nem com a 0.1.0 posta no lugar dela, nem com a 0.2.0 fora do disco.
    m.c.runtimes.instalar(&m.pacote("0.1.0")).unwrap();
    m.c.runtimes.instalar(&m.pacote("0.1.1")).unwrap();
    m.c.runtimes.instalar(&m.pacote("0.1.2")).unwrap();
    assert_eq!(m.c.papeis().len(), 2);
    assert!(matches!(m.atualizar(), Ok(Procurada::Recusada { .. })));
    m.publicar("0.1.9");
    assert_eq!(m.atualizar(), Ok(Procurada::Nenhuma));
}

/// Quem já tem o APK Runtime não tem o arquivo do estado, e ele também pode se estragar.
#[test]
fn sem_o_estado_vale_o_que_os_runtimes_inteiros_dizem() {
    let m = Mundo::novo();
    m.com_chaves("0.2.0", &[&OUTRA], &PRIVADA);
    m.tags(&["v0.2.0"]);
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
    m.c.voltar().unwrap();
    let arquivo = m.c.runtimes.caminho("estado");
    fs::remove_file(&arquivo).unwrap();
    assert!(m.c.runtimes.sabe_atualizar());
    let certo = fs::read_to_string(&arquivo).unwrap();
    assert!(certo.contains(&Mundo::chaves(&[&OUTRA])), "{certo}");
    let mexido = certo.replace("0.2.0", "0.0.2");
    assert_ne!(mexido, certo);
    for conteudo in [
        None,
        Some(""),
        Some("{}"),
        Some(&certo[..40]),
        Some(&mexido),
    ] {
        match conteudo {
            None => fs::remove_file(&arquivo).unwrap(),
            Some(conteudo) => fs::write(&arquivo, conteudo).unwrap(),
        }
        assert_eq!(m.c.runtimes.falta(&m.pacote("0.2.0")), None, "ela voltou");
        assert_eq!(fs::read_to_string(&arquivo).unwrap(), certo, "é refeito");
    }

    // A guardada estragada não diz nada: valem a em vigor e as chaves dela.
    let guardada = m.c.runtimes.caminho(&m.c.papeis()[1].0);
    fs::write(guardada.join(FRAMEWORK), "").unwrap();
    fs::remove_file(&arquivo).unwrap();
    let falta = m.c.runtimes.falta(&m.pacote("0.2.0"));
    assert_eq!(falta, Some(crate::runtimes::Falta::MaisVelho));
    m.publicar("0.1.5");
    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.1.5".into())));
}

/// Um Runtime de antes do estado troca as versões sem o escrever: o que ele diz do que está em vigor não vale
/// mais, e o que já tinha entrado, sim.
#[test]
fn a_troca_de_quem_nao_conhece_o_estado_e_percebida() {
    let m = Mundo::novo();
    m.com_chaves("0.2.0", &[&OUTRA], &PRIVADA);
    m.tags(&["v0.2.0"]);
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
    let arquivo = m.c.runtimes.caminho("estado");
    let de_antes = fs::read(&arquivo).unwrap();
    m.c.voltar().unwrap();
    fs::write(&arquivo, de_antes).unwrap();
    assert_eq!(m.c.runtimes.numero_em_vigor(), Some("0.1.0".into()));
    assert_eq!(m.c.runtimes.falta(&m.pacote("0.2.0")), None);
    m.com_chaves("0.9.0", &[&PRIVADA], &PRIVADA);
    m.tags(&["v0.9.0"]);
    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.2.0".into())));
}

/// O estado vale quando a troca vale, também se quem a fazia morreu no meio.
#[test]
fn o_estado_sobrevive_a_uma_morte_no_meio_da_troca() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
    let r = &m.c.runtimes;
    let nomes: Vec<String> = m.c.papeis().into_iter().map(|p| p.0).collect();
    let depois = fs::read(r.caminho("estado")).unwrap();
    m.c.voltar().unwrap();
    let voltou = fs::read(r.caminho("estado")).unwrap();
    let anotar = |sai: &str, entra: &str, estado: &[u8]| {
        fs::write(r.caminho("estado-da-troca"), estado).unwrap();
        fs::write(r.caminho("troca"), format!("{sai}\n{entra}\n")).unwrap();
    };
    // Antes de o link mudar, vale o de antes.
    anotar(&nomes[1], &nomes[0], &depois);
    r.guardar("outro", || None).unwrap();
    assert_eq!(fs::read(r.caminho("estado")).unwrap(), voltou);
    // Depois, o anotado: nada ainda está escrito, e quem só lê o conclui.
    fs::write(r.caminho("estado"), &depois).unwrap();
    anotar(&nomes[0], &nomes[1], &voltou);
    assert_eq!(r.falta(&m.pacote("0.2.0")), None, "ela voltou");
    assert_eq!(fs::read(r.caminho("estado")).unwrap(), voltou);
    assert!(!r.caminho("troca").exists());
}

/// A 0.2.0 se estragou, e a do programa, mais velha, a consertou. O DMG da 0.2.0 a traz de volta.
#[test]
fn a_guardada_estragada_nao_segura_o_runtime_que_um_dmg_traz() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    for arquivo in [CHAVES, FRAMEWORK] {
        assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.2.0".into())));
        fs::write(m.c.runtimes.em_vigor().unwrap().join(arquivo), "").unwrap();
        m.c.runtimes.instalar(&m.pacote("0.1.0")).unwrap();
        let falta = m.c.runtimes.falta(&m.pacote("0.2.0"));
        assert_eq!(falta, Some(crate::runtimes::Falta::MaisVelho), "{arquivo}");
        m.publicar("0.2.0");
        let sozinha = Ok(Some(Procurada::Nova("0.2.0".into())));
        assert_eq!(m.procurar_a_do_dia(), sozinha, "{arquivo}");
    }
}

/// O terminal e a janela pedem a versão nova ao mesmo tempo, e ela é a guardada: um não desfaz o que o outro fez.
#[test]
fn dois_pedidos_da_guardada_a_deixam_em_vigor() {
    let m = Mundo::novo();
    m.publicar("0.3.0");
    assert_eq!(m.atualizar(), Ok(Procurada::Nova("0.3.0".into())));
    for _ in 0..5 {
        m.c.voltar().unwrap();
        let juntos = std::sync::Barrier::new(2);
        let pedir = || {
            let github = m.github();
            juntos.wait();
            let desistir = Cancelamento::default();
            m.c.runtimes.atualizar(&github, &desistir, &mut |_| ())
        };
        let ditos = std::thread::scope(|s| {
            let outro = s.spawn(pedir);
            [pedir(), outro.join().unwrap()]
        });
        assert_eq!(m.numero(), "0.3.0", "{ditos:?}");
        for dito in ditos {
            assert!(
                matches!(&dito, Ok(Procurada::Nenhuma))
                    || matches!(&dito, Ok(Procurada::Nova(f)) if f.feito == "0.3.0"),
                "{dito:?}"
            );
        }
    }
}

/// Outro comando põe a mesma versão em vigor enquanto a janela lê a lista dela.
#[test]
fn a_procura_que_cruza_com_uma_instalacao_nao_diz_que_arquivos_mudaram() {
    let m = Mundo::novo();
    m.publicar("0.2.0");
    let nova = m.c.pasta.join("a-nova");
    fs::rename(m.pacote("0.2.0"), &nova).unwrap();
    let pasta = m.c.runtimes.caminho("");
    let pedacos = std::sync::atomic::AtomicU32::new(0);
    let na_lista = move || {
        // O primeiro pedaço é o da API.
        if pedacos.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 1 {
            let outro = Runtimes::novo(pasta.clone());
            outro.instalar(&nova).unwrap();
        }
    };
    *m.rede.a_cada_pedaco.lock().unwrap() = Some(Box::new(na_lista));
    assert_eq!(m.procurar_a_do_dia(), Ok(Some(Procurada::Nenhuma)));
    assert_eq!(m.numero(), "0.2.0");
    assert_eq!(m.c.runtimes.versao_achada(), None);
}

/// A faixa dos arquivos que mudaram só vem de uma procura que os viu assim, e sai com a conferência que os vê
/// certos. A da versão nova fica.
#[test]
fn a_conferencia_que_acha_tudo_inteiro_apaga_o_sinal_do_que_mudou() {
    let m = Mundo::novo();
    let framework = m.c.runtimes.em_vigor().unwrap().join(FRAMEWORK);
    let certo = fs::read(&framework).unwrap();
    m.publicar("0.1.0");
    fs::write(&framework, "").unwrap();
    let conferir = || m.c.runtimes.conferir_o_em_vigor(&Cancelamento::default());
    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.1.0".into())));
    assert_eq!(conferir(), Ok(false));
    assert_eq!(m.c.runtimes.versao_achada(), Some("0.1.0".into()));
    fs::write(&framework, certo).unwrap();
    assert_eq!(conferir(), Ok(true));
    assert_eq!(m.c.runtimes.versao_achada(), None);

    m.publicar("0.2.0");
    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.2.0".into())));
    assert_eq!(conferir(), Ok(true));
    assert_eq!(m.c.runtimes.versao_achada(), Some("0.2.0".into()));

    // O que uma versão de antes guardou não diz que viu nada.
    let sem_dizer = r#"{"formato": "apk-runtime procura 1", "em": 1000, "achada": "0.1.0"}"#;
    fs::write(m.c.runtimes.caminho(PROCURA), sem_dizer).unwrap();
    assert_eq!(m.c.runtimes.versao_achada(), None);
}

impl Mundo {
    /// Põe no ar as versões `0.n.0` deste intervalo.
    fn no_ar(&self, quais: std::ops::RangeInclusive<usize>) {
        let tags: Vec<String> = quais.map(|n| format!("v0.{n}.0")).collect();
        self.tags(&tags.iter().map(String::as_str).collect::<Vec<_>>());
    }

    /// Onde está a lista de arquivos da versão.
    fn da_lista(numero: &str) -> String {
        format!("{SITE}v{numero}/{}", arquivo_da_lista(numero))
    }
}

/// As vinte são de versões que a pessoa pode ter: uma prévia e uma tag sem versão não tomam o lugar delas.
#[test]
fn so_as_versoes_publicadas_contam_entre_as_vinte() {
    let m = Mundo::novo();
    m.com_chaves("0.2.0", &[&PRIVADA], &PRIVADA);
    let previa = [(arquivo_da_lista("0.3.0"), b"x".to_vec())];
    for n in 3..=VERSOES_DO_RUNTIME + 9 {
        m.anexar(&format!("0.{n}.0"), true, &previa);
    }
    m.no_ar(2..=VERSOES_DO_RUNTIME + 9);
    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.2.0".into())));
    assert_eq!(m.rede.pedidos(), [api(VERSOES), Mundo::da_lista("0.2.0")]);
}

/// Cada versão conferida custa só a lista dela, que não vem da API, onde os pedidos são contados.
#[test]
fn uma_procura_faz_um_pedido_so_a_api() {
    let m = Mundo::novo();
    for n in 2..=VERSOES_DO_RUNTIME {
        m.com_chaves(&format!("0.{n}.0"), &[&OUTRA], &OUTRA);
    }
    m.no_ar(2..=VERSOES_DO_RUNTIME);
    assert!(matches!(m.procurar(), Ok(Procurada::Recusada { .. })));
    let pedidos = m.rede.pedidos();
    assert_eq!(pedidos.len(), VERSOES_DO_RUNTIME, "{pedidos:?}");
    let da_api = pedidos.iter().filter(|p| p.contains("api.github.com"));
    assert_eq!(da_api.count(), 1);
}

#[test]
fn as_versoes_em_mais_de_uma_parte_sao_lidas_ate_um_limite() {
    let m = Mundo::novo();
    m.publicar("0.3.0");
    let com_ela = m.rede.respostas.lock().unwrap()[&api(VERSOES)]
        .corpo
        .clone();
    let segue = [("Link", r#"<https://api.github.com/x?page=2>; rel="next""#)];
    let parte = |n: usize| api(&VERSOES.replace("&page=1", &format!("&page={n}")));
    m.rede.responder(&parte(1), 200, &segue, b"[]");
    m.rede.responder(&parte(2), 200, &[], &com_ela);
    assert_eq!(m.procurar(), Ok(Procurada::Nova("0.3.0".into())));
    m.com_chaves("0.4.0", &[&OUTRA], &OUTRA);
    m.tags(&["v0.4.0"]);
    let recusada = m.rede.respostas.lock().unwrap()[&api(VERSOES)]
        .corpo
        .clone();
    m.rede.responder(&parte(1), 200, &segue, &recusada);
    for n in 2..=PARTES_DA_LISTA + 1 {
        m.rede.responder(&parte(n), 200, &segue, b"[]");
    }
    m.rede.pedidos();
    assert!(matches!(m.procurar(), Ok(Procurada::Recusada { .. })));
    assert_eq!(m.rede.pedidos().len(), PARTES_DA_LISTA + 1);
}

/// Um erro na lista da 0.3.0 não esconde a 0.2.0, e só é dito se nenhuma serve. O limite, a rede que cai e a
/// desistência encerram a procura.
#[test]
fn o_erro_na_lista_de_uma_versao_nao_encerra_a_procura() {
    let m = Mundo::novo();
    m.com_chaves("0.2.0", &[&PRIVADA], &PRIVADA);
    m.com_chaves("0.3.0", &[&PRIVADA], &PRIVADA);
    let lista = Mundo::da_lista("0.3.0");
    let enorme = vec![b'x'; lista::MAIOR_LISTA as usize + 1];
    let erros: [(u16, &[u8], &str); 5] = [
        (500, b"", "erro 500"),
        (404, b"", "erro 404"),
        (403, b"", "erro 403"),
        (200, &enorme, "a resposta passou de"),
        (200, b"x", "não é uma lista assinada"),
    ];
    for (estado, corpo, dito) in erros {
        m.rede.responder(&lista, estado, &[], corpo);
        m.tags(&["v0.2.0", "v0.3.0"]);
        assert_eq!(m.procurar(), Ok(Procurada::Nova("0.2.0".into())), "{dito}");
        m.tags(&["v0.3.0"]);
        let motivo = m.recusa();
        assert!(motivo.contains(dito), "{motivo}");
    }
    m.tags(&["v0.2.0", "v0.3.0"]);
    m.rede.responder(&lista, 0, &[], b"");
    assert!(matches!(m.procurar(), Err(Falha::Outra(m)) if m.contains("caiu no meio")));
    m.rede
        .responder(&lista, 429, &[("Retry-After", "600")], b"");
    assert_eq!(m.procurar(), Err(Falha::Limite { segundos: 600 }));
}

/// A versão que este Runtime aceita está abaixo das vinte: a janela diz para baixar o APK Runtime de novo, e não
/// que não há nenhuma.
#[test]
fn com_outras_abaixo_das_vinte_o_caminho_e_baixar_de_novo() {
    let m = Mundo::novo();
    m.com_chaves("0.2.0", &[&PRIVADA], &PRIVADA);
    for n in 3..=VERSOES_DO_RUNTIME + 2 {
        m.anexar(&format!("0.{n}.0"), false, &[]);
    }
    let ultima = format!("0.{}.0", VERSOES_DO_RUNTIME + 2);
    m.no_ar(3..=VERSOES_DO_RUNTIME + 2);
    let sem_arquivo = Procurada::SemArquivo {
        versao: ultima.clone(),
    };
    assert_eq!(m.procurar(), Ok(sem_arquivo));
    m.no_ar(2..=VERSOES_DO_RUNTIME + 2);
    let achada = m.procurar();
    assert!(
        matches!(&achada, Ok(Procurada::Recusada { versao, .. }) if *versao == ultima),
        "{achada:?}"
    );
    // A recusada diz mais que a que ainda está sendo enviada.
    m.com_chaves("0.5.0", &[&OUTRA], &OUTRA);
    m.no_ar(2..=VERSOES_DO_RUNTIME + 2);
    let achada = m.procurar();
    assert!(
        matches!(&achada, Ok(Procurada::Recusada { versao, .. }) if versao == "0.5.0"),
        "{achada:?}"
    );
}

/// A 0.3.0 em vigor, com um arquivo vazio e nada igual no disco, e o que veio com o programa.
impl Mundo {
    fn estragado(&self) {
        self.publicar("0.3.0");
        assert_eq!(self.atualizar(), Ok(Procurada::Nova("0.3.0".into())));
        self.estragar();
    }

    fn estragar(&self) {
        let framework = self.c.runtimes.em_vigor().unwrap().join(FRAMEWORK);
        fs::write(framework, "").unwrap();
    }

    fn do_programa(&self, numero: &str) -> std::path::PathBuf {
        let destino = self.c.pasta.join(format!("do-programa-{numero}"));
        if !destino.exists() {
            fs::rename(self.pacote(numero), &destino).unwrap();
        }
        destino
    }

    fn consertar(&self, com: Option<&str>) -> Result<Option<String>, Falha> {
        let do_programa = com.map(|numero| self.do_programa(numero));
        let desistir = Cancelamento::default();
        let github = self.github();
        let feito =
            self.c
                .runtimes
                .consertar(&github, do_programa.as_deref(), &desistir, &mut |_| ())?;
        Ok(feito.map(|f| sem_ressalva(f.entrou)))
    }

    fn inteiro(&self) -> bool {
        self.c.runtimes.em_vigor_confere(&|| false).unwrap()
    }
}

/// Nenhuma destas falhas diz que não há de onde baixar a versão certa.
#[test]
fn uma_falha_que_passa_nao_poe_o_runtime_velho_do_programa() {
    let m = Mundo::novo();
    m.estragado();
    let velho = Some("0.1.0");
    let parte = format!("{SITE}v0.3.0/{}", arquivo_da_parte("0.3.0", "android"));
    let certa = m.rede.respostas.lock().unwrap()[&parte].corpo.clone();
    let tentar = |dito: &str| {
        let antes = m.c.papeis();
        let motivo = m.consertar(velho).unwrap_err().to_string();
        assert!(motivo.contains(dito), "{motivo}");
        assert_eq!((m.numero(), m.c.papeis()), ("0.3.0".into(), antes));
    };
    let app = usar(&m.c.runtimes.em_vigor().unwrap().canonicalize().unwrap()).unwrap();
    m.rede.pedidos();
    tentar("em uso por um app aberto");
    assert_eq!(m.rede.pedidos(), Vec::<String>::new(), "antes de baixar");
    drop(app);
    m.rede.responder(&parte, 503, &[], b"");
    tentar("erro 503: tente de novo em alguns minutos");
    m.rede.responder(&parte, 200, &[], &certa[1..]);
    tentar("o download veio errado, e foi apagado: tente de novo");
    m.rede
        .responder(&parte, 429, &[("Retry-After", "600")], b"");
    tentar("tente de novo em 10 minutos");
    tentar("tente de novo em 10 minutos");
    fs::remove_file(m.espera()).unwrap();
    m.rede.responder(&parte, 200, &[], &certa);

    let desistir = Cancelamento::default();
    let (github, do_programa) = (m.github(), m.do_programa("0.1.0"));
    let desistiu =
        m.c.runtimes
            .consertar(&github, Some(&do_programa), &desistir, &mut |passo| {
                if matches!(passo, Passo::Baixando { .. }) {
                    desistir.cancelar();
                }
            });
    assert_eq!(desistiu, Err(Falha::Cancelada));
    assert_eq!(m.numero(), "0.3.0");

    assert_eq!(m.consertar(velho), Ok(Some("0.3.0".into())));
    assert!(m.inteiro());
    assert_eq!(m.consertar(velho), Ok(None));
}

/// Sem rede, ou sem nada lá que sirva, o velho é melhor que nenhum. Ninguém voltou de versão: a nova é anunciada.
#[test]
fn sem_github_o_velho_do_programa_entra_e_a_versao_nova_e_anunciada() {
    let m = Mundo::novo();
    m.estragado();
    let guardada = m.c.papeis()[1].clone();
    for sem_ela in ["rede", "repositório", "versão"] {
        match sem_ela {
            "rede" => m.rede.responder(&api(VERSOES), 0, &[], b""),
            "repositório" => m.rede.responder(&api(VERSOES), 404, &[], b""),
            _ => m.publicar("0.2.0").clear(),
        }
        assert!(m.consertar(None).is_err(), "{sem_ela}");
        assert_eq!(m.consertar(Some("0.1.1")), Ok(Some("0.1.1".into())));
        assert_eq!(m.numero(), "0.1.1", "{sem_ela}");
        assert!(m.inteiro());
        assert_eq!(m.c.papeis().get(1), Some(&guardada), "a boa continua");
        m.publicar("0.3.0");
        let nova = Procurada::Nova("0.3.0".to_owned());
        assert_eq!(m.procurar_a_do_dia(), Ok(Some(nova.clone())));
        assert_eq!(m.c.runtimes.versao_achada(), Some("0.3.0".into()));
        // De volta à 0.1.0 como guardada, para a volta seguinte.
        m.c.voltar().unwrap();
        assert_eq!(m.atualizar(), Ok(nova));
        m.estragar();
    }
}

/// O que veio com o programa, se é a mesma versão ou uma mais nova, não espera a rede.
#[test]
fn o_do_programa_igual_ou_mais_novo_serve_sempre() {
    let m = Mundo::novo();
    m.estragado();
    m.rede.pedidos();
    for numero in ["0.3.0", "0.4.0"] {
        assert_eq!(m.consertar(Some(numero)), Ok(Some(numero.into())));
        assert_eq!((m.numero(), m.inteiro()), (numero.into(), true));
        m.estragar();
    }
    assert_eq!(m.rede.pedidos(), Vec::<String>::new());
    // E um app aberto também o segura.
    let app = usar(&m.c.runtimes.em_vigor().unwrap().canonicalize().unwrap()).unwrap();
    let motivo = m.consertar(Some("0.4.0")).unwrap_err().to_string();
    assert!(motivo.contains("feche os apps"), "{motivo}");
    drop(app);
}

/// O Runtime em vigor é uma cópia do que está no app, e no APFS os dois dividem os blocos do disco: o mesmo
/// estrago pode estar nos dois.
#[test]
fn o_do_programa_com_o_mesmo_numero_e_outro_conteudo_nao_serve() {
    let m = Mundo::novo();
    m.estragado();
    let do_programa = m.do_programa("0.3.0");
    fs::write(do_programa.join(FRAMEWORK), "").unwrap();
    // Sem rede, nada muda, e a mensagem diz o que fazer.
    let versoes = m.rede.respostas.lock().unwrap()[&api(VERSOES)]
        .corpo
        .clone();
    m.rede.responder(&api(VERSOES), 0, &[], b"");
    let motivo = m.consertar(Some("0.3.0")).unwrap_err().to_string();
    assert!(
        motivo.contains("ligue a internet") && motivo.contains("baixe o APK Runtime de novo em"),
        "{motivo}"
    );
    assert_eq!((m.numero(), m.inteiro()), ("0.3.0".into(), false));
    // Sem ela no GitHub, só baixar de novo resolve.
    m.rede.responder(&api(VERSOES), 200, &[], b"[]");
    let motivo = m.consertar(Some("0.3.0")).unwrap_err().to_string();
    assert!(
        !motivo.contains("internet") && motivo.contains("baixe o APK Runtime de novo em"),
        "{motivo}"
    );
    m.rede.responder(&api(VERSOES), 200, &[], &versoes);
    assert_eq!(m.consertar(Some("0.3.0")), Ok(Some("0.3.0".into())));
    let framework = m.c.runtimes.em_vigor().unwrap().join(FRAMEWORK);
    assert_eq!(fs::read_to_string(framework).unwrap(), "0.3.0");
    assert!(m.inteiro());
    // Nem se só a marca de executável é outra.
    m.estragar();
    let certo = m.do_programa("0.3.0");
    fs::write(certo.join(FRAMEWORK), "0.3.0").unwrap();
    let programa = File::open(certo.join("system/bin/lancador")).unwrap();
    host::permissoes::permitir(&programa, false).unwrap();
    m.rede.pedidos();
    assert_eq!(m.consertar(Some("0.3.0")), Ok(Some("0.3.0".into())));
    assert_ne!(m.rede.pedidos(), Vec::<String>::new());
    assert!(m.inteiro());
}

impl Mundo {
    /// Quem estava na 0.3.0 e voltou para a 0.2.0, que se estragou. As duas estão no ar.
    fn de_quem_voltou() -> Mundo {
        let m = Mundo::novo();
        for numero in ["0.2.0", "0.3.0"] {
            m.publicar(numero);
            assert_eq!(m.atualizar(), Ok(Procurada::Nova(numero.into())));
        }
        m.tags(&["v0.2.0", "v0.3.0"]);
        m.c.voltar().unwrap();
        m.estragar();
        m
    }

    fn consertado(&self, com: &str) -> Result<Option<(String, Como)>, Falha> {
        let do_programa = self.do_programa(com);
        let desistir = Cancelamento::default();
        let runtimes = &self.c.runtimes;
        let feito =
            runtimes.consertar(&self.github(), Some(&do_programa), &desistir, &mut |_| ())?;
        Ok(feito.map(|f| (sem_ressalva(f.entrou), f.como)))
    }

    /// Se a janela ainda sabe que a pessoa voltou da 0.3.0.
    fn segue_de_volta(&self) -> bool {
        let _ = fs::remove_file(self.c.runtimes.caminho(PROCURA));
        self.procurar_a_do_dia() == Ok(Some(Procurada::Nenhuma))
            && self.c.runtimes.falta(&self.pacote("0.3.0")).is_none()
    }
}

/// A versão em uso é refeita, mesmo com uma maior já instalada antes. Fora do conserto, ela continua a não entrar.
#[test]
fn o_conserto_de_quem_voltou_repoe_a_versao_que_a_pessoa_escolheu() {
    let m = Mundo::de_quem_voltou();
    // O do app pode ser mais velho, ou a própria versão de que a pessoa saiu.
    for do_programa in ["0.1.1", "0.3.0"] {
        assert_eq!(
            m.consertado(do_programa),
            Ok(Some(("0.2.0".into(), Como::NaMesma)))
        );
        assert_eq!((m.numero(), m.inteiro()), ("0.2.0".into(), true));
        assert!(m.segue_de_volta());
        m.estragar();
    }
    m.tags(&["v0.2.0"]);
    assert_eq!(
        m.procurar(),
        Ok(Procurada::Nova("0.3.0".into())),
        "a guardada"
    );
    // Uma chave retirada não a assina de novo, e uma mais velha que ela não toma o lugar dela.
    m.com_chaves("0.2.0", &[&OUTRA], &OUTRA);
    m.com_chaves("0.1.5", &[&PRIVADA], &PRIVADA);
    m.tags(&["v0.1.5", "v0.2.0"]);
    let consertado = m.consertado("0.1.1");
    assert_eq!(
        consertado,
        Ok(Some(("0.3.0".into(), Como::ComADeQueVoltou))),
        "a guardada entra, e a pessoa fica sabendo"
    );
}

/// Um erro que passa não leva quem voltou para a versão de que saiu.
#[test]
fn quem_voltou_nao_recebe_a_outra_por_um_erro_que_passa() {
    let m = Mundo::de_quem_voltou();
    let lista = Mundo::da_lista("0.2.0");
    let certa = m.rede.respostas.lock().unwrap()[&lista].corpo.clone();
    m.rede.responder(&lista, 503, &[], b"");
    let motivo = m.consertado("0.1.1").unwrap_err().to_string();
    assert!(motivo.contains("erro 503"), "{motivo}");
    assert_eq!(m.numero(), "0.2.0");
    m.rede.responder(&lista, 200, &[], &certa);
    assert_eq!(
        m.consertado("0.1.1"),
        Ok(Some(("0.2.0".into(), Como::NaMesma)))
    );
}

/// Sem rede, entra a do app, e ela não apaga que a pessoa voltou da 0.3.0.
#[test]
fn o_conserto_sem_rede_nao_apaga_a_marca_de_quem_voltou() {
    let m = Mundo::de_quem_voltou();
    m.rede.responder(&api(VERSOES), 0, &[], b"");
    let Ok(Some((numero, Como::ComUmaVelha { porque }))) = m.consertado("0.1.1") else {
        panic!();
    };
    assert_eq!(numero, "0.1.1");
    assert!(porque.contains("o GitHub não foi alcançado"), "{porque}");
    m.publicar("0.3.0");
    assert!(m.segue_de_volta());
    // Uma mais nova que a de que ela saiu é novidade como antes.
    m.publicar("0.4.0");
    let _ = fs::remove_file(m.c.runtimes.caminho(PROCURA));
    let nova = Procurada::Nova("0.4.0".into());
    assert_eq!(m.procurar_a_do_dia(), Ok(Some(nova)));
}

/// Quem não voltou também recebe de novo a que usa. Se ela não está no ar, recebe a mais nova.
#[test]
fn o_conserto_repoe_a_mesma_versao_antes_de_procurar_outra() {
    let m = Mundo::novo();
    m.estragado();
    m.com_chaves("0.4.0", &[&PRIVADA], &PRIVADA);
    m.tags(&["v0.3.0", "v0.4.0"]);
    assert_eq!(
        m.consertado("0.1.1"),
        Ok(Some(("0.3.0".into(), Como::NaMesma)))
    );
    m.estragar();
    // A lista da mesma falha, e a mais nova serve.
    m.rede.responder(&Mundo::da_lista("0.3.0"), 503, &[], b"");
    assert_eq!(
        m.consertado("0.1.1"),
        Ok(Some(("0.4.0".into(), Como::ComUmaNova)))
    );
}

/// Outro comando resolve enquanto a janela baixa a versão certa: ela diz que está inteiro, e não põe a velha.
#[test]
fn quem_foi_consertado_por_outro_comando_esta_inteiro() {
    for (no_ar, outra, cai) in [
        ("0.3.0", "0.3.0", false),
        ("0.3.0", "0.4.0", false),
        ("0.3.0", "0.4.0", true),
        ("0.4.0", "0.3.0", false),
    ] {
        let m = Mundo::novo();
        m.estragado();
        m.publicar(no_ar);
        let pacote = m.do_programa(outra);
        if cai {
            let parte = arquivo_da_parte("0.3.0", "apk-runtime");
            let endereco = format!("{SITE}v0.3.0/{parte}");
            m.rede.responder(&endereco, 503, &[], b"");
        }
        let (github, velho) = (m.github(), m.do_programa("0.1.0"));
        let mut outro = Some(Runtimes::novo(m.c.runtimes.caminho("")));
        let desistir = Cancelamento::default();
        let consertado =
            m.c.runtimes
                .consertar(&github, Some(&velho), &desistir, &mut |passo| {
                    if matches!(passo, Passo::Baixando { .. })
                        && let Some(outro) = outro.take()
                    {
                        outro.instalar(&pacote).unwrap();
                    }
                });
        assert_eq!(consertado, Ok(None), "{no_ar} {outra} {cai}");
        assert!(outro.is_none());
        assert_eq!((m.numero(), m.inteiro()), (outra.into(), true));
    }
}

/// Um app abre durante o download: ele segue no Runtime dele, e nada muda.
#[test]
fn o_app_que_abre_durante_o_conserto_tambem_o_segura() {
    let m = Mundo::novo();
    m.estragado();
    m.publicar("0.4.0");
    let antes = m.c.papeis();
    let em_vigor = m.c.runtimes.em_vigor().unwrap().canonicalize().unwrap();
    let mut app = None;
    let (github, velho) = (m.github(), m.do_programa("0.1.0"));
    let desistir = Cancelamento::default();
    let consertado =
        m.c.runtimes
            .consertar(&github, Some(&velho), &desistir, &mut |passo| {
                if matches!(passo, Passo::Baixando { .. }) && app.is_none() {
                    app = Some(usar(&em_vigor).unwrap());
                }
            });
    let motivo = consertado.unwrap_err().to_string();
    assert!(motivo.contains("feche os apps"), "{motivo}");
    assert_eq!(m.c.papeis(), antes);
    assert!(app.is_some());
}

/// A 0.4.0 é recusada por outro motivo, que fica, e o erro na lista da 0.3.0 passa: é ele que se diz.
#[test]
fn a_versao_mais_nova_recusada_nao_esconde_o_erro_que_passa() {
    let m = Mundo::novo();
    m.com_chaves("0.3.0", &[&PRIVADA], &PRIVADA);
    let lista = Mundo::da_lista("0.3.0");
    for estado in [503, 0] {
        m.rede.responder(&lista, estado, &[], b"");
        m.anexar("0.4.0", false, &[]);
        m.tags(&["v0.3.0", "v0.4.0"]);
        let sem_arquivo = m.procurar().unwrap_err().to_string();
        m.com_chaves("0.4.0", &[&OUTRA], &OUTRA);
        m.tags(&["v0.3.0", "v0.4.0"]);
        let de_outra_chave = m.procurar().unwrap_err().to_string();
        for motivo in [sem_arquivo, de_outra_chave] {
            assert!(
                motivo.contains("caiu no meio") || motivo.contains("versão 0.3.0 não veio: "),
                "{motivo}"
            );
        }
    }
}

/// Sem resposta nenhuma, não há como chegar ao GitHub. Depois da primeira, a conexão que cai é um erro que passa.
#[test]
fn so_e_sem_github_quando_nada_respondeu() {
    let m = Mundo::novo();
    m.publicar("0.3.0");
    let parte = format!("{SITE}v0.3.0/{}", arquivo_da_parte("0.3.0", "android"));
    let versoes = m.rede.respostas.lock().unwrap()[&api(VERSOES)]
        .corpo
        .clone();
    let segue = [("Link", r#"<https://api.github.com/x?page=2>; rel="next""#)];
    let na_segunda = api(&VERSOES.replace("&page=1", "&page=2"));
    for depois in [parte, Mundo::da_lista("0.3.0"), na_segunda] {
        m.publicar("0.3.0");
        if depois.contains("page=2") {
            m.rede.responder(&api(VERSOES), 200, &segue, &versoes);
        }
        m.rede.responder(&depois, 0, &[], b"");
        let falha = m.atualizar().unwrap_err();
        assert!(
            matches!(&falha, Falha::Outra(m) if m.contains("caiu no meio")),
            "{depois}: {falha:?}"
        );
    }
    m.rede.responder(&api(VERSOES), 0, &[], b"");
    assert!(matches!(m.atualizar(), Err(Falha::SemGitHub(_))));
}

/// Trezentas prévias acima da boa: ela não foi lida, e a resposta não é que não há nenhuma.
#[test]
fn so_com_previas_nas_partes_lidas_o_caminho_e_baixar_de_novo() {
    let m = Mundo::novo();
    m.anexar("0.9.0", true, &[]);
    m.tags(&["v0.9.0"]);
    let previa = m.rede.respostas.lock().unwrap()[&api(VERSOES)]
        .corpo
        .clone();
    let segue = [("Link", r#"<https://api.github.com/x?page=2>; rel="next""#)];
    for n in 1..=PARTES_DA_LISTA {
        let parte = api(&VERSOES.replace("&page=1", &format!("&page={n}")));
        m.rede.responder(&parte, 200, &segue, &previa);
    }
    let motivo = m.procurar().unwrap_err().to_string();
    assert!(motivo.contains("baixe o APK Runtime de novo"), "{motivo}");
    // Com uma publicada entre elas, e nada mais novo que a em uso, não há o que dizer.
    m.anexar("0.1.0", false, &[]);
    m.tags(&["v0.1.0"]);
    let publicada = m.rede.respostas.lock().unwrap()[&api(VERSOES)]
        .corpo
        .clone();
    m.rede.responder(&api(VERSOES), 200, &segue, &publicada);
    assert_eq!(m.procurar(), Ok(Procurada::Nenhuma));
}

/// O erro na lista da 0.3.0 pode não passar nunca. Com ele, a pessoa fica sabendo da 0.4.0 e do que fazer.
#[test]
fn o_erro_que_nao_passa_nao_esconde_que_o_caminho_e_baixar_de_novo() {
    let m = Mundo::novo();
    m.com_chaves("0.3.0", &[&PRIVADA], &PRIVADA);
    m.rede.responder(&Mundo::da_lista("0.3.0"), 404, &[], b"");
    m.tags(&["v0.3.0"]);
    let baixar = "Se tentar de novo não resolver, baixe o APK Runtime de novo em github.com/";
    let so_o_erro = m.recusa();
    assert!(
        so_o_erro.starts_with("a lista de arquivos da versão 0.3.0 não veio: ")
            && so_o_erro.contains(baixar)
            && !so_o_erro.contains("0.4.0"),
        "{so_o_erro}"
    );
    m.com_chaves("0.4.0", &[&OUTRA], &OUTRA);
    m.tags(&["v0.3.0", "v0.4.0"]);
    let os_dois = m.recusa();
    assert!(
        os_dois.contains("erro 404")
            && os_dois.contains(baixar)
            && os_dois
                .contains("a versão 0.4.0 já saiu, e este não a aceita, porque não foi assinada"),
        "{os_dois}"
    );
    // O conserto continua a não pôr uma velha por isso.
    m.estragar();
    assert_eq!(m.consertar(Some("0.0.9")).unwrap_err().to_string(), os_dois);
    assert_eq!(m.numero(), "0.1.0");
}

impl Mundo {
    /// Quem voltou da 0.3.0 para a 0.2.0 e a consertou sem rede: ficou com a 0.1.1 do app. A rede voltou depois.
    fn consertado_sem_rede() -> Mundo {
        let m = Mundo::de_quem_voltou();
        m.rede.responder(&api(VERSOES), 0, &[], b"");
        assert_eq!(m.consertar(Some("0.1.1")), Ok(Some("0.1.1".into())));
        m.tags(&["v0.2.0", "v0.3.0"]);
        m
    }

    fn repor(&self, com: Option<&str>) -> Result<Option<String>, Falha> {
        let do_programa = com.map(|numero| self.do_programa(numero));
        let desistir = Cancelamento::default();
        let runtimes = &self.c.runtimes;
        let reposta = runtimes.repor(
            &self.github(),
            do_programa.as_deref(),
            &desistir,
            &mut |_| (),
        )?;
        Ok(reposta.map(sem_ressalva))
    }

    /// O que a janela oferece pôr de volta, com este Runtime no app.
    fn pode_voltar(&self, com: &str) -> Option<String> {
        let do_programa = self.do_programa(com);
        self.c.runtimes.que_pode_voltar(Some(&do_programa))
    }
}

/// Abrir o DMG da versão que a pessoa tinha escolhido a traz de volta, sem rede e sem o Terminal.
#[test]
fn o_dmg_da_versao_escolhida_a_poe_de_volta_depois_do_conserto() {
    let m = Mundo::consertado_sem_rede();
    let falta = |numero: &str| m.c.runtimes.falta(&m.do_programa(numero));
    // Nem o da versão de que ela saiu, nem um do meio, que ela não escolheu.
    assert_eq!((falta("0.3.0"), falta("0.1.5")), (None, None));
    assert_eq!(falta("0.2.0"), Some(crate::runtimes::Falta::MaisVelho));
    let escolhida = m.do_programa("0.2.0");
    let entrou = m.c.runtimes.instalar_se_falta(&escolhida, &|_, _| ());
    assert!(entrou.unwrap().is_some());
    assert_eq!((m.numero(), m.inteiro()), ("0.2.0".into(), true));
    assert!(m.segue_de_volta(), "ela continua a ter saído da 0.3.0");
    assert_eq!(m.pode_voltar("0.2.0"), None);
}

/// Com rede, a janela diz que ela pode voltar, e só o clique a traz.
#[test]
fn a_versao_escolhida_volta_pela_rede_a_pedido() {
    let m = Mundo::consertado_sem_rede();
    assert_eq!(m.pode_voltar("0.1.1"), None, "ainda não se procurou");
    assert_eq!(m.procurar_a_do_dia(), Ok(Some(Procurada::Nenhuma)));
    assert_eq!(m.pode_voltar("0.1.1"), Some("0.2.0".into()));
    assert_eq!(m.numero(), "0.1.1", "nada vem sozinho");
    assert_eq!(m.repor(Some("0.1.1")), Ok(Some("0.2.0".into())));
    assert_eq!((m.numero(), m.inteiro()), ("0.2.0".into(), true));
    assert!(m.segue_de_volta());
    assert_eq!(m.repor(None), Ok(None), "ela já voltou");
}

/// O conserto trouxe a 0.3.0, de que a pessoa tinha saído. O DMG da 0.2.0 desceria a versão: ele só oferece.
#[test]
fn o_dmg_da_escolhida_nao_desce_a_versao_sem_a_pessoa_pedir() {
    let m = Mundo::de_quem_voltou();
    m.tags(&["v0.3.0"]);
    assert_eq!(m.consertar(Some("0.1.1")), Ok(Some("0.3.0".into())));
    let escolhida = m.do_programa("0.2.0");
    assert_eq!(m.c.runtimes.falta(&escolhida), None);
    assert_eq!(
        (m.pode_voltar("0.2.0"), m.pode_voltar("0.1.1")),
        (Some("0.2.0".into()), None)
    );
    let motivo = m.repor(Some("0.1.1")).unwrap_err().to_string();
    assert!(motivo.contains("abra o app do DMG dela"), "{motivo}");
    assert_eq!(m.numero(), "0.3.0");
    m.rede.pedidos();
    assert_eq!(m.repor(Some("0.2.0")), Ok(Some("0.2.0".into())));
    assert_eq!(m.rede.pedidos(), Vec::<String>::new());
    assert_eq!((m.numero(), m.inteiro()), ("0.2.0".into(), true));
    assert!(m.segue_de_volta());
}

/// Repor não abre a porta a outra versão, nem a uma chave retirada, e a escolha acaba quando a pessoa faz outra.
#[test]
fn so_a_versao_escolhida_volta_e_so_ate_a_pessoa_escolher_outra() {
    let m = Mundo::consertado_sem_rede();
    m.com_chaves("0.1.9", &[&PRIVADA], &PRIVADA);
    m.com_chaves("0.2.0", &[&OUTRA], &OUTRA);
    m.tags(&["v0.1.9", "v0.2.0", "v0.3.0"]);
    let motivo = m.repor(None).unwrap_err().to_string();
    assert!(
        motivo.contains("não foi assinada por uma chave"),
        "{motivo}"
    );
    assert_eq!(m.procurar_a_do_dia(), Ok(Some(Procurada::Nenhuma)));
    assert_eq!((m.pode_voltar("0.1.1"), m.numero()), (None, "0.1.1".into()));

    let nova = m.do_programa("0.4.0");
    assert!(
        m.c.runtimes
            .instalar_se_falta(&nova, &|_, _| ())
            .unwrap()
            .is_some()
    );
    assert_eq!(m.pode_voltar("0.2.0"), None);
    assert_eq!(m.repor(Some("0.2.0")), Ok(None));
    assert_eq!(m.c.runtimes.falta(&m.do_programa("0.2.0")), None);
    assert_eq!(m.numero(), "0.4.0");
}

/// O mesmo quando a janela abre e falta um arquivo essencial ao Runtime em uso: a do app entra na hora.
#[test]
fn quem_voltou_e_abre_a_janela_sem_um_arquivo_essencial_nao_perde_a_escolha() {
    let m = Mundo::de_quem_voltou();
    fs::remove_file(m.c.runtimes.em_vigor().unwrap().join(FRAMEWORK)).unwrap();
    let do_programa = m.do_programa("0.1.1");
    let entrou = m.c.runtimes.instalar_se_falta(&do_programa, &|_, _| ());
    assert!(entrou.unwrap().is_some());
    assert_eq!(m.numero(), "0.1.1");
    assert!(m.segue_de_volta());
    assert_eq!(m.pode_voltar("0.2.0"), Some("0.2.0".into()));
}

/// Um conserto da que ficou no lugar põe a escolhida, se ela está no ar.
#[test]
fn outro_conserto_traz_a_escolhida() {
    let m = Mundo::consertado_sem_rede();
    m.estragar();
    let consertado = m.consertado("0.1.0");
    assert_eq!(consertado, Ok(Some(("0.2.0".into(), Como::ComAEscolhida))));
    assert!(m.segue_de_volta());
}

/// A lista da versão nova dá erro, e a escolhida está no ar: a janela a oferece mesmo assim.
#[test]
fn um_erro_em_outra_lista_nao_esconde_que_a_escolhida_pode_voltar() {
    let m = Mundo::consertado_sem_rede();
    m.com_chaves("0.4.0", &[&PRIVADA], &PRIVADA);
    m.rede.responder(&Mundo::da_lista("0.4.0"), 503, &[], b"");
    m.tags(&["v0.2.0", "v0.3.0", "v0.4.0"]);
    assert!(m.procurar_a_do_dia().is_err());
    assert_eq!(m.pode_voltar("0.1.1"), Some("0.2.0".into()));
}

impl Mundo {
    /// Quem voltou da 0.3.0 para a 0.2.0, e um conserto pôs a 0.3.0 de novo, porque a 0.2.0 não estava no ar.
    fn consertado_com_a_de_que_voltou() -> Mundo {
        let m = Mundo::de_quem_voltou();
        m.tags(&["v0.3.0"]);
        assert_eq!(m.consertar(Some("0.1.1")), Ok(Some("0.3.0".into())));
        m
    }
}

/// A que está em uso, mais nova que a escolhida, se estraga, e as duas estão no ar.
#[test]
fn um_erro_que_passa_na_lista_da_em_uso_nao_a_troca_pela_escolhida() {
    let m = Mundo::consertado_com_a_de_que_voltou();
    m.estragar();
    m.tags(&["v0.2.0", "v0.3.0"]);
    let lista = Mundo::da_lista("0.3.0");
    let certa = m.rede.respostas.lock().unwrap()[&lista].corpo.clone();
    m.rede.responder(&lista, 503, &[], b"");
    for do_programa in ["0.1.1", "0.2.0"] {
        let motivo = m.consertado(do_programa).unwrap_err().to_string();
        assert!(
            motivo.contains("a lista de arquivos da versão 0.3.0 não veio")
                && motivo.contains("erro 503"),
            "{motivo}"
        );
        assert_eq!(m.numero(), "0.3.0");
    }
    m.rede.responder(&lista, 200, &[], &certa);
    let na_mesma = Ok(Some(("0.3.0".into(), Como::NaMesma)));
    assert_eq!(m.consertado("0.1.1"), na_mesma);
}

/// A escolhida vem do GitHub, ou do app, se não está lá.
#[test]
fn a_escolhida_entra_num_conserto_se_a_em_uso_saiu_do_ar() {
    for (no_ar, do_programa) in [(&["v0.2.0"][..], "0.1.1"), (&[], "0.2.0")] {
        let m = Mundo::consertado_com_a_de_que_voltou();
        m.estragar();
        m.tags(no_ar);
        let consertado = m.consertado(do_programa);
        assert_eq!(consertado, Ok(Some(("0.2.0".into(), Como::ComAEscolhida))));
        assert!(m.segue_de_volta());
    }
}

/// Instalar de novo a que o conserto pôs é ficar com ela. Um conserto dela não é.
#[test]
fn instalar_a_mesma_versao_acaba_com_a_escolha() {
    let m = Mundo::consertado_com_a_de_que_voltou();
    m.estragar();
    assert_eq!(m.consertar(Some("0.1.1")), Ok(Some("0.3.0".into())));
    assert_eq!(m.pode_voltar("0.2.0"), Some("0.2.0".into()));
    m.c.runtimes.instalar(&m.do_programa("0.3.0")).unwrap();
    assert_eq!((m.pode_voltar("0.2.0"), m.numero()), (None, "0.3.0".into()));
}

/// O que se sabia da escolhida vale até uma procura ver que ela saiu do ar.
#[test]
fn um_erro_que_passa_na_lista_da_escolhida_nao_apaga_que_ela_pode_voltar() {
    let m = Mundo::consertado_com_a_de_que_voltou();
    m.tags(&["v0.2.0", "v0.3.0"]);
    let pode_voltar = || m.pode_voltar("0.1.1");
    let sabida = Some("0.2.0".to_owned());
    assert_eq!(m.procurar(), Ok(Procurada::Nenhuma));
    assert_eq!(pode_voltar(), sabida);
    m.rede.responder(&Mundo::da_lista("0.2.0"), 503, &[], b"");
    assert_eq!(m.procurar(), Ok(Procurada::Nenhuma));
    assert_eq!(pode_voltar(), sabida);
    assert!(m.repor(None).is_err());
    assert_eq!(pode_voltar(), sabida);
    m.tags(&["v0.3.0"]);
    assert_eq!(m.procurar(), Ok(Procurada::Nenhuma));
    assert_eq!(pode_voltar(), None);
}

/// O app traz a escolhida sem um arquivo essencial: ela vem do GitHub, e só pode voltar se está lá.
#[test]
fn o_app_com_a_escolhida_incompleta_nao_impede_de_a_baixar() {
    let m = Mundo::consertado_com_a_de_que_voltou();
    let do_programa = m.do_programa("0.2.0");
    fs::remove_file(do_programa.join(FRAMEWORK)).unwrap();
    assert_eq!(m.pode_voltar("0.2.0"), None);
    m.tags(&["v0.2.0", "v0.3.0"]);
    assert_eq!(m.procurar(), Ok(Procurada::Nenhuma));
    assert_eq!(m.pode_voltar("0.2.0"), Some("0.2.0".into()));
    assert_eq!(m.repor(Some("0.2.0")), Ok(Some("0.2.0".into())));
    assert_eq!((m.numero(), m.inteiro()), ("0.2.0".into(), true));
}

/// O mesmo num conserto, em que a escolhida do app entraria na hora.
#[test]
fn o_conserto_com_a_escolhida_incompleta_no_app_a_baixa() {
    let m = Mundo::consertado_sem_rede();
    m.estragar();
    fs::remove_file(m.do_programa("0.2.0").join(FRAMEWORK)).unwrap();
    let consertado = m.consertado("0.2.0");
    assert_eq!(consertado, Ok(Some(("0.2.0".into(), Como::ComAEscolhida))));
}
