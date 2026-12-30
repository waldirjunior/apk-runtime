// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela do APK Runtime, sem a janela: o que ela mostra e o que cada botão faz, igual em todos os
//! sistemas (ADR 0049). A janela de cada sistema (`host::painel`) desenha a `Tela` e devolve o que a
//! pessoa fez.
//!
//! O que demora (ler um APK, instalar, baixar, desenhar o ícone) roda em outra thread, um trabalho por vez, e
//! `ao_mudar` avisa a janela de que há uma tela nova. A chamada vem da thread do trabalho.
//!
//! Uma ação só vale se for um botão ligado na tela deste momento. É o que faz o clique repetido, o botão
//! de uma folha que já fechou e o de um app que já saiu da lista não terem efeito.

use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use host::painel::{
    Acao, Andamento, Aviso, Botao, Centro, Comando, Conteudo, Folha, LinhaDeApp, Simbolo, Tela,
    TipoDeAviso, Tom,
};
use instalacao::Registro;
use instalacao::de_fora::{MAIOR_MENSAGEM, MAIOR_NOME, citado, limpo, termo};
use instalacao::runtime::usar;

use crate::lugares::Lugares;
use crate::origem::{
    Cancelamento, DESISTIU, GitHub, Origem, Passo as PassoDaOrigem, Procurada, RedeDoSistema,
    runtime,
};
use crate::runtimes::{Falta, Passo, Runtimes, numero_do, versao_do};
use crate::{Apk, Exame, Feito, Instalado, Instalador, Resultado, Situacao, Troca};

mod versoes;

pub use versoes::DoRuntime;

/// O lado, em pixels, do ícone do APK que a folha mostra.
const LADO_DO_ICONE: u32 = 256;

/// O arquivo do Runtime com as licenças e os avisos do que ele leva.
const LICENCAS: &str = "AVISOS.txt";
/// Em quantas partes um andamento é mostrado.
const PARTES_DO_ANDAMENTO: f64 = 200.0;

/// O que o painel manda fazer. Com o Instalador de verdade é o `ComInstalador`.
pub trait Motor: Send + Sync + 'static {
    fn instalados(&self) -> Resultado<Vec<Instalado>>;
    fn examinar(&self, arquivo: &Path, desistir: &Cancelamento) -> Resultado<Exame>;
    fn icone(&self, exame: &Exame, lado: u32, desistir: &Cancelamento) -> Resultado<Vec<u8>>;
    /// Com `desistir`, para sem mudar nada, se a mudança ainda não começou. O mesmo em `atualizar` e `voltar`.
    fn instalar(&self, exame: &Exame, desistir: &Cancelamento) -> Resultado<Feito<Registro>>;
    fn atualizar(&self, exame: &Exame, desistir: &Cancelamento) -> Resultado<Feito<Troca>>;
    /// O APK que `voltar` poria em uso.
    fn anterior(&self, pacote: &str) -> Resultado<Apk>;
    fn voltar(&self, pacote: &str, desistir: &Cancelamento) -> Resultado<Feito<Troca>>;
    fn remover(&self, pacote: &str) -> Resultado<Feito<PathBuf>>;
    fn abrir(&self, pacote: &str) -> Resultado<()>;
    /// Se outro comando está mexendo nas Instalações.
    fn ocupado(&self) -> bool;
    /// Espera esse comando terminar, ou a pessoa desistir.
    fn esperar_a_vez(&self, desistir: &Cancelamento);
    /// Por que o Runtime que vem com o programa da janela tem de ser instalado, se tem.
    fn a_preparar(&self) -> Option<Falta>;
    /// Instala esse Runtime, se ele ainda falta, dizendo o passo e quanto já foi, de 0 a 1. Com ele no lugar, devolve o que mais
    /// não deu certo, se algo não deu.
    fn preparar(&self, dizer: &dyn Fn(Passo, f64)) -> Resultado<Option<String>>;
    /// O arquivo com as licenças e os avisos.
    fn licencas(&self) -> PathBuf;
    /// O que um endereço colado diz, conferido no GitHub. Não guarda nada.
    fn entender(&self, endereco: &str, desistir: &Cancelamento) -> Resultado<Origem>;
    /// Com `desistir`, não guarda, se ainda não guardou. O mesmo em `desligar`.
    fn ligar(&self, pacote: &str, origem: Origem, desistir: &Cancelamento) -> Resultado<()>;
    fn desligar(&self, pacote: &str, desistir: &Cancelamento) -> Resultado<()>;
    /// Procura uma versão mais nova do app, sem a baixar, e diz qual é.
    fn procurar(&self, pacote: &str, desistir: &Cancelamento) -> Resultado<Procurada<String>>;
    /// Baixa e examina a versão mais nova do app, sem mexer nele, e diz de onde ela veio.
    fn baixar(
        &self,
        pacote: &str,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(PassoDaOrigem),
    ) -> Resultado<Procurada<(Exame, Origem)>>;
    /// As procuras que a janela aberta faz sozinha, uma por dia. Verdadeiro se fez alguma.
    fn procurar_as_do_dia(&self) -> bool;
    fn do_runtime(&self) -> DoRuntime;
    /// Procura uma versão mais nova do próprio APK Runtime, sem a baixar, e diz o número dela.
    fn procurar_o_runtime(&self, desistir: &Cancelamento) -> Resultado<Procurada<String>>;
    /// Baixa e põe em vigor a versão mais nova do APK Runtime, e diz qual entrou e o que ficou por fazer.
    fn atualizar_o_runtime(
        &self,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(runtime::Passo),
    ) -> Resultado<Procurada<Feito<String>>>;
    /// Confere o APK Runtime em vigor, arquivo por arquivo, e o refaz se algum mudou: com a mesma versão ou uma mais
    /// nova ou, sem conseguir baixar, com a que vem com o programa. Diz a que ficou; nada se ele está inteiro.
    fn consertar_o_runtime(
        &self,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(runtime::Passo),
    ) -> Resultado<Option<Feito<String>>>;
}

