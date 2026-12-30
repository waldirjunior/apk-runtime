// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As versões novas na janela, com o motor de mentira.

use super::*;
use crate::origem::runtime::Como;

const COLADO: &str = "github.com/dono/repo/releases/tag/app-v1.2";

pub fn origem() -> Origem {
    Origem {
        dono: "dono".into(),
        repositorio: "repo".into(),
        comeco: "app-v".into(),
        arquivo: "app-{versao}.apk".into(),
    }
}

fn ligado(pacote: &str, versao: i64, nova: Option<&str>) -> Instalado {
    Instalado {
        ligacao: Some(Ok(Ligacao {
            origem: origem(),
            versao_nova: nova.map(str::to_owned),
        })),
        ..instalado(pacote, versao)
    }
}

/// O texto e o tipo do aviso com que o trabalho em curso termina.
fn fim(j: &Janela) -> (String, TipoDeAviso) {
    let aviso = j.pronta().aviso.unwrap();
    (aviso.texto, aviso.tipo)
}

fn linhas(folha: &Folha) -> Vec<&str> {
    folha.linhas.iter().map(|(_, l)| l.as_str()).collect()
}

/// Escreve o endereço no campo da folha aberta e continua.
fn colar(j: &Janela, endereco: &str) -> bool {
    let Comando::EnviarCampo(folha) = achar(&j.painel.tela(), "Continuar").comando else {
        panic!("o Continuar não envia o campo");
    };
    let endereco = endereco.to_owned();
    j.painel.fazer(Acao::Entender { folha, endereco })
}

#[test]
fn ligar_mostra_o_que_entendeu_antes_e_ja_procura() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.falso.mudar(|m| {
        m.novas.insert("a.a".into(), 3);
    });
    j.clicar("Ligar a um endereço do GitHub…");
    let folha = j.painel.tela().folha.unwrap();
    assert_eq!(folha.titulo, "De onde vêm as versões novas de “App a.a”?");
    assert_eq!(folha.campo.unwrap().nome, "Endereço da versão");
    assert!(colar(&j, COLADO));
    let folha = j.pronta().folha.unwrap();
    assert_eq!(folha.titulo, "Ligar “App a.a” a este endereço?");
    assert_eq!(
        linhas(&folha)[..3],
        [
            "As versões saem em github.com/dono/repo.",
            "As versões do app são as que começam com “app-v”.",
            "O arquivo é “app-{versao}.apk”, com o número no lugar de {versao}.",
        ]
    );
    assert_eq!(
        j.feitos(),
        [format!("entender {COLADO}")],
        "nada foi guardado"
    );

    j.clicar("Ligar");
    let texto = "“App a.a” ligado a github.com/dono/repo. Saiu a versão 1.3 de “App a.a”.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Recado));
    assert_eq!(j.feitos()[1..], ["ligar a.a", "procurar a.a"]);
    let tela = j.painel.tela();
    assert_eq!(tela.folha, None);
    let baixar = tela.apps[0].novidade.as_ref().unwrap();
    assert_eq!(
        (baixar.texto.as_str(), baixar.ligado),
        ("Baixar a versão 1.3", true)
    );
}

#[test]
fn o_endereco_que_nao_serve_deixa_a_folha_e_cancelar_nao_liga() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.clicar("Ligar a um endereço do GitHub…");
    j.falso.mudar(|m| {
        m.falhas
            .insert("entender", "o endereço não é o de uma versão");
    });
    let antes = j.painel.tela().folha;
    assert!(colar(&j, "github.com/dono/repo"));
    let texto = "O endereço não é o de uma versão.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Falha));
    assert_eq!(
        j.painel.tela().folha,
        antes,
        "a pessoa corrige o que escreveu"
    );

    j.falso.mudar(|m| {
        m.falhas.clear();
        m.presas.push("entender");
    });
    assert!(colar(&j, COLADO));
    assert!(!colar(&j, COLADO), "um trabalho por vez");
    let tela = j.painel.tela();
    assert_eq!(dito(&tela), Some("Conferindo o endereço no GitHub…"));
    assert_eq!(
        tela.trabalho.unwrap().cancelar,
        None,
        "quem cancela é a folha"
    );
    j.clicar("Cancelar");
    let tela = j.pronta();
    assert_eq!((tela.folha, tela.aviso), (None, None));
    assert_eq!(j.feitos(), Vec::<String>::new());

    // O número de uma folha que já fechou não envia nada.
    let endereco = COLADO.to_owned();
    assert!(!j.painel.fazer(Acao::Entender { folha: 1, endereco }));
}

