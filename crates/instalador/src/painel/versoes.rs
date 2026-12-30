// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As versões novas na janela: ligar um app a um endereço do GitHub, procurar, baixar e atualizar, e o mesmo
//! com o próprio APK Runtime (ADR 0049).
//!
//! **A janela só baixa a pedido.** Sozinha, ela procura uma vez por dia, e o que acha vira um botão na lista.

use std::sync::MutexGuard;

use host::painel::{Acao, Botao, Campo, Comando, Folha, Novidade, Tom};
use instalacao::Registro;
use instalacao::de_fora::{citado, termo};

use super::{
    Assunto, Dito, Estado, Motor, Painel, Tipo, TipoDeAviso, a_salvo, botao, com_ponto, frase,
    nome, porque, versao,
};
use crate::origem::runtime::{Como, Consertado};
use crate::origem::{Cancelamento, Origem, Passo, Procurada, recusada, runtime, sem_arquivo};
use crate::{Feito, Instalado, Resultado};

/// O que se sabe do próprio APK Runtime.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DoRuntime {
    /// O número da versão em vigor.
    pub numero: Option<String>,
    /// Se ele sabe conferir uma versão nova.
    pub sabe_atualizar: bool,
    /// A que a última procura achou.
    pub versao_nova: Option<String>,
    /// A que a pessoa tinha escolhido, e que um conserto trocou por outra, se dá para a pôr de volta.
    pub escolhida: Option<String>,
}

const DO_RUNTIME: &str = "do APK Runtime";
const LIGAR: &str = "Ligar a um endereço do GitHub…";
const DESLIGAR: &str = "Desligar do endereço do GitHub…";
const EXEMPLO: &str = "github.com/dono/repositorio/releases/tag/v1.0";
const SEM_CHAVE: &str = "Esta versão do APK Runtime ainda não sabe conferir uma versão nova.";

impl<M: Motor> Painel<M> {
    pub(super) fn pedir_ligacao(&self, mut estado: MutexGuard<Estado>, pacote: &str) -> bool {
        let Some(app) = estado.registro(pacote).cloned() else {
            return false;
        };
        estado.aviso = None;
        estado.abrir(Assunto::Endereco { app });
        true
    }

    pub(super) fn pedir_desligamento(&self, mut estado: MutexGuard<Estado>, pacote: &str) -> bool {
        let ligado = estado.instalado(pacote);
        let ligado = ligado.and_then(|i| Some((i.registro.clone(), i.ligacao.clone()?)));
        let Some((app, ligacao)) = ligado else {
            return false;
        };
        let origem = ligacao.map(|ligacao| ligacao.origem);
        estado.aviso = None;
        estado.abrir(Assunto::Desligamento { app, origem });
        true
    }

    /// Confere o endereço no GitHub e mostra o que entendeu dele, para a pessoa confirmar.
    pub(super) fn entender(&self, estado: MutexGuard<Estado>, endereco: String) -> bool {
        let Some(Assunto::Endereco { app }) = estado.folha.as_ref().map(|f| f.assunto.clone())
        else {
            return false;
        };
        let texto = "Conferindo o endereço no GitHub…".to_owned();
        self.comecar(estado, texto, Tipo::Cancelavel, move |painel, desistir| {
            let origem = painel.0.motor.entender(&endereco, desistir);
            let origem = origem.map_err(|e| frase(&e))?;
            painel.estado().abrir(Assunto::Ligacao { app, origem });
            Ok(None)
        });
        true
    }

    pub(super) fn procurar(&self, estado: MutexGuard<Estado>, pacote: String) {
        let de_quem = format!("de {}", estado.nome_de(&pacote));
        let texto = format!("Procurando uma versão nova {de_quem}…");
        self.comecar(estado, texto, Tipo::Cancelavel, move |painel, desistir| {
            let achada = painel.0.motor.procurar(&pacote, desistir);
            let achada = achada.map_err(|e| nao_procurada(&de_quem, &e))?;
            Ok(Some(match achada {
                Procurada::Nova(nova) => (saiu(&nova, &de_quem), TipoDeAviso::Recado),
                outra => painel.sem_versao_nova(&pacote, outra),
            }))
        });
    }

