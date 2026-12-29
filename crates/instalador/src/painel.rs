// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela do APK Runtime, sem a janela: o que ela mostra e o que cada botão faz, igual em todos os
//! sistemas (ADR 0049). A janela de cada sistema (`host::painel`) desenha a `Tela` e devolve o que a
//! pessoa fez.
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

use host::painel::{Acao, Aviso, Botao, Comando, Conteudo, Folha, LinhaDeApp, SemApps, Tela, Tom};
use instalacao::Registro;

use crate::origem::Cancelamento;
use crate::{Apk, Exame, Feito, Instalado, Instalador, Resultado, Situacao, Troca};
use instalacao::de_fora::{MAIOR_MENSAGEM, MAIOR_NOME, citado, limpo, termo};

/// O lado, em pixels, do ícone do APK que a folha mostra.
const LADO_DO_ICONE: u32 = 256;

/// O que o painel manda fazer. Com o Instalador de verdade é o `ComInstalador`.
pub trait Motor: Send + Sync + 'static {
    fn instalados(&self) -> Resultado<Vec<Instalado>>;
    fn examinar(&self, arquivo: &Path) -> Resultado<Exame>;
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
}

/// O texto de um aviso e se é um erro.
type Dito = (String, bool);

struct Trabalho {
    texto: String,
    /// Se ele muda um app: a janela não fecha no meio dele.
    muda: bool,
    desistencia: Cancelamento,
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

    /// A janela vai fechar: para o que dá para parar. Verdadeiro se ela já pode; se não, o trabalho em curso
    /// está mudando um app, e ela fecha quando ele sair da tela.
    pub fn encerrar(&self) -> bool {
        let mut estado = self.estado();
        estado.folha = None;
        let Some(trabalho) = &estado.trabalho else {
            return true;
        };
        trabalho.desistencia.cancelar();
        !trabalho.muda
    }

