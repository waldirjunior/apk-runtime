// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A versão nova do próprio APK Runtime (ADR 0049, DI.8): a mesma procura da origem de um app, no
//! repositório do projeto, e um download que só vale com a lista de arquivos assinada.
//!
//! **Quem manda é a assinatura e o número.** A lista é conferida com as chaves do Runtime mais novo deste
//! computador, e o número dela tem de passar do de todos os que já estão nele. A procura desce até a versão
//! mais nova que uma dessas chaves assinou, e só ela é anunciada: quem tomar o repositório não consegue pôr
//! uma dele no lugar, e quem pulou uma troca de chave passa primeiro pela versão que a trouxe (ADR 0045).

use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{ErrorKind, Seek, Write};
use std::path::Path;
use std::time::Duration;

use instalacao::json::{self, Valor};
use instalacao::runtime::conferir;
use sha2::{Digest, Sha256};

use super::{
    Cancelamento, Falha, GitHub, Numero, Procurada, Rede, UM_DIA, agora, arquivo_temporario,
    malformada, respondeu_com,
};
use crate::runtimes::estado::Estado;
use crate::runtimes::leitura::Leitura;
use crate::runtimes::lista::{
    self, ChavePublica, Fonte, Lista, MAIOR_LISTA, Parte, eh_numero, sistema,
};
use crate::runtimes::{self, Para, Runtimes, numero_do};
use crate::{Feito, Resultado};

/// O repositório do projeto, e o começo das tags das versões dele.
pub(crate) const PROJETO: &str = "https://github.com/waldirjunior/apk-runtime";
const COMECO: &str = "v";

/// Quantas versões, da mais nova para baixo, uma procura confere. Quem publica conta com isto: a versão que
/// troca uma chave tem de estar entre estas para quem ainda não passou por ela (ADR 0045).
const VERSOES_DO_RUNTIME: usize = 20;
/// Quantas partes, de cem versões cada uma, se leem da lista delas.
const PARTES_DA_LISTA: usize = 3;

/// O arquivo do Runtime com as chaves públicas que assinam as versões seguintes.
pub const CHAVES: &str = "chaves-das-versoes";
/// O que ficou da última procura, na pasta dos Runtimes.
pub(crate) const PROCURA: &str = "procura.json";
const FORMATO: &str = "apk-runtime procura 1";

const PRAZO_DA_LISTA: Duration = Duration::from_secs(60);
const PRAZO_DO_RUNTIME: Duration = Duration::from_secs(4 * 60 * 60);
const CABECALHOS: [(&str, &str); 1] = [("Accept", "application/octet-stream")];

/// O dono e o nome do repositório do projeto.
fn do_projeto() -> (&'static str, &'static str) {
    let caminho = PROJETO.strip_prefix("https://github.com/");
    let partes = caminho.and_then(|c| c.split_once('/'));
    partes.expect("o endereço do projeto diz o dono e o repositório")
}

/// O nome do arquivo publicado com a lista de uma versão.
pub fn arquivo_da_lista(numero: &str) -> String {
    format!("APK-Runtime-{numero}-{}.lista", sistema())
}

/// O nome do arquivo publicado com uma das partes.
pub fn arquivo_da_parte(numero: &str, parte: &str) -> String {
    format!("APK-Runtime-{numero}-{}-{parte}.parte", sistema())
}

/// Se o programa traz a versão que a pessoa tinha escolhido, sem lhe faltar um arquivo essencial.
fn traz(do_programa: &Path, escolhida: &Option<String>) -> bool {
    escolhida.is_some() && numero_do(do_programa) == *escolhida && conferir(do_programa).is_ok()
}

/// A página do projeto, como se mostra a uma pessoa.
fn pagina() -> &'static str {
    PROJETO.trim_start_matches("https://")
}

/// O que dizer a quem tem uma versão nova que este Runtime não aceita: só baixar de novo resolve.
pub fn recusada(versao: &str, motivo: &str) -> String {
    let pagina = pagina();
    format!(
        "saiu a versão {versao} do APK Runtime, e este não a aceita: {motivo}. Para usá-la, baixe o APK \
         Runtime de novo em {pagina}"
    )
}

/// Se o primeiro número passa do segundo.
pub fn e_mais_nova(numero: &str, outro: &str) -> bool {
    Numero::ler(numero) > Numero::ler(outro)
}

/// Em que ponto está a atualização.
#[derive(Clone, Debug, PartialEq)]
pub enum Passo {
    Procurando,
    /// Vem de novo a cada centésimo do arquivo.
    Baixando {
        versao: String,
        recebidos: u64,
        total: u64,
    },
    /// Quanto já foi, de 0 a 1.
    Instalando(runtimes::Passo, f64),
}