    /// Por que não há uma versão nova do app para baixar.
    fn sem_versao_nova<N>(&self, pacote: &str, achada: Procurada<N>) -> Dito {
        let estado = self.estado();
        let app = estado.nome_de(pacote);
        let de_quem = format!("de {app}");
        match achada {
            Procurada::Recusada { versao, motivo } => (
                frase(&recusada(&versao, &de_quem, &motivo)),
                TipoDeAviso::Falha,
            ),
            Procurada::SemArquivo { versao } => {
                (frase(&sem_arquivo(&versao, &de_quem)), TipoDeAviso::Recado)
            }
            Procurada::Nova(_) | Procurada::Nenhuma => {
                let instalada = estado.registro(pacote).map(versao).unwrap_or_default();
                let texto =
                    format!("Não há versão mais nova de {app} que a instalada, {instalada}.");
                (texto, TipoDeAviso::Feito)
            }
        }
    }

    /// Baixa a versão nova e a mostra como a um APK escolhido. A atualização vem depois, se a pessoa
    /// confirmar.
    pub(super) fn baixar(&self, estado: MutexGuard<Estado>, pacote: String) {
        let app = estado.nome_de(&pacote);
        let texto = format!("Procurando a versão nova de {app}…");
        self.comecar(estado, texto, Tipo::Cancelavel, move |painel, desistir| {
            let andar = &mut |passo| match passo {
                Passo::Procurando => {}
                Passo::Baixando {
                    versao,
                    recebidos,
                    total,
                } => {
                    let texto = format!("Baixando a versão {} de {app}…", termo(&versao));
                    let (quanto, fracao) = quanto(recebidos, total);
                    painel.andar_o_trabalho(desistir, texto, Some(quanto), Some(fracao));
                }
                Passo::Conferindo => {
                    painel.andar_o_trabalho(desistir, "Conferindo o APK…".into(), None, None);
                }
            };
            let baixado = painel.0.motor.baixar(&pacote, desistir, andar);
            let baixado = baixado.map_err(|e| format!("A versão nova de {app} não entrou: {e}"))?;
            let (exame, origem) = match baixado {
                Procurada::Nova(baixado) => baixado,
                outra => return Ok(Some(painel.sem_versao_nova(&pacote, outra))),
            };
            painel.mostrar_o_apk(exame, Some(pacote), Some(repositorio(&origem)), desistir);
            Ok(None)
        });
    }

    pub(super) fn procurar_o_runtime(&self, estado: MutexGuard<Estado>) {
        let texto = format!("Procurando uma versão nova {DO_RUNTIME}…");
        self.comecar(estado, texto, Tipo::Cancelavel, move |painel, desistir| {
            let achada = painel.0.motor.procurar_o_runtime(desistir);
            let achada = achada.map_err(|e| nao_procurada(DO_RUNTIME, &e))?;
            let do_runtime = painel.0.motor.do_runtime();
            Ok(Some(match (achada, &do_runtime.escolhida) {
                (Procurada::Nova(nova), _) => (do_runtime.anuncio(&nova), TipoDeAviso::Recado),
                (Procurada::Nenhuma, Some(escolhida)) => {
                    (pode_voltar(escolhida), TipoDeAviso::Recado)
                }
                (outra, _) => painel.sem_runtime_novo(outra),
            }))
        });
    }

    /// Por que não há uma versão nova do APK Runtime para baixar.
    fn sem_runtime_novo<N>(&self, achada: Procurada<N>) -> Dito {
        match achada {
            Procurada::Recusada { versao, motivo } => (
                frase(&runtime::recusada(&versao, &motivo)),
                TipoDeAviso::Falha,
            ),
            Procurada::SemArquivo { versao } => (
                frase(&sem_arquivo(&versao, DO_RUNTIME)),
                TipoDeAviso::Recado,
            ),
            Procurada::Nova(_) | Procurada::Nenhuma => {
                let numero = self.0.motor.do_runtime().numero.unwrap_or_default();
                let texto = format!("O APK Runtime já está na versão mais nova, {numero}.");
                (texto, TipoDeAviso::Feito)
            }
        }
    }

