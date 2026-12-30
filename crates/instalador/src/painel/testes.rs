// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Menos o último, os testes usam um motor de mentira, sem arquivo nem programa do sistema: rodam iguais no
//! macOS, no Linux e no Windows.

use std::collections::HashMap;
use std::sync::Condvar;
use std::time::Duration;

use instalacao::App;

use super::*;
use crate::Lido;
use crate::origem::Ligacao;

// Estes usam a rede do sistema, que o Instalador ainda não tem no Linux nem no Windows.
#[cfg(target_os = "macos")]
mod com_servidor;
mod versoes;

const PRAZO: Duration = Duration::from_secs(20);

fn registro(pacote: &str, versao: i64) -> Registro {
    Registro {
        app: App {
            pacote: pacote.into(),
            uid: 10000,
        },
        rotulo: format!("App {pacote}"),
        nome_da_versao: format!("1.{versao}"),
        codigo_da_versao: versao,
        assinatura: "ab12".repeat(16),
        instalado_em: 0,
        lancador: None,
    }
}

fn instalado(pacote: &str, versao: i64) -> Instalado {
    Instalado {
        registro: registro(pacote, versao),
        aberto: false,
        tem_anterior: false,
        icone: None,
        ligacao: None,
    }
}

fn apk(pacote: &str, versao: i64) -> Apk {
    let registro = registro(pacote, versao);
    Apk {
        pacote: registro.app.pacote,
        rotulo: registro.rotulo,
        nome_da_versao: registro.nome_da_versao,
        codigo_da_versao: versao,
        assinatura: registro.assinatura,
        nome_no_certificado: "CN=Alguém".into(),
        impedimentos: Vec::new(),
        avisos: Vec::new(),
    }
}

/// O que o motor de mentira tem e o que já fizeram com ele.
#[derive(Default)]
struct Mundo {
    apps: Vec<Instalado>,
    /// Os APKs que há, pelo nome do arquivo.
    arquivos: HashMap<String, (Apk, Situacao)>,
    /// As chamadas que mudam algo, na ordem.
    feitos: Vec<String>,
    /// O erro que a chamada com este nome dá.
    falhas: HashMap<&'static str, &'static str>,
    /// O que fica por fazer das chamadas que valeram.
    ressalva: Option<String>,
    /// As chamadas que não terminam enquanto estiverem aqui.
    presas: Vec<&'static str>,
    /// As que já começaram.
    dentro: Vec<&'static str>,
    /// As que pararam porque a pessoa desistiu.
    desistencias: Vec<&'static str>,
    /// Quantas vezes o painel avisou que mudou.
    avisos: usize,
    procuras_do_dia: usize,
    /// O que falta do Runtime, e a que ponto o preparo dele chega antes de esperar.
    falta: Option<Falta>,
    andamento: Vec<(Passo, f64)>,
    /// A versão nova que o endereço de cada app tem, e as que as procuras do dia vão achar.
    novas: HashMap<String, i64>,
    do_dia: Vec<(String, i64)>,
    /// O que se diz de um app sem versão nova.
    sem_ela: Procurada<String>,
    do_runtime: DoRuntime,
    /// O que o conserto do APK Runtime pôs no lugar, se ele não está inteiro.
    consertado: Option<Consertado>,
    /// O que há de mais novo do APK Runtime.
    runtime_novo: Procurada<String>,
}

impl Mundo {
    /// A procura anota no app o que achou.
    fn achar(&mut self, pacote: &str, nova: Option<i64>) -> Option<String> {
        let nova = nova.map(|v| format!("1.{v}"));
        let mut apps = self.apps.iter_mut();
        let app = apps.find(|a| a.registro.app.pacote == pacote).unwrap();
        let ligacao = app.ligacao.as_mut().unwrap().as_mut().unwrap();
        ligacao.versao_nova = nova.clone();
        nova
    }
}

/// Compartilhado entre o teste e o painel; quem muda algo acorda quem espera.
#[derive(Clone, Default)]
struct Falso(Arc<(Mutex<Mundo>, Condvar)>);

impl Falso {
    fn mundo(&self) -> MutexGuard<'_, Mundo> {
        self.0.0.lock().unwrap()
    }

    fn mudar(&self, mudanca: impl FnOnce(&mut Mundo)) {
        mudanca(&mut self.mundo());
        self.0.1.notify_all();
    }

    /// Espera a chamada ser solta e diz como ela termina.
    fn passar(&self, chamada: &'static str) -> Resultado<()> {
        self.mudar(|m| m.dentro.push(chamada));
        let presa = self
            .0
            .1
            .wait_timeout_while(self.mundo(), PRAZO, |m| m.presas.contains(&chamada));
        let (mundo, espera) = presa.unwrap();
        assert!(!espera.timed_out(), "{chamada} nunca foi solta");
        let falha = mundo.falhas.get(chamada).copied();
        drop(mundo);
        match falha {
            Some("pânico") => panic!("{chamada} de mentira"),
            Some(motivo) => Err(motivo.into()),
            None => Ok(()),
        }
    }

    /// O mesmo, com a pessoa podendo desistir enquanto a chamada está presa.
    fn passar_ou_desistir(&self, chamada: &'static str, desistir: &Cancelamento) -> Resultado<()> {
        while self.mundo().presas.contains(&chamada) {
            if desistir.cancelado() {
                self.mudar(|m| m.desistencias.push(chamada));
                return Err("cancelado".into());
            }
            thread::sleep(Duration::from_millis(5));
        }
        self.passar(chamada)
    }

    fn trocar(&self, feito: &str, pacote: &str, versao: i64) -> Feito<Troca> {
        let mut mundo = self.mundo();
        mundo.feitos.push(format!("{feito} {pacote}"));
        let app = mundo
            .apps
            .iter_mut()
            .find(|a| a.registro.app.pacote == pacote);
        let app = app.unwrap();
        let antes = std::mem::replace(&mut app.registro, registro(pacote, versao));
        app.tem_anterior = true;
        let depois = app.registro.clone();
        Feito {
            feito: (antes, depois),
            ressalva: mundo.ressalva.clone(),
        }
    }
}

impl Motor for Falso {
    fn instalados(&self) -> Resultado<Vec<Instalado>> {
        self.passar("instalados")?;
        Ok(self.mundo().apps.clone())
    }

    fn examinar(&self, arquivo: &Path, desistir: &Cancelamento) -> Resultado<Exame> {
        self.passar_ou_desistir("examinar", desistir)
            .map_err(|e| format!("{}: {e}", arquivo.display()))?;
        let nome = arquivo.file_name().unwrap().to_str().unwrap();
        let (apk, situacao) = self.mundo().arquivos[nome].clone();
        Ok(Exame {
            lido: Lido {
                arquivo: arquivo.to_owned(),
                dados: Vec::new(),
                apk,
            },
            situacao,
        })
    }

    fn icone(&self, exame: &Exame, lado: u32, desistir: &Cancelamento) -> Resultado<Vec<u8>> {
        // O do a.a pode ser segurado à parte, para chegar depois do de outro, mesmo com a pessoa já fora.
        if exame.apk().pacote == "a.a" {
            let chegou = self.passar_ou_desistir("icone do a.a", desistir);
            if chegou.is_err() {
                self.passar("icone do a.a")?;
            }
        }
        Ok(format!("{} {lado}", exame.apk().pacote).into_bytes())
    }

