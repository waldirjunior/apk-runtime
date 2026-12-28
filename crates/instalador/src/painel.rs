// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela do APK Runtime, sem a janela: o que ela mostra e o que cada botão faz, igual em todos os
//! sistemas (ADR 0049). A janela de cada sistema desenha a `Tela` e devolve o que a pessoa fez.
//!
//! O que demora (ler um APK, instalar, desenhar o ícone) roda em outra thread, um trabalho por vez, e
//! `ao_mudar` avisa a janela de que há uma tela nova. A chamada vem da thread do trabalho.
//!
//! Uma ação só vale se for um botão ligado na tela deste momento. É o que faz o clique repetido, o botão
//! de uma folha que já fechou e o de um app que já saiu da lista não terem efeito.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use instalacao::Registro;

use crate::lancador::so_o_visivel;
use crate::{Apk, Exame, Instalado, Instalador, Resultado, Situacao};

/// O lado, em pixels, do ícone do APK que a folha mostra.
const LADO_DO_ICONE: u32 = 256;

/// O que o painel manda fazer. Com o Instalador de verdade é o `ComInstalador`.
pub trait Motor: Send + Sync + 'static {
    fn instalados(&self) -> Resultado<Vec<Instalado>>;
    fn examinar(&self, arquivo: &Path) -> Resultado<Exame>;
    fn icone(&self, exame: &Exame, lado: u32) -> Resultado<Vec<u8>>;
    fn instalar(&self, exame: &Exame) -> Resultado<Registro>;
    fn atualizar(&self, exame: &Exame) -> Resultado<(Registro, Registro)>;
    /// O APK que `voltar` poria em uso.
    fn anterior(&self, pacote: &str) -> Resultado<Apk>;
    fn voltar(&self, pacote: &str) -> Resultado<(Registro, Registro)>;
    fn remover(&self, pacote: &str) -> Resultado<()>;
    fn abrir(&self, pacote: &str) -> Resultado<()>;
    /// Se outro comando está mexendo nas Instalações.
    fn ocupado(&self) -> bool;
    /// Espera esse comando terminar.
    fn esperar_a_vez(&self);
}

/// O Instalador com o jeito de abrir um Lançador, que é de cada sistema.
pub struct ComInstalador<F> {
    pub instalador: Instalador,
    pub abrir: F,
}

impl<F: Fn(&Path) -> Resultado<()> + Send + Sync + 'static> Motor for ComInstalador<F> {
    fn instalados(&self) -> Resultado<Vec<Instalado>> {
        self.instalador.instalados()
    }

    fn examinar(&self, arquivo: &Path) -> Resultado<Exame> {
        self.instalador.examinar(arquivo)
    }

    fn icone(&self, exame: &Exame, lado: u32) -> Resultado<Vec<u8>> {
        self.instalador.icone(exame, lado)
    }

    fn instalar(&self, exame: &Exame) -> Resultado<Registro> {
        Ok(self.instalador.instalar_examinado(exame)?.0)
    }

    fn atualizar(&self, exame: &Exame) -> Resultado<(Registro, Registro)> {
        self.instalador.atualizar_examinado(exame)
    }

    fn anterior(&self, pacote: &str) -> Resultado<Apk> {
        self.instalador.anterior(pacote)
    }

    fn voltar(&self, pacote: &str) -> Resultado<(Registro, Registro)> {
        self.instalador.voltar(pacote)
    }

    fn remover(&self, pacote: &str) -> Resultado<()> {
        self.instalador.remover(pacote).map(|_| ())
    }

    fn abrir(&self, pacote: &str) -> Resultado<()> {
        (self.abrir)(&self.instalador.lancador(pacote)?)
    }

    fn ocupado(&self) -> bool {
        self.instalador.ocupado()
    }

    fn esperar_a_vez(&self) {
        self.instalador.esperar_a_vez();
    }
}

/// O que a pessoa fez.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acao {
    /// Escolheu um arquivo ou o arrastou para a janela. `para` é o pacote do app em que ela pediu para
    /// atualizar, se foi de lá.
    Examinar {
        arquivo: PathBuf,
        para: Option<String>,
    },
    /// A janela abriu ou voltou para a frente: um app pode ter sido aberto ou fechado.
    Recarregar,
    Abrir(String),
    PedirVolta(String),
    PedirRemocao(String),
    /// O botão principal da folha com este número.
    Confirmar(u64),
    FecharFolha(u64),
    FecharAviso,
}