/// O Instalador com o jeito de abrir um Lançador, que é de cada sistema.
pub struct ComInstalador<F> {
    instalador: Instalador,
    abrir: F,
    runtimes: Runtimes,
    github: GitHub<RedeDoSistema>,
    /// O Runtime que vem com o programa da janela.
    do_programa: Option<PathBuf>,
    /// Enquanto a janela usa o Runtime em vigor, ninguém o apaga.
    uso: Mutex<Option<File>>,
}

impl<F> ComInstalador<F> {
    pub fn novo(
        mut lugares: Lugares,
        do_programa: Option<PathBuf>,
        abrir: F,
    ) -> Resultado<ComInstalador<F>> {
        let runtimes = lugares.runtimes.take();
        let runtimes = runtimes.ok_or("falta dizer onde ficam os Runtimes")?;
        let em_vigor = runtimes.caminho_do_em_vigor();
        let falta = do_programa.as_deref().and_then(|p| runtimes.falta(p));
        // Preso, o que está incompleto não poderia ser posto de novo no lugar.
        let uso = match falta {
            Some(Falta::Nenhum | Falta::Incompleto) => None,
            Some(Falta::MaisVelho) | None => Some(usar(&em_vigor)?),
        };
        Ok(ComInstalador {
            github: lugares.github()?,
            instalador: lugares.instalador(em_vigor),
            abrir,
            runtimes,
            do_programa,
            uso: Mutex::new(uso),
        })
    }
}

impl<F> ComInstalador<F> {
    /// Faz isto com o Runtime em vigor solto: preso por esta janela, ele não poderia ser refeito no lugar. O
    /// código dela já está na memória.
    fn sem_prender<T>(&self, fazer: impl FnOnce() -> T) -> T {
        let mut uso = self.uso.lock().unwrap_or_else(PoisonError::into_inner);
        *uso = None;
        let feito = fazer();
        *uso = usar(&self.runtimes.caminho_do_em_vigor()).ok();
        feito
    }

    fn refazer_o_runtime(
        &self,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(runtime::Passo),
    ) -> Resultado<Feito<String>> {
        let do_programa = self.do_programa.as_deref();
        // A mesma versão, que veio com o programa, não precisa ser baixada.
        let a_mesma = do_programa.filter(|p| versao_do(p).ok() == self.runtimes.versao_em_vigor());
        let mut motivo = String::new();
        if a_mesma.is_none() {
            match self.runtimes.atualizar(&self.github, desistir, dizer) {
                Ok(Procurada::Nova(entrou)) => return Ok(entrou),
                Ok(_) => motivo = "não há de onde o baixar".into(),
                Err(falha) => motivo = falha.into(),
            }
        }
        let do_programa = do_programa
            .filter(|_| !desistir.cancelado())
            .ok_or(motivo)?;
        let dizer = std::cell::RefCell::new(dizer);
        let instalado = self.runtimes.instalar_ou_desistir(
            do_programa,
            &|| desistir.cancelado(),
            &|passo, fracao| (dizer.borrow_mut())(runtime::Passo::Instalando(passo, fracao)),
        )?;
        Ok(Feito {
            feito: numero_do(do_programa).unwrap_or(instalado.feito.0),
            ressalva: instalado.ressalva,
        })
    }
}