/// O nome e o endereço de cada arquivo publicado com uma versão.
type Anexos = Vec<(String, String)>;

/// As versões publicadas, pelo número, da mais nova para a mais velha.
struct Publicadas {
    versoes: Vec<(String, Anexos)>,
    /// Se há outras que não foram lidas.
    ha_outras: bool,
}

/// Uma versão publicada do Runtime que este computador aceita, com a lista de arquivos já conferida.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publicada {
    pub lista: Lista,
    anexos: Anexos,
}

/// O que há de melhor que o Runtime em vigor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Melhor {
    Publicada(Publicada),
    /// Já está no computador, com este nome: basta voltar a ela.
    Guardada {
        nome: String,
        numero: String,
    },
}

impl Melhor {
    pub fn numero(&self) -> &str {
        match self {
            Melhor::Publicada(publicada) => &publicada.lista.numero,
            Melhor::Guardada { numero, .. } => numero,
        }
    }
}

/// O que um conserto pôs em vigor, pelo número.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consertado {
    pub entrou: Feito<String>,
    pub como: Como,
    /// A versão que a pessoa tinha escolhido, se não foi ela que entrou.
    pub escolhida: Option<String>,
}

/// O que a versão que entrou num conserto é da que estava estragada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Como {
    NaMesma,
    ComUmaNova,
    /// A que a pessoa tinha escolhido, e que outro conserto tinha trocado.
    ComAEscolhida,
    /// A de que a pessoa tinha voltado, porque a em vigor não pôde ser refeita.
    ComADeQueVoltou,
    ComUmaVelha {
        porque: String,
    },
}

/// Para quem é uma procura.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quem {
    /// A janela, que não lê os Runtimes nem anuncia a versão de que a pessoa voltou.
    Janela,
    Pessoa,
    /// Para refazer a em vigor: a mesma versão vem antes das outras, mesmo se uma maior já entrou. Se ela saiu do ar,
    /// a que a pessoa tinha escolhido.
    Conserto,
    /// Para pôr de volta a que a pessoa tinha escolhido, e só ela.
    Reposicao,
}

/// O que se guarda da procura.
#[derive(Debug, Default)]
struct Procura {
    /// Em segundos desde 1970, com ou sem resposta.
    em: Option<i64>,
    achada: Option<String>,
    /// A achada é a mesma que está em vigor, e a procura viu que arquivos dela mudaram.
    mudou: bool,
    /// A versão que a pessoa tinha escolhido, se a procura viu que ela pode ser baixada de novo.
    escolhida: Option<String>,
}

impl Procura {
    /// O arquivo que não se lê conta como nenhum: a procura seguinte o refaz.
    fn ler(arquivo: &Path) -> Procura {
        let texto = fs::read_to_string(arquivo).unwrap_or_default();
        let Ok(lida) = json::valor(&texto) else {
            return Procura::default();
        };
        let numero = |campo: &str| {
            let numero = lida.campo(campo).and_then(Valor::como_texto);
            numero.filter(|n| eh_numero(n)).map(str::to_owned)
        };
        Procura {
            em: lida.campo("em").and_then(Valor::como_inteiro),
            achada: numero("achada"),
            escolhida: numero("escolhida"),
            mudou: lida.campo("mudou") == Some(&Valor::Logico(true)),
        }
    }

    fn escrever(&self) -> String {
        let numero = |campo: &str, n: &Option<String>| {
            let n = n.as_ref()?;
            Some(format!("\"{campo}\": \"{n}\""))
        };
        let campos = [
            Some(format!("\"formato\": \"{FORMATO}\"")),
            self.em.map(|em| format!("\"em\": {em}")),
            numero("achada", &self.achada),
            numero("escolhida", &self.escolhida),
            self.mudou.then(|| "\"mudou\": true".to_owned()),
        ];
        let campos: Vec<String> = campos.into_iter().flatten().collect();
        format!("{{{}}}\n", campos.join(", "))
    }

    /// Se já passou um dia da última. Uma data no futuro é de quando o relógio estava errado.
    fn na_hora(&self, agora: i64) -> bool {
        self.em
            .is_none_or(|em| !(em..em.saturating_add(UM_DIA)).contains(&agora))
    }
}