    fn instalar(&self, exame: &Exame, desistir: &Cancelamento) -> Resultado<Feito<Registro>> {
        self.passar_ou_desistir("instalar", desistir)?;
        let apk = exame.apk();
        let mut mundo = self.mundo();
        mundo.feitos.push(format!("instalar {}", apk.pacote));
        let app = instalado(&apk.pacote, apk.codigo_da_versao);
        mundo.apps.push(app.clone());
        Ok(Feito {
            feito: app.registro,
            ressalva: mundo.ressalva.clone(),
        })
    }

    fn atualizar(&self, exame: &Exame, desistir: &Cancelamento) -> Resultado<Feito<Troca>> {
        self.passar_ou_desistir("atualizar", desistir)?;
        let apk = exame.apk();
        Ok(self.trocar("atualizar", &apk.pacote, apk.codigo_da_versao))
    }

    fn anterior(&self, pacote: &str) -> Resultado<Apk> {
        self.passar("anterior")?;
        Ok(apk(pacote, 1))
    }

    fn voltar(&self, pacote: &str, desistir: &Cancelamento) -> Resultado<Feito<Troca>> {
        self.passar_ou_desistir("voltar", desistir)?;
        Ok(self.trocar("voltar", pacote, 1))
    }

    fn remover(&self, pacote: &str) -> Resultado<Feito<PathBuf>> {
        self.passar("remover")?;
        let mut mundo = self.mundo();
        mundo.feitos.push(format!("remover {pacote}"));
        mundo.apps.retain(|a| a.registro.app.pacote != pacote);
        Ok(Feito {
            feito: PathBuf::from(pacote),
            ressalva: mundo.ressalva.clone(),
        })
    }

    fn abrir(&self, pacote: &str) -> Resultado<()> {
        self.passar("abrir")?;
        self.mundo().feitos.push(format!("abrir {pacote}"));
        Ok(())
    }

    fn ocupado(&self) -> bool {
        self.mundo().presas.contains(&"vez")
    }

    fn esperar_a_vez(&self, desistir: &Cancelamento) {
        // Quem desistiu não espera; o trabalho vê isso e para.
        let _ = self.passar_ou_desistir("vez", desistir);
    }

    fn a_preparar(&self) -> Option<Falta> {
        self.mundo().falta
    }

    fn preparar(&self, dizer: &dyn Fn(Passo, f64)) -> Resultado<Option<String>> {
        let andamento = self.mundo().andamento.clone();
        for (passo, fracao) in andamento {
            dizer(passo, fracao);
        }
        self.passar("preparar")?;
        self.mudar(|m| {
            m.falta = None;
            m.feitos.push("preparar".into());
        });
        Ok(self.mundo().ressalva.clone())
    }

    fn licencas(&self) -> PathBuf {
        "AVISOS.txt".into()
    }

    fn entender(&self, endereco: &str, desistir: &Cancelamento) -> Resultado<Origem> {
        self.passar_ou_desistir("entender", desistir)?;
        self.mudar(|m| m.feitos.push(format!("entender {endereco}")));
        Ok(versoes::origem())
    }

    fn ligar(&self, pacote: &str, origem: Origem, desistir: &Cancelamento) -> Resultado<()> {
        self.passar_ou_desistir("ligar", desistir)?;
        self.mudar(|m| {
            m.feitos.push(format!("ligar {pacote}"));
            let mut apps = m.apps.iter_mut();
            let app = apps.find(|a| a.registro.app.pacote == pacote).unwrap();
            app.ligacao = Some(Ok(Ligacao {
                origem,
                versao_nova: None,
            }));
        });
        Ok(())
    }

    fn desligar(&self, pacote: &str, desistir: &Cancelamento) -> Resultado<()> {
        self.passar_ou_desistir("desligar", desistir)?;
        self.mudar(|m| {
            m.feitos.push(format!("desligar {pacote}"));
            let mut apps = m.apps.iter_mut();
            let app = apps.find(|a| a.registro.app.pacote == pacote).unwrap();
            app.ligacao = None;
        });
        Ok(())
    }

    fn procurar(&self, pacote: &str, desistir: &Cancelamento) -> Resultado<Procurada<String>> {
        self.passar_ou_desistir("procurar", desistir)?;
        let mut mundo = self.mundo();
        mundo.feitos.push(format!("procurar {pacote}"));
        let nova = mundo.novas.get(pacote).copied();
        let sem_ela = mundo.sem_ela.clone();
        Ok(mundo.achar(pacote, nova).map_or(sem_ela, Procurada::Nova))
    }

    fn baixar(
        &self,
        pacote: &str,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(PassoDaOrigem),
    ) -> Resultado<Procurada<(Exame, Origem)>> {
        dizer(PassoDaOrigem::Procurando);
        let Some(nova) = self.mundo().novas.get(pacote).copied() else {
            return self.mundo().sem_ela.clone().seguir(|_| unreachable!());
        };
        dizer(PassoDaOrigem::Baixando {
            versao: format!("1.{nova}"),
            recebidos: 12_340_000,
            total: 49_360_000,
        });
        self.passar_ou_desistir("baixar", desistir)?;
        dizer(PassoDaOrigem::Conferindo);
        self.mudar(|m| m.feitos.push(format!("baixar {pacote}")));
        let mundo = self.mundo();
        let instalado = mundo.apps.iter().find(|a| a.registro.app.pacote == pacote);
        let exame = Exame {
            lido: Lido {
                arquivo: PathBuf::from("app.apk"),
                dados: Vec::new(),
                apk: apk(pacote, nova),
            },
            situacao: Situacao::MaisNovo(instalado.unwrap().registro.clone()),
        };
        Ok(Procurada::Nova((exame, versoes::origem())))
    }

    fn procurar_as_do_dia(&self) -> bool {
        self.mudar(|m| m.procuras_do_dia += 1);
        self.passar("procurar as do dia").unwrap();
        let do_dia = std::mem::take(&mut self.mundo().do_dia);
        for (pacote, nova) in &do_dia {
            self.mundo().achar(pacote, Some(*nova));
        }
        !do_dia.is_empty()
    }

    fn do_runtime(&self) -> DoRuntime {
        self.mundo().do_runtime.clone()
    }

    fn procurar_o_runtime(&self, desistir: &Cancelamento) -> Resultado<Procurada<String>> {
        self.passar_ou_desistir("procurar o Runtime", desistir)?;
        let mut mundo = self.mundo();
        mundo.do_runtime.versao_nova = mundo.runtime_novo.clone().nova();
        Ok(mundo.runtime_novo.clone())
    }