/// O que um botão pede: algo do painel, ou que a janela mostre a escolha de arquivo e mande o escolhido
/// em `Acao::Examinar`, com o mesmo `para`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comando {
    Fazer(Acao),
    EscolherArquivo { para: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Botao {
    pub texto: String,
    pub comando: Comando,
    pub ligado: bool,
    /// Por que está desligado.
    pub motivo: Option<String>,
    /// Apaga algo que não volta.
    pub destrutivo: bool,
}

/// Tudo o que a janela mostra.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tela {
    pub escolher: Botao,
    pub apps: Vec<LinhaDeApp>,
    /// O que a lista diz no lugar dos apps, quando não há nenhum.
    pub sem_apps: Option<String>,
    /// O que está sendo feito, enquanto dura.
    pub trabalho: Option<String>,
    pub aviso: Option<Aviso>,
    /// O que está por cima da lista, à espera de uma resposta.
    pub folha: Option<Folha>,
    /// Se um arquivo arrastado para a janela seria aceito agora.
    pub aceita_arquivo: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinhaDeApp {
    pub pacote: String,
    pub nome: String,
    /// A versão e, se está aberto, que está.
    pub descricao: String,
    pub icone: Option<Vec<u8>>,
    pub botoes: Vec<Botao>,
}

/// Como terminou o último trabalho.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aviso {
    pub texto: String,
    pub erro: bool,
    pub fechar: Botao,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tom {
    Comum,
    Atencao,
    /// Por que não dá para seguir.
    Impede,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folha {
    pub titulo: String,
    pub icone: Option<Vec<u8>>,
    pub linhas: Vec<(Tom, String)>,
    /// O que só interessa a quem quer conferir: o nome e o valor.
    pub detalhes: Vec<(String, String)>,
    /// O que sai sem mudar nada e, se dá para seguir, o principal.
    pub botoes: Vec<Botao>,
}

/// O painel de uma janela. As cópias são do mesmo painel.
pub struct Painel<M>(Arc<Dentro<M>>);

struct Dentro<M> {
    motor: M,
    estado: Mutex<Estado>,
    ao_mudar: Box<dyn Fn() + Send + Sync>,
}

#[derive(Default)]
struct Estado {
    /// Nulo até a primeira leitura.
    apps: Option<Vec<Instalado>>,
    folha: Option<Aberta>,
    trabalho: Option<String>,
    /// O texto e se é um erro.
    aviso: Option<(String, bool)>,
    /// Quantas folhas já abriram: o número da última.
    folhas: u64,
    /// Quantas leituras da lista já foram pedidas. Só a última pedida vale.
    leituras: u64,
}

struct Aberta {
    numero: u64,
    assunto: Assunto,
}

/// Do que trata uma folha.
#[derive(Clone)]
enum Assunto {
    Apk {
        exame: Arc<Exame>,
        para: Option<String>,
        icone: Option<Vec<u8>>,
    },
    Volta {
        app: Registro,
        /// A versão para a qual se volta.
        versao: String,
    },
    Remocao {
        app: Registro,
    },
}

impl<M> Clone for Painel<M> {
    fn clone(&self) -> Self {
        Painel(Arc::clone(&self.0))
    }
}

impl<M: Motor> Painel<M> {
    /// O painel, com a primeira leitura da lista já pedida.
    pub fn novo(motor: M, ao_mudar: impl Fn() + Send + Sync + 'static) -> Painel<M> {
        let painel = Painel(Arc::new(Dentro {
            motor,
            estado: Mutex::default(),
            ao_mudar: Box::new(ao_mudar),
        }));
        painel.fazer(Acao::Recarregar);
        painel
    }

    pub fn tela(&self) -> Tela {
        self.estado().tela()
    }

    /// Faz o que a pessoa pediu, ou começa a fazer. Devolve falso se não era a hora: há outro trabalho em
    /// curso, ou o botão já não está na tela.
    pub fn fazer(&self, acao: Acao) -> bool {
        let mut estado = self.estado();
        let tela = estado.tela();
        let vale = match &acao {
            Acao::Recarregar => true,
            Acao::Examinar { .. } => tela.aceita_arquivo,
            outra => tela.oferece(outra),
        };
        if !vale {
            return false;
        }
        match acao {
            Acao::Recarregar => {
                drop(estado);
                let painel = self.clone();
                thread::spawn(move || {
                    painel.ler_a_lista();
                    painel.avisar();
                });
                return true;
            }
            Acao::Examinar { arquivo, para } => {
                estado.folha = None;
                self.comecar(estado, "Conferindo o APK…".into(), move |painel| {
                    painel.examinar(&arquivo, para)
                });
            }
            Acao::Abrir(pacote) => {
                let app = estado.nome_de(&pacote);
                self.comecar(estado, format!("Abrindo {app}…"), move |painel| {
                    let aberto = painel.0.motor.abrir(&pacote);
                    aberto.map_err(|e| format!("{app} não abriu: {e}"))?;
                    Ok(None)
                });
            }
            Acao::PedirVolta(pacote) => {
                let Some(app) = estado.registro(&pacote).cloned() else {
                    return false;
                };
                let texto = format!("Lendo a versão anterior de {}…", nome(&app));
                self.comecar(estado, texto, move |painel| {
                    let anterior = painel.0.motor.anterior(&pacote);
                    let anterior = anterior.map_err(|e| {
                        format!("A versão anterior de {} não foi lida: {e}", nome(&app))
                    })?;
                    let versao = so_o_visivel(&anterior.nome_da_versao);
                    painel.estado().abrir(Assunto::Volta { app, versao });
                    Ok(None)
                });
            }
            Acao::PedirRemocao(pacote) => {
                let Some(app) = estado.registro(&pacote).cloned() else {
                    return false;
                };
                estado.aviso = None;
                estado.abrir(Assunto::Remocao { app });
                drop(estado);
            }
            Acao::Confirmar(_) => {
                let Some(assunto) = estado.folha.as_ref().map(|f| f.assunto.clone()) else {
                    return false;
                };
                let texto = assunto.fazendo();
                self.comecar(estado, texto, move |painel| painel.concluir(&assunto));
            }
            Acao::FecharFolha(_) => {
                estado.folha = None;
                drop(estado);
            }
            Acao::FecharAviso => {
                estado.aviso = None;
                drop(estado);
            }
        }
        self.avisar();
        true
    }

    fn estado(&self) -> MutexGuard<'_, Estado> {
        // Quem entra em pânico com o estado preso não o deixa pela metade: cada mudança é uma atribuição.
        self.0.estado.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn avisar(&self) {
        (self.0.ao_mudar)();
    }

    /// Põe o trabalho em outra thread. O que ele devolve vira o aviso, e a lista é lida de novo no fim. A
    /// folha fica se ele falhou sem mudar o app dela, para a pessoa tentar outra vez.
    fn comecar(
        &self,
        mut estado: MutexGuard<Estado>,
        texto: String,
        trabalho: impl FnOnce(&Painel<M>) -> Resultado<Option<String>> + Send + 'static,
    ) {
        estado.aviso = None;
        estado.trabalho = Some(texto.clone());
        drop(estado);
        let painel = self.clone();
        thread::spawn(move || {
            painel.esperar_a_vez(texto);
            // O APK é de quem a pessoa quis, e pode ser feito para derrubar quem o lê.
            let feito = catch_unwind(AssertUnwindSafe(|| trabalho(&painel)))
                .unwrap_or_else(|_| Err("O APK Runtime teve uma falha interna".into()));
            let antes = painel.estado().app_da_folha();
            painel.ler_a_lista();
            let mut estado = painel.estado();
            estado.trabalho = None;
            match feito {
                Ok(aviso) => estado.aviso = aviso.map(|texto| (texto, false)),
                Err(motivo) => {
                    estado.aviso = Some((com_ponto(motivo), true));
                    if estado.app_da_folha() != antes {
                        estado.folha = None;
                    }
                }
            }
            drop(estado);
            painel.avisar();
        });
    }

    /// Diz que há outro trabalho mexendo nas Instalações, enquanto houver: um comando, ou o ícone de um APK
    /// que ainda está sendo desenhado.
    fn esperar_a_vez(&self, texto: String) {
        if !self.0.motor.ocupado() {
            return;
        }
        let dizer = |texto: String| {
            self.estado().trabalho = Some(texto);
            self.avisar();
        };
        dizer("Esperando outro trabalho do APK Runtime terminar…".to_owned());
        self.0.motor.esperar_a_vez();
        dizer(texto);
    }

    fn ler_a_lista(&self) {
        let leitura = {
            let mut estado = self.estado();
            estado.leituras += 1;
            estado.leituras
        };
        let lidos = self.0.motor.instalados();
        let mut estado = self.estado();
        if estado.leituras != leitura {
            return;
        }
        match lidos {
            Ok(apps) => estado.apps = Some(apps),
            Err(motivo) => {
                estado.apps.get_or_insert_default();
                let motivo = format!("A lista de apps não foi lida: {motivo}");
                estado.aviso = Some((com_ponto(motivo), true));
            }
        }
    }

    fn examinar(&self, arquivo: &Path, para: Option<String>) -> Resultado<Option<String>> {
        let exame = self.0.motor.examinar(arquivo).map_err(|motivo| {
            // A pessoa acabou de escolher o arquivo: o caminho inteiro só atrapalha a leitura.
            let sem_caminho = motivo.strip_prefix(&format!("{}: ", arquivo.display()));
            format!(
                "O arquivo {} não serve: {}",
                arquivo.file_name().unwrap_or_default().to_string_lossy(),
                sem_caminho.unwrap_or(&motivo)
            )
        })?;
        let exame = Arc::new(exame);
        let numero = self.estado().abrir(Assunto::Apk {
            exame: Arc::clone(&exame),
            para,
            icone: None,
        });
        // O ícone pede a VM, e a folha não espera por ele. Sem ele, ela fica sem ícone.
        let painel = self.clone();
        thread::spawn(move || {
            let Ok(png) = painel.0.motor.icone(&exame, LADO_DO_ICONE) else {
                return;
            };
            if let Some(Aberta {
                numero: aberta,
                assunto: Assunto::Apk { icone, .. },
            }) = &mut painel.estado().folha
                && *aberta == numero
            {
                *icone = Some(png);
            }
            painel.avisar();
        });
        Ok(None)
    }

    /// Faz o que a folha pedia e a fecha.
    fn concluir(&self, assunto: &Assunto) -> Resultado<Option<String>> {
        let motor = &self.0.motor;
        let app = assunto.nome();
        let trocado = |verbo: &str, (de, para): (Registro, Registro), fim: &str| {
            format!(
                "{} {verbo} da versão {} para a {}, com os dados mantidos.{fim}",
                nome(&para),
                versao(&de),
                versao(&para)
            )
        };
        let feito = match assunto {
            Assunto::Apk { exame, .. } if exame.situacao == Situacao::Novo => motor
                .instalar(exame)
                .map(|novo| {
                    let arquivo = novo.lancador.as_ref().map(Path::new);
                    match arquivo
                        .and_then(Path::file_stem)
                        .map(|n| n.to_string_lossy())
                    {
                        Some(outro) if outro != app => {
                            format!("{app} instalado. Entre os apps, ele se chama {outro}.")
                        }
                        _ => format!("{app} instalado."),
                    }
                })
                .map_err(|e| format!("{app} não foi instalado: {e}")),
            Assunto::Apk { exame, .. } => motor
                .atualizar(exame)
                .map(|troca| {
                    let volta = " Se algo não funcionar, use Voltar.";
                    trocado("atualizado", troca, volta)
                })
                .map_err(|e| format!("{app} não foi atualizado: {e}")),
            Assunto::Volta { app: atual, .. } => motor
                .voltar(&atual.app.pacote)
                .map(|troca| trocado("voltou", troca, ""))
                .map_err(|e| format!("{app} não voltou: {e}")),
            Assunto::Remocao { app: atual } => motor
                .remover(&atual.app.pacote)
                .map(|()| format!("{app} removido, com os dados dele."))
                .map_err(|e| format!("{app} não foi removido: {e}")),
        }?;
        self.estado().folha = None;
        Ok(Some(feito))
    }
}

impl Tela {
    /// Se a ação é a de um botão ligado.
    fn oferece(&self, acao: &Acao) -> bool {
        let da_folha = self.folha.iter().flat_map(|f| &f.botoes);
        let da_lista = self.apps.iter().flat_map(|a| &a.botoes);
        let do_aviso = self.aviso.iter().map(|a| &a.fechar);
        da_folha.chain(da_lista).chain(do_aviso).any(
            |b| matches!(&b.comando, Comando::Fazer(oferecida) if b.ligado && oferecida == acao),
        )
    }
}

impl Estado {
    fn abrir(&mut self, assunto: Assunto) -> u64 {
        self.folhas += 1;
        self.folha = Some(Aberta {
            numero: self.folhas,
            assunto,
        });
        self.folhas
    }

    fn instalado(&self, pacote: &str) -> Option<&Instalado> {
        let mut apps = self.apps.iter().flatten();
        apps.find(|i| i.registro.app.pacote == pacote)
    }

    fn registro(&self, pacote: &str) -> Option<&Registro> {
        self.instalado(pacote).map(|i| &i.registro)
    }

    fn nome_de(&self, pacote: &str) -> String {
        self.registro(pacote).map_or_else(|| pacote.into(), nome)
    }

    /// O app de que a folha trata, como está instalado.
    fn app_da_folha(&self) -> Option<Registro> {
        let assunto = &self.folha.as_ref()?.assunto;
        self.registro(assunto.pacote()).cloned()
    }

    fn tela(&self) -> Tela {
        // Com uma folha aberta, a lista atrás dela não responde.
        let livre = self.trabalho.is_none() && self.folha.is_none();
        let apps = self.apps.iter().flatten();
        Tela {
            escolher: Botao {
                ligado: livre,
                ..botao("Escolher APK…", Comando::EscolherArquivo { para: None })
            },
            apps: apps.map(|app| linha(app, livre)).collect(),
            sem_apps: match &self.apps {
                Some(apps) if apps.is_empty() => Some(
                    "Nenhum app instalado. Escolha um APK deste computador ou arraste-o para cá."
                        .into(),
                ),
                _ => None,
            },
            trabalho: self.trabalho.clone(),
            aviso: self.aviso.as_ref().map(|(texto, erro)| Aviso {
                texto: texto.clone(),
                erro: *erro,
                fechar: botao("Fechar", Comando::Fazer(Acao::FecharAviso)),
            }),
            folha: self.folha.as_ref().map(|folha| self.folha(folha)),
            aceita_arquivo: self.trabalho.is_none(),
        }
    }

    fn folha(&self, aberta: &Aberta) -> Folha {
        let sair = |texto: &str| {
            let fechar = Acao::FecharFolha(aberta.numero);
            botao(texto, Comando::Fazer(fechar))
        };
        let confirmar = |texto: &str| {
            let confirmar = Acao::Confirmar(aberta.numero);
            botao(texto, Comando::Fazer(confirmar))
        };
        let app = aberta.assunto.nome();
        let mut folha = match &aberta.assunto {
            Assunto::Apk { exame, para, icone } => {
                let apk = exame.apk();
                let (mut linhas, principal) = self.linhas_do_apk(exame, para.as_deref());
                if principal.is_some() {
                    linhas.extend(apk.avisos.iter().map(|a| (Tom::Atencao, frase(a))));
                }
                Folha {
                    titulo: app,
                    icone: icone.clone(),
                    linhas,
                    detalhes: detalhes(apk),
                    botoes: match principal {
                        Some(texto) => vec![sair("Cancelar"), confirmar(texto)],
                        None => vec![sair("Fechar")],
                    },
                }
            }
            Assunto::Volta {
                app: atual,
                versao: anterior,
            } => Folha {
                titulo: format!("Voltar {app} para a versão {anterior}?"),
                icone: self.icone_de(&atual.app.pacote),
                linhas: vec![(
                    Tom::Comum,
                    format!(
                        "A versão {}, em uso, fica guardada no lugar dela, e os dados do app não mudam.",
                        versao(atual)
                    ),
                )],
                detalhes: Vec::new(),
                botoes: vec![sair("Cancelar"), confirmar("Voltar")],
            },
            Assunto::Remocao { app: atual } => Folha {
                titulo: format!("Remover {app}?"),
                icone: self.icone_de(&atual.app.pacote),
                linhas: vec![(
                    Tom::Atencao,
                    "O app, os dados e as senhas que ele guardou saem deste computador. Não dá para \
                     desfazer."
                        .into(),
                )],
                detalhes: Vec::new(),
                botoes: vec![
                    sair("Cancelar"),
                    Botao {
                        destrutivo: true,
                        ..confirmar("Remover")
                    },
                ],
            },
        };
        let aberto = self
            .instalado(aberta.assunto.pacote())
            .is_some_and(|i| i.aberto);
        for botao in &mut folha.botoes {
            botao.ligado = self.trabalho.is_none();
            if aberto && matches!(botao.comando, Comando::Fazer(Acao::Confirmar(_))) {
                botao.ligado = false;
                botao.motivo = Some(FECHE_O_APP.into());
            }
        }
        folha
    }

    fn icone_de(&self, pacote: &str) -> Option<Vec<u8>> {
        self.instalado(pacote)?.icone.clone()
    }

    /// O que a folha diz do APK e o texto do botão que segue, se dá para seguir.
    fn linhas_do_apk(
        &self,
        exame: &Exame,
        para: Option<&str>,
    ) -> (Vec<(Tom, String)>, Option<&'static str>) {
        let apk = exame.apk();
        let nova = so_o_visivel(&apk.nome_da_versao);
        let impede = |motivos: Vec<String>| {
            let versao = (Tom::Comum, format!("Versão {nova}."));
            let motivos = motivos.into_iter().map(|m| (Tom::Impede, m));
            ([versao].into_iter().chain(motivos).collect(), None)
        };
        if let Some(outro) = para.filter(|p| *p != apk.pacote) {
            return impede(vec![format!(
                "Este é o APK de outro app, e não uma versão nova de {}.",
                self.nome_de(outro)
            )]);
        }
        if !apk.impedimentos.is_empty() {
            return impede(apk.impedimentos.iter().map(|i| frase(i)).collect());
        }
        let mesma_chave = "Assinado com a mesma chave do app instalado.".to_owned();
        let com = |linhas: [String; 2], principal| {
            (linhas.map(|l| (Tom::Comum, l)).to_vec(), Some(principal))
        };
        match &exame.situacao {
            Situacao::Novo => com(
                [
                    format!("Versão {nova}."),
                    format!(
                        "Assinado com a chave {}. As próximas versões precisam ter a mesma.",
                        chave_curta(&apk.assinatura)
                    ),
                ],
                if apk.avisos.is_empty() {
                    "Instalar"
                } else {
                    "Instalar mesmo assim"
                },
            ),
            Situacao::MaisNovo(atual) => com(
                [
                    format!(
                        "Da versão {} para a {nova}, com os dados do app mantidos.",
                        versao(atual)
                    ),
                    mesma_chave,
                ],
                "Atualizar",
            ),
            Situacao::Igual(_) => com(
                [
                    format!("A versão {nova} já está instalada. Os dados do app são mantidos."),
                    mesma_chave,
                ],
                "Instalar de novo",
            ),
            Situacao::MaisAntigo(atual) => impede(vec![format!(
                "A versão instalada, {}, é mais nova. Para voltar à que estava antes dela, use Voltar na \
                 lista.",
                versao(atual)
            )]),
            Situacao::DeOutraChave(_) => impede(vec![
                "Este APK foi assinado por outra chave, e não pela do app instalado. Pode ser de outra \
                 pessoa, e não recebe os dados dele. Para usar este, é preciso antes remover o instalado, \
                 com os dados."
                    .into(),
            ]),
        }
    }
}

impl Assunto {
    fn pacote(&self) -> &str {
        match self {
            Assunto::Apk { exame, .. } => &exame.apk().pacote,
            Assunto::Volta { app, .. } | Assunto::Remocao { app } => &app.app.pacote,
        }
    }

    fn nome(&self) -> String {
        match self {
            Assunto::Apk { exame, .. } => {
                visivel(&exame.apk().rotulo).unwrap_or_else(|| exame.apk().pacote.clone())
            }
            Assunto::Volta { app, .. } | Assunto::Remocao { app } => nome(app),
        }
    }

    fn fazendo(&self) -> String {
        let verbo = match self {
            Assunto::Apk { exame, .. } if exame.situacao == Situacao::Novo => "Instalando",
            Assunto::Apk { .. } => "Atualizando",
            Assunto::Volta { .. } => "Voltando",
            Assunto::Remocao { .. } => "Removendo",
        };
        format!("{verbo} {}…", self.nome())
    }
}

const FECHE_O_APP: &str = "Feche o app antes.";

fn botao(texto: &str, comando: Comando) -> Botao {
    Botao {
        texto: texto.into(),
        comando,
        ligado: true,
        motivo: None,
        destrutivo: false,
    }
}

fn linha(app: &Instalado, livre: bool) -> LinhaDeApp {
    let registro = &app.registro;
    let pacote = &registro.app.pacote;
    let fechado = |botao: Botao| Botao {
        ligado: livre && !app.aberto,
        motivo: app.aberto.then(|| FECHE_O_APP.into()),
        ..botao
    };
    let fazer =
        |texto, acao: fn(String) -> Acao| botao(texto, Comando::Fazer(acao(pacote.clone())));
    let mut botoes = vec![
        Botao {
            ligado: livre,
            ..fazer("Abrir", Acao::Abrir)
        },
        fechado(botao(
            "Atualizar…",
            Comando::EscolherArquivo {
                para: Some(pacote.clone()),
            },
        )),
    ];
    if app.tem_anterior {
        botoes.push(fechado(fazer("Voltar…", Acao::PedirVolta)));
    }
    botoes.push(fechado(fazer("Remover…", Acao::PedirRemocao)));
    LinhaDeApp {
        pacote: pacote.clone(),
        nome: nome(registro),
        descricao: format!(
            "Versão {}{}",
            versao(registro),
            if app.aberto { ", aberto" } else { "" }
        ),
        icone: app.icone.clone(),
        botoes,
    }
}

fn detalhes(apk: &Apk) -> Vec<(String, String)> {
    let nome = visivel(&apk.nome_no_certificado).map_or_else(
        || "nenhum".into(),
        |nome| format!("{nome} (quem fez o APK é que escreve, e ninguém confere)"),
    );
    [
        ("Pacote", apk.pacote.clone()),
        (
            "Versão",
            format!(
                "{} ({})",
                so_o_visivel(&apk.nome_da_versao),
                apk.codigo_da_versao
            ),
        ),
        ("Chave (SHA-256)", apk.assinatura.clone()),
        ("Nome no certificado", nome),
    ]
    .map(|(nome, valor)| (nome.to_owned(), valor))
    .to_vec()
}

fn nome(app: &Registro) -> String {
    visivel(&app.rotulo).unwrap_or_else(|| app.app.pacote.clone())
}

fn versao(app: &Registro) -> String {
    so_o_visivel(&app.nome_da_versao)
}

/// O texto de fora como aparece na tela, sem o que não se vê; nulo se não sobra nada.
fn visivel(texto: &str) -> Option<String> {
    Some(so_o_visivel(texto)).filter(|t| !t.is_empty())
}

/// O começo da chave, que basta para comparar de olho com a que o autor publica.
fn chave_curta(impressao: &str) -> String {
    let grupos: Vec<&str> = (0..4)
        .filter_map(|i| impressao.get(4 * i..4 * i + 4))
        .collect();
    format!("{}…", grupos.join(" "))
}

/// O motivo como frase: com maiúscula e ponto.
fn frase(motivo: &str) -> String {
    let mut letras = motivo.chars();
    let Some(primeira) = letras.next() else {
        return String::new();
    };
    com_ponto(format!("{}{}", primeira.to_uppercase(), letras.as_str()))
}

fn com_ponto(mut texto: String) -> String {
    if !texto.ends_with(['.', '!', '?', '…']) {
        texto.push('.');
    }
    texto
}

#[cfg(test)]
mod testes;