#[test]
fn ligado_sem_rede_para_a_primeira_procura_continua_ligado() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.falso.mudar(|m| {
        m.falhas.insert("procurar", "sem rede");
    });
    j.clicar("Ligar a um endereço do GitHub…");
    assert!(colar(&j, COLADO));
    j.pronta();
    j.clicar("Ligar");
    let texto = "“App a.a” ligado a github.com/dono/repo. A versão nova de “App a.a” não foi \
                 procurada: sem rede.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Falha));
    achar(&j.painel.tela(), "Desligar do endereço do GitHub…");
}

/// O endereço já está guardado: o que se cancela é a procura, e a tela diz isso antes e depois.
#[test]
fn com_o_app_ligado_o_cancelar_e_o_da_procura() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.clicar("Ligar a um endereço do GitHub…");
    assert!(colar(&j, COLADO));
    j.pronta();
    j.falso.mudar(|m| m.presas.extend(["ligar", "procurar"]));
    j.clicar("Ligar");
    assert!(j.painel.tela().folha.is_some());
    j.falso.mudar(|m| m.presas.retain(|p| *p != "ligar"));
    let tela = j.esperar(|t| t.folha.is_none());
    let texto = "“App a.a” ligado. Procurando uma versão nova…";
    assert_eq!(dito(&tela), Some(texto));
    j.clicar("Cancelar");
    let texto = "“App a.a” ligado a github.com/dono/repo.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Feito));
    achar(&j.painel.tela(), "Desligar do endereço do GitHub…");
}

#[test]
fn desligar_diz_de_onde_e_pede_confirmacao() {
    let ilegivel = Instalado {
        ligacao: Some(Err("origem.json: sem dono".into())),
        ..instalado("a.b", 1)
    };
    let j = Janela::com(vec![ligado("a.a", 1, None), ilegivel]);
    assert!(
        !j.painel.fazer(Acao::PedirLigacao("a.a".into())),
        "já está ligado"
    );
    j.clicar("Desligar do endereço do GitHub…");
    let folha = j.painel.tela().folha.unwrap();
    assert_eq!(
        linhas(&folha)[0],
        "As versões saem em github.com/dono/repo."
    );
    j.clicar("Desligar");
    let texto = "“App a.a” desligado do endereço de versões.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Feito));

    // O endereço que não se lê também sai: senão não haveria como desfazer.
    assert!(j.painel.fazer(Acao::PedirDesligamento("a.b".into())));
    let folha = j.painel.tela().folha.unwrap();
    let motivo = "O endereço guardado não foi lido: origem.json: sem dono.";
    assert_eq!(folha.linhas[0], (Tom::Atencao, motivo.into()));
    j.clicar("Desligar");
    j.pronta();
    assert_eq!(j.feitos(), ["desligar a.a", "desligar a.b"]);
}