    pub(super) fn atualizar_o_runtime(&self, estado: MutexGuard<Estado>) {
        let antes = estado.do_runtime.numero.clone();
        let texto = format!("Procurando a versão nova {DO_RUNTIME}…");
        self.comecar(estado, texto, Tipo::Cancelavel, move |painel, desistir| {
            let andar = &mut |passo| painel.andar_o_runtime(desistir, passo);
            let entrou = painel.0.motor.atualizar_o_runtime(desistir, andar);
            let entrou = entrou.map_err(|e| format!("O APK Runtime não foi atualizado: {e}"))?;
            Ok(Some(match entrou {
                Procurada::Nova(entrou) => runtime_no_lugar(entrou, antes.as_deref()),
                outra => painel.sem_runtime_novo(outra),
            }))
        });
    }

    pub(super) fn consertar_o_runtime(&self, estado: MutexGuard<Estado>) {
        let antes = estado.do_runtime.numero.clone();
        let texto = format!("Conferindo os arquivos {DO_RUNTIME}…");
        self.comecar(estado, texto, Tipo::Cancelavel, move |painel, desistir| {
            let andar = &mut |passo| painel.andar_o_runtime(desistir, passo);
            let feito = painel.0.motor.consertar_o_runtime(desistir, andar);
            let feito = feito.map_err(|e| {
                format!("Arquivos {DO_RUNTIME} mudaram, e ele não foi consertado: {e}")
            })?;
            Ok(Some(match feito {
                Some(consertado) => runtime_consertado(consertado, antes.as_deref()),
                None => {
                    let texto = "O APK Runtime está inteiro, como foi instalado.";
                    (texto.into(), TipoDeAviso::Feito)
                }
            }))
        });
    }

    pub(super) fn repor_o_runtime(&self, estado: MutexGuard<Estado>) {
        let escolhida = estado.do_runtime.escolhida.clone().unwrap_or_default();
        let texto = format!("Pondo de volta a versão {escolhida} {DO_RUNTIME}…");
        self.comecar(estado, texto, Tipo::Cancelavel, move |painel, desistir| {
            let andar = &mut |passo| painel.andar_o_runtime(desistir, passo);
            let reposta = painel.0.motor.repor_o_runtime(desistir, andar);
            let reposta = reposta
                .map_err(|e| format!("A versão {escolhida} {DO_RUNTIME} não voltou: {e}"))?;
            Ok(Some(match reposta {
                Some(Feito { feito, ressalva }) => com_a_ressalva(
                    format!("APK Runtime de volta à versão {feito}, a que você usava. {SEGUEM}"),
                    ressalva,
                ),
                None => {
                    let numero = painel.0.motor.do_runtime().numero.unwrap_or_default();
                    let texto = format!(
                        "Outro comando já trocou o APK Runtime: ele está na versão {numero}."
                    );
                    (texto, TipoDeAviso::Recado)
                }
            }))
        });
    }

    fn andar_o_runtime(&self, desistir: &Cancelamento, passo: runtime::Passo) {
        match passo {
            runtime::Passo::Procurando => {}
            runtime::Passo::Baixando {
                versao,
                recebidos,
                total,
            } => {
                let texto = format!("Baixando a versão {versao} {DO_RUNTIME}…");
                let (quanto, fracao) = quanto(recebidos, total);
                self.andar_o_trabalho(desistir, texto, Some(quanto), Some(fracao));
            }
            runtime::Passo::Instalando(_, fracao) => {
                let texto = "Instalando o APK Runtime…".to_owned();
                self.andar_o_trabalho(desistir, texto, None, Some(fracao));
            }
        }
    }

    /// Procura sozinha, sem dizer nada: o que acha aparece na lista. Sem rede, fica para o dia seguinte, e a
    /// pessoa que pede a procura vê o motivo.
    pub(super) fn procurar_as_do_dia(&self) {
        if std::mem::replace(&mut self.estado().procurando, true) {
            return;
        }
        let procurou = a_salvo(|| Ok(self.0.motor.procurar_as_do_dia()));
        self.estado().procurando = false;
        if procurou == Ok(true) {
            self.ler_a_lista();
            self.avisar();
        }
    }