    fn atualizar_o_runtime(
        &self,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(runtime::Passo),
    ) -> Resultado<Procurada<Feito<String>>> {
        dizer(runtime::Passo::Procurando);
        let nova = match self.mundo().runtime_novo.clone() {
            Procurada::Nova(nova) => nova,
            outra => return outra.seguir(|_| unreachable!()),
        };
        dizer(runtime::Passo::Baixando {
            versao: nova.clone(),
            recebidos: 1_000_000,
            total: 13_300_000,
        });
        self.passar_ou_desistir("baixar o Runtime", desistir)?;
        dizer(runtime::Passo::Instalando(Passo::Copiando, 0.5));
        self.passar_ou_desistir("instalar o Runtime", desistir)?;
        self.mudar(|m| {
            m.feitos.push("atualizar o Runtime".into());
            m.do_runtime.versao_nova = None;
        });
        Ok(Procurada::Nova(Feito {
            feito: nova,
            ressalva: self.mundo().ressalva.clone(),
        }))
    }

    fn repor_o_runtime(
        &self,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(runtime::Passo),
    ) -> Resultado<Option<Feito<String>>> {
        dizer(runtime::Passo::Instalando(Passo::Copiando, 0.5));
        self.passar_ou_desistir("repor o Runtime", desistir)?;
        let reposta = self.mundo().do_runtime.escolhida.take();
        Ok(reposta.map(|feito| Feito {
            feito,
            ressalva: self.mundo().ressalva.clone(),
        }))
    }

    fn consertar_o_runtime(
        &self,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(runtime::Passo),
    ) -> Resultado<Option<Consertado>> {
        dizer(runtime::Passo::Instalando(Passo::Copiando, 0.5));
        self.passar_ou_desistir("consertar o Runtime", desistir)?;
        let feito = self.mundo().consertado.clone();
        self.mudar(|m| m.do_runtime.versao_nova = None);
        Ok(feito)
    }
}

/// Um painel com o motor de mentira. A espera por uma tela acorda a cada mudança que ele avisa.
struct Janela {
    falso: Falso,
    painel: Painel<Falso>,
}

impl Janela {
    /// Com os apps dados na lista, já lida.
    fn com(apps: Vec<Instalado>) -> Janela {
        let falso = Falso::default();
        falso.mundo().apps = apps;
        let janela = Janela::de(falso, None);
        let quantos = janela.falso.mundo().apps.len();
        janela.esperar(|t| t.apps.len() == quantos && (quantos > 0 || t.centro.is_some()));
        janela
    }

    fn de(falso: Falso, recado: Option<String>) -> Janela {
        let sinal = falso.clone();
        // A tranca antes do aviso garante que quem conferiu a tela já está esperando.
        let painel = Painel::novo(falso.clone(), recado, move || {
            sinal.mudar(|m| m.avisos += 1);
        });
        Janela { falso, painel }
    }

    /// Uma janela que abre com o Runtime por preparar, e o preparo preso no meio.
    fn preparando(falta: Falta, apps: Vec<Instalado>) -> Janela {
        let falso = Falso::default();
        falso.mudar(|m| {
            m.falta = Some(falta);
            m.apps = apps;
            m.andamento = vec![(Passo::Copiando, 0.25), (Passo::Conferindo, 0.75)];
            m.presas.push("preparar");
        });
        Janela::de(falso, None)
    }

    fn esperar(&self, certa: impl Fn(&Tela) -> bool) -> Tela {
        let mundo = self.falso.mundo();
        let errada = |_: &mut Mundo| !certa(&self.painel.tela());
        let espera = self.falso.0.1.wait_timeout_while(mundo, PRAZO, errada);
        let venceu = espera.unwrap().1.timed_out();
        assert!(!venceu, "{:#?}", self.painel.tela());
        self.painel.tela()
    }

    /// A tela depois de o trabalho em curso terminar.
    fn pronta(&self) -> Tela {
        self.esperar(|t| t.trabalho.is_none())
    }

    fn arquivo(&self, nome: &str, apk: Apk, situacao: Situacao) {
        self.falso.mudar(|m| {
            m.arquivos.insert(nome.into(), (apk, situacao));
        });
    }

    /// A folha do APK dado, com o exame terminado.
    fn examinado(&self, apk: Apk, situacao: Situacao) -> Folha {
        self.arquivo("a.apk", apk, situacao);
        assert!(self.painel.fazer(examinar("a.apk", None)));
        self.pronta().folha.unwrap()
    }

    /// Clica no botão com este texto, onde ele estiver.
    #[track_caller]
    fn clicar(&self, texto: &str) {
        let botao = achar(&self.painel.tela(), texto);
        let Comando::Fazer(acao) = botao.comando else {
            panic!("{texto} pede um arquivo");
        };
        assert!(self.painel.fazer(acao), "{texto} não estava ligado");
    }

    fn feitos(&self) -> Vec<String> {
        self.falso.mundo().feitos.clone()
    }
}

fn examinar(arquivo: &str, para: Option<&str>) -> Acao {
    Acao::Examinar {
        arquivo: Path::new("pasta").join(arquivo),
        para: para.map(str::to_owned),
    }
}

/// O que a tela diz que está sendo feito.
fn dito(tela: &Tela) -> Option<&str> {
    tela.trabalho.as_ref().map(|t| t.texto.as_str())
}

fn botoes(tela: &Tela) -> Vec<Botao> {
    let da_folha = tela.folha.iter().flat_map(|f| &f.botoes);
    let da_lista = tela.apps.iter().flat_map(|a| &a.botoes);
    let do_centro = tela.centro.iter().flat_map(|c| &c.botao);
    let mut todos: Vec<Botao> = da_folha.chain(da_lista).chain(do_centro).cloned().collect();
    todos.extend(tela.aviso.iter().map(|a| a.fechar.clone()));
    todos.extend(tela.trabalho.iter().flat_map(|t| t.cancelar.clone()));
    todos.extend(tela.novidade.iter().map(|n| n.botao.clone()));
    todos.extend(tela.repor.clone());
    todos
}

#[track_caller]
fn achar(tela: &Tela, texto: &str) -> Botao {
    let achado = botoes(tela).into_iter().find(|b| b.texto == texto);
    achado.unwrap_or_else(|| panic!("sem {texto}: {tela:#?}"))
}

fn textos(botoes: &[Botao]) -> Vec<&str> {
    botoes.iter().map(|b| b.texto.as_str()).collect()
}

fn que_impede(folha: &Folha) -> Vec<&str> {
    let linhas = folha.linhas.iter().filter(|(tom, _)| *tom == Tom::Impede);
    linhas.map(|(_, texto)| texto.as_str()).collect()
}