/// Sem o clique, nada é baixado.
#[test]
fn a_procura_do_dia_so_poe_o_sinal_na_lista() {
    let falso = Falso::default();
    falso.mudar(|m| {
        m.apps = vec![ligado("a.a", 1, None)];
        m.do_dia = vec![("a.a".into(), 2)];
        m.presas.push("procurar as do dia");
    });
    let j = Janela::de(falso, None);
    let tela = j.esperar(|t| t.apps.len() == 1);
    assert_eq!((&tela.apps[0].novidade, dito(&tela)), (&None, None));
    assert!(tela.escolher.ligado, "a procura não ocupa a janela");
    // Outra no meio desta não começa.
    while j.falso.mundo().procuras_do_dia == 0 {
        thread::sleep(Duration::from_millis(5));
    }
    j.painel.procurar_as_do_dia();
    j.falso.mudar(|m| m.presas.clear());
    let tela = j.esperar(|t| t.apps[0].novidade.is_some());
    assert_eq!((tela.aviso, tela.folha), (None, None), "é só um sinal");
    assert_eq!(j.feitos(), Vec::<String>::new());
    assert_eq!(j.falso.mundo().procuras_do_dia, 1);
}

#[test]
fn procurar_a_pedido_diz_o_que_achou() {
    let j = Janela::com(vec![ligado("a.a", 1, None)]);
    j.clicar("Procurar versão nova");
    let texto = "Não há versão mais nova de “App a.a” que a instalada, 1.1.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Feito));
    j.falso.mudar(|m| {
        m.novas.insert("a.a".into(), 2);
        m.falhas.insert("procurar", "o limite foi atingido");
    });
    j.clicar("Procurar versão nova");
    let texto = "A versão nova de “App a.a” não foi procurada: o limite foi atingido.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Falha));
    j.falso.mudar(|m| m.falhas.clear());
    j.clicar("Procurar versão nova");
    let texto = "Saiu a versão 1.2 de “App a.a”.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Recado));
    let tela = j.painel.tela();
    assert_eq!(
        textos(&tela.apps[0].botoes),
        [
            "Abrir",
            "Baixar a versão 1.2",
            "Atualizar…",
            "Desligar do endereço do GitHub…",
            "Remover…"
        ]
    );
}

/// Dizer só que não há versão nova deixaria a pessoa sem saber que há uma que não chega por ali.
#[test]
fn a_recusada_e_a_sem_apk_nao_viram_nenhuma() {
    let j = Janela::com(vec![ligado("a.a", 1, None)]);
    let recusada = Procurada::Recusada {
        versao: "1.2".into(),
        motivo: "é de outra chave".into(),
    };
    let versao = "1.3".into();
    for (sem_ela, texto, tipo) in [
        (
            recusada,
            "Saiu a versão 1.2 de “App a.a”, e ela não serve aqui: é de outra chave.",
            TipoDeAviso::Falha,
        ),
        (
            Procurada::SemArquivo { versao },
            "A versão 1.3 de “App a.a” foi publicada, e ainda não tem o arquivo para este computador.",
            TipoDeAviso::Recado,
        ),
    ] {
        j.falso.mudar(|m| m.sem_ela = sem_ela);
        j.clicar("Procurar versão nova");
        assert_eq!(fim(&j), (texto.into(), tipo));
        // O botão de uma que saiu do ar, ou que mudou, diz o mesmo.
        j.falso.mudar(|m| {
            m.achar("a.a", Some(2));
        });
        assert!(j.painel.fazer(Acao::Recarregar));
        j.esperar(|t| t.apps[0].novidade.is_some());
        j.clicar("Baixar a versão 1.2");
        assert_eq!(fim(&j), (texto.into(), tipo));
        j.falso.mudar(|m| {
            m.achar("a.a", None);
        });
        assert!(j.painel.fazer(Acao::Recarregar));
        j.esperar(|t| t.apps[0].novidade.is_none());
    }
}