impl<F: Fn(&Path) -> Resultado<()> + Send + Sync + 'static> Motor for ComInstalador<F> {
    fn instalados(&self) -> Resultado<Vec<Instalado>> {
        self.instalador.instalados()
    }

    fn examinar(&self, arquivo: &Path, desistir: &Cancelamento) -> Resultado<Exame> {
        self.instalador.examinar(arquivo, desistir)
    }

    fn icone(&self, exame: &Exame, lado: u32, desistir: &Cancelamento) -> Resultado<Vec<u8>> {
        self.instalador.icone(exame, lado, desistir)
    }

    fn instalar(&self, exame: &Exame, desistir: &Cancelamento) -> Resultado<Feito<Registro>> {
        let instalado = self.instalador.instalar_examinado(exame, desistir)?;
        Ok(Feito {
            feito: instalado.feito.0,
            ressalva: instalado.ressalva,
        })
    }

    fn atualizar(&self, exame: &Exame, desistir: &Cancelamento) -> Resultado<Feito<Troca>> {
        self.instalador.atualizar_examinado(exame, desistir)
    }

    fn anterior(&self, pacote: &str) -> Resultado<Apk> {
        self.instalador.anterior(pacote)
    }

    fn voltar(&self, pacote: &str, desistir: &Cancelamento) -> Resultado<Feito<Troca>> {
        self.instalador.voltar(pacote, desistir)
    }

    fn remover(&self, pacote: &str) -> Resultado<Feito<PathBuf>> {
        self.instalador.remover(pacote)
    }

    fn abrir(&self, pacote: &str) -> Resultado<()> {
        (self.abrir)(&self.instalador.lancador(pacote)?)
    }

    fn ocupado(&self) -> bool {
        self.instalador.ocupado()
    }

    fn esperar_a_vez(&self, desistir: &Cancelamento) {
        self.instalador.esperar_a_vez(desistir);
    }

    fn a_preparar(&self) -> Option<Falta> {
        self.runtimes.falta(self.do_programa.as_deref()?)
    }

    fn preparar(&self, dizer: &dyn Fn(Passo, f64)) -> Resultado<Option<String>> {
        let do_programa = self.do_programa.as_deref();
        let do_programa = do_programa.ok_or("o programa não traz um Runtime")?;
        let instalado = self.runtimes.instalar_se_falta(do_programa, dizer)?;
        let em_vigor = self.runtimes.caminho_do_em_vigor();
        *self.uso.lock().unwrap_or_else(PoisonError::into_inner) = Some(usar(&em_vigor)?);
        let apontados = self.instalador.apontar_lancadores(&em_vigor);
        Ok(apontados.err().or(instalado.and_then(|i| i.ressalva)))
    }

    fn licencas(&self) -> PathBuf {
        let do_em_vigor = self.runtimes.caminho_do_em_vigor().join(LICENCAS);
        match &self.do_programa {
            Some(do_programa) if !do_em_vigor.is_file() => do_programa.join(LICENCAS),
            _ => do_em_vigor,
        }
    }

    fn entender(&self, endereco: &str, desistir: &Cancelamento) -> Resultado<Origem> {
        Ok(Origem::entender(&self.github, endereco, None, desistir)?)
    }

    fn ligar(&self, pacote: &str, origem: Origem, desistir: &Cancelamento) -> Resultado<()> {
        self.instalador.ligar(pacote, origem, desistir)
    }

    fn desligar(&self, pacote: &str, desistir: &Cancelamento) -> Resultado<()> {
        let desligado = self.instalador.desligar(pacote, desistir);
        // O endereço que não se lia saiu também, com o motivo como erro.
        if self.instalador.origem(pacote) == Ok(None) {
            return Ok(());
        }
        desligado.map(drop)
    }

    fn procurar(&self, pacote: &str, desistir: &Cancelamento) -> Resultado<Procurada<String>> {
        let achada = self.instalador.procurar(pacote, &self.github, desistir)?;
        achada.seguir(|nova| Ok(nova.versao))
    }

    fn baixar(
        &self,
        pacote: &str,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(PassoDaOrigem),
    ) -> Resultado<Procurada<(Exame, Origem)>> {
        let github = &self.github;
        let baixada = self
            .instalador
            .baixar_da_origem(pacote, github, desistir, dizer)?;
        baixada.seguir(|baixada| Ok(baixada.into()))
    }

    fn procurar_as_do_dia(&self) -> bool {
        let (github, sem_cancelar) = (&self.github, Cancelamento::default());
        let apps = self.instalador.procurar_as_do_dia(github, &sem_cancelar);
        let do_runtime = self.runtimes.procurar_a_do_dia(github, &sem_cancelar);
        apps.is_ok_and(|procurados| !procurados.is_empty()) || matches!(do_runtime, Ok(Some(_)))
    }

    fn do_runtime(&self) -> DoRuntime {
        DoRuntime {
            numero: self.runtimes.numero_em_vigor(),
            sabe_atualizar: self.runtimes.sabe_atualizar(),
            versao_nova: self.runtimes.versao_achada(),
        }
    }

    fn procurar_o_runtime(&self, desistir: &Cancelamento) -> Resultado<Procurada<String>> {
        let achada = self.runtimes.procurar(&self.github, desistir)?;
        achada.seguir(|nova| Ok(nova.numero().to_owned()))
    }

    fn atualizar_o_runtime(
        &self,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(runtime::Passo),
    ) -> Resultado<Procurada<Feito<String>>> {
        self.sem_prender(|| Ok(self.runtimes.atualizar(&self.github, desistir, dizer)?))
    }

    fn consertar_o_runtime(
        &self,
        desistir: &Cancelamento,
        dizer: &mut dyn FnMut(runtime::Passo),
    ) -> Resultado<Option<Feito<String>>> {
        if self.runtimes.em_vigor_confere(&|| desistir.cancelado())? {
            return Ok(None);
        }
        self.sem_prender(|| self.refazer_o_runtime(desistir, dizer))
            .map(Some)
    }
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
    trabalho: Option<Trabalho>,
    aviso: Option<Dito>,
    /// Quantas folhas já abriram: o número da última.
    folhas: u64,
    /// Quantas leituras da lista já foram pedidas. Só a última pedida vale.
    leituras: u64,
    /// Enquanto o Runtime do programa não está no lugar.
    preparo: Option<Preparo>,
    /// Como estava na última leitura da lista.
    do_runtime: DoRuntime,
    /// A procura do dia está em curso.
    procurando: bool,
}

struct Preparo {
    falta: Falta,
    passo: Passo,
    /// Quanto já foi, de 0 a 1.
    fracao: f64,
    /// Por que parou.
    falha: Option<String>,
}

/// O texto de um aviso e o que ele é.
type Dito = (String, TipoDeAviso);

struct Trabalho {
    texto: String,
    /// Quanto já veio, em palavras.
    quanto: Option<String>,
    /// Quanto já foi, de 0 a 1.
    fracao: Option<f64>,
    tipo: Tipo,
    desistencia: Cancelamento,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tipo {
    /// Termina logo e não muda nada.
    Leitura,
    /// Pode demorar, e a pessoa pode desistir a qualquer momento.
    Cancelavel,
    /// Muda um app: a janela não fecha no meio dele.
    Mudanca,
}

struct Aberta {
    numero: u64,
    assunto: Assunto,
    /// Do ícone que ainda está sendo desenhado para ela.
    desenho: Cancelamento,
}

impl Drop for Aberta {
    /// Fechada ou trocada por outra, o ícone dela não interessa mais.
    fn drop(&mut self) {
        self.desenho.cancelar();
    }
}

/// Do que trata uma folha.
#[derive(Clone)]
enum Assunto {
    Apk {
        exame: Arc<Exame>,
        para: Option<String>,
        icone: Option<Vec<u8>>,
        /// De onde a janela o baixou, se não é um arquivo que a pessoa escolheu.
        baixado_de: Option<String>,
    },
    Volta {
        app: Registro,
        /// A versão para a qual se volta.
        versao: String,
    },
    Remocao {
        app: Registro,
    },
    /// O campo do endereço das versões.
    Endereco {
        app: Registro,
    },
    Ligacao {
        app: Registro,
        origem: Origem,
    },
    Desligamento {
        app: Registro,
        /// O motivo, se o que estava guardado não se lê.
        origem: Resultado<Origem>,
    },
}

impl<M> Clone for Painel<M> {
    fn clone(&self) -> Self {
        Painel(Arc::clone(&self.0))
    }
}

impl<M: Motor> Conteudo for Painel<M> {
    fn tela(&self) -> Tela {
        Painel::tela(self)
    }

    fn fazer(&self, acao: Acao) -> bool {
        Painel::fazer(self, acao)
    }

    fn encerrar(&self) -> bool {
        Painel::encerrar(self)
    }