impl<R: Rede> GitHub<R> {
    /// A versão mais nova destas que `serve` e cuja lista uma das chaves assinou. Por que uma delas não serve só é
    /// dito se nenhuma serve: um erro na lista de uma não esconde as de baixo. O erro vem antes dos outros motivos,
    /// porque pode passar: na procura seguinte, a mesma lista pode dizer que a versão serve. Se não passa, o que
    /// resta é baixar de novo, e isso é dito com ele.
    fn a_que_serve(
        &self,
        publicadas: &Publicadas,
        serve: &dyn Fn(&str) -> Result<bool, Falha>,
        chaves: &[ChavePublica],
        cancelamento: &Cancelamento,
    ) -> Result<Procurada<Publicada>, Falha> {
        let mut ha_outras = publicadas.ha_outras;
        let (mut sem_ela, mut erro) = (Vec::new(), None);
        for (i, (versao, anexos)) in publicadas.versoes.iter().enumerate() {
            if !serve(versao)? {
                continue;
            }
            if sem_ela.len() == VERSOES_DO_RUNTIME {
                ha_outras = true;
                break;
            }
            let versao = versao.clone();
            // A lista é a última a ser enviada.
            let Some(da_lista) = endereco(anexos, &arquivo_da_lista(&versao)) else {
                sem_ela.push(Procurada::SemArquivo { versao });
                continue;
            };
            sem_ela.push(match self.lista(da_lista, &versao, chaves, cancelamento) {
                Ok(Ok(lista)) => {
                    let anexos = publicadas.versoes[i].1.clone();
                    return Ok(Procurada::Nova(Publicada { lista, anexos }));
                }
                Ok(Err(motivo)) => Procurada::Recusada { versao, motivo },
                Err(Falha::Outra(motivo)) => {
                    erro.get_or_insert(format!(
                        "a lista de arquivos da versão {versao} não veio: {motivo}"
                    ));
                    Procurada::SemArquivo { versao }
                }
                Err(outra) => return Err(outra.depois_de_responder()),
            });
        }
        let recusada = |achada: &Procurada<_>| matches!(achada, Procurada::Recusada { .. });
        if let Some(erro) = erro {
            let porque = match sem_ela.into_iter().find(recusada) {
                Some(Procurada::Recusada { versao, motivo }) => {
                    format!(": a versão {versao} já saiu, e este não a aceita, porque {motivo}")
                }
                _ => String::new(),
            };
            let pagina = pagina();
            return Err(Falha::Outra(format!(
                "{erro}. Se tentar de novo não resolver, baixe o APK Runtime de novo em {pagina}{porque}"
            )));
        }
        // Se ficaram outras por ver, a que este Runtime aceita está abaixo, e só baixar de novo resolve.
        let qual = match sem_ela.iter().position(recusada) {
            Some(qual) if ha_outras => qual,
            _ => 0,
        };
        Ok(match sem_ela.into_iter().nth(qual) {
            None => Procurada::Nenhuma,
            Some(Procurada::SemArquivo { versao }) if ha_outras => Procurada::Recusada {
                versao,
                motivo: "as versões mais novas não têm o arquivo que diz o que há nelas".into(),
            },
            Some(achada) => achada,
        })
    }

    /// As versões publicadas do Runtime, sem as prévias, da mais nova para a mais velha, com os arquivos de cada
    /// uma. São poucos os pedidos que o GitHub aceita por hora, e um traz cem versões.
    fn publicadas(&self, cancelamento: &Cancelamento) -> Result<Publicadas, Falha> {
        let mut versoes = Vec::new();
        let mut ha_outras = true;
        for parte in 1..=PARTES_DA_LISTA {
            let caminho = format!("releases?per_page=100&page={parte}");
            let lidas = self.parte_da_api(do_projeto(), &caminho, cancelamento);
            let lidas = lidas.map_err(|falha| match parte {
                1 => falha,
                _ => falha.depois_de_responder(),
            })?;
            let (lidas, outra) = lidas.ok_or_else(|| {
                Falha::SemGitHub("o repositório do APK Runtime não está mais no GitHub".into())
            })?;
            let lidas = lidas.como_lista();
            let lidas = lidas.ok_or_else(|| malformada("não é uma lista"))?;
            versoes.extend(lidas.iter().filter_map(publicada));
            ha_outras = outra;
            if !ha_outras {
                break;
            }
        }
        if ha_outras && versoes.is_empty() {
            let pagina = pagina();
            return Err(Falha::Outra(format!(
                "as versões mais novas do APK Runtime no GitHub são todas prévias, e as outras não foram \
                 lidas: para ter a mais nova, baixe o APK Runtime de novo em {pagina}"
            )));
        }
        versoes.sort_by(|(a, _), (b, _)| Numero::ler(b).cmp(&Numero::ler(a)));
        Ok(Publicadas { versoes, ha_outras })
    }