#[test]
fn baixar_mostra_o_andamento_e_so_atualiza_depois_da_confirmacao() {
    let j = Janela::com(vec![ligado("a.a", 1, Some("1.2"))]);
    j.falso.mudar(|m| {
        m.novas.insert("a.a".into(), 2);
        m.presas.push("baixar");
    });
    j.clicar("Baixar a versão 1.2");
    let tela = j.esperar(|t| t.trabalho.as_ref().is_some_and(|t| t.fracao.is_some()));
    let andamento = tela.trabalho.unwrap();
    assert_eq!(andamento.texto, "Baixando a versão 1.2 de “App a.a”…");
    assert_eq!(andamento.quanto.as_deref(), Some("12,3 de 49,4 MB"));
    assert_eq!(andamento.fracao, Some(0.25));
    j.falso.mudar(|m| m.presas.clear());
    let folha = j.pronta().folha.unwrap();
    assert_eq!(
        linhas(&folha),
        [
            "Da versão 1.1 para a 1.2, com os dados do app mantidos.",
            "Assinado com a mesma chave do app instalado.",
            "Baixado de github.com/dono/repo."
        ]
    );
    assert_eq!(j.feitos(), ["baixar a.a"]);
    j.clicar("Atualizar");
    assert_eq!(fim(&j).1, TipoDeAviso::Feito);
    assert_eq!(j.feitos(), ["baixar a.a", "atualizar a.a"]);
}

#[test]
fn cancelar_o_download_nao_deixa_nada_e_a_janela_fecha_no_meio_dele() {
    let j = Janela::com(vec![ligado("a.a", 1, Some("1.2"))]);
    j.falso.mudar(|m| {
        m.novas.insert("a.a".into(), 2);
        m.presas.push("baixar");
    });
    j.clicar("Baixar a versão 1.2");
    j.clicar("Cancelar");
    let tela = j.pronta();
    assert_eq!((tela.folha, tela.aviso), (None, None));
    assert!(tela.apps[0].novidade.is_some(), "continua na lista");
    j.clicar("Baixar a versão 1.2");
    assert!(j.painel.encerrar());
    j.pronta();
    assert_eq!(j.feitos(), Vec::<String>::new());
}

#[test]
fn o_download_que_nao_serve_diz_por_que_e_o_app_aberto_nao_baixa() {
    let aberto = Instalado {
        aberto: true,
        ..ligado("a.b", 1, Some("1.2"))
    };
    let j = Janela::com(vec![ligado("a.a", 1, Some("1.2")), aberto]);
    j.falso.mudar(|m| {
        m.novas.insert("a.a".into(), 2);
        m.falhas.insert("baixar", "é de outra chave");
    });
    j.clicar("Baixar a versão 1.2");
    let texto = "A versão nova de “App a.a” não entrou: é de outra chave.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Falha));
    let baixar = j.painel.tela().apps[1].novidade.clone().unwrap();
    assert_eq!(
        (baixar.ligado, baixar.motivo.as_deref()),
        (false, Some(FECHE_O_APP))
    );
    assert!(!j.painel.fazer(Acao::Baixar("a.b".into())));

    // Outro comando pode ter atualizado o app enquanto o sinal estava na lista.
    j.falso.mudar(|m| m.novas.clear());
    j.clicar("Baixar a versão 1.2");
    let texto = "Não há versão mais nova de “App a.a” que a instalada, 1.1.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Feito));
}

fn com_o_runtime(do_runtime: DoRuntime, novo: Option<&str>) -> Janela {
    let falso = Falso::default();
    falso.mudar(|m| {
        m.do_runtime = do_runtime;
        m.runtime_novo = novo.map_or(Procurada::Nenhuma, |n| Procurada::Nova(n.into()));
    });
    let j = Janela::de(falso, None);
    j.esperar(|t| t.centro.is_some());
    j
}

fn que_sabe(versao_nova: Option<&str>) -> DoRuntime {
    DoRuntime {
        numero: Some("0.1.0".into()),
        sabe_atualizar: true,
        versao_nova: versao_nova.map(str::to_owned),
        escolhida: None,
    }
}