    fn licencas(&self) -> PathBuf {
        self.0.motor.licencas()
    }
}

impl<M: Motor> Painel<M> {
    /// O painel, com a primeira leitura da lista já pedida ou, se falta o Runtime, com o preparo dele já em
    /// curso. `recado` é o que a janela diz ao abrir.
    pub fn novo(
        motor: M,
        recado: Option<String>,
        ao_mudar: impl Fn() + Send + Sync + 'static,
    ) -> Painel<M> {
        let falta = motor.a_preparar();
        let painel = Painel(Arc::new(Dentro {
            motor,
            estado: Mutex::new(Estado {
                aviso: recado.map(|texto| (texto, TipoDeAviso::Recado)),
                ..Estado::default()
            }),
            ao_mudar: Box::new(ao_mudar),
        }));
        match falta {
            Some(falta) => painel.preparar(painel.estado(), falta),
            None => {
                painel.fazer(Acao::Recarregar);
            }
        }
        painel
    }

    pub fn tela(&self) -> Tela {
        self.estado().tela()
    }

    /// A janela vai fechar: para o que dá para parar. Verdadeiro se ela já pode; se não, o trabalho em curso
    /// está mudando um app, e ela fecha quando ele sair da tela.
    pub fn encerrar(&self) -> bool {
        let mut estado = self.estado();
        estado.folha = None;
        let Some(trabalho) = &estado.trabalho else {
            return true;
        };
        trabalho.desistencia.cancelar();
        let espera = trabalho.tipo == Tipo::Mudanca;
        drop(estado);
        if espera {
            // Sem a folha, a janela mostra o que ainda está sendo feito.
            self.avisar();
        }
        !espera
    }