    /// A lista de arquivos da versão, ou por que ela não serve.
    fn lista(
        &self,
        endereco: String,
        versao: &str,
        chaves: &[ChavePublica],
        cancelamento: &Cancelamento,
    ) -> Result<Resultado<Lista>, Falha> {
        let mut assinada = Vec::new();
        let como = (&CABECALHOS[..], PRAZO_DA_LISTA, MAIOR_LISTA);
        let resposta = self.pedir(endereco, como, cancelamento, &mut |pedaco| {
            assinada.extend_from_slice(pedaco);
            Ok(())
        })?;
        conferir_estado(resposta.estado)?;
        Ok(Lista::conferir(&assinada, chaves).and_then(|lista| {
            // Uma lista verdadeira, de outra versão, no lugar da desta.
            if lista.numero != versao {
                return Err(format!("a lista de arquivos dela é a da {}", lista.numero));
            }
            Ok(lista)
        }))
    }

    /// Uma parte, num arquivo sem nome, conferida com a lista. `andar` recebe quantos bytes chegaram.
    fn parte(
        &self,
        publicada: &Publicada,
        parte: &Parte,
        cancelamento: &Cancelamento,
        andar: &mut dyn FnMut(u64),
    ) -> Result<File, Falha> {
        let numero = &publicada.lista.numero;
        let nome = arquivo_da_parte(numero, &parte.nome);
        let endereco = endereco(&publicada.anexos, &nome)
            .ok_or_else(|| format!("a versão {numero} não tem o arquivo {nome}"))?;
        let mut arquivo = arquivo_temporario()?;
        let (mut resumo, mut recebidos) = (Sha256::new(), 0);
        let como = (&CABECALHOS[..], PRAZO_DO_RUNTIME, parte.tamanho);
        let resposta = self.pedir(endereco, como, cancelamento, &mut |pedaco| {
            arquivo.write_all(pedaco).map_err(|e| {
                if e.kind() == ErrorKind::StorageFull {
                    let megas = parte.tamanho.div_ceil(1_000_000);
                    format!(
                        "falta espaço no disco para baixar {megas} MB: libere espaço e tente de novo"
                    )
                } else {
                    format!("o arquivo temporário: {e}")
                }
            })?;
            resumo.update(pedaco);
            recebidos += pedaco.len() as u64;
            andar(pedaco.len() as u64);
            Ok(())
        })?;
        conferir_estado(resposta.estado)?;
        if recebidos != parte.tamanho || *resumo.finalize() != parte.resumo {
            return Err(Falha::Outra(
                "o download veio errado, e foi apagado: tente de novo".into(),
            ));
        }
        arquivo
            .rewind()
            .map_err(|e| format!("o arquivo temporário: {e}"))?;
        Ok(arquivo)
    }
}

/// O número da versão e os endereços dos arquivos dela, se é uma do Runtime e não é prévia nem rascunho.
fn publicada(lida: &Valor) -> Option<(String, Anexos)> {
    let texto = |de: &Valor, nome: &str| de.campo(nome)?.como_texto().map(str::to_owned);
    let numero = texto(lida, "tag_name")?.strip_prefix(COMECO)?.to_owned();
    let sim = |nome: &str| lida.campo(nome) == Some(&Valor::Logico(true));
    if !eh_numero(&numero) || sim("draft") || sim("prerelease") {
        return None;
    }
    let anexos = lida.campo("assets").and_then(Valor::como_lista);
    let anexos = anexos
        .unwrap_or_default()
        .iter()
        .filter(|anexo| texto(anexo, "state").as_deref() == Some("uploaded"))
        .filter_map(|anexo| Some((texto(anexo, "name")?, texto(anexo, "browser_download_url")?)))
        .collect();
    Some((numero, anexos))
}

fn endereco(anexos: &[(String, String)], nome: &str) -> Option<String> {
    let anexo = anexos.iter().find(|(n, _)| n == nome);
    anexo.map(|(_, endereco)| endereco.clone())
}

fn conferir_estado(estado: u16) -> Resultado<()> {
    match estado {
        200 => Ok(()),
        outro => Err(respondeu_com(outro)),
    }
}

impl Runtimes {
    /// Se este Runtime sabe conferir uma versão nova. Sem chave nenhuma, não há o que procurar.
    pub fn sabe_atualizar(&self) -> bool {
        self.chaves().is_ok()
    }