    /// Liga o app e procura a primeira vez: a pessoa acabou de dizer que quer saber. Com o endereço guardado, a
    /// folha fecha, e o Cancelar que fica é o da procura.
    pub(super) fn ligar(
        &self,
        app: &Registro,
        origem: &Origem,
        desistir: &Cancelamento,
    ) -> Resultado<Dito> {
        let (motor, pacote) = (&self.0.motor, &app.app.pacote);
        let app = nome(app);
        motor
            .ligar(pacote, origem.clone(), desistir)
            .map_err(|e| porque(&app, "não foi ligado", e))?;
        let ligado = format!("{app} ligado a {}.", repositorio(origem));
        let de_quem = format!("de {app}");
        let mut estado = self.estado();
        estado.folha = None;
        if let Some(trabalho) = &mut estado.trabalho {
            trabalho.tipo = Tipo::Cancelavel;
            let texto = format!("{app} ligado. Procurando uma versão nova…");
            trabalho.andou(texto, None, None);
        }
        drop(estado);
        self.avisar();
        Ok(match motor.procurar(pacote, desistir) {
            Ok(Procurada::Nova(nova)) => (
                format!("{ligado} {}", saiu(&nova, &de_quem)),
                TipoDeAviso::Recado,
            ),
            Err(motivo) if !desistir.cancelado() => (
                format!("{ligado} {}", nao_procurada(&de_quem, &motivo)),
                TipoDeAviso::Falha,
            ),
            Ok(outra @ (Procurada::Recusada { .. } | Procurada::SemArquivo { .. })) => {
                let (texto, tipo) = self.sem_versao_nova(pacote, outra);
                (format!("{ligado} {texto}"), tipo)
            }
            _ => (ligado, TipoDeAviso::Feito),
        })
    }

    pub(super) fn desligar(&self, app: &Registro, desistir: &Cancelamento) -> Resultado<Dito> {
        let desligado = self.0.motor.desligar(&app.app.pacote, desistir);
        let app = nome(app);
        desligado.map_err(|e| porque(&app, "não foi desligado", e))?;
        let texto = format!("{app} desligado do endereço de versões.");
        Ok((texto, TipoDeAviso::Feito))
    }
}

impl DoRuntime {
    /// Se a versão que se achou é a mesma em uso, que não está mais como foi instalada.
    fn mudou(&self, nova: &str) -> bool {
        self.numero.as_deref() == Some(nova)
    }

    fn anuncio(&self, nova: &str) -> String {
        if self.mudou(nova) {
            format!("Arquivos {DO_RUNTIME} mudaram depois de instalados. Ele precisa ser refeito.")
        } else {
            saiu(nova, DO_RUNTIME)
        }
    }
}

const SEGUEM: &str = "Os apps abertos e esta janela seguem com a de antes até fechar.";

/// O que dizer da versão do APK Runtime que entrou no lugar da de antes.
fn runtime_no_lugar(entrou: Feito<String>, antes: Option<&str>) -> Dito {
    let Feito { feito, ressalva } = entrou;
    let texto = match antes {
        Some(antes) if antes == feito => na_mesma(&feito),
        _ => format!("APK Runtime atualizado para a versão {feito}. {SEGUEM}"),
    };
    com_a_ressalva(texto, ressalva)
}

fn na_mesma(numero: &str) -> String {
    format!("APK Runtime consertado, na mesma versão, {numero}.")
}

fn pode_voltar(escolhida: &str) -> String {
    format!("A versão {escolhida} {DO_RUNTIME}, a que você usava, pode voltar.")
}