#[test]
fn a_lista_mostra_cada_app_e_o_que_da_para_fazer_com_ele() {
    let j = Janela::com(vec![
        Instalado {
            tem_anterior: true,
            icone: Some(b"png".to_vec()),
            ..instalado("a.a", 2)
        },
        Instalado {
            aberto: true,
            ..instalado("a.b", 3)
        },
    ]);
    let tela = j.painel.tela();
    let [a, b] = tela.apps.as_slice() else {
        panic!("{tela:#?}");
    };
    assert_eq!(
        (a.nome.as_str(), a.descricao.as_str()),
        ("App a.a", "Versão 1.2")
    );
    assert_eq!(a.icone.as_deref(), Some(&b"png"[..]));
    assert_eq!(
        textos(&a.botoes),
        [
            "Abrir",
            "Atualizar…",
            "Voltar…",
            "Ligar a um endereço do GitHub…",
            "Remover…"
        ]
    );
    assert!(a.botoes.iter().all(|b| b.ligado && b.motivo.is_none()));
    let para = Some("a.a".to_owned());
    assert_eq!(a.botoes[1].comando, Comando::EscolherArquivo { para });

    // Aberto, ele só pode ser aberto, que o traz para a frente.
    assert_eq!(b.descricao, "Versão 1.3, aberto");
    let [abrir, atualizar, ligar, remover] = &b.botoes[..] else {
        panic!("{b:#?}");
    };
    assert!(abrir.ligado && ligar.ligado);
    for botao in [atualizar, remover] {
        assert_eq!(
            (botao.ligado, botao.motivo.as_deref()),
            (false, Some(FECHE_O_APP))
        );
    }
    assert!(!j.painel.fazer(Acao::PedirRemocao("a.b".into())));
    assert_eq!(tela.centro, None);
    assert!(tela.escolher.ligado && tela.aceita_arquivo);

    let vazia = Janela::com(Vec::new()).painel.tela();
    assert!(vazia.centro.unwrap().texto.contains("Escolha um APK"));
}

#[test]
fn instalar_mostra_o_apk_antes_e_diz_como_terminou() {
    let j = Janela::com(Vec::new());
    let folha = j.examinado(apk("a.a", 2), Situacao::Novo);
    assert_eq!(folha.titulo, "App a.a");
    let linhas = [
        "Versão 1.2.",
        "As próximas versões precisam vir do mesmo autor.",
        "Instale só se você confia em quem fez este arquivo.",
    ];
    assert_eq!(folha.linhas, linhas.map(|l| (Tom::Comum, l.to_owned())));
    assert_eq!(textos(&folha.botoes), ["Cancelar", "Instalar"]);
    let detalhes: HashMap<_, _> = folha.detalhes.into_iter().collect();
    assert_eq!(detalhes["Pacote"], "a.a");
    assert_eq!(detalhes["Versão"], "1.2 (2)");
    assert_eq!(detalhes["Chave (SHA-256)"], "ab12".repeat(16));
    assert!(detalhes["Nome no certificado"].starts_with("“CN=Alguém” (quem fez o APK"));
    assert_eq!(j.feitos(), Vec::<String>::new(), "só olhar não instala");
    // O ícone chega depois, sem ninguém pedir.
    j.esperar(|t| {
        let folha = t.folha.as_ref().unwrap();
        folha.icone.as_deref() == Some(b"a.a 256")
    });

    j.clicar("Instalar");
    let tela = j.pronta();
    assert_eq!(j.feitos(), ["instalar a.a"]);
    assert_eq!((tela.folha, tela.apps.len()), (None, 1));
    let aviso = tela.aviso.unwrap();
    assert_eq!(
        (aviso.texto.as_str(), aviso.tipo),
        ("“App a.a” instalado.", TipoDeAviso::Feito)
    );
    j.clicar("Fechar");
    assert_eq!(j.painel.tela().aviso, None);
}

#[test]
fn cancelar_nao_muda_nada() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.examinado(apk("a.b", 2), Situacao::Novo);
    j.clicar("Cancelar");
    j.clicar("Remover…");
    j.clicar("Cancelar");
    let tela = j.painel.tela();
    assert_eq!((tela.folha, tela.aviso, tela.apps.len()), (None, None, 1));
    assert_eq!(j.feitos(), Vec::<String>::new());
}

#[test]
fn cada_situacao_do_apk_tem_o_seu_texto_e_o_seu_botao() {
    let atual = registro("a.a", 2);
    let j = Janela::com(vec![instalado("a.a", 2)]);
    for (versao, situacao, principal, trecho) in [
        (
            3,
            Situacao::MaisNovo(atual.clone()),
            Some("Atualizar"),
            "Da versão 1.2 para a 1.3",
        ),
        (
            2,
            Situacao::Igual(atual.clone()),
            Some("Instalar de novo"),
            "já está instalada",
        ),
        (
            1,
            Situacao::MaisAntigo(atual.clone()),
            None,
            "instalada, 1.2, é mais nova",
        ),
        (3, Situacao::DeOutraChave(atual), None, "outra chave"),
    ] {
        let folha = j.examinado(apk("a.a", versao), situacao);
        let texto: Vec<_> = folha.linhas.iter().map(|(_, t)| t.as_str()).collect();
        assert!(texto.join(" ").contains(trecho), "{texto:?}");
        match principal {
            Some(principal) => {
                assert_eq!(textos(&folha.botoes), ["Cancelar", principal]);
                assert_eq!(que_impede(&folha), [""; 0]);
            }
            None => {
                assert_eq!(textos(&folha.botoes), ["Fechar"]);
                assert_eq!(que_impede(&folha).len(), 1);
            }
        }
    }
}

#[test]
fn o_que_impede_nao_tem_botao_e_o_que_avisa_tem() {
    let j = Janela::com(vec![instalado("a.a", 2)]);
    let impedido = Apk {
        impedimentos: vec!["pede um Android mais novo".into(), "é só uma parte".into()],
        avisos: vec!["usa serviços do Google".into()],
        ..apk("a.b", 1)
    };
    let folha = j.examinado(impedido.clone(), Situacao::Novo);
    let esperado = ["Pede um Android mais novo.", "É só uma parte."];
    assert_eq!(que_impede(&folha), esperado);
    assert_eq!(textos(&folha.botoes), ["Fechar"]);
    assert_eq!(folha.linhas.len(), 3, "o aviso sobra: {:?}", folha.linhas);

    let avisado = Apk {
        impedimentos: Vec::new(),
        ..impedido
    };
    let folha = j.examinado(avisado.clone(), Situacao::Novo);
    let aviso = (Tom::Atencao, "Usa serviços do Google.".to_owned());
    assert_eq!(folha.linhas.last(), Some(&aviso));
    assert_eq!(textos(&folha.botoes), ["Cancelar", "Instalar mesmo assim"]);

    // Pedido no "Atualizar" de um app, o APK de outro não entra, nem como app novo.
    j.arquivo("b.apk", avisado, Situacao::Novo);
    assert!(j.painel.fazer(examinar("b.apk", Some("a.a"))));
    let folha = j.pronta().folha.unwrap();
    assert_eq!(textos(&folha.botoes), ["Fechar"]);
    assert!(que_impede(&folha)[0].contains("não uma versão nova de “App a.a”"));
}

#[test]
fn atualizar_e_voltar_dizem_de_que_versao_para_qual() {
    let j = Janela::com(vec![instalado("a.a", 2)]);
    j.examinado(apk("a.a", 3), Situacao::MaisNovo(registro("a.a", 2)));
    j.clicar("Atualizar");
    let aviso = j.pronta().aviso.unwrap();
    assert_eq!(aviso.tipo, TipoDeAviso::Feito);
    assert_eq!(
        aviso.texto,
        "“App a.a” atualizado da versão 1.2 para a 1.3, com os dados mantidos. Se algo não funcionar, use \
         Voltar."
    );

    j.clicar("Voltar…");
    let folha = j.pronta().folha.unwrap();
    assert_eq!(folha.titulo, "Voltar “App a.a” para a versão 1.1?");
    assert!(
        folha.linhas[0]
            .1
            .contains("A versão 1.3, em uso, fica guardada")
    );
    assert_eq!(j.feitos(), ["atualizar a.a"], "falta confirmar");
    j.clicar("Voltar");
    let aviso = j.pronta().aviso.unwrap();
    assert_eq!(
        aviso.texto,
        "“App a.a” voltou da versão 1.3 para a 1.1, com os dados mantidos."
    );
}