    /// As chaves em que este computador confia: as que vieram com o Runtime de maior número que já entrou nele.
    /// Voltar de versão, ou um arquivo que se estragou, não traz de volta uma chave que a mais nova tirou.
    fn chaves(&self) -> Resultado<Vec<ChavePublica>> {
        let chaves = lista::chaves(&self.estado().chaves.join("\n"))?;
        if chaves.is_empty() {
            return Err(
                "este APK Runtime ainda não tem a chave que confere as versões novas".into(),
            );
        }
        Ok(chaves)
    }

    /// O número da versão que a última procura achou. O mesmo que o da em vigor quer dizer que a procura viu que
    /// ela não está mais como foi instalada. É o sinal da janela, e não usa a rede nem lê os Runtimes.
    pub fn versao_achada(&self) -> Option<String> {
        let Procura { achada, mudou, .. } = Procura::ler(&self.caminho(PROCURA));
        let achada = achada?;
        let em_vigor = self.numero_em_vigor().as_deref().and_then(Numero::ler);
        let vale = match Numero::ler(&achada).cmp(&em_vigor) {
            Ordering::Greater => true,
            Ordering::Equal => mudou,
            Ordering::Less => false,
        };
        (vale && self.sabe_atualizar()).then_some(achada)
    }

    /// O número da versão que a pessoa tinha escolhido, e que um conserto trocou por outra, se dá para a pôr de volta:
    /// ela é a que veio com o programa, ou a última procura a viu no GitHub. Não usa a rede.
    pub fn que_pode_voltar(&self, do_programa: Option<&Path>) -> Option<String> {
        let escolhida = self.estado().escolhida;
        let veio = do_programa.is_some_and(|p| traz(p, &escolhida));
        let no_ar =
            || Procura::ler(&self.caminho(PROCURA)).escolhida == escolhida && self.sabe_atualizar();
        escolhida.clone().filter(|_| veio || no_ar())
    }

    /// Põe de volta a versão que a pessoa tinha escolhido, a pedido dela: a que veio com o programa, ou a do GitHub,
    /// assinada por uma chave que vale hoje. Nada se ela já voltou. Só ela serve, e em qualquer falha nada muda.
    pub fn repor<R: Rede>(
        &self,
        github: &GitHub<R>,
        do_programa: Option<&Path>,
        cancelamento: &Cancelamento,
        ao_andar: &mut dyn FnMut(Passo),
    ) -> Result<Option<Feito<String>>, Falha> {
        let escolhida = self.estado().escolhida;
        let Some(numero) = escolhida.clone() else {
            return Ok(None);
        };
        if let Some(do_programa) = do_programa.filter(|p| traz(p, &escolhida)) {
            let andar = std::cell::RefCell::new(ao_andar);
            let instalada = self.instalar_a_escolhida(
                do_programa,
                &|| cancelamento.cancelado(),
                &|passo, fracao| (andar.borrow_mut())(Passo::Instalando(passo, fracao)),
            );
            let instalada = cancelamento.ou_parou(instalada)?;
            return Ok(instalada.map(|entrou| Feito {
                feito: numero,
                ressalva: entrou.ressalva,
            }));
        }
        let motivo = match self.atualizar_para(Para::Repor, github, cancelamento, ao_andar)? {
            Procurada::Nova(entrou) => return Ok(Some(entrou)),
            _ if self.estado().escolhida.is_none() => return Ok(None),
            Procurada::Recusada { motivo, .. } => format!("não é aceita por este, porque {motivo}"),
            Procurada::Nenhuma | Procurada::SemArquivo { .. } => "não está no GitHub".into(),
        };
        Err(Falha::Outra(format!(
            "a versão {numero} {motivo}; para a ter, abra o app do DMG dela"
        )))
    }

    /// Se todos os arquivos do Runtime em vigor são os que foram instalados, a pedido da pessoa. Se são, uma
    /// procura que os viu mudados não vale mais.
    pub fn conferir_o_em_vigor(&self, cancelamento: &Cancelamento) -> Result<bool, Falha> {
        let cancelado = || cancelamento.cancelado();
        let inteiro = cancelamento.ou_parou(self.em_vigor_confere(&cancelado))?;
        if inteiro {
            self.guardar(PROCURA, || {
                let mut procura = Procura::ler(&self.caminho(PROCURA));
                let mudou = std::mem::take(&mut procura.mudou);
                procura.achada = None;
                mudou.then(|| procura.escrever())
            })?;
        }
        Ok(inteiro)
    }

    /// Procura agora, a pedido da pessoa, algo melhor que o Runtime em vigor: uma versão mais nova, a mesma, se a
    /// em vigor não está mais como foi instalada, ou a guardada, se é ela a mais nova. Só a lista de arquivos é
    /// baixada.
    pub fn procurar<R: Rede>(
        &self,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
    ) -> Result<Procurada<Melhor>, Falha> {
        self.procurar_para(Quem::Pessoa, github, cancelamento)
    }