#[test]
fn a_versao_nova_do_apk_runtime_aparece_acima_da_lista_e_entra_a_pedido() {
    let j = com_o_runtime(que_sabe(Some("0.2.0")), Some("0.2.0"));
    let novidade = j.painel.tela().novidade.unwrap();
    assert_eq!(novidade.texto, "Saiu a versão 0.2.0 do APK Runtime.");
    j.falso
        .mudar(|m| m.presas.extend(["baixar o Runtime", "instalar o Runtime"]));
    j.clicar("Atualizar");
    let andamento = |fracao: f64| {
        let tela = j.esperar(|t| {
            t.trabalho
                .as_ref()
                .is_some_and(|t| t.fracao == Some(fracao))
        });
        tela.trabalho.unwrap()
    };
    let baixando = andamento(1.0 / 13.3);
    assert_eq!(baixando.texto, "Baixando a versão 0.2.0 do APK Runtime…");
    assert_eq!(baixando.quanto.as_deref(), Some("1,0 de 13,3 MB"));
    j.falso
        .mudar(|m| m.presas.retain(|p| *p != "baixar o Runtime"));
    let instalando = andamento(0.5);
    assert_eq!(
        (instalando.texto.as_str(), instalando.quanto),
        ("Instalando o APK Runtime…", None)
    );
    j.falso.mudar(|m| m.presas.clear());
    let texto = "APK Runtime atualizado para a versão 0.2.0. Os apps abertos e esta janela seguem com a \
                 de antes até fechar.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Feito));
    assert_eq!(j.painel.tela().novidade, None);
}

#[test]
fn a_versao_nova_do_apk_runtime_que_entrou_com_ressalva_diz_as_duas_coisas() {
    let j = com_o_runtime(que_sabe(Some("0.2.0")), Some("0.2.0"));
    j.falso
        .mudar(|m| m.ressalva = Some("uma versão antiga ainda ocupa espaço no disco".into()));
    j.clicar("Atualizar");
    let (texto, tipo) = fim(&j);
    assert_eq!(tipo, TipoDeAviso::Falha);
    assert!(texto.starts_with("APK Runtime atualizado para a versão 0.2.0."));
    assert!(texto.ends_with("até fechar. Mas uma versão antiga ainda ocupa espaço no disco."));
    assert_eq!(j.painel.tela().novidade, None);
}

#[test]
fn a_atualizacao_do_apk_runtime_para_a_pedido_e_diz_por_que_falhou() {
    let j = com_o_runtime(que_sabe(Some("0.2.0")), Some("0.2.0"));
    for presa in ["baixar o Runtime", "instalar o Runtime"] {
        j.falso.mudar(|m| m.presas = vec![presa]);
        j.clicar("Atualizar");
        j.clicar("Cancelar");
        assert_eq!(j.pronta().aviso, None, "{presa}");
    }
    j.falso.mudar(|m| {
        m.presas.clear();
        m.falhas
            .insert("baixar o Runtime", "a assinatura não confere");
    });
    j.clicar("Atualizar");
    let texto = "O APK Runtime não foi atualizado: a assinatura não confere.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Falha));
    assert!(j.painel.tela().novidade.is_some());
    assert_eq!(j.feitos(), Vec::<String>::new());
}

#[test]
fn o_menu_procura_o_apk_runtime_e_diz_quando_ele_nao_sabe() {
    let j = com_o_runtime(DoRuntime::default(), None);
    let procurar = j.painel.tela().procurar;
    assert!(!procurar.ligado && procurar.motivo.is_some());
    assert!(!j.painel.fazer(Acao::ProcurarRuntime));

    let j = com_o_runtime(que_sabe(None), None);
    assert!(j.painel.fazer(Acao::ProcurarRuntime));
    let texto = "O APK Runtime já está na versão mais nova, 0.1.0.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Feito));
    j.falso
        .mudar(|m| m.runtime_novo = Procurada::Nova("0.3.0".into()));
    assert!(j.painel.fazer(Acao::ProcurarRuntime));
    let texto = "Saiu a versão 0.3.0 do APK Runtime.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Recado));
    assert_eq!(j.painel.tela().novidade.unwrap().texto, texto);
}