/// O que dizer depois de um conserto: também quando a versão é outra, a pessoa pediu um conserto.
fn runtime_consertado(consertado: Consertado, antes: Option<&str>) -> Dito {
    let Feito { feito, ressalva } = consertado.entrou;
    let antes = antes.unwrap_or("de antes");
    let com = format!("APK Runtime consertado com a versão {feito}");
    let voltar = consertado.escolhida.map(|escolhida| {
        format!(
            "Para voltar à {escolhida}, abra o app do DMG dela, ou espere esta janela a achar no GitHub."
        )
    });
    let depois = voltar
        .clone()
        .unwrap_or_else(|| "Procure a versão nova quando puder.".into());
    let texto = match consertado.como {
        Como::NaMesma => na_mesma(&feito),
        Como::ComUmaNova => {
            let voltar = voltar.map(|v| format!("{v} ")).unwrap_or_default();
            format!("{com}, mais nova que a {antes}. {voltar}{SEGUEM}")
        }
        Como::ComAEscolhida => format!("{com}, a que você usava antes. {SEGUEM}"),
        Como::ComADeQueVoltou => format!(
            "{com}, a de que você tinha voltado: a {antes} não pôde ser refeita. {depois} {SEGUEM}"
        ),
        Como::ComUmaVelha { porque } => format!(
            "{com}, que veio com este app e é mais velha que a {antes}, porque {} {depois} {SEGUEM}",
            com_ponto(porque)
        ),
    };
    com_a_ressalva(texto, ressalva)
}

fn com_a_ressalva(texto: String, ressalva: Option<String>) -> Dito {
    match ressalva {
        None => (texto, TipoDeAviso::Feito),
        Some(ressalva) => {
            let texto = com_ponto(format!("{texto} Mas {ressalva}"));
            (texto, TipoDeAviso::Falha)
        }
    }
}

impl Estado {
    /// A versão nova do APK Runtime, acima da lista. Sem uma, a que a pessoa usava e um conserto trocou: um conserto
    /// de segurança não espera a pessoa voltar de versão antes. O menu oferece a que ela usava nos dois casos.
    pub(super) fn novidade(&self, livre: bool) -> Option<Novidade> {
        let Some(nova) = &self.do_runtime.versao_nova else {
            return Some(Novidade {
                texto: pode_voltar(self.do_runtime.escolhida.as_ref()?),
                botao: self.voltar_a_escolhida(livre)?,
            });
        };
        Some(Novidade {
            texto: self.do_runtime.anuncio(nova),
            botao: Botao {
                ligado: livre,
                ..if self.do_runtime.mudou(nova) {
                    botao("Consertar", Comando::Fazer(Acao::ConsertarRuntime))
                } else {
                    botao("Atualizar", Comando::Fazer(Acao::AtualizarRuntime))
                }
            },
        })
    }

    pub(super) fn voltar_a_escolhida(&self, livre: bool) -> Option<Botao> {
        let escolhida = self.do_runtime.escolhida.as_ref()?;
        Some(Botao {
            ligado: livre,
            ..botao(
                &format!("Voltar à {escolhida}"),
                Comando::Fazer(Acao::ReporRuntime),
            )
        })
    }

    pub(super) fn procurar_no_menu(&self, livre: bool) -> Botao {
        let sabe = self.do_runtime.sabe_atualizar;
        Botao {
            ligado: livre && sabe,
            motivo: (!sabe).then(|| SEM_CHAVE.into()),
            ..botao(
                "Procurar versão nova do APK Runtime",
                Comando::Fazer(Acao::ProcurarRuntime),
            )
        }
    }
}

/// Os botões das versões na linha de um app: o que baixa a nova, e os do menu.
pub(super) struct DaLinha {
    pub baixar: Option<Botao>,
    pub procurar: Option<Botao>,
    pub ligar: Botao,
}

pub(super) fn da_linha(app: &Instalado) -> DaLinha {
    let pacote = &app.registro.app.pacote;
    let fazer =
        |texto: &str, acao: fn(String) -> Acao| botao(texto, Comando::Fazer(acao(pacote.clone())));
    let Some(ligacao) = &app.ligacao else {
        return DaLinha {
            baixar: None,
            procurar: None,
            ligar: fazer(LIGAR, Acao::PedirLigacao),
        };
    };
    let nova = ligacao.as_ref().ok().and_then(|l| l.versao_nova.as_ref());
    let baixar = nova.map(|v| fazer(&format!("Baixar a versão {}", termo(v)), Acao::Baixar));
    DaLinha {
        procurar: baixar
            .is_none()
            .then(|| fazer("Procurar versão nova", Acao::Procurar)),
        baixar,
        ligar: fazer(DESLIGAR, Acao::PedirDesligamento),
    }
}