    fn procurar_para<R: Rede>(
        &self,
        quem: Quem,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
    ) -> Result<Procurada<Melhor>, Falha> {
        let chaves = self.chaves()?;
        github.conferir_a_espera()?;
        let mut procura = Procura::ler(&self.caminho(PROCURA));
        // A procura conta antes de sair: a que falha, com a rede fora, também é a do dia.
        // A de uma versão só não conta, porque não olha as outras.
        if quem != Quem::Reposicao {
            procura.em = Some(agora());
        }
        self.guardar(PROCURA, || Some(procura.escrever()))?;
        let cancelado = || cancelamento.cancelado();
        let leitura = Leitura::nova(self, &cancelado);
        let publicadas = github.publicadas(cancelamento)?;
        let que_serve = |serve: &dyn Fn(&str) -> Result<bool, Falha>| {
            github.a_que_serve(&publicadas, serve, &chaves, cancelamento)
        };
        if quem != Quem::Conserto {
            match que_serve(&|numero| Ok(leitura.e_a_escolhida(numero))) {
                // Um erro que passa não diz que ela saiu do ar: vale o que já se sabia.
                Err(Falha::Outra(_)) if quem != Quem::Reposicao => {}
                achada => {
                    let escolhida = achada?;
                    procura.escolhida = match &escolhida {
                        Procurada::Nova(escolhida) => Some(escolhida.lista.numero.clone()),
                        _ => None,
                    };
                    // Antes das outras: um erro na lista de uma delas não esconde que esta pode voltar.
                    self.guardar(PROCURA, || Some(procura.escrever()))?;
                    if quem == Quem::Reposicao {
                        return escolhida.seguir(|p| Ok(Melhor::Publicada(p)));
                    }
                }
            }
        }
        let mut publicada = Procurada::Nenhuma;
        let mut erro_da_pessoa = None;
        if quem == Quem::Conserto {
            // A escolhida só entra se a em vigor saiu do ar: um erro na lista desta pode passar.
            let mesma = que_serve(&|numero| Ok(leitura.e_a_em_vigor(numero)));
            let da_pessoa = match mesma {
                Ok(Procurada::Nova(_)) | Err(_) => mesma,
                Ok(_) => que_serve(&|numero| Ok(leitura.e_a_escolhida(numero))),
            };
            publicada = match da_pessoa {
                // Quem voltou não recebe a de que saiu por um erro que passa.
                Err(erro @ Falha::Outra(_)) if !leitura.voltou() => {
                    erro_da_pessoa = Some(erro);
                    Procurada::Nenhuma
                }
                achada => achada?,
            };
        }
        if !matches!(publicada, Procurada::Nova(_)) {
            publicada = que_serve(&|numero| match quem {
                Quem::Janela => Ok(leitura.e_novidade(numero)),
                Quem::Conserto if leitura.e_a_da_pessoa(numero) => Ok(false),
                _ => Ok(cancelamento
                    .ou_parou(leitura.por_que_nao(numero))?
                    .is_none()),
            })?;
        }
        let mut achada = publicada.seguir(|p| Ok::<_, Falha>(Melhor::Publicada(p)))?;
        if quem != Quem::Janela
            && !matches!(achada, Procurada::Nova(_))
            && let Some((nome, numero)) = cancelamento.ou_parou(leitura.guardada_melhor())?
        {
            achada = Procurada::Nova(Melhor::Guardada { nome, numero });
        }
        if let (Some(erro), false) = (erro_da_pessoa, matches!(achada, Procurada::Nova(_))) {
            return Err(erro);
        }
        self.guardar(PROCURA, || {
            if let Procurada::Nova(nova) = &achada
                && !leitura.ainda_vale(nova.numero())
            {
                achada = Procurada::Nenhuma;
            }
            let numero = match &achada {
                Procurada::Nova(nova) => Some(nova.numero()),
                _ => None,
            };
            procura.mudou = numero.is_some_and(|n| leitura.e_a_em_vigor(n));
            procura.achada = numero.map(str::to_owned);
            Some(procura.escrever())
        })?;
        Ok(achada)
    }

    /// A procura que a janela aberta faz sozinha, no máximo uma por dia. Não lê os Runtimes nem anuncia a versão
    /// de que a pessoa voltou. Nada se não é a hora.
    pub fn procurar_a_do_dia<R: Rede>(
        &self,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
    ) -> Result<Option<Procurada<Melhor>>, Falha> {
        let procura = Procura::ler(&self.caminho(PROCURA));
        if !self.sabe_atualizar()
            || !procura.na_hora(agora())
            || github.conferir_a_espera().is_err()
        {
            return Ok(None);
        }
        self.procurar_para(Quem::Janela, github, cancelamento)
            .map(Some)
    }