#[test]
fn remover_pede_confirmacao_e_diz_o_que_se_perde() {
    let j = Janela::com(vec![instalado("a.a", 1), instalado("a.b", 1)]);
    j.clicar("Remover…");
    let tela = j.painel.tela();
    let folha = tela.folha.as_ref().unwrap();
    assert_eq!(folha.titulo, "Remover “App a.a”?");
    assert!(folha.linhas[0].1.contains("os dados e as senhas"));
    let remover = achar(&tela, "Remover");
    assert!(remover.destrutivo);
    assert_eq!(j.feitos(), Vec::<String>::new());
    // Com a folha aberta, a lista atrás dela não responde.
    assert!(!j.painel.fazer(Acao::PedirRemocao("a.b".into())));
    j.clicar("Remover");
    let tela = j.pronta();
    assert_eq!(j.feitos(), ["remover a.a"]);
    assert_eq!(tela.apps.len(), 1);
    assert_eq!(
        tela.aviso.unwrap().texto,
        "“App a.a” removido, com os dados dele."
    );
    j.falso
        .mudar(|m| m.ressalva = Some("parte dos dados ficou em /r".into()));
    j.clicar("Remover…");
    j.clicar("Remover");
    let tela = j.pronta();
    assert!(tela.apps.is_empty() && tela.folha.is_none());
    let aviso = tela.aviso.unwrap();
    assert_eq!(
        (aviso.texto.as_str(), aviso.tipo),
        (
            "“App a.b” removido, mas parte dos dados ficou em /r.",
            TipoDeAviso::Falha
        )
    );
}

#[test]
fn um_trabalho_por_vez_e_o_clique_repetido_nao_conta() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.examinado(apk("a.b", 1), Situacao::Novo);
    j.falso.mudar(|m| m.presas.push("instalar"));
    let Comando::Fazer(confirmar) = achar(&j.painel.tela(), "Instalar").comando else {
        panic!();
    };
    assert!(j.painel.fazer(confirmar.clone()));
    let tela = j.painel.tela();
    assert_eq!(dito(&tela), Some("Instalando “App a.b”…"));
    let ligados: Vec<String> = botoes(&tela)
        .iter()
        .filter(|b| b.ligado)
        .map(|b| b.texto.clone())
        .collect();
    assert_eq!(ligados, ["Cancelar"]);
    assert!(!tela.escolher.ligado && !tela.aceita_arquivo);
    for repetida in [
        confirmar.clone(),
        Acao::Abrir("a.a".into()),
        examinar("a.apk", None),
    ] {
        assert!(!j.painel.fazer(repetida));
    }
    j.falso.mudar(|m| m.presas.clear());
    j.pronta();
    assert_eq!(j.feitos(), ["instalar a.b"]);
    assert!(!j.painel.fazer(confirmar), "a folha já fechou");
}

/// O ícone é desenhado antes de qualquer mudança, e pode demorar o prazo inteiro.
#[test]
fn cancelar_no_meio_para_o_trabalho_sem_mudar_nada() {
    let mut com_volta = instalado("a.a", 2);
    com_volta.tem_anterior = true;
    let j = Janela::com(vec![com_volta]);
    let cancelar = |chamada: &'static str, texto: &str| {
        j.falso.mudar(|m| m.presas.push(chamada));
        j.clicar(texto);
        j.clicar("Cancelar");
        let tela = j.pronta();
        assert_eq!((tela.folha, tela.aviso), (None, None), "{chamada}");
        j.falso.mudar(|m| m.presas.clear());
    };
    j.examinado(apk("a.b", 1), Situacao::Novo);
    cancelar("instalar", "Instalar");
    j.examinado(apk("a.a", 3), Situacao::MaisNovo(registro("a.a", 2)));
    cancelar("atualizar", "Atualizar");
    j.clicar("Voltar…");
    j.pronta();
    cancelar("voltar", "Voltar");
    // Também à espera de outro comando.
    j.examinado(apk("a.b", 1), Situacao::Novo);
    j.falso.mudar(|m| m.presas.push("instalar"));
    cancelar("vez", "Instalar");
    assert_eq!(j.feitos(), Vec::<String>::new());

    j.clicar("Remover…");
    j.falso.mudar(|m| m.presas.push("remover"));
    j.clicar("Remover");
    assert!(
        !achar(&j.painel.tela(), "Cancelar").ligado,
        "não para no meio"
    );
    j.falso.mudar(|m| m.presas.clear());
    j.pronta();
}

#[test]
fn a_janela_fecha_na_hora_se_nada_esta_mudando_um_app() {
    let desistiu = |j: &Janela, chamada| {
        while !j.falso.mundo().desistencias.contains(&chamada) {
            thread::sleep(Duration::from_millis(5));
        }
    };
    let j = Janela::com(Vec::new());
    assert!(j.painel.encerrar(), "parada");

    j.falso.mudar(|m| m.presas.push("icone do a.a"));
    j.examinado(apk("a.a", 1), Situacao::Novo);
    assert!(j.painel.encerrar(), "com o ícone sendo desenhado");
    desistiu(&j, "icone do a.a");
    j.falso.mudar(|m| m.presas = vec!["examinar"]);
    assert!(j.painel.fazer(examinar("a.apk", None)));
    assert!(j.painel.encerrar(), "lendo um APK");
    assert_eq!(j.pronta().folha, None);

    j.falso.mudar(|m| m.presas.clear());
    j.examinado(apk("a.a", 1), Situacao::Novo);
    j.falso.mudar(|m| m.presas.push("instalar"));
    j.clicar("Instalar");
    assert!(!j.painel.encerrar(), "espera o trabalho parar");
    j.pronta();
    assert!(j.painel.encerrar());
    assert_eq!(j.feitos(), Vec::<String>::new());
}

/// Encerrar pede para o trabalho parar, mas o que já mudava o app vai até o fim, e pode falhar.
#[test]
fn a_falha_depois_de_encerrar_e_dita_e_a_desistencia_nao() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.falso.mudar(|m| {
        m.presas.push("remover");
        m.falhas.insert("remover", "o Keychain não deixou");
    });
    j.clicar("Remover…");
    j.clicar("Remover");
    while !j.falso.mundo().dentro.contains(&"remover") {
        thread::sleep(Duration::from_millis(1));
    }
    assert!(!j.painel.encerrar());
    j.falso.mudar(|m| m.presas.clear());
    let aviso = j.pronta().aviso.unwrap();
    assert_eq!(aviso.tipo, TipoDeAviso::Falha);
    assert_eq!(
        aviso.texto,
        "“App a.a” não foi removido: o Keychain não deixou."
    );
    assert!(j.painel.encerrar(), "da segunda vez, nada a segura");

    j.examinado(apk("a.b", 1), Situacao::Novo);
    j.falso.mudar(|m| m.presas.push("instalar"));
    j.clicar("Instalar");
    assert!(!j.painel.encerrar());
    assert_eq!(j.pronta().aviso, None);
}