    /// Faz o que a pessoa pediu, ou começa a fazer. Devolve falso se não era a hora: há outro trabalho em
    /// curso, ou o botão já não está na tela.
    pub fn fazer(&self, acao: Acao) -> bool {
        let mut estado = self.estado();
        let tela = estado.tela();
        let vale = match &acao {
            Acao::Recarregar => estado.preparo.is_none(),
            Acao::Examinar { .. } => tela.aceita_arquivo,
            Acao::Entender { folha, .. } => oferece(&tela, &Comando::EnviarCampo(*folha)),
            outra => oferece(&tela, &Comando::Fazer(outra.clone())),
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
                    painel.procurar_as_do_dia();
                });
                return true;
            }
            Acao::Examinar { arquivo, para } => {
                estado.folha = None;
                self.comecar(
                    estado,
                    "Conferindo o APK…".into(),
                    Tipo::Cancelavel,
                    move |painel, desistir| painel.examinar(&arquivo, para, desistir),
                );
            }
            Acao::Abrir(pacote) => {
                let app = estado.nome_de(&pacote);
                self.comecar(
                    estado,
                    format!("Abrindo {app}…"),
                    Tipo::Mudanca,
                    move |painel, _| {
                        let aberto = painel.0.motor.abrir(&pacote);
                        aberto.map_err(|e| format!("{app} não abriu: {e}"))?;
                        Ok(None)
                    },
                );
            }
            Acao::PedirVolta(pacote) => {
                let Some(app) = estado.registro(&pacote).cloned() else {
                    return false;
                };
                let texto = format!("Lendo a versão anterior de {}…", nome(&app));
                self.comecar(estado, texto, Tipo::Leitura, move |painel, _| {
                    let anterior = painel.0.motor.anterior(&pacote);
                    let anterior = anterior.map_err(|e| {
                        format!("A versão anterior de {} não foi lida: {e}", nome(&app))
                    })?;
                    let versao = termo(&anterior.nome_da_versao);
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
                self.comecar(estado, texto, Tipo::Mudanca, move |painel, desistir| {
                    painel.concluir(&assunto, desistir)
                });
            }
            Acao::FecharFolha(_) | Acao::Cancelar => {
                match &mut estado.trabalho {
                    Some(trabalho) => {
                        trabalho.desistencia.cancelar();
                        trabalho.andou("Cancelando…".into(), None, None);
                    }
                    None => estado.folha = None,
                }
                drop(estado);
            }
            Acao::FecharAviso => {
                estado.aviso = None;
                drop(estado);
            }
            Acao::Preparar => {
                let Some(falta) = estado.preparo.as_ref().map(|p| p.falta) else {
                    return false;
                };
                self.preparar(estado, falta);
            }
            Acao::PedirLigacao(pacote) => {
                if !self.pedir_ligacao(estado, &pacote) {
                    return false;
                }
            }
            Acao::Entender { endereco, .. } => {
                if !self.entender(estado, endereco) {
                    return false;
                }
            }
            Acao::PedirDesligamento(pacote) => {
                if !self.pedir_desligamento(estado, &pacote) {
                    return false;
                }
            }
            Acao::Procurar(pacote) => self.procurar(estado, pacote),
            Acao::Baixar(pacote) => self.baixar(estado, pacote),
            Acao::ProcurarRuntime => self.procurar_o_runtime(estado),
            Acao::AtualizarRuntime => self.atualizar_o_runtime(estado),
            Acao::ConsertarRuntime => self.consertar_o_runtime(estado),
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

    /// Instala o Runtime do programa em outra thread e, com ele no lugar, lê a lista.
    fn preparar(&self, mut estado: MutexGuard<Estado>, falta: Falta) {
        estado.preparo = Some(Preparo {
            falta,
            passo: Passo::Copiando,
            fracao: 0.0,
            falha: None,
        });
        drop(estado);
        let painel = self.clone();
        thread::spawn(move || {
            let feito = a_salvo(|| {
                painel
                    .0
                    .motor
                    .preparar(&|passo, fracao| painel.andou(passo, fracao))
            });
            // O que vale é o Runtime que ficou em vigor: o do programa, se só o que vem depois falhou, ou o de
            // antes, que também serve.
            let falta = painel.0.motor.a_preparar();
            let segue = feito.is_ok() || !matches!(falta, Some(Falta::Nenhum | Falta::Incompleto));
            if segue {
                painel.ler_a_lista();
            }
            let mut estado = painel.estado();
            let dito = match feito {
                Ok(None) => None,
                Ok(Some(ressalva)) => Some(format!("O APK Runtime está pronto, mas {ressalva}")),
                Err(motivo) if falta.is_none() => {
                    Some(format!("O APK Runtime está pronto, mas {motivo}"))
                }
                Err(motivo) if segue => Some(format!("O APK Runtime não foi atualizado: {motivo}")),
                Err(motivo) => Some(motivo),
            };
            let dito = dito.map(com_ponto);
            if segue {
                estado.preparo = None;
                if let Some(texto) = dito {
                    estado.aviso = Some((texto, TipoDeAviso::Falha));
                }
            } else if let Some(preparo) = &mut estado.preparo {
                preparo.falha = dito;
            }
            drop(estado);
            painel.avisar();
            if segue {
                painel.procurar_as_do_dia();
            }
        });
    }

    fn andou(&self, passo: Passo, fracao: f64) {
        let mut estado = self.estado();
        let Some(preparo) = &mut estado.preparo else {
            return;
        };
        if (preparo.passo, parte(preparo.fracao)) == (passo, parte(fracao)) {
            return;
        }
        (preparo.passo, preparo.fracao) = (passo, fracao);
        drop(estado);
        self.avisar();
    }

    /// Diz em que ponto está o trabalho em curso. Quem cancelou já não quer saber.
    fn andar_o_trabalho(
        &self,
        desistir: &Cancelamento,
        texto: String,
        quanto: Option<String>,
        fracao: Option<f64>,
    ) {
        let mut estado = self.estado();
        let Some(trabalho) = estado.trabalho.as_mut().filter(|_| !desistir.cancelado()) else {
            return;
        };
        if trabalho.texto == texto && trabalho.fracao.map(parte) == fracao.map(parte) {
            return;
        }
        trabalho.andou(texto, quanto, fracao);
        drop(estado);
        self.avisar();
    }

    /// Põe o trabalho em outra thread. O que ele devolve vira o aviso, e a lista é lida de novo no fim. A
    /// folha fica se ele falhou sem mudar o app dela, para a pessoa tentar outra vez.
    fn comecar(
        &self,
        mut estado: MutexGuard<Estado>,
        texto: String,
        tipo: Tipo,
        trabalho: impl FnOnce(&Painel<M>, &Cancelamento) -> Resultado<Option<Dito>> + Send + 'static,
    ) {
        let desistencia = Cancelamento::default();
        estado.aviso = None;
        estado.trabalho = Some(Trabalho {
            texto: texto.clone(),
            quanto: None,
            fracao: None,
            tipo,
            desistencia: desistencia.clone(),
        });
        drop(estado);
        let painel = self.clone();
        thread::spawn(move || {
            painel.esperar_a_vez(texto, &desistencia);
            // Quem desistiu na espera não começa. O APK é de quem a pessoa quis, e pode ser feito para derrubar
            // quem o lê.
            let feito = a_salvo(|| {
                desistencia.conferir()?;
                trabalho(&painel, &desistencia)
            });
            let antes = painel.estado().app_da_folha();
            painel.ler_a_lista();
            let mut estado = painel.estado();
            estado.trabalho = None;
            match feito {
                Ok(aviso) => estado.aviso = aviso,
                // A pessoa sabe que cancelou. O que falhou depois de começar a mudar um app é outra coisa.
                Err(motivo)
                    if desistencia.cancelado()
                        && (tipo != Tipo::Mudanca || motivo.starts_with(DESISTIU)) =>
                {
                    estado.folha = None;
                }
                Err(motivo) => {
                    estado.aviso = Some((com_ponto(motivo), TipoDeAviso::Falha));
                    if estado.app_da_folha() != antes {
                        estado.folha = None;
                    }
                }
            }
            drop(estado);
            painel.avisar();
        });
    }

    /// Diz que há outro comando mexendo nas Instalações, enquanto houver.
    fn esperar_a_vez(&self, texto: String, desistir: &Cancelamento) {
        if !self.0.motor.ocupado() {
            return;
        }
        let dizer = |texto: String| {
            if let Some(trabalho) = &mut self.estado().trabalho
                && !desistir.cancelado()
            {
                trabalho.texto = texto;
            }
            self.avisar();
        };
        dizer("Esperando outro trabalho do APK Runtime terminar…".to_owned());
        self.0.motor.esperar_a_vez(desistir);
        dizer(texto);
    }

    fn ler_a_lista(&self) {
        let leitura = {
            let mut estado = self.estado();
            estado.leituras += 1;
            estado.leituras
        };
        let lidos = self.0.motor.instalados();
        let do_runtime = self.0.motor.do_runtime();
        let mut estado = self.estado();
        if estado.leituras != leitura {
            return;
        }
        estado.do_runtime = do_runtime;
        match lidos {
            Ok(apps) => estado.apps = Some(apps),
            Err(motivo) => {
                estado.apps.get_or_insert_default();
                let motivo = format!("A lista de apps não foi lida: {motivo}");
                estado.aviso = Some((com_ponto(motivo), TipoDeAviso::Falha));
            }
        }
    }

    fn examinar(
        &self,
        arquivo: &Path,
        para: Option<String>,
        desistir: &Cancelamento,
    ) -> Resultado<Option<Dito>> {
        let exame = self.0.motor.examinar(arquivo, desistir);
        let exame = exame.map_err(|motivo| {
            // A pessoa acabou de escolher o arquivo: o caminho inteiro só atrapalha a leitura.
            let sem_caminho = motivo.strip_prefix(&format!("{}: ", arquivo.display()));
            format!(
                "O arquivo {} não serve: {}",
                termo(&arquivo.file_name().unwrap_or_default().to_string_lossy()),
                sem_caminho.unwrap_or(&motivo)
            )
        })?;
        self.mostrar_o_apk(exame, para, None, desistir);
        Ok(None)
    }

    /// Abre a folha de um APK examinado, se a pessoa não desistiu dele.
    fn mostrar_o_apk(
        &self,
        exame: Exame,
        para: Option<String>,
        baixado_de: Option<String>,
        desistir: &Cancelamento,
    ) {
        let exame = Arc::new(exame);
        let mut estado = self.estado();
        if desistir.cancelado() {
            return;
        }
        let numero = estado.abrir(Assunto::Apk {
            exame: Arc::clone(&exame),
            para,
            icone: None,
            baixado_de,
        });
        let desenho = estado.folha.as_ref().map(|f| f.desenho.clone());
        let desenho = desenho.unwrap_or_default();
        drop(estado);
        // O ícone pede a VM, e a folha não espera por ele. Sem ele, ela fica sem ícone.
        let painel = self.clone();
        thread::spawn(move || {
            let Ok(png) = painel.0.motor.icone(&exame, LADO_DO_ICONE, &desenho) else {
                return;
            };
            if let Some(Aberta {
                numero: aberta,
                assunto: Assunto::Apk { icone, .. },
                ..
            }) = &mut painel.estado().folha
                && *aberta == numero
            {
                *icone = Some(png);
            }
            painel.avisar();
        });
    }

    /// Faz o que a folha pedia e a fecha.
    fn concluir(&self, assunto: &Assunto, desistir: &Cancelamento) -> Resultado<Option<Dito>> {
        let motor = &self.0.motor;
        let app = citado(&assunto.nome());
        // O que valeu, com a ressalva no lugar do que se diria a mais.
        let dito = |feito: String, fim: &str, ressalva: Option<String>| match ressalva {
            None => (format!("{feito}.{fim}"), TipoDeAviso::Feito),
            Some(ressalva) => (
                com_ponto(format!("{feito}, mas {ressalva}")),
                TipoDeAviso::Falha,
            ),
        };
        let trocado = |verbo: &str, troca: Feito<Troca>, fim: &str| {
            let (de, para) = troca.feito;
            if de.codigo_da_versao == para.codigo_da_versao {
                let feito = format!(
                    "{} instalado de novo, na versão {}, com os dados mantidos",
                    nome(&para),
                    versao(&para)
                );
                return dito(feito, "", troca.ressalva);
            }
            let feito = format!(
                "{} {verbo} da versão {} para a {}, com os dados mantidos",
                nome(&para),
                versao(&de),
                versao(&para)
            );
            dito(feito, fim, troca.ressalva)
        };
        let feito = match assunto {
            Assunto::Apk {
                exame,
                baixado_de: None,
                ..
            } if exame.situacao == Situacao::Novo => motor
                .instalar(exame, desistir)
                .map(|novo| {
                    let arquivo = novo.feito.lancador.as_ref().map(Path::new);
                    let arquivo = arquivo.and_then(Path::file_stem);
                    let outro = arquivo
                        .map(|n| citado(&n.to_string_lossy()))
                        .filter(|outro| *outro != app)
                        .map(|outro| format!(" Entre os apps, ele se chama {outro}."));
                    let feito = format!("{app} instalado");
                    dito(feito, &outro.unwrap_or_default(), novo.ressalva)
                })
                .map_err(|e| porque(&app, "não foi instalado", e)),
            Assunto::Apk { exame, .. } => motor
                .atualizar(exame, desistir)
                .map(|troca| trocado("atualizado", troca, " Se algo não funcionar, use Voltar."))
                .map_err(|e| porque(&app, "não foi atualizado", e)),
            Assunto::Volta { app: atual, .. } => motor
                .voltar(&atual.app.pacote, desistir)
                .map(|troca| trocado("voltou", troca, ""))
                .map_err(|e| porque(&app, "não voltou", e)),
            Assunto::Remocao { app: atual } => motor
                .remover(&atual.app.pacote)
                .map(|removido| match removido.ressalva {
                    None => (
                        format!("{app} removido, com os dados dele."),
                        TipoDeAviso::Feito,
                    ),
                    ressalva => dito(format!("{app} removido"), "", ressalva),
                })
                .map_err(|e| porque(&app, "não foi removido", e)),
            Assunto::Endereco { .. } => return Ok(None),
            Assunto::Ligacao { app, origem } => self.ligar(app, origem, desistir),
            Assunto::Desligamento { app, .. } => self.desligar(app, desistir),
        }?;
        self.estado().folha = None;
        Ok(Some(feito))
    }
}

/// Por que o app não mudou. Quem desistiu já sabe.
fn porque(app: &str, o_que: &str, motivo: String) -> String {
    if motivo.starts_with(DESISTIU) {
        motivo
    } else {
        format!("{app} {o_que}: {motivo}")
    }
}

fn a_salvo<T>(trabalho: impl FnOnce() -> Resultado<T>) -> Resultado<T> {
    catch_unwind(AssertUnwindSafe(trabalho))
        .unwrap_or_else(|_| Err("O APK Runtime teve uma falha interna".into()))
}

fn parte(fracao: f64) -> f64 {
    (fracao * PARTES_DO_ANDAMENTO).floor()
}

/// Se o comando é o de um botão ligado da tela.
fn oferece(tela: &Tela, comando: &Comando) -> bool {
    let da_folha = tela.folha.iter().flat_map(|f| &f.botoes);
    let da_lista = tela
        .apps
        .iter()
        .flat_map(|a| a.botoes.iter().chain(&a.novidade));
    let do_aviso = tela.aviso.iter().map(|a| &a.fechar);
    let do_centro = tela.centro.iter().flat_map(|c| &c.botao);
    let do_trabalho = tela.trabalho.iter().flat_map(|t| &t.cancelar);
    let da_novidade = tela.novidade.iter().map(|n| &n.botao);
    da_folha
        .chain(da_lista)
        .chain(do_aviso)
        .chain(do_centro)
        .chain(do_trabalho)
        .chain(da_novidade)
        .chain([&tela.procurar, &tela.consertar])
        .any(|b| b.ligado && b.comando == *comando)
}

impl Trabalho {
    fn andou(&mut self, texto: String, quanto: Option<String>, fracao: Option<f64>) {
        (self.texto, self.quanto, self.fracao) = (texto, quanto, fracao);
    }
}

impl Estado {
    fn abrir(&mut self, assunto: Assunto) -> u64 {
        self.folhas += 1;
        self.folha = Some(Aberta {
            numero: self.folhas,
            assunto,
            desenho: Cancelamento::default(),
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
        self.registro(pacote).map_or_else(|| citado(pacote), nome)
    }

    /// O app de que a folha trata, como está instalado.
    fn app_da_folha(&self) -> Option<Registro> {
        let assunto = &self.folha.as_ref()?.assunto;
        self.registro(assunto.pacote()).cloned()
    }

    /// A tela. O que é de fora já vem limpo de onde nasce; aqui passa tudo, porque um erro pode citar
    /// qualquer coisa.
    fn tela(&self) -> Tela {
        let mut tela = self.montar_a_tela();
        let folha = tela.folha.iter_mut();
        let da_folha = folha.flat_map(|f| {
            let linhas = f.linhas.iter_mut().map(|(_, texto)| texto);
            let detalhes = f.detalhes.iter_mut().map(|(_, valor)| valor);
            [&mut f.titulo].into_iter().chain(linhas).chain(detalhes)
        });
        let da_lista = tela
            .apps
            .iter_mut()
            .flat_map(|a| [&mut a.nome, &mut a.descricao]);
        let do_aviso = tela.aviso.iter_mut().map(|a| &mut a.texto);
        for texto in da_folha
            .chain(da_lista)
            .chain(do_aviso)
            .chain(tela.centro.iter_mut().map(|c| &mut c.texto))
            .chain(tela.trabalho.iter_mut().map(|t| &mut t.texto))
        {
            *texto = limpo(texto, MAIOR_MENSAGEM);
        }
        tela
    }

    fn montar_a_tela(&self) -> Tela {
        // Com uma folha aberta, a lista atrás dela não responde.
        let parado = self.trabalho.is_none() && self.preparo.is_none();
        let livre = parado && self.folha.is_none();
        let apps = self.apps.iter().flatten();
        let escolher = Botao {
            ligado: livre,
            ..botao("Escolher APK…", Comando::EscolherArquivo { para: None })
        };
        Tela {
            centro: match (&self.preparo, &self.apps) {
                (Some(preparo), _) => Some(preparo.centro()),
                (None, Some(apps)) if apps.is_empty() => Some(Centro {
                    simbolo: Simbolo::App,
                    titulo: "Nenhum app instalado".into(),
                    texto: "Escolha um APK deste computador ou arraste-o para cá.".into(),
                    fracao: None,
                    botao: Some(escolher.clone()),
                }),
                _ => None,
            },
            escolher,
            apps: apps.map(|app| linha(app, livre)).collect(),
            novidade: self.novidade(livre),
            procurar: self.procurar_no_menu(livre),
            consertar: Botao {
                ligado: livre,
                ..botao(
                    "Conferir e consertar o APK Runtime",
                    Comando::Fazer(Acao::ConsertarRuntime),
                )
            },
            trabalho: self.trabalho.as_ref().map(|t| Andamento {
                texto: t.texto.clone(),
                quanto: t.quanto.clone(),
                fracao: t.fracao,
                cancelar: (t.tipo == Tipo::Cancelavel && self.folha.is_none()).then(|| Botao {
                    ligado: !t.desistencia.cancelado(),
                    ..botao("Cancelar", Comando::Fazer(Acao::Cancelar))
                }),
            }),
            aviso: self.aviso.as_ref().map(|(texto, tipo)| Aviso {
                texto: texto.clone(),
                tipo: *tipo,
                fechar: botao("Fechar", Comando::Fazer(Acao::FecharAviso)),
            }),
            folha: self.folha.as_ref().map(|folha| self.folha(folha)),
            aceita_arquivo: parado,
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
        let app = citado(&aberta.assunto.nome());
        let mut folha = match &aberta.assunto {
            Assunto::Apk {
                exame,
                para,
                icone,
                baixado_de,
            } => {
                let apk = exame.apk();
                let (mut linhas, principal) = self.linhas_do_apk(exame, para.as_deref());
                let de_onde = baixado_de.as_ref();
                linhas.extend(de_onde.map(|d| (Tom::Comum, format!("Baixado de {d}."))));
                if principal.is_some() {
                    linhas.extend(apk.avisos.iter().map(|a| (Tom::Atencao, frase(a))));
                }
                Folha {
                    titulo: aberta.assunto.nome(),
                    icone: icone.clone(),
                    linhas,
                    campo: None,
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
                campo: None,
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
                campo: None,
                detalhes: Vec::new(),
                botoes: vec![
                    sair("Cancelar"),
                    Botao {
                        destrutivo: true,
                        ..confirmar("Remover")
                    },
                ],
            },
            Assunto::Endereco { app: atual } => Folha {
                icone: self.icone_de(&atual.app.pacote),
                botoes: vec![
                    sair("Cancelar"),
                    botao("Continuar", Comando::EnviarCampo(aberta.numero)),
                ],
                ..versoes::folha_do_endereco(&app)
            },
            Assunto::Ligacao { app: atual, origem } => Folha {
                icone: self.icone_de(&atual.app.pacote),
                botoes: vec![sair("Cancelar"), confirmar("Ligar")],
                ..versoes::folha_da_ligacao(&app, origem)
            },
            Assunto::Desligamento { app: atual, origem } => Folha {
                icone: self.icone_de(&atual.app.pacote),
                botoes: vec![sair("Cancelar"), confirmar("Desligar")],
                ..versoes::folha_do_desligamento(&app, origem)
            },
        };
        let aberto = aberta.assunto.mexe_no_app()
            && self
                .instalado(aberta.assunto.pacote())
                .is_some_and(|i| i.aberto);
        // Remover não tem o que esperar, e não para no meio.
        let da_para_desistir = !matches!(aberta.assunto, Assunto::Remocao { .. })
            && self
                .trabalho
                .as_ref()
                .is_some_and(|t| !t.desistencia.cancelado());
        for botao in &mut folha.botoes {
            let sai = matches!(botao.comando, Comando::Fazer(Acao::FecharFolha(_)));
            botao.ligado = self.trabalho.is_none() || sai && da_para_desistir;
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
        let nova = termo(&apk.nome_da_versao);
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
        let com = |linhas: Vec<String>, principal| {
            let linhas = linhas.into_iter().map(|l| (Tom::Comum, l));
            (linhas.collect(), Some(principal))
        };
        match &exame.situacao {
            Situacao::Novo => com(
                vec![
                    format!("Versão {nova}."),
                    "As próximas versões precisam vir do mesmo autor.".into(),
                    "Instale só se você confia em quem fez este arquivo.".into(),
                ],
                if apk.avisos.is_empty() {
                    "Instalar"
                } else {
                    "Instalar mesmo assim"
                },
            ),
            Situacao::MaisNovo(atual) => com(
                vec![
                    format!(
                        "Da versão {} para a {nova}, com os dados do app mantidos.",
                        versao(atual)
                    ),
                    mesma_chave,
                ],
                "Atualizar",
            ),
            Situacao::Igual(_) => com(
                vec![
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

impl Preparo {
    fn centro(&self) -> Centro {
        if let Some(motivo) = &self.falha {
            return Centro {
                simbolo: Simbolo::Falha,
                titulo: "O APK Runtime não ficou pronto".into(),
                texto: frase(motivo),
                fracao: None,
                botao: Some(botao("Tentar de novo", Comando::Fazer(Acao::Preparar))),
            };
        }
        let titulo = match self.falta {
            Falta::Nenhum => "Preparando o APK Runtime",
            Falta::Incompleto => "Consertando o APK Runtime",
            Falta::MaisVelho => "Atualizando o APK Runtime",
        };
        let texto = match self.passo {
            Passo::Copiando => "Copiando os arquivos…",
            Passo::Conferindo => "Conferindo os arquivos…",
        };
        Centro {
            simbolo: Simbolo::Preparo,
            titulo: titulo.into(),
            texto: texto.into(),
            fracao: Some(self.fracao),
            botao: None,
        }
    }
}

impl Assunto {
    fn pacote(&self) -> &str {
        match self {
            Assunto::Apk { exame, .. } => &exame.apk().pacote,
            Assunto::Volta { app, .. }
            | Assunto::Remocao { app }
            | Assunto::Endereco { app }
            | Assunto::Ligacao { app, .. }
            | Assunto::Desligamento { app, .. } => &app.app.pacote,
        }
    }

    /// Se confirmar troca ou apaga o app, que por isso precisa estar fechado.
    fn mexe_no_app(&self) -> bool {
        matches!(
            self,
            Assunto::Apk { .. } | Assunto::Volta { .. } | Assunto::Remocao { .. }
        )
    }

    /// O nome do app, para aparecer sozinho.
    fn nome(&self) -> String {
        match self {
            Assunto::Apk { exame, .. } => nome_ou_pacote(&exame.apk().rotulo, &exame.apk().pacote),
            Assunto::Volta { app, .. }
            | Assunto::Remocao { app }
            | Assunto::Endereco { app }
            | Assunto::Ligacao { app, .. }
            | Assunto::Desligamento { app, .. } => nome_sozinho(app),
        }
    }

    fn fazendo(&self) -> String {
        let verbo = match self {
            Assunto::Apk { exame, .. } if exame.situacao == Situacao::Novo => "Instalando",
            Assunto::Apk { .. } => "Atualizando",
            Assunto::Volta { .. } => "Voltando",
            Assunto::Remocao { .. } => "Removendo",
            Assunto::Endereco { .. } | Assunto::Ligacao { .. } => "Ligando",
            Assunto::Desligamento { .. } => "Desligando",
        };
        format!("{verbo} {}…", citado(&self.nome()))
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
    let solto = |botao: Botao| Botao {
        ligado: livre,
        ..botao
    };
    let versoes = versoes::da_linha(app);
    let novidade = versoes.baixar.map(fechado);
    let mut botoes = vec![solto(fazer("Abrir", Acao::Abrir))];
    botoes.extend(novidade.clone());
    botoes.extend(versoes.procurar.map(solto));
    botoes.push(fechado(botao(
        "Atualizar…",
        Comando::EscolherArquivo {
            para: Some(pacote.clone()),
        },
    )));
    if app.tem_anterior {
        botoes.push(fechado(fazer("Voltar…", Acao::PedirVolta)));
    }
    botoes.push(solto(versoes.ligar));
    botoes.push(fechado(fazer("Remover…", Acao::PedirRemocao)));
    LinhaDeApp {
        pacote: pacote.clone(),
        nome: nome_sozinho(registro),
        descricao: format!(
            "Versão {}{}",
            versao(registro),
            if app.aberto { ", aberto" } else { "" }
        ),
        novidade,
        icone: app.icone.clone(),
        botoes,
    }
}

fn detalhes(apk: &Apk) -> Vec<(String, String)> {
    let nome = match limpo(&apk.nome_no_certificado, MAIOR_NOME).as_str() {
        "" => "nenhum".into(),
        nome => format!(
            "{} (quem fez o APK é que escreve, e ninguém confere)",
            citado(nome)
        ),
    };
    [
        ("Pacote", apk.pacote.clone()),
        (
            "Versão",
            format!("{} ({})", termo(&apk.nome_da_versao), apk.codigo_da_versao),
        ),
        ("Chave (SHA-256)", apk.assinatura.clone()),
        ("Nome no certificado", nome),
    ]
    .map(|(nome, valor)| (nome.to_owned(), valor))
    .to_vec()
}

/// O nome do app no meio de uma frase.
fn nome(app: &Registro) -> String {
    citado(&nome_sozinho(app))
}

fn nome_sozinho(app: &Registro) -> String {
    nome_ou_pacote(&app.rotulo, &app.app.pacote)
}

fn nome_ou_pacote(rotulo: &str, pacote: &str) -> String {
    let rotulo = limpo(rotulo, MAIOR_NOME);
    if rotulo.is_empty() {
        pacote.to_owned()
    } else {
        rotulo
    }
}

fn versao(app: &Registro) -> String {
    termo(&app.nome_da_versao)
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