    /// De onde sai cada parte da versão: do disco, a que é igual à de um Runtime que já está nele, e do GitHub,
    /// as outras.
    fn reunir<R: Rede>(
        &self,
        github: &GitHub<R>,
        publicada: &Publicada,
        cancelamento: &Cancelamento,
        ao_andar: &mut dyn FnMut(Passo),
    ) -> Result<Vec<Fonte>, Falha> {
        let lista = &publicada.lista;
        let cancelado = || cancelamento.cancelado();
        let no_disco = lista.partes.iter().map(|p| self.que_tem(p, &cancelado));
        let no_disco: Vec<_> = no_disco.collect();
        cancelamento.conferir()?;
        let partes = || lista.partes.iter().zip(&no_disco);
        let total: u64 = partes()
            .filter(|(_, pasta)| pasta.is_none())
            .map(|(parte, _)| parte.tamanho)
            .sum();
        let (mut recebidos, mut dito) = (0, None);
        let mut andar = |bytes: u64| {
            recebidos += bytes;
            let centesimo = recebidos * 100 / total;
            if dito.replace(centesimo) != Some(centesimo) {
                ao_andar(Passo::Baixando {
                    versao: lista.numero.clone(),
                    recebidos,
                    total,
                });
            }
        };
        partes()
            .map(|(parte, pasta)| match pasta {
                Some(pasta) => Ok(Fonte::Pasta(pasta.clone())),
                None => github
                    .parte(publicada, parte, cancelamento, &mut andar)
                    .map(Fonte::Baixada),
            })
            .collect()
    }

    /// Procura, como `procurar`, e põe em vigor o que achou: a guardada, sem baixar nada, ou a publicada, depois
    /// de baixada e conferida. Só vêm da rede as partes que não estão no disco. É para um pedido da pessoa. Em
    /// qualquer falha, o que está em vigor não muda. `ao_andar` recebe o andamento na thread de quem chamou.
    /// Devolve o número da que entrou, com a ressalva de `instalar`; nenhuma se outro comando já a tinha posto.
    ///
    /// A que entrou pode reconhecer uma ainda mais nova, que esta não reconhecia: a procura do dia recomeça.
    pub fn atualizar<R: Rede>(
        &self,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
        ao_andar: &mut dyn FnMut(Passo),
    ) -> Result<Procurada<Feito<String>>, Falha> {
        self.atualizar_para(Para::Atualizar, github, cancelamento, ao_andar)
    }