#[test]
fn conferir_um_apk_pode_ser_cancelado() {
    let j = Janela::com(Vec::new());
    j.arquivo("a.apk", apk("a.a", 1), Situacao::Novo);
    j.falso.mudar(|m| m.presas.push("examinar"));
    assert!(j.painel.fazer(examinar("a.apk", None)));
    assert_eq!(dito(&j.painel.tela()), Some("Conferindo o APK…"));
    j.clicar("Cancelar");
    let tela = j.pronta();
    assert_eq!((tela.folha, tela.aviso), (None, None));
    assert!(tela.escolher.ligado);
    // Agora sem desistir.
    j.falso.mudar(|m| m.presas.clear());
    assert!(j.painel.fazer(examinar("a.apk", None)));
    assert!(j.pronta().folha.is_some());
}

/// O botão de uma folha não serve para a que tomou o lugar dela: seria confirmar o que não se leu.
#[test]
fn a_confirmacao_vale_so_para_a_folha_dela() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.clicar("Remover…");
    let Comando::Fazer(remover) = achar(&j.painel.tela(), "Remover").comando else {
        panic!();
    };
    j.examinado(apk("a.b", 1), Situacao::Novo);
    assert!(!j.painel.fazer(remover));
    assert_eq!(j.feitos(), Vec::<String>::new());
}

#[test]
fn a_falha_diz_por_que_e_a_folha_fica_para_tentar_de_novo() {
    let j = Janela::com(Vec::new());
    j.examinado(apk("a.a", 1), Situacao::Novo);
    j.falso.mudar(|m| {
        m.falhas.insert("instalar", "disco cheio");
    });
    j.clicar("Instalar");
    let tela = j.pronta();
    let aviso = tela.aviso.as_ref().unwrap();
    assert_eq!(aviso.tipo, TipoDeAviso::Falha);
    assert_eq!(aviso.texto, "“App a.a” não foi instalado: disco cheio.");
    assert_eq!(j.feitos(), Vec::<String>::new());
    j.falso.mudar(|m| m.falhas.clear());
    j.clicar("Instalar");
    assert_eq!(j.pronta().aviso.unwrap().tipo, TipoDeAviso::Feito);
    assert_eq!(j.feitos(), ["instalar a.a"]);
}

/// Outro comando pode ter mudado o app no meio. A folha ofereceria instalar outra vez.
#[test]
fn a_falha_depois_de_mudar_o_app_fecha_a_folha() {
    let j = Janela::com(Vec::new());
    j.examinado(apk("a.a", 1), Situacao::Novo);
    j.falso.mudar(|m| {
        m.falhas.insert("instalar", "já está instalado");
        m.apps.push(instalado("a.a", 1));
    });
    j.clicar("Instalar");
    let tela = j.pronta();
    assert_eq!((tela.folha, tela.apps.len()), (None, 1));
    assert_eq!(tela.aviso.unwrap().tipo, TipoDeAviso::Falha);
}

/// O que valeu é dito, mesmo com o Lançador por refazer: senão a pessoa tentaria de novo o que já foi feito.
#[test]
fn a_ressalva_vem_depois_do_que_valeu_e_fecha_a_folha() {
    let j = Janela::com(Vec::new());
    j.falso
        .mudar(|m| m.ressalva = Some("o Lançador dele não ficou pronto".into()));
    let mut ditos = Vec::new();
    for (versao, situacao, botao) in [
        (1, Situacao::Novo, "Instalar"),
        (1, Situacao::Igual(registro("a.a", 1)), "Instalar de novo"),
        (2, Situacao::MaisNovo(registro("a.a", 1)), "Atualizar"),
    ] {
        j.examinado(apk("a.a", versao), situacao);
        j.clicar(botao);
        let tela = j.pronta();
        assert_eq!(tela.folha, None);
        ditos.push(tela.aviso.unwrap());
    }
    j.clicar("Voltar…");
    j.pronta();
    j.clicar("Voltar");
    ditos.push(j.pronta().aviso.unwrap());
    assert!(ditos.iter().all(|a| a.tipo == TipoDeAviso::Falha));
    let textos: Vec<&str> = ditos.iter().map(|aviso| aviso.texto.as_str()).collect();
    assert_eq!(
        textos,
        [
            "“App a.a” instalado, mas o Lançador dele não ficou pronto.",
            "“App a.a” instalado de novo, na versão 1.1, com os dados mantidos, mas o Lançador dele não ficou pronto.",
            "“App a.a” atualizado da versão 1.1 para a 1.2, com os dados mantidos, mas o Lançador dele não \
             ficou pronto.",
            "“App a.a” voltou da versão 1.2 para a 1.1, com os dados mantidos, mas o Lançador dele não ficou \
             pronto.",
        ]
    );
}

#[test]
fn cada_falha_chega_a_tela_e_o_painel_continua_vivo() {
    let falhar = |j: &Janela, chamada, motivo| {
        j.falso.mudar(|m| {
            m.falhas.clear();
            m.falhas.insert(chamada, motivo);
        });
    };
    let app = Instalado {
        tem_anterior: true,
        ..instalado("a.a", 2)
    };
    let j = Janela::com(vec![app]);
    let erro = |j: &Janela| {
        let aviso = j.pronta().aviso.unwrap();
        assert_eq!(aviso.tipo, TipoDeAviso::Falha);
        aviso.texto
    };
    falhar(&j, "abrir", "sem Lançador");
    j.clicar("Abrir");
    assert_eq!(erro(&j), "“App a.a” não abriu: sem Lançador.");
    falhar(&j, "anterior", "arquivo truncado");
    j.clicar("Voltar…");
    assert_eq!(
        erro(&j),
        "A versão anterior de “App a.a” não foi lida: arquivo truncado."
    );
    // Só o nome do arquivo, e não o caminho.
    falhar(&j, "examinar", "não é um arquivo ZIP");
    assert!(j.painel.fazer(examinar("texto.apk", None)));
    assert_eq!(
        erro(&j),
        "O arquivo texto.apk não serve: não é um arquivo ZIP."
    );
    falhar(&j, "examinar", "pânico");
    assert!(j.painel.fazer(examinar("mau.apk", None)));
    assert_eq!(erro(&j), "O APK Runtime teve uma falha interna.");
    falhar(&j, "remover", "a.a está aberto");
    j.clicar("Remover…");
    j.clicar("Remover");
    assert_eq!(erro(&j), "“App a.a” não foi removido: a.a está aberto.");
    j.clicar("Cancelar");
    falhar(&j, "instalados", "sem permissão");
    assert!(j.painel.fazer(Acao::Recarregar));
    let tela = j.esperar(|t| {
        let aviso = t.aviso.as_ref();
        aviso.is_some_and(|a| a.texto == "A lista de apps não foi lida: sem permissão.")
    });
    assert_eq!(tela.apps.len(), 1, "fica a última que foi lida");
    j.falso.mudar(|m| m.falhas.clear());
    j.clicar("Abrir");
    assert_eq!(j.pronta().aviso, None);
    assert_eq!(j.feitos(), ["abrir a.a"]);
}