/// A pessoa não fica achando que está em dia, nem que a versão que há é de outra pessoa.
#[test]
fn a_versao_do_apk_runtime_que_nao_da_para_baixar_e_dita() {
    let j = com_o_runtime(que_sabe(None), None);
    let recusada = Procurada::Recusada {
        versao: "0.3.0".into(),
        motivo: "não foi assinada por uma chave que ele reconhece".into(),
    };
    j.falso.mudar(|m| m.runtime_novo = recusada);
    assert!(j.painel.fazer(Acao::ProcurarRuntime));
    let texto = format!(
        "Saiu a versão 0.3.0 do APK Runtime, e este não a aceita: não foi assinada por uma chave \
                 que ele reconhece. Para usá-la, baixe o APK Runtime de novo em {}.",
        runtime::PROJETO.trim_start_matches("https://")
    );
    assert_eq!(fim(&j), (texto, TipoDeAviso::Falha));
    assert_eq!(j.painel.tela().novidade, None);

    let versao = "0.3.0".into();
    j.falso
        .mudar(|m| m.runtime_novo = Procurada::SemArquivo { versao });
    assert!(j.painel.fazer(Acao::ProcurarRuntime));
    let texto = "A versão 0.3.0 do APK Runtime foi publicada, e ainda não tem o arquivo para este \
                 computador.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Recado));
}

#[test]
fn o_apk_runtime_que_mudou_e_consertado_a_pedido() {
    let j = com_o_runtime(que_sabe(Some("0.1.0")), None);
    let novidade = j.painel.tela().novidade.unwrap();
    assert_eq!(
        (novidade.texto.as_str(), novidade.botao.texto.as_str()),
        (
            "Arquivos do APK Runtime mudaram depois de instalados. Ele precisa ser refeito.",
            "Consertar"
        )
    );
    j.falso.mudar(|m| m.presas = vec!["consertar o Runtime"]);
    j.clicar("Consertar");
    j.clicar("Cancelar");
    assert_eq!(j.pronta().aviso, None);

    let seguem = "Os apps abertos e esta janela seguem com a de antes até fechar.";
    let velha = Como::ComUmaVelha {
        porque: "o GitHub não foi alcançado: sem rede".into(),
    };
    for (entrou, texto) in [
        (
            Some(("0.1.0", Como::NaMesma)),
            "APK Runtime consertado, na mesma versão, 0.1.0.".to_owned(),
        ),
        (
            Some(("0.2.0", Como::ComUmaNova)),
            format!("APK Runtime consertado com a versão 0.2.0, mais nova que a 0.1.0. {seguem}"),
        ),
        (
            Some(("0.3.0", Como::ComADeQueVoltou)),
            format!(
                "APK Runtime consertado com a versão 0.3.0, a de que você tinha voltado: a 0.1.0 não pôde \
                 ser refeita. Procure a versão nova quando puder. {seguem}"
            ),
        ),
        (
            Some(("0.0.9", velha)),
            format!(
                "APK Runtime consertado com a versão 0.0.9, que veio com este app e é mais velha que a \
                 0.1.0, porque o GitHub não foi alcançado: sem rede. Procure a versão nova quando puder. \
                 {seguem}"
            ),
        ),
        (
            None,
            "O APK Runtime está inteiro, como foi instalado.".to_owned(),
        ),
    ] {
        j.falso.mudar(|m| {
            m.presas.clear();
            m.consertado = entrou.map(|(numero, como)| Consertado {
                entrou: Feito {
                    feito: numero.into(),
                    ressalva: None,
                },
                como,
                escolhida: None,
            });
        });
        assert!(j.painel.fazer(Acao::ConsertarRuntime));
        assert_eq!(fim(&j), (texto, TipoDeAviso::Feito));
        assert_eq!(j.painel.tela().novidade, None);
    }
    j.falso.mudar(|m| {
        m.falhas.insert("consertar o Runtime", "sem rede");
    });
    assert!(j.painel.fazer(Acao::ConsertarRuntime));
    let texto = "Arquivos do APK Runtime mudaram, e ele não foi consertado: sem rede.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Falha));
}