    /// Confere o Runtime em vigor, arquivo por arquivo, e o refaz se algum mudou. Nada se ele está inteiro, ou se
    /// outro comando o consertou antes.
    ///
    /// O que veio com o programa serve na hora se é a mesma versão, com o mesmo conteúdo, ou uma mais nova. Com o
    /// mesmo número e outro conteúdo, um dos dois está estragado, e não há como saber qual: ele não serve. O mais
    /// velho, e o que não passa da versão de que a pessoa voltou, só entram se não há como chegar ao GitHub ou se
    /// nada de lá serve. Um erro que passa, a desistência e um app aberto não são motivo: nada muda, e o erro diz o
    /// que houve.
    pub fn consertar<R: Rede>(
        &self,
        github: &GitHub<R>,
        do_programa: Option<&Path>,
        cancelamento: &Cancelamento,
        ao_andar: &mut dyn FnMut(Passo),
    ) -> Result<Option<Consertado>, Falha> {
        if self.conferir_o_em_vigor(cancelamento)? {
            return Ok(None);
        }
        self.conferir_que_da_para_consertar()?;
        let Estado {
            numero: antes,
            voltou_de,
            escolhida,
            ..
        } = self.estado();
        let ler = |numero: &Option<String>| Numero::ler(numero.as_deref()?);
        let como = |entrou: &str, porque: String| {
            let entrou = Some(entrou.to_owned());
            match ler(&entrou).cmp(&ler(&antes)) {
                _ if entrou == voltou_de => Como::ComADeQueVoltou,
                _ if entrou == escolhida => Como::ComAEscolhida,
                Ordering::Less => Como::ComUmaVelha { porque },
                Ordering::Equal => Como::NaMesma,
                Ordering::Greater => Como::ComUmaNova,
            }
        };
        let cancelado = || cancelamento.cancelado();
        let mut na_hora = false;
        let mut so_sem_outra = false;
        if let Some(do_programa) = do_programa {
            let numero = ler(&numero_do(do_programa));
            let igual = cancelamento.ou_parou(self.e_o_em_vigor(do_programa, &cancelado))?;
            let escolhida = traz(do_programa, &escolhida);
            na_hora = igual || numero > ler(&antes) && (escolhida || numero > ler(&voltou_de));
            so_sem_outra = numero != ler(&antes);
        }
        // Por que nada do GitHub serve, e o que a pessoa pode fazer.
        let mut porque = "não há no GitHub uma versão que sirva".to_owned();
        let mut fazer = format!("baixe o APK Runtime de novo em {}", pagina());
        if let Err(sem_chave) = self.chaves() {
            porque = sem_chave;
        } else if !na_hora {
            match self.atualizar_para(Para::Consertar, github, cancelamento, ao_andar) {
                Ok(Procurada::Nova(entrou)) => {
                    let como = como(&entrou.feito, String::new());
                    return Ok(Some(Consertado {
                        entrou,
                        como,
                        escolhida: self.estado().escolhida,
                    }));
                }
                Ok(Procurada::Recusada { versao, motivo }) => {
                    porque = format!("a versão {versao} não é aceita por este: {motivo}");
                }
                Ok(Procurada::Nenhuma | Procurada::SemArquivo { .. }) => {}
                Err(Falha::SemGitHub(motivo)) => {
                    porque = motivo;
                    fazer = format!("ligue a internet e tente de novo, ou {fazer}");
                }
                Err(Falha::Cancelada) => return Err(Falha::Cancelada),
                Err(falha) => {
                    let consertado = self.conferir_o_em_vigor(cancelamento)?;
                    return if consertado { Ok(None) } else { Err(falha) };
                }
            }
        }
        let Some(do_programa) = do_programa.filter(|_| na_hora || so_sem_outra) else {
            let consertado = self.conferir_o_em_vigor(cancelamento)?;
            return if consertado {
                Ok(None)
            } else {
                Err(Falha::Outra(format!("{porque}; {fazer}")))
            };
        };
        let andar = std::cell::RefCell::new(ao_andar);
        let instalado = self.instalar_no_conserto(do_programa, &cancelado, &|passo, fracao| {
            (andar.borrow_mut())(Passo::Instalando(passo, fracao));
        });
        let instalado = cancelamento.ou_parou(instalado)?;
        Ok(instalado.map(|instalado| {
            let numero = numero_do(do_programa).unwrap_or(instalado.feito.0);
            Consertado {
                como: como(&numero, porque),
                escolhida: self.estado().escolhida,
                entrou: Feito {
                    feito: numero,
                    ressalva: instalado.ressalva,
                },
            }
        }))
    }

    fn atualizar_para<R: Rede>(
        &self,
        para: Para,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
        ao_andar: &mut dyn FnMut(Passo),
    ) -> Result<Procurada<Feito<String>>, Falha> {
        ao_andar(Passo::Procurando);
        let quem = match para {
            Para::Consertar => Quem::Conserto,
            Para::Repor => Quem::Reposicao,
            Para::Atualizar | Para::Voltar => Quem::Pessoa,
        };
        let achada = self.procurar_para(quem, github, cancelamento)?;
        let entrou = achada.seguir(|melhor| {
            cancelamento.conferir()?;
            let publicada = match melhor {
                Melhor::Publicada(publicada) => publicada,
                Melhor::Guardada { nome, numero } => {
                    let voltou = self.voltar_para(&nome, para)?;
                    return Ok::<_, Falha>(voltou.map(|saiu| Feito {
                        feito: numero,
                        ressalva: saiu.ressalva,
                    }));
                }
            };
            // Refazer a que está em vigor pede os apps fechados, e isso é dito antes do download.
            self.conferir_que_da_para_por(&publicada.lista.numero)?;
            let fontes = self
                .reunir(github, &publicada, cancelamento, ao_andar)
                .map_err(Falha::depois_de_responder)?;
            let andar = std::cell::RefCell::new(ao_andar);
            let instalada = self.instalar_publicada(
                &publicada.lista,
                fontes,
                para,
                &|| cancelamento.cancelado(),
                &|passo, fracao| (andar.borrow_mut())(Passo::Instalando(passo, fracao)),
            );
            if instalada.is_err() {
                cancelamento.conferir()?;
            }
            Ok(instalada?.map(|entrou| Feito {
                feito: publicada.lista.numero,
                ressalva: entrou.ressalva,
            }))
        })?;
        Ok(entrou.se_houve())
    }
}

#[cfg(test)]
#[path = "runtime_testes.rs"]
mod testes;