    /// Faz o que a pessoa pediu, ou começa a fazer. Devolve falso se não era a hora: há outro trabalho em
    /// curso, ou o botão já não está na tela.
    pub fn fazer(&self, acao: Acao) -> bool {
        let mut estado = self.estado();
        let tela = estado.tela();
        let vale = match &acao {
            Acao::Recarregar => true,
            Acao::Examinar { .. } => tela.aceita_arquivo,
            outra => oferece(&tela, outra),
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
                self.comecar(
                    estado,
                    "Conferindo o APK…".into(),
                    false,
                    move |painel, _| painel.examinar(&arquivo, para),
                );
            }
            Acao::Abrir(pacote) => {
                let app = estado.nome_de(&pacote);
                self.comecar(
                    estado,
                    format!("Abrindo {app}…"),
                    true,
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
                self.comecar(estado, texto, false, move |painel, _| {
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
                self.comecar(estado, texto, true, move |painel, desistir| {
                    painel.concluir(&assunto, desistir)
                });
            }
            Acao::FecharFolha(_) => {
                match &mut estado.trabalho {
                    Some(trabalho) => {
                        trabalho.desistencia.cancelar();
                        trabalho.texto = "Cancelando…".into();
                    }
                    None => estado.folha = None,
                }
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
        muda: bool,
        trabalho: impl FnOnce(&Painel<M>, &Cancelamento) -> Resultado<Option<Dito>> + Send + 'static,
    ) {
        let desistencia = Cancelamento::default();
        estado.aviso = None;
        estado.trabalho = Some(Trabalho {
            texto: texto.clone(),
            muda,
            desistencia: desistencia.clone(),
        });
        drop(estado);
        let painel = self.clone();
        thread::spawn(move || {
            painel.esperar_a_vez(texto, &desistencia);
            // O APK é de quem a pessoa quis, e pode ser feito para derrubar quem o lê.
            let feito = catch_unwind(AssertUnwindSafe(|| trabalho(&painel, &desistencia)))
                .unwrap_or_else(|_| Err("O APK Runtime teve uma falha interna".into()));
            let antes = painel.estado().app_da_folha();
            painel.ler_a_lista();
            let mut estado = painel.estado();
            estado.trabalho = None;
            match feito {
                Ok(aviso) => estado.aviso = aviso,
                // A pessoa sabe que cancelou.
                Err(_) if desistencia.cancelado() => estado.folha = None,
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

    fn examinar(&self, arquivo: &Path, para: Option<String>) -> Resultado<Option<Dito>> {
        let exame = self.0.motor.examinar(arquivo).map_err(|motivo| {
            // A pessoa acabou de escolher o arquivo: o caminho inteiro só atrapalha a leitura.
            let sem_caminho = motivo.strip_prefix(&format!("{}: ", arquivo.display()));
            format!(
                "O arquivo {} não serve: {}",
                termo(&arquivo.file_name().unwrap_or_default().to_string_lossy()),
                sem_caminho.unwrap_or(&motivo)
            )
        })?;
        let exame = Arc::new(exame);
        let mut estado = self.estado();
        let numero = estado.abrir(Assunto::Apk {
            exame: Arc::clone(&exame),
            para,
            icone: None,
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
        Ok(None)
    }

    /// Faz o que a folha pedia e a fecha.
    fn concluir(&self, assunto: &Assunto, desistir: &Cancelamento) -> Resultado<Option<Dito>> {
        let motor = &self.0.motor;
        let app = citado(&assunto.nome());
        // O que valeu, com a ressalva no lugar do que se diria a mais.
        let dito = |feito: String, fim: &str, ressalva: Option<String>| match ressalva {
            None => (format!("{feito}.{fim}"), false),
            Some(ressalva) => (com_ponto(format!("{feito}, mas {ressalva}")), true),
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
            Assunto::Apk { exame, .. } if exame.situacao == Situacao::Novo => motor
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
                .map_err(|e| format!("{app} não foi instalado: {e}")),
            Assunto::Apk { exame, .. } => motor
                .atualizar(exame, desistir)
                .map(|troca| trocado("atualizado", troca, " Se algo não funcionar, use Voltar."))
                .map_err(|e| format!("{app} não foi atualizado: {e}")),
            Assunto::Volta { app: atual, .. } => motor
                .voltar(&atual.app.pacote, desistir)
                .map(|troca| trocado("voltou", troca, ""))
                .map_err(|e| format!("{app} não voltou: {e}")),
            Assunto::Remocao { app: atual } => motor
                .remover(&atual.app.pacote)
                .map(|removido| match removido.ressalva {
                    None => (format!("{app} removido, com os dados dele."), false),
                    ressalva => dito(format!("{app} removido"), "", ressalva),
                })
                .map_err(|e| format!("{app} não foi removido: {e}")),
        }?;
        self.estado().folha = None;
        Ok(Some(feito))
    }
}

/// Se a ação é a de um botão ligado da tela.
fn oferece(tela: &Tela, acao: &Acao) -> bool {
    let da_folha = tela.folha.iter().flat_map(|f| &f.botoes);
    let da_lista = tela.apps.iter().flat_map(|a| &a.botoes);
    let do_aviso = tela.aviso.iter().map(|a| &a.fechar);
    da_folha
        .chain(da_lista)
        .chain(do_aviso)
        .any(|b| matches!(&b.comando, Comando::Fazer(oferecida) if b.ligado && oferecida == acao))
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
            .chain(&mut tela.trabalho)
        {
            *texto = limpo(texto, MAIOR_MENSAGEM);
        }
        tela
    }

    fn montar_a_tela(&self) -> Tela {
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
                Some(apps) if apps.is_empty() => Some(SemApps {
                    titulo: "Nenhum app instalado".into(),
                    texto: "Escolha um APK deste computador ou arraste-o para cá.".into(),
                }),
                _ => None,
            },
            trabalho: self.trabalho.as_ref().map(|t| t.texto.clone()),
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
        let app = citado(&aberta.assunto.nome());
        let mut folha = match &aberta.assunto {
            Assunto::Apk { exame, para, icone } => {
                let apk = exame.apk();
                let (mut linhas, principal) = self.linhas_do_apk(exame, para.as_deref());
                if principal.is_some() {
                    linhas.extend(apk.avisos.iter().map(|a| (Tom::Atencao, frase(a))));
                }
                Folha {
                    titulo: aberta.assunto.nome(),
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
        // Remover não tem o que esperar, e não para no meio.
        let da_para_desistir = !matches!(aberta.assunto, Assunto::Remocao { .. })
            && self
                .trabalho
                .as_ref()
                .is_some_and(|t| t.muda && !t.desistencia.cancelado());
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

impl Assunto {
    fn pacote(&self) -> &str {
        match self {
            Assunto::Apk { exame, .. } => &exame.apk().pacote,
            Assunto::Volta { app, .. } | Assunto::Remocao { app } => &app.app.pacote,
        }
    }

    /// O nome do app, para aparecer sozinho.
    fn nome(&self) -> String {
        match self {
            Assunto::Apk { exame, .. } => nome_ou_pacote(&exame.apk().rotulo, &exame.apk().pacote),
            Assunto::Volta { app, .. } | Assunto::Remocao { app } => nome_sozinho(app),
        }
    }

    fn fazendo(&self) -> String {
        let verbo = match self {
            Assunto::Apk { exame, .. } if exame.situacao == Situacao::Novo => "Instalando",
            Assunto::Apk { .. } => "Atualizando",
            Assunto::Volta { .. } => "Voltando",
            Assunto::Remocao { .. } => "Removendo",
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
        nome: nome_sozinho(registro),
        descricao: format!(
            "Versão {}{}",
            versao(registro),
            if app.aberto { ", aberto" } else { "" }
        ),
        novidade: None,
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