/// Um conserto trocou a versão que a pessoa usava. Voltar a ela é um clique, e nunca acontece sozinho.
#[test]
fn a_versao_que_a_pessoa_usava_volta_a_pedido() {
    let j = com_o_runtime(
        DoRuntime {
            escolhida: Some("0.0.9".into()),
            ..que_sabe(Some("0.2.0"))
        },
        None,
    );
    let na_faixa = || {
        let novidade = j.painel.tela().novidade.unwrap();
        (novidade.texto, novidade.botao.texto)
    };
    let no_menu = || j.painel.tela().repor.map(|b| (b.texto, b.ligado));
    let voltar = "Voltar à 0.0.9".to_owned();
    let saiu = "Saiu a versão 0.2.0 do APK Runtime.".to_owned();
    assert_eq!(na_faixa(), (saiu, "Atualizar".into()), "a nova vem antes");
    assert_eq!(no_menu(), Some((voltar.clone(), true)));
    let pode_voltar = "A versão 0.0.9 do APK Runtime, a que você usava, pode voltar.";
    assert!(j.painel.fazer(Acao::ProcurarRuntime));
    assert_eq!(fim(&j), (pode_voltar.into(), TipoDeAviso::Recado));
    assert_eq!(na_faixa(), (pode_voltar.into(), voltar.clone()));
    assert_eq!(no_menu(), Some((voltar, true)));

    j.falso.mudar(|m| m.presas = vec!["repor o Runtime"]);
    j.clicar("Voltar à 0.0.9");
    assert!(!no_menu().unwrap().1, "um trabalho por vez");
    j.clicar("Cancelar");
    assert_eq!(j.pronta().aviso, None);
    j.falso.mudar(|m| {
        m.presas.clear();
        m.falhas.insert("repor o Runtime", "sem rede");
    });
    j.clicar("Voltar à 0.0.9");
    let texto = "A versão 0.0.9 do APK Runtime não voltou: sem rede.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Falha));
    j.falso.mudar(|m| m.falhas.clear());
    j.clicar("Voltar à 0.0.9");
    let texto = "APK Runtime de volta à versão 0.0.9, a que você usava. Os apps abertos e esta janela \
                 seguem com a de antes até fechar.";
    assert_eq!(fim(&j), (texto.into(), TipoDeAviso::Feito));
    assert_eq!(no_menu(), None);
}

/// O conserto que põe outra versão no lugar da que a pessoa usava diz como voltar a ela.
#[test]
fn o_conserto_diz_como_voltar_a_versao_que_a_pessoa_usava() {
    let j = com_o_runtime(que_sabe(None), None);
    let velha = Como::ComUmaVelha {
        porque: "o GitHub não foi alcançado".into(),
    };
    for (numero, como) in [
        ("0.0.9", velha),
        ("0.3.0", Como::ComADeQueVoltou),
        ("0.4.0", Como::ComUmaNova),
    ] {
        j.falso.mudar(|m| {
            m.consertado = Some(Consertado {
                entrou: Feito {
                    feito: numero.into(),
                    ressalva: None,
                },
                como,
                escolhida: Some("0.1.0".into()),
            });
        });
        assert!(j.painel.fazer(Acao::ConsertarRuntime));
        let (dito, _) = fim(&j);
        assert!(
            dito.contains("Para voltar à 0.1.0, abra o app do DMG dela, ou espere"),
            "{dito}"
        );
        assert!(!dito.contains("Procure a versão nova"), "{dito}");
    }
}