/// A folha que pede o endereço, sem os botões.
pub(super) fn folha_do_endereco(app: &str) -> Folha {
    Folha {
        titulo: format!("De onde vêm as versões novas de {app}?"),
        icone: None,
        linhas: vec![(
            Tom::Comum,
            "Abra no GitHub uma versão deste app, a que tem o APK, e cole aqui o endereço dela."
                .into(),
        )],
        campo: Some(Campo {
            nome: "Endereço da versão".into(),
            exemplo: EXEMPLO.into(),
        }),
        detalhes: Vec::new(),
        botoes: Vec::new(),
    }
}

/// O que se entendeu do endereço, sem os botões.
pub(super) fn folha_da_ligacao(app: &str, origem: &Origem) -> Folha {
    let mut linhas = o_que_e(origem);
    linhas.push(
        "Com esta janela aberta, o APK Runtime procura uma versão nova uma vez por dia. Ele só baixa quando \
         você pedir."
            .into(),
    );
    linhas.push("Só entra uma versão assinada com a chave do app instalado.".into());
    Folha {
        titulo: format!("Ligar {app} a este endereço?"),
        icone: None,
        linhas: linhas.into_iter().map(|l| (Tom::Comum, l)).collect(),
        campo: None,
        detalhes: Vec::new(),
        botoes: Vec::new(),
    }
}

pub(super) fn folha_do_desligamento(app: &str, origem: &Resultado<Origem>) -> Folha {
    let mut linhas = match origem {
        Ok(origem) => o_que_e(origem)
            .into_iter()
            .map(|l| (Tom::Comum, l))
            .collect(),
        Err(motivo) => vec![(
            Tom::Atencao,
            com_ponto(format!("O endereço guardado não foi lido: {motivo}")),
        )],
    };
    let fim =
        "O app e os dados dele não mudam. O APK Runtime deixa de procurar versões novas dele.";
    linhas.push((Tom::Comum, fim.into()));
    Folha {
        titulo: format!("Desligar {app} do endereço de versões?"),
        icone: None,
        linhas,
        campo: None,
        detalhes: Vec::new(),
        botoes: Vec::new(),
    }
}

fn o_que_e(origem: &Origem) -> Vec<String> {
    let quais = match origem.comeco.as_str() {
        "" => "As versões do app são as que têm só o número no nome.".into(),
        comeco => format!(
            "As versões do app são as que começam com {}.",
            citado(comeco)
        ),
    };
    let arquivo = citado(&origem.arquivo);
    let arquivo = if origem.arquivo.contains("{versao}") {
        format!("O arquivo é {arquivo}, com o número no lugar de {{versao}}.")
    } else {
        format!("O arquivo é {arquivo}.")
    };
    vec![
        format!("As versões saem em {}.", repositorio(origem)),
        quais,
        arquivo,
    ]
}

fn repositorio(origem: &Origem) -> String {
    termo(&format!(
        "github.com/{}/{}",
        origem.dono, origem.repositorio
    ))
}

/// `de_quem` é o app, com o "de" antes.
fn saiu(nova: &str, de_quem: &str) -> String {
    format!("Saiu a versão {} {de_quem}.", termo(nova))
}

fn nao_procurada(de_quem: &str, motivo: &str) -> String {
    com_ponto(format!(
        "A versão nova {de_quem} não foi procurada: {motivo}"
    ))
}

/// Quanto já veio, em palavras e de 0 a 1.
fn quanto(recebidos: u64, total: u64) -> (String, f64) {
    let megas = |bytes: u64| format!("{:.1}", bytes as f64 / 1e6).replace('.', ",");
    (
        format!("{} de {} MB", megas(recebidos), megas(total)),
        recebidos as f64 / total as f64,
    )
}