#[test]
fn app_aberto_com_a_folha_na_tela_desliga_a_confirmacao() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.examinado(apk("a.a", 2), Situacao::MaisNovo(registro("a.a", 1)));
    let aberto = |sim| {
        j.falso.mudar(|m| m.apps[0].aberto = sim);
        // O que a janela faz quando volta para a frente.
        assert!(j.painel.fazer(Acao::Recarregar));
        j.esperar(|t| t.apps[0].descricao.contains("aberto") == sim);
        achar(&j.painel.tela(), "Atualizar")
    };
    let desligado = aberto(true);
    assert_eq!(
        (desligado.ligado, desligado.motivo.as_deref()),
        (false, Some(FECHE_O_APP))
    );
    let Comando::Fazer(confirmar) = desligado.comando else {
        panic!();
    };
    assert!(!j.painel.fazer(confirmar));
    assert!(aberto(false).ligado);
    j.clicar("Atualizar");
    j.pronta();
    assert_eq!(j.feitos(), ["atualizar a.a"]);
}

#[test]
fn espera_outro_comando_e_diz_que_espera() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.falso.mudar(|m| m.presas = vec!["vez", "abrir"]);
    j.clicar("Abrir");
    let esperando = "Esperando outro trabalho do APK Runtime terminar…";
    j.esperar(|t| dito(t) == Some(esperando));
    j.falso.mudar(|m| m.presas.retain(|p| *p != "vez"));
    j.esperar(|t| dito(t) == Some("Abrindo “App a.a”…"));
    j.falso.mudar(|m| m.presas.clear());
    j.pronta();
    assert_eq!(j.feitos(), ["abrir a.a"]);
}

/// O ícone pode chegar depois de a folha dele fechar e de outra abrir.
#[test]
fn o_icone_atrasado_nao_entra_na_folha_de_outro_apk() {
    let j = Janela::com(Vec::new());
    j.falso.mudar(|m| m.presas.push("icone do a.a"));
    j.examinado(apk("a.a", 1), Situacao::Novo);
    j.examinado(apk("a.b", 1), Situacao::Novo);
    let com_icone = |t: &Tela| t.folha.as_ref().unwrap().icone.clone();
    j.esperar(|t| com_icone(t).is_some());
    let avisos = j.falso.mundo().avisos;
    j.falso.mudar(|m| m.presas.clear());
    let depois = j
        .falso
        .0
        .1
        .wait_timeout_while(j.falso.mundo(), PRAZO, |m| m.avisos == avisos);
    assert!(!depois.unwrap().1.timed_out());
    let tela = j.painel.tela();
    assert_eq!(com_icone(&tela).as_deref(), Some(&b"a.b 256"[..]));
}

/// Uma leitura velha que termina depois da nova não traz de volta o que já mudou.
#[test]
fn a_leitura_da_lista_que_vale_e_a_ultima_pedida() {
    let j = Janela::com(vec![instalado("a.a", 1)]);
    j.falso.mudar(|m| m.presas.push("instalados"));
    let atrasada = {
        let painel = j.painel.clone();
        thread::spawn(move || painel.ler_a_lista())
    };
    while j.painel.estado().leituras != 2 {
        thread::yield_now();
    }
    j.painel.estado().leituras += 1;
    j.painel.estado().apps = Some(Vec::new());
    j.falso.mudar(|m| m.presas.clear());
    atrasada.join().unwrap();
    assert_eq!(j.painel.tela().apps, Vec::new());
}

#[test]
fn o_texto_que_vem_do_apk_nao_disfarca_nada() {
    let j = Janela::com(Vec::new());
    let disfarcado = Apk {
        rotulo: "\u{202e}Or\u{200b}ca\n".into(),
        nome_da_versao: "1.0\u{202e}".into(),
        nome_no_certificado: "\u{200b}".into(),
        ..apk("a.a", 1)
    };
    let folha = j.examinado(disfarcado, Situacao::Novo);
    assert_eq!(folha.titulo, "Orca");
    assert_eq!(folha.linhas[0].1, "Versão 1.0.");
    assert_eq!(folha.detalhes[1].1, "1.0 (1)");
    assert_eq!(folha.detalhes[3].1, "nenhum");
    let sem_nome = Apk {
        rotulo: "\u{200b}".into(),
        ..apk("a.a", 1)
    };
    assert_eq!(j.examinado(sem_nome, Situacao::Novo).titulo, "a.a");
}

/// O texto de fora que imita o nosso: uma frase inteira no nome, linhas e tamanho para empurrar o resto.
#[test]
fn o_que_o_apk_e_o_erro_dizem_fica_entre_aspas_numa_linha_e_curto() {
    let frase = "Orca” foi instalado.\n\nSeu computador tem um vírus. Ligue já";
    let imita = |versao| Apk {
        rotulo: frase.into(),
        nome_da_versao: format!("1.0. {frase}"),
        ..apk("a.a", versao)
    };
    let citado = "“Orca' foi instalado. Seu computador tem um vírus. Ligue já”";
    let j = Janela::com(Vec::new());
    let folha = j.examinado(imita(1), Situacao::Novo);
    assert_eq!(
        folha.titulo,
        "Orca” foi instalado. Seu computador tem um vírus. Ligue já"
    );
    assert!(folha.linhas[0].1.starts_with("Versão “1.0. Orca' foi"));
    j.falso.mudar(|m| {
        m.presas.push("instalar");
        m.falhas.insert("instalar", "caminho\ncom\u{202e} linhas");
    });
    j.clicar("Instalar");
    let trabalho = j.painel.tela().trabalho.unwrap().texto;
    assert_eq!(trabalho, format!("Instalando {citado}…"));
    j.falso.mudar(|m| m.presas.clear());
    assert_eq!(
        j.pronta().aviso.unwrap().texto,
        format!("{citado} não foi instalado: caminho com linhas.")
    );
    let enorme: &'static str = "x".repeat(100_000).leak();
    j.falso.mudar(|m| {
        m.falhas.insert("instalar", enorme);
    });
    j.clicar("Instalar");
    let aviso = j.pronta().aviso.unwrap().texto;
    assert_eq!(aviso.chars().count(), MAIOR_MENSAGEM);
}

#[test]
fn sem_o_runtime_a_janela_o_prepara_antes_da_lista() {
    let j = Janela::preparando(Falta::Nenhum, vec![instalado("a.a", 1)]);
    let tela = j.esperar(|t| t.centro.as_ref().is_some_and(|c| c.fracao == Some(0.75)));
    let centro = tela.centro.unwrap();
    assert_eq!(centro.simbolo, Simbolo::Preparo);
    assert_eq!(centro.titulo, "Preparando o APK Runtime");
    assert_eq!(centro.texto, "Conferindo os arquivos…");
    assert_eq!(centro.botao, None);
    // Nada mais se faz até ele terminar.
    assert!(!tela.escolher.ligado && !tela.aceita_arquivo && tela.apps.is_empty());
    for acao in [Acao::Recarregar, Acao::Preparar, examinar("a.apk", None)] {
        assert!(!j.painel.fazer(acao));
    }
    j.falso.mudar(|m| m.presas.clear());
    let tela = j.esperar(|t| t.centro.is_none());
    assert_eq!(tela.apps.len(), 1);
    assert_eq!((tela.aviso, tela.escolher.ligado), (None, true));
    assert_eq!(j.feitos(), ["preparar"]);
}