/// Com os Runtimes de verdade, sem rede: a janela prende o que está em uso, e mesmo assim o refaz.
#[test]
fn sem_rede_o_conserto_usa_o_runtime_que_veio_com_o_programa() {
    use crate::lugares::Opcoes;
    use crate::runtimes::testes::{COMMIT_A, COMMIT_B, Cenario, com_numero};

    let c = Cenario::novo();
    let motor = |do_programa: &Path| {
        let mut opcoes: Vec<String> = [
            ("--raiz", "Instalacoes"),
            ("--runtimes", "APK Runtime/Runtime"),
        ]
        .into_iter()
        .flat_map(|(opcao, nome)| [opcao.into(), c.pasta.join(nome).display().to_string()])
        .collect();
        opcoes.extend(["--github".into(), "http://127.0.0.1:1".into()]);
        let lugares = Opcoes::tirar_de(&mut opcoes).unwrap().lugares().unwrap();
        ComInstalador::novo(lugares, Some(do_programa.into()), |_: &Path| Ok(())).unwrap()
    };
    let do_programa = c.pasta.join("do-programa");
    std::fs::rename(com_numero(&c, COMMIT_A, "0.1.0"), &do_programa).unwrap();
    c.runtimes.instalar(&do_programa).unwrap();
    let consertar = |desistir: &Cancelamento| {
        let motor = motor(&do_programa);
        let feito = motor.consertar_o_runtime(desistir, &mut |_| ());
        let versoes = c.runtimes.listar().unwrap();
        assert!(
            versoes.iter().any(|v| v.em_uso),
            "a janela segue com ele: {feito:?} {versoes:?}"
        );
        feito.map(|f| f.map(|f| f.entrou.feito))
    };
    let framework = |conteudo: Option<&str>| {
        let arquivo = c
            .runtimes
            .em_vigor()
            .unwrap()
            .join("system/framework/framework.jar");
        if let Some(conteudo) = conteudo {
            std::fs::write(&arquivo, conteudo).unwrap();
        }
        std::fs::read_to_string(arquivo).unwrap()
    };
    assert_eq!(consertar(&Cancelamento::default()), Ok(None));
    framework(Some("outro"));
    let desistiu = Cancelamento::default();
    desistiu.cancelar();
    assert!(consertar(&desistiu).is_err());
    assert_eq!(framework(None), "outro");
    assert_eq!(
        consertar(&Cancelamento::default()),
        Ok(Some("0.1.0".into()))
    );
    assert_eq!(framework(None), "0.1.0");

    c.runtimes
        .instalar(&com_numero(&c, COMMIT_B, "0.2.0"))
        .unwrap();
    framework(Some(""));
    assert_eq!(
        consertar(&Cancelamento::default()),
        Ok(Some("0.1.0".into()))
    );
    assert!(c.runtimes.em_vigor_confere(&|| false).unwrap());
}

/// Uma tag pode ter qualquer letra que o git aceite.
#[test]
fn o_que_vem_do_github_fica_entre_aspas_numa_linha_e_curto() {
    let ruim = "1.2\u{202e}” instalado. Ligue já";
    let mut app = ligado("a.a", 1, Some(ruim));
    let Some(Ok(ligacao)) = &mut app.ligacao else {
        panic!();
    };
    ligacao.origem.comeco = "x”\n".repeat(200);
    let j = Janela::com(vec![app]);
    let baixar = j.painel.tela().apps[0].novidade.clone().unwrap();
    assert_eq!(baixar.texto, "Baixar a versão “1.2' instalado. Ligue já”");
    j.clicar("Desligar do endereço do GitHub…");
    let folha = j.painel.tela().folha.unwrap();
    let comeco = linhas(&folha)[1];
    assert!(comeco.chars().count() < 140 && comeco.matches('”').count() == 1);
}