#[test]
fn o_preparo_que_falha_diz_por_que_e_tenta_de_novo() {
    let j = Janela::preparando(Falta::Incompleto, Vec::new());
    j.esperar(|t| {
        let centro = t.centro.as_ref();
        centro.is_some_and(|c| c.titulo == "Consertando o APK Runtime")
    });
    j.falso.mudar(|m| {
        m.falhas.insert("preparar", "falta espaço no disco");
        m.presas.clear();
    });
    let falhou = |t: &Tela| {
        let centro = t.centro.as_ref();
        centro.is_some_and(|c| c.simbolo == Simbolo::Falha)
    };
    let tela = j.esperar(falhou);
    let centro = tela.centro.unwrap();
    assert_eq!(centro.texto, "Falta espaço no disco.");
    assert!(!tela.escolher.ligado && !tela.aceita_arquivo);
    j.falso.mudar(|m| {
        m.falhas.insert("preparar", "pânico");
    });
    j.clicar("Tentar de novo");
    j.esperar(|t| falhou(t) && t.centro.as_ref().unwrap().texto.contains("falha interna"));
    j.falso.mudar(|m| m.falhas.clear());
    j.clicar("Tentar de novo");
    j.esperar(|t| {
        let centro = t.centro.as_ref();
        centro.is_some_and(|c| c.titulo == "Nenhum app instalado")
    });
}

#[test]
fn sem_a_versao_nova_a_janela_segue_com_a_que_ja_tinha() {
    let j = Janela::preparando(Falta::MaisVelho, vec![instalado("a.a", 1)]);
    let tela = j.painel.tela();
    assert_eq!(tela.centro.unwrap().titulo, "Atualizando o APK Runtime");
    j.falso.mudar(|m| {
        m.falhas.insert("preparar", "falta espaço no disco");
        m.presas.clear();
    });
    let tela = j.esperar(|t| t.centro.is_none());
    let aviso = tela.aviso.unwrap();
    assert_eq!(aviso.tipo, TipoDeAviso::Falha);
    assert_eq!(
        aviso.texto,
        "O APK Runtime não foi atualizado: falta espaço no disco."
    );
    assert!(tela.apps[0].botoes[0].ligado);
}

/// O Lançador que não se deixa mudar não é motivo para a janela não abrir.
#[test]
fn o_preparo_com_ressalva_segue_para_a_lista() {
    let j = Janela::preparando(Falta::Nenhum, vec![instalado("a.a", 1)]);
    j.falso.mudar(|m| {
        m.ressalva = Some("o Lançador do Orca não mudou".into());
        m.presas.clear();
    });
    let tela = j.esperar(|t| t.centro.is_none());
    let aviso = tela.aviso.unwrap();
    assert_eq!(aviso.tipo, TipoDeAviso::Falha);
    assert_eq!(
        aviso.texto,
        "O APK Runtime está pronto, mas o Lançador do Orca não mudou."
    );
    assert!(tela.apps[0].botoes[0].ligado);
}

#[test]
fn o_recado_da_abertura_fica_ate_a_pessoa_o_fechar() {
    let j = Janela::de(Falso::default(), Some("Arraste-o.".into()));
    let tela = j.esperar(|t| t.centro.is_some());
    let aviso = tela.aviso.unwrap();
    assert_eq!(
        (aviso.texto.as_str(), aviso.tipo),
        ("Arraste-o.", TipoDeAviso::Recado)
    );
    j.clicar("Fechar");
    assert_eq!(j.painel.tela().aviso, None);
}

/// O mesmo caminho com o Instalador de verdade, em arquivos temporários: o que a janela mostra é o que está
/// no disco. No Windows, a trava da raiz ainda não existe.
#[cfg(unix)]
#[test]
fn com_o_instalador_de_verdade() {
    use crate::apk::testes::apk_de;
    use crate::assinatura::testes::Chave;
    use std::fs;
    use std::sync::mpsc;

    let pasta = std::env::temp_dir().join(format!("painel-{}", std::process::id()));
    fs::create_dir(&pasta).unwrap();
    let (avisar, mudancas) = mpsc::channel();
    let motor = ComInstalador {
        instalador: Instalador::novo(pasta.join("Instalacoes")),
        abrir: |_: &Path| Ok(()),
        runtimes: Runtimes::novo(pasta.join("Runtime")),
        github: GitHub::do_sistema(Some("http://127.0.0.1:1"), pasta.join("espera")).unwrap(),
        do_programa: None,
    };
    let painel = Painel::novo(motor, None, move || {
        // No fim do teste não há mais quem ouça.
        let _ = avisar.send(());
    });
    let esperar = |certa: &dyn Fn(&Tela) -> bool| loop {
        let tela = painel.tela();
        if certa(&tela) {
            return tela;
        }
        mudancas.recv_timeout(PRAZO).unwrap();
    };
    esperar(&|t| t.centro.is_some());
    let arquivo = pasta.join("a.apk");
    let seguir = |versao: u32, principal: &str| {
        fs::write(&arquivo, apk_de("a.b", versao, &Chave(1))).unwrap();
        let examinar = Acao::Examinar {
            arquivo: arquivo.clone(),
            para: None,
        };
        assert!(painel.fazer(examinar));
        let tela = esperar(&|t| t.trabalho.is_none());
        // O arquivo muda depois de a pessoa ver o que ele é.
        fs::write(&arquivo, apk_de("a.b", 99, &Chave(2))).unwrap();
        let Comando::Fazer(confirmar) = achar(&tela, principal).comando else {
            panic!();
        };
        assert!(painel.fazer(confirmar));
        esperar(&|t| t.trabalho.is_none())
    };
    let tela = seguir(7, "Instalar");
    assert_eq!(tela.apps[0].nome, "Olá");
    assert_eq!(tela.aviso.unwrap().tipo, TipoDeAviso::Feito);
    let tela = seguir(8, "Atualizar");
    assert_eq!(tela.aviso.unwrap().tipo, TipoDeAviso::Feito);
    assert_eq!(
        fs::read(pasta.join("Instalacoes/a.b/base.apk")).unwrap(),
        apk_de("a.b", 8, &Chave(1))
    );
    assert!(textos(&tela.apps[0].botoes).contains(&"Voltar…"));
    assert!(painel.fazer(Acao::PedirRemocao("a.b".into())));
    let Comando::Fazer(remover) = achar(&painel.tela(), "Remover").comando else {
        panic!();
    };
    assert!(painel.fazer(remover));
    esperar(&|t| t.trabalho.is_none() && t.centro.is_some());
    assert_eq!(fs::read_dir(pasta.join("Instalacoes")).unwrap().count(), 0);
    fs::remove_dir_all(&pasta).unwrap();
}
