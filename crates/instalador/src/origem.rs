// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A origem de versões: um endereço do GitHub ligado a um app já instalado, de onde sai a versão nova
//! quando a pessoa pede (ADR 0049).
//!
//! **Quem manda é a assinatura, e nunca o endereço.** O que se baixa passa pelo mesmo exame e pela mesma
//! atualização de um arquivo escolhido: mesmo pacote, mesma chave, versão igual ou maior. A origem só diz
//! onde procurar.
//!
//! O número da tag também não vale sozinho, porque quem tomar o repositório escreve nela o que quiser: o APK
//! baixado tem de dizer que é daquela versão, e que é mais nova que a instalada. A que não passa é recusada
//! com o motivo e não é oferecida de novo, para não esconder a que vier depois.
//!
//! A procura é pelas tags com o mesmo começo da que a pessoa colou, e não pela "última versão" do
//! repositório, que pode ser a de outro produto dele. O número da tag diz a ordem.
//!
//! Tudo o que vem da rede é tratado como de um estranho: o tamanho tem limite, cada redirecionamento só
//! vale para endereços do GitHub, e o texto com letras que não se veem não é mostrado.

pub mod runtime;

use std::cmp::Ordering;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering as Memoria};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use host::transferencia::{self, Pedido, Receber, Resposta};
use instalacao::json::{self, Valor};
use sha2::{Digest, Sha256};

use crate::assinatura::hexadecimal;
use crate::{Exame, Feito, Instalador, Lido, Raiz, Registro, Resultado, Troca, em, gravar};
use instalacao::de_fora::{MAIOR_MENSAGEM, limpo, lista, termo};

/// A origem na Instalação, onde o app só lê.
const ARQUIVO: &str = "origem.json";
const PROVISORIO: &str = ".origem.json";
const FORMATO: &str = "apk-runtime origem 1";
/// O arquivo com a hora, em segundos desde 1970, até quando o GitHub pediu para esperar.
pub const ESPERA: &str = ".espera-do-github";

/// O lugar do número da versão no nome do arquivo.
const VERSAO: &str = "{versao}";

/// O maior APK que se baixa. O arquivo escolhido à mão não tem limite.
const MAIOR_APK: u64 = 1 << 30;
/// A maior resposta da API: cerca de vinte mil tags.
const MAIOR_RESPOSTA: u64 = 8 << 20;
const PRAZO_DA_API: Duration = Duration::from_secs(60);
const PRAZO_DO_APK: Duration = Duration::from_secs(2 * 60 * 60);
const REDIRECIONAMENTOS: usize = 5;
/// Quanto se mostra de um endereço que não serve.
const MAIOR_ENDERECO: usize = 200;
/// Em quantas das versões mais novas se procura um APK: uma tag pode ainda não ter o arquivo.
const VERSOES_CONFERIDAS: usize = 5;

/// Quantas versões recusadas se guardam.
const MAIS_RECUSADAS: usize = 100;
/// De quantas delas, as mais novas, se pergunta se o arquivo mudou.
const RECUSADAS_CONFERIDAS: usize = 5;

/// O intervalo das procuras que a pessoa não pediu.
const UM_DIA: i64 = 24 * 60 * 60;
/// A janela do limite de pedidos do GitHub. Um relógio errado não faz esperar mais que isto.
const MAIOR_ESPERA: i64 = 60 * 60;
/// A espera que o GitHub pede quando não diz quanto.
const MENOR_ESPERA: i64 = 60;

const CABECALHOS_DA_API: [(&str, &str); 2] = [
    ("Accept", "application/vnd.github+json"),
    ("X-GitHub-Api-Version", "2026-03-10"),
];
const CABECALHOS_DO_APK: [(&str, &str); 1] = [("Accept", "application/octet-stream")];

/// Como o nome de um arquivo diz que é para o processador deste Runtime (`bibliotecas::ABI`), e como diz
/// que é para outro.
const DESTE_PROCESSADOR: [&str; 3] = ["arm64", "aarch64", "armv8"];
const DE_OUTRO_PROCESSADOR: [&str; 6] = ["x86", "x64", "armeabi", "armv7", "arm32", "riscv"];

/// Como começa o motivo do que parou porque a pessoa desistiu.
pub(crate) const DESISTIU: &str = "cancelado";

/// Por que não deu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Falha {
    /// A pessoa desistiu.
    Cancelada,
    /// O GitHub não aceita mais pedidos deste endereço de internet por estes segundos.
    Limite {
        segundos: i64,
    },
    /// Não há como chegar ao GitHub, ou o que se procura não está mais lá.
    SemGitHub(String),
    Outra(String),
}

impl Falha {
    /// O GitHub tinha respondido, e a conexão se perdeu: é um erro que passa.
    fn caiu(motivo: &str) -> Falha {
        Falha::Outra(format!(
            "a conexão com o GitHub caiu no meio, e é preciso tentar de novo: {motivo}"
        ))
    }

    /// Esta falha, numa procura em que o GitHub já respondeu a um pedido.
    fn depois_de_responder(self) -> Falha {
        match self {
            Falha::SemGitHub(motivo) => Falha::caiu(&motivo),
            outra => outra,
        }
    }
}

impl fmt::Display for Falha {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Falha::Cancelada => f.write_str(DESISTIU),
            Falha::Limite { segundos } => {
                let minutos = (segundos + 59) / 60;
                let plural = if minutos == 1 { "" } else { "s" };
                write!(
                    f,
                    "o GitHub limita quantas procuras aceita por hora, e o limite foi atingido: tente de \
                     novo em {minutos} minuto{plural}"
                )
            }
            Falha::SemGitHub(motivo) | Falha::Outra(motivo) => f.write_str(motivo),
        }
    }
}

impl From<String> for Falha {
    fn from(motivo: String) -> Falha {
        Falha::Outra(motivo)
    }
}

impl From<Falha> for String {
    fn from(falha: Falha) -> String {
        falha.to_string()
    }
}

/// O pedido de parar, que outra thread pode fazer. As cópias são do mesmo pedido.
#[derive(Clone, Default)]
pub struct Cancelamento(Arc<AtomicBool>);

impl Cancelamento {
    pub fn cancelar(&self) {
        self.0.store(true, Memoria::Relaxed);
    }

    pub fn cancelado(&self) -> bool {
        self.0.load(Memoria::Relaxed)
    }

    pub(crate) fn conferir(&self) -> Result<(), Falha> {
        if self.cancelado() {
            Err(Falha::Cancelada)
        } else {
            Ok(())
        }
    }

    /// O erro do que parou é a desistência, se a pessoa desistiu.
    fn ou_parou<T>(&self, feito: Resultado<T>) -> Result<T, Falha> {
        feito.map_err(|motivo| match self.cancelado() {
            true => Falha::Cancelada,
            false => Falha::Outra(motivo),
        })
    }
}

/// Em que ponto está a busca de uma versão nova.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Passo {
    Procurando,
    /// Vem de novo a cada centésimo do arquivo.
    Baixando {
        versao: String,
        recebidos: u64,
        total: u64,
    },
    Conferindo,
}

/// Quem faz os pedidos. O de verdade é o [`RedeDoSistema`].
pub trait Rede: Send + Sync {
    /// O contrato de `host::transferencia`.
    fn pedir(&self, pedido: &Pedido, receber: &mut Receber) -> Resultado<Resposta>;
}

pub struct RedeDoSistema;

impl Rede for RedeDoSistema {
    fn pedir(&self, pedido: &Pedido, receber: &mut Receber) -> Resultado<Resposta> {
        transferencia::pedir(pedido, receber)
    }
}

/// O GitHub, ou um servidor deste computador no lugar dele.
///
/// O limite de pedidos dele é por endereço de internet. A espera que ele pede é uma só, para todos os apps e
/// para o próprio Runtime, e fica num arquivo, que vale também para o próximo comando.
pub struct GitHub<R> {
    rede: R,
    espera: PathBuf,
    /// O endereço do servidor de teste, que é o único a que ele leva.
    de_teste: Option<String>,
}

impl GitHub<RedeDoSistema> {
    /// O GitHub, pela rede do sistema, ou o servidor de teste, se o endereço de um é dado.
    pub fn do_sistema(de_teste: Option<&str>, espera: PathBuf) -> Resultado<GitHub<RedeDoSistema>> {
        let github = GitHub::novo(RedeDoSistema, espera);
        match de_teste {
            Some(endereco) => github.no_servidor(endereco),
            None => Ok(github),
        }
    }
}

impl<R: Rede> GitHub<R> {
    /// `espera` é o arquivo da espera pedida.
    pub fn novo(rede: R, espera: PathBuf) -> GitHub<R> {
        GitHub {
            rede,
            espera,
            de_teste: None,
        }
    }

    /// Para os testes: tudo é pedido a `http://127.0.0.1:PORTA`, e a mais ninguém.
    pub fn no_servidor(self, endereco: &str) -> Resultado<GitHub<R>> {
        let porta = endereco.strip_prefix("http://127.0.0.1:");
        if porta.and_then(|p| p.parse::<u16>().ok()).is_none() {
            return Err(format!(
                "{endereco}: o servidor de teste é http://127.0.0.1:PORTA"
            ));
        }
        Ok(GitHub {
            de_teste: Some(endereco.to_owned()),
            ..self
        })
    }

    /// Erro enquanto dura a espera que o GitHub pediu. Uma mais longa que a maior é de quando o relógio
    /// estava errado.
    fn conferir_a_espera(&self) -> Result<(), Falha> {
        let ate = fs::read_to_string(&self.espera).ok();
        let ate = ate.and_then(|texto| texto.trim().parse::<i64>().ok());
        let falta = ate.map(|ate| ate.saturating_sub(agora()));
        match falta {
            Some(segundos) if (1..=MAIOR_ESPERA).contains(&segundos) => {
                Err(Falha::Limite { segundos })
            }
            _ => Ok(()),
        }
    }

    /// Anota a espera, inteira de uma vez. Sem conseguir, o pedido seguinte recebe outra igual.
    fn esperar_por(&self, segundos: i64) {
        let provisorio = self.espera.with_extension(std::process::id().to_string());
        // Antes do primeiro app, a pasta ainda não existe.
        let _ = self.espera.parent().map(fs::create_dir_all);
        let _ = gravar(&provisorio, format!("{}\n", agora() + segundos).as_bytes())
            .and_then(|()| fs::rename(&provisorio, &self.espera).map_err(em(&self.espera)));
    }

    /// Se o endereço é de quem pode responder. Vale para o pedido e para cada redirecionamento.
    fn permite(&self, endereco: &str) -> bool {
        if let Some(servidor) = &self.de_teste {
            let resto = endereco.strip_prefix(servidor.as_str());
            return resto.is_some_and(|r| r.starts_with('/'));
        }
        let Some(resto) = endereco.strip_prefix("https://") else {
            return false;
        };
        let site = resto.split(['/', '?', '#']).next().unwrap_or_default();
        // Uma letra fora destas, como o @ e a barra ao contrário, faria o site ser outro.
        site.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-.".contains(&b))
            && (["github.com", "api.github.com"].contains(&site)
                || site.ends_with(".githubusercontent.com"))
    }

    /// Faz o pedido, seguindo os redirecionamentos que valem, e entrega o corpo de um 200, até `maior`
    /// bytes.
    fn pedir(
        &self,
        endereco: String,
        (cabecalhos, prazo, maior): (&[(&str, &str)], Duration, u64),
        cancelamento: &Cancelamento,
        receber: &mut dyn FnMut(&[u8]) -> Resultado<()>,
    ) -> Result<Resposta, Falha> {
        let mut endereco = endereco;
        for saltos in 0..=REDIRECIONAMENTOS {
            if !self.permite(&endereco) {
                let endereco = limpo(&endereco, MAIOR_ENDERECO);
                return Err(Falha::Outra(format!(
                    "o GitHub mandou para um endereço que não é dele, e nada foi pedido lá: {endereco}"
                )));
            }
            let mut recebidos = 0;
            // O que quem recebe não aceitou, ou não conseguiu guardar, não é da rede.
            let mut recusado = None;
            let pedido = Pedido {
                endereco: &endereco,
                cabecalhos,
                prazo,
                cancelado: &|| cancelamento.cancelado(),
            };
            let resposta = self.rede.pedir(&pedido, &mut |resposta, pedaco| {
                if resposta.estado != 200 {
                    return Ok(());
                }
                recebidos += pedaco.len() as u64;
                let recebido = match recebidos > maior {
                    true => Err(format!("a resposta passou de {maior} bytes: tente de novo")),
                    false => receber(pedaco),
                };
                recebido.inspect_err(|motivo| recusado = Some(motivo.clone()))
            });
            cancelamento.conferir()?;
            let resposta = resposta.map_err(|e| {
                let sem_resposta = Falha::SemGitHub(format!("o GitHub não foi alcançado: {e}"));
                match recusado {
                    Some(motivo) => Falha::Outra(motivo),
                    None if saltos == 0 && recebidos == 0 => sem_resposta,
                    None => Falha::caiu(&e),
                }
            })?;
            match resposta.estado {
                301 | 302 | 303 | 307 | 308 => {
                    endereco = resposta
                        .cabecalho("Location")
                        .ok_or_else(|| "o GitHub redirecionou sem dizer para onde".to_owned())?
                        .to_owned();
                }
                _ => {
                    return match limite(&resposta) {
                        None => Ok(resposta),
                        Some(segundos) => {
                            self.esperar_por(segundos);
                            Err(Falha::Limite { segundos })
                        }
                    };
                }
            }
        }
        Err(Falha::Outra("o GitHub redirecionou vezes demais".into()))
    }

    /// A resposta da API a `/repos/DONO/REPOSITORIO/<caminho>`; nada se ela diz que não existe.
    fn api(
        &self,
        repositorio: (&str, &str),
        caminho: &str,
        cancelamento: &Cancelamento,
    ) -> Result<Option<Valor>, Falha> {
        match self.parte_da_api(repositorio, caminho, cancelamento)? {
            // Uma lista em partes, lida só na primeira, diria que não há versão nova sem ter olhado todas.
            Some((_, true)) => Err(Falha::Outra(
                "o GitHub mandou a lista de versões em partes, e o APK Runtime não lê as outras"
                    .into(),
            )),
            resposta => Ok(resposta.map(|(valor, _)| valor)),
        }
    }

    /// O mesmo, dizendo se há mais uma parte depois desta.
    fn parte_da_api(
        &self,
        (dono, repositorio): (&str, &str),
        caminho: &str,
        cancelamento: &Cancelamento,
    ) -> Result<Option<(Valor, bool)>, Falha> {
        self.conferir_a_espera()?;
        let servidor = self.de_teste.as_deref().unwrap_or("https://api.github.com");
        let endereco = format!("{servidor}/repos/{dono}/{repositorio}/{caminho}");
        let mut corpo = Vec::new();
        let como = (&CABECALHOS_DA_API[..], PRAZO_DA_API, MAIOR_RESPOSTA);
        let resposta = self.pedir(endereco, como, cancelamento, &mut |pedaco| {
            corpo.extend_from_slice(pedaco);
            Ok(())
        })?;
        match resposta.estado {
            200 => {}
            404 => return Ok(None),
            outro => return Err(Falha::Outra(respondeu_com(outro))),
        }
        let segue = resposta
            .cabecalho("Link")
            .is_some_and(|l| l.contains("rel=\"next\""));
        let texto = String::from_utf8(corpo).map_err(|_| malformada("não é texto"))?;
        let valor = json::valor(&texto).map_err(|e| malformada(&e))?;
        Ok(Some((valor, segue)))
    }

    /// A versão publicada da tag; nada se a tag não tem uma.
    fn versao(
        &self,
        repositorio: (&str, &str),
        tag: &str,
        cancelamento: &Cancelamento,
    ) -> Result<Option<Versao>, Falha> {
        let caminho = format!("releases/tags/{}", codificar(tag));
        let Some(lida) = self.api(repositorio, &caminho, cancelamento)? else {
            return Ok(None);
        };
        Ok(Some(Versao::ler(&lida, tag)?))
    }

    /// As tags do repositório que começam assim.
    fn tags(&self, origem: &Origem, cancelamento: &Cancelamento) -> Result<Vec<String>, Falha> {
        let caminho = format!("git/matching-refs/tags/{}", codificar(&origem.comeco));
        let Some(lidas) = self.api(origem.repositorio(), &caminho, cancelamento)? else {
            return Err(Falha::Outra(format!(
                "o repositório {}/{} não está mais no GitHub, ou deixou de ser público",
                origem.dono, origem.repositorio
            )));
        };
        let lidas = lidas
            .como_lista()
            .ok_or_else(|| malformada("não é uma lista"))?;
        let mut tags = Vec::new();
        for lida in lidas {
            let referencia = lida.campo("ref").and_then(Valor::como_texto);
            let referencia = referencia.ok_or_else(|| malformada("tag sem nome"))?;
            tags.extend(referencia.strip_prefix("refs/tags/").map(str::to_owned));
        }
        Ok(tags)
    }

    /// A versão mais nova da origem que passa da instalada e tem um APK para baixar, sem as já recusadas. Sem
    /// nenhuma assim, diz o que há com a mais nova das outras.
    fn procurar(&self, ligada: &Ligada, instalada: &str, cancelamento: &Cancelamento) -> Achada {
        let origem = &ligada.origem;
        let numero_da_instalada = Numero::achar(instalada);
        let mut novas: Vec<(Numero, String)> = self
            .tags(origem, cancelamento)?
            .into_iter()
            .filter(|tag| mostravel(tag))
            .filter_map(|tag| Some((origem.numero(&tag)?, tag)))
            .collect();
        novas.sort_by(|a, b| b.cmp(a));
        if let (Some(numero), Some((maior, tag))) = (&numero_da_instalada, novas.first())
            && numero > maior
        {
            return Err(Falha::Outra(format!(
                "a versão instalada, {}, está acima de todas as de {}/{}, onde a mais nova é {tag}. Se o \
                 app se numera de outro jeito lá, a versão nova tem de vir de um arquivo",
                termo(instalada),
                origem.dono,
                origem.repositorio
            )));
        }
        novas.retain(|(numero, _)| numero_da_instalada.as_ref().is_none_or(|i| numero > i));
        let (mut conferidas, mut reconferidas) = (0, 0);
        let mut sem_ela = Procurada::Nenhuma;
        for (_, tag) in &novas {
            let recusada = ligada.recusadas.iter().find(|r| r.tag == *tag);
            if recusada.is_some() {
                reconferidas += 1;
                if reconferidas > RECUSADAS_CONFERIDAS {
                    continue;
                }
            } else {
                conferidas += 1;
            }
            if conferidas > VERSOES_CONFERIDAS {
                return Err(Falha::Outra(format!(
                    "nenhuma das {VERSOES_CONFERIDAS} versões mais novas de {}/{} tem um APK",
                    origem.dono, origem.repositorio
                )));
            }
            let Some(versao) = self.versao(origem.repositorio(), tag, cancelamento)? else {
                continue;
            };
            let modelo = Some(origem.arquivo.as_str());
            let numero = tag[origem.comeco.len()..].to_owned();
            let achada = match (escolher(&versao, &origem.comeco, modelo)?, recusada) {
                (None, _) => Procurada::SemArquivo { versao: numero },
                (Some(arquivo), Some(recusada)) if recusada.arquivo == arquivo.marca() => {
                    Procurada::Recusada {
                        versao: numero,
                        motivo: recusada.motivo.clone(),
                    }
                }
                (Some(arquivo), _) => {
                    return Ok(Procurada::Nova(Novidade {
                        versao: numero,
                        tag: tag.clone(),
                        previa: versao.previa,
                        arquivo: arquivo.clone(),
                        origem: origem.clone(),
                    }));
                }
            };
            if sem_ela == Procurada::Nenhuma {
                sem_ela = achada;
            }
        }
        Ok(sem_ela)
    }

    /// Os bytes do APK, conferidos com o tamanho e o resumo que o GitHub diz. Eles passam por um arquivo
    /// sem nome, que some sozinho em qualquer falha.
    fn baixar(
        &self,
        nova: &Novidade,
        cancelamento: &Cancelamento,
        ao_andar: &mut dyn FnMut(Passo),
    ) -> Result<Vec<u8>, Falha> {
        let total = nova.arquivo.tamanho;
        let mut arquivo = arquivo_temporario()?;
        let (mut recebidos, mut dito) = (0, None);
        let mut andar = |recebidos: u64| {
            let parte = recebidos * 100 / total;
            if dito.replace(parte) != Some(parte) {
                ao_andar(Passo::Baixando {
                    versao: nova.versao.clone(),
                    recebidos,
                    total,
                });
            }
        };
        andar(0);
        let como = (&CABECALHOS_DO_APK[..], PRAZO_DO_APK, total);
        let endereco = nova.arquivo.endereco.clone();
        let resposta = self.pedir(endereco, como, cancelamento, &mut |pedaco| {
            arquivo
                .write_all(pedaco)
                .map_err(|e| format!("o arquivo temporário: {e}"))?;
            recebidos += pedaco.len() as u64;
            andar(recebidos);
            Ok(())
        })?;
        if resposta.estado != 200 {
            return Err(Falha::Outra(format!(
                "o GitHub respondeu com o erro {} ao pedido de {}",
                resposta.estado, nova.arquivo.nome
            )));
        }
        ao_andar(Passo::Conferindo);
        let mut dados = Vec::new();
        arquivo
            .rewind()
            .and_then(|()| arquivo.read_to_end(&mut dados))
            .map_err(|e| format!("o arquivo temporário: {e}"))?;
        // Sem o resumo, que o GitHub não tem dos arquivos antigos, fica o tamanho. A assinatura cobre o
        // resto nos dois casos.
        let inteiro = dados.len() as u64 == total
            && nova
                .arquivo
                .resumo
                .is_none_or(|resumo| resumo == *Sha256::digest(&dados));
        if !inteiro {
            return Err(Falha::Outra(format!(
                "o download de {} veio errado, e foi apagado: tente de novo",
                nova.arquivo.nome
            )));
        }
        Ok(dados)
    }
}

/// Os segundos a esperar, se a resposta diz que o limite de pedidos foi atingido.
fn limite(resposta: &Resposta) -> Option<i64> {
    let numero = |nome| resposta.cabecalho(nome)?.trim().parse::<i64>().ok();
    let espera = numero("Retry-After").or_else(|| {
        let esgotado = numero("X-RateLimit-Remaining") == Some(0);
        esgotado.then(|| numero("X-RateLimit-Reset").map_or(MENOR_ESPERA, |fim| fim - agora()))
    });
    let segundos = match resposta.estado {
        403 => espera?,
        429 => espera.unwrap_or(MENOR_ESPERA),
        _ => return None,
    };
    Some(segundos.clamp(1, MAIOR_ESPERA))
}

/// O que dizer de um erro do GitHub, que costuma passar.
fn respondeu_com(erro: u16) -> String {
    format!("o GitHub respondeu com o erro {erro}: tente de novo em alguns minutos")
}

fn malformada(motivo: &str) -> String {
    format!("a resposta do GitHub não foi entendida: {motivo}")
}

fn agora() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Um arquivo que já nasce sem nome: some quando é fechado, também se o processo for morto.
fn arquivo_temporario() -> Resultado<File> {
    static NUMERO: AtomicU32 = AtomicU32::new(0);
    let caminho = std::env::temp_dir().join(format!(
        "apk-runtime-{}-{}.apk",
        std::process::id(),
        NUMERO.fetch_add(1, Memoria::Relaxed)
    ));
    let arquivo = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&caminho)
        .map_err(em(&caminho))?;
    fs::remove_file(&caminho).map_err(em(&caminho))?;
    Ok(arquivo)
}

/// O texto num caminho de endereço, com a barra também codificada: uma tag pode ter uma.
fn codificar(texto: &str) -> String {
    let mut codificado = String::new();
    for byte in texto.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            codificado.push(byte as char);
        } else {
            codificado.push_str(&format!("%{byte:02X}"));
        }
    }
    codificado
}

fn decodificar(texto: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut resto = texto.as_bytes();
    while let [byte, seguintes @ ..] = resto {
        resto = seguintes;
        if *byte != b'%' {
            bytes.push(*byte);
            continue;
        }
        let digito = |i: usize| (*seguintes.get(i)? as char).to_digit(16);
        bytes.push((digito(0)? << 4 | digito(1)?) as u8);
        resto = &seguintes[2..];
    }
    String::from_utf8(bytes).ok()
}

/// Se o texto de fora aparece inteiro para quem o lê, e como uma palavra só: ele vai no meio das nossas frases.
/// O GitHub troca os espaços do nome de um arquivo, e uma tag não tem nenhum.
fn mostravel(texto: &str) -> bool {
    termo(texto) == texto
}

/// O que um endereço colado diz.
#[derive(Debug, PartialEq, Eq)]
struct Endereco {
    dono: String,
    repositorio: String,
    tag: String,
    /// O nome do APK, se o endereço é o do arquivo.
    arquivo: Option<String>,
}

impl Endereco {
    fn ler(colado: &str) -> Resultado<Endereco> {
        const EXEMPLO: &str = "github.com/DONO/REPOSITORIO/releases/tag/v1.0";
        let colado = colado.trim();
        let sem_esquema = colado.split_once("://").map_or(colado, |(esquema, resto)| {
            if ["https", "http"].contains(&esquema.to_ascii_lowercase().as_str()) {
                resto
            } else {
                ""
            }
        });
        let caminho = sem_esquema.split(['?', '#']).next().unwrap_or_default();
        let (site, caminho) = caminho.split_once('/').unwrap_or((caminho, ""));
        let site = site.to_ascii_lowercase();
        if site.strip_prefix("www.").unwrap_or(&site) != "github.com" {
            return Err(format!(
                "só dá para ligar um app a um endereço do GitHub, como {EXEMPLO}"
            ));
        }
        let partes: Option<Vec<String>> = caminho
            .split('/')
            .filter(|parte| !parte.is_empty())
            .map(decodificar)
            .collect();
        let partes = partes.ok_or("o endereço tem um % que não diz uma letra")?;
        let partes: Vec<&str> = partes.iter().map(String::as_str).collect();
        let (dono, repositorio, resto) = match &partes[..] {
            [dono, repositorio, resto @ ..] => (*dono, *repositorio, resto),
            _ => {
                return Err(format!(
                    "o endereço não diz o repositório: cole um como {EXEMPLO}"
                ));
            }
        };
        let repositorio = repositorio.strip_suffix(".git").unwrap_or(repositorio);
        let nome = |nome: &str, mais: &[u8]| {
            let letra = |b: u8| b.is_ascii_alphanumeric() || mais.contains(&b);
            (1..=100).contains(&nome.len()) && nome.bytes().all(letra)
        };
        if !nome(dono, b"-") || !nome(repositorio, b"-_.") || [".", ".."].contains(&repositorio) {
            return Err("o endereço tem um dono ou um repositório que não existe no GitHub".into());
        }
        let (tag, arquivo) = match resto {
            ["releases", "tag", tag @ ..] if !tag.is_empty() => (tag.join("/"), None),
            ["releases", "download", tag @ .., arquivo] if !tag.is_empty() => {
                (tag.join("/"), Some((*arquivo).to_owned()))
            }
            _ => {
                return Err(format!(
                    "o endereço não é o de uma versão. Um repositório pode ter vários produtos, e é a \
                     versão que diz qual é o app: abra a que tem o APK e cole o endereço dela, como {EXEMPLO}"
                ));
            }
        };
        // O que o git não aceita no nome de uma tag.
        let proibida = |c: char| c.is_whitespace() || "~^:?*[\\".contains(c);
        if !mostravel(&tag) || tag.contains(proibida) || tag.contains("..") {
            return Err("o endereço tem uma versão com letras que uma tag não pode ter".into());
        }
        if let Some(arquivo) = &arquivo
            && (!mostravel(arquivo) || !eh_apk(arquivo))
        {
            return Err(format!(
                "o endereço é o de um arquivo que não é um APK: {}",
                termo(arquivo)
            ));
        }
        Ok(Endereco {
            dono: dono.to_owned(),
            repositorio: repositorio.to_owned(),
            tag,
            arquivo,
        })
    }
}

fn eh_apk(nome: &str) -> bool {
    nome.to_ascii_lowercase().ends_with(".apk")
}

/// O número de uma versão, na ordem do versionamento semântico: `0.0.100` vem depois de `0.0.75`, e
/// `1.0-rc.1` antes de `1.0`.
#[derive(Clone, Debug)]
pub(crate) struct Numero {
    /// Sem os zeros do fim: `1.0` e `1.0.0` são a mesma.
    partes: Vec<u64>,
    /// O que vem depois do número, até um `+`.
    marcas: Vec<Marca>,
}

/// Um número vem antes de uma palavra.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Marca {
    Numero(u64),
    Palavra(String),
}

impl Numero {
    /// O número com que o texto começa.
    pub(crate) fn ler(texto: &str) -> Option<Numero> {
        let fim = fim_do_numero(texto);
        let mut partes = texto[..fim]
            .split('.')
            .map(|parte| parte.parse().ok())
            .collect::<Option<Vec<u64>>>()?;
        while partes.last() == Some(&0) {
            partes.pop();
        }
        let resto = texto[fim..].split(['+', ' ']).next().unwrap_or_default();
        let mut marcas = Vec::new();
        let mut inicio = 0;
        for (i, letra) in resto.char_indices() {
            let segue = resto[i + letra.len_utf8()..].chars().next();
            let mesma = |outra: char| {
                outra.is_alphanumeric() && outra.is_ascii_digit() == letra.is_ascii_digit()
            };
            if !letra.is_alphanumeric() {
                inicio = i + letra.len_utf8();
            } else if !segue.is_some_and(mesma) {
                let marca = &resto[inicio..i + letra.len_utf8()];
                inicio = i + letra.len_utf8();
                marcas.push(match marca.parse() {
                    Ok(numero) => Marca::Numero(numero),
                    Err(_) => Marca::Palavra(marca.to_lowercase()),
                });
            }
        }
        Some(Numero { partes, marcas })
    }

    /// O número de um nome de versão qualquer, como o `versionName` de um APK.
    fn achar(texto: &str) -> Option<Numero> {
        Numero::ler(&texto[inicio_do_numero(texto)?..])
    }
}

impl Ord for Numero {
    fn cmp(&self, outro: &Numero) -> Ordering {
        // Sem marca, a versão é a final, que vem depois das que a preparam.
        let ordem = |n: &Numero| (n.partes.clone(), n.marcas.is_empty(), n.marcas.clone());
        ordem(self).cmp(&ordem(outro))
    }
}

impl PartialOrd for Numero {
    fn partial_cmp(&self, outro: &Numero) -> Option<Ordering> {
        Some(self.cmp(outro))
    }
}

impl PartialEq for Numero {
    fn eq(&self, outro: &Numero) -> bool {
        self.cmp(outro) == Ordering::Equal
    }
}

impl Eq for Numero {}

/// Onde termina o número com que o texto começa: algarismos em grupos separados por ponto.
fn fim_do_numero(texto: &str) -> usize {
    let bytes = texto.as_bytes();
    let algarismo = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
    (0..bytes.len())
        .find(|i| !(algarismo(*i) || bytes[*i] == b'.' && *i > 0 && algarismo(i + 1)))
        .unwrap_or(bytes.len())
}

/// Onde começa o número de versão no texto: o primeiro que tem um ponto ou, sem nenhum assim, o primeiro.
/// É o que separa o 2 do nome do número em `app2-v1.0`.
fn inicio_do_numero(texto: &str) -> Option<usize> {
    let bytes = texto.as_bytes();
    let mut inicios = (0..bytes.len())
        .filter(|i| bytes[*i].is_ascii_digit())
        .filter(|i| *i == 0 || !(bytes[i - 1].is_ascii_digit() || bytes[i - 1] == b'.'));
    let primeiro = inicios.clone().next()?;
    let com_ponto = |i: &usize| texto[*i..*i + fim_do_numero(&texto[*i..])].contains('.');
    Some(inicios.find(com_ponto).unwrap_or(primeiro))
}

/// O nome do arquivo com `{versao}` no lugar do número da tag, que é o que muda de uma versão para outra.
fn modelo(nome: &str, versao: &str) -> String {
    for numero in [versao, &versao[..fim_do_numero(versao)]] {
        let inteiro = |i: &usize| {
            let antes = nome[..*i].chars().next_back();
            let depois = nome[i + numero.len()..].chars().next();
            // O 7 de armeabi-v7a, por exemplo, não é o da versão 7.
            !antes.is_some_and(|c| c.is_ascii_digit() || c == '.')
                && !depois.is_some_and(char::is_alphanumeric)
        };
        let achado = nome.match_indices(numero).map(|(i, _)| i).find(inteiro);
        if let Some(i) = achado {
            return format!("{}{VERSAO}{}", &nome[..i], &nome[i + numero.len()..]);
        }
    }
    nome.to_owned()
}

/// Uma versão publicada no GitHub.
#[derive(Debug)]
struct Versao {
    tag: String,
    previa: bool,
    apks: Vec<Arquivo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arquivo {
    pub nome: String,
    pub tamanho: u64,
    /// O SHA-256 que o GitHub calculou, que ele não tem dos arquivos antigos.
    resumo: Option<[u8; 32]>,
    endereco: String,
}

impl Arquivo {
    /// O que muda se outro arquivo for publicado no lugar deste.
    fn marca(&self) -> String {
        match self.resumo {
            Some(resumo) => hexadecimal(&resumo),
            None => format!("{} bytes", self.tamanho),
        }
    }
}

impl Versao {
    fn ler(lida: &Valor, tag: &str) -> Resultado<Versao> {
        let campo = |de: &Valor, nome: &str| {
            let texto = de.campo(nome).and_then(Valor::como_texto);
            texto
                .map(str::to_owned)
                .ok_or_else(|| malformada(&format!("sem {nome}")))
        };
        if campo(lida, "tag_name")? != tag {
            return Err(malformada("é a de outra versão"));
        }
        let arquivos = lida.campo("assets").and_then(Valor::como_lista);
        let mut apks = Vec::new();
        for arquivo in arquivos.ok_or_else(|| malformada("sem assets"))? {
            let nome = campo(arquivo, "name")?;
            // O arquivo que ainda está sendo enviado não serve.
            if !eh_apk(&nome) || !mostravel(&nome) || campo(arquivo, "state")? != "uploaded" {
                continue;
            }
            let tamanho = arquivo.campo("size").and_then(Valor::como_inteiro);
            let resumo = arquivo.campo("digest").and_then(Valor::como_texto);
            apks.push(Arquivo {
                tamanho: tamanho
                    .and_then(|t| u64::try_from(t).ok())
                    .filter(|t| *t > 0)
                    .ok_or_else(|| malformada("arquivo sem tamanho"))?,
                resumo: resumo
                    .map(|r| ler_resumo(r).ok_or_else(|| malformada("o resumo não é SHA-256")))
                    .transpose()?,
                endereco: campo(arquivo, "browser_download_url")?,
                nome,
            });
        }
        Ok(Versao {
            tag: tag.to_owned(),
            previa: lida.campo("prerelease") == Some(&Valor::Logico(true)),
            apks,
        })
    }
}

fn ler_resumo(texto: &str) -> Option<[u8; 32]> {
    let digitos = texto.strip_prefix("sha256:")?.as_bytes();
    let mut resumo = [0; 32];
    if digitos.len() != 64 {
        return None;
    }
    for (byte, par) in resumo.iter_mut().zip(digitos.chunks(2)) {
        let digito = |i: usize| (par[i] as char).to_digit(16);
        *byte = (digito(0)? << 4 | digito(1)?) as u8;
    }
    Some(resumo)
}

/// O APK da versão que serve aqui; nada se ela não tem nenhum, e erro se não dá para saber qual é.
fn escolher<'a>(
    versao: &'a Versao,
    comeco: &str,
    esperado: Option<&str>,
) -> Resultado<Option<&'a Arquivo>> {
    let numero = &versao.tag[comeco.len()..];
    let diz = |arquivo: &Arquivo, marcas: &[&str]| {
        let nome = arquivo.nome.to_ascii_lowercase();
        marcas.iter().any(|marca| nome.contains(marca))
    };
    let apks = versao.apks.iter();
    // Do mais certo ao que se deduz: o mesmo nome de antes, o único, o deste processador e o que não é de
    // nenhum outro.
    let grupos: [Vec<&Arquivo>; 4] = [
        apks.clone()
            .filter(|a| esperado.is_some_and(|e| modelo(&a.nome, numero) == e))
            .collect(),
        apks.clone().collect(),
        apks.clone()
            .filter(|a| diz(a, &DESTE_PROCESSADOR))
            .collect(),
        apks.filter(|a| !diz(a, &DESTE_PROCESSADOR) && !diz(a, &DE_OUTRO_PROCESSADOR))
            .collect(),
    ];
    let unico = grupos.iter().find(|grupo| grupo.len() == 1);
    let Some(arquivo) = unico.map(|grupo| grupo[0]) else {
        if versao.apks.is_empty() {
            return Ok(None);
        }
        let nomes = lista(versao.apks.iter().map(|a| a.nome.as_str()));
        return Err(format!(
            "a versão {} tem mais de um APK, e não dá para saber qual é o do app: ligue de novo com o \
             endereço do próprio arquivo, ou com o nome dele ({})",
            versao.tag, nomes
        ));
    };
    if arquivo.tamanho > MAIOR_APK {
        return Err(format!(
            "{} é grande demais para baixar por aqui",
            arquivo.nome
        ));
    }
    Ok(Some(arquivo))
}

/// De onde saem as versões de um app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origem {
    pub dono: String,
    pub repositorio: String,
    /// O começo das tags do app, que separa as versões dele das de outros produtos do repositório.
    pub comeco: String,
    /// O nome do APK, com `{versao}` no lugar do número.
    pub arquivo: String,
}

impl Origem {
    /// Entende o endereço colado, conferindo no GitHub que a versão existe e tem um APK. `arquivo` é o
    /// nome do APK, para quando a versão tem mais de um. Não guarda nada: quem chama mostra o que foi
    /// entendido e, se a pessoa quiser, liga.
    pub fn entender<R: Rede>(
        github: &GitHub<R>,
        colado: &str,
        arquivo: Option<&str>,
        cancelamento: &Cancelamento,
    ) -> Result<Origem, Falha> {
        let lido = Endereco::ler(colado)?;
        let inicio = inicio_do_numero(&lido.tag).ok_or_else(|| {
            format!(
                "a versão {} não tem número, e sem ele não dá para saber qual é a mais nova",
                lido.tag
            )
        })?;
        let comeco = &lido.tag[..inicio];
        let repositorio = (lido.dono.as_str(), lido.repositorio.as_str());
        let versao = github.versao(repositorio, &lido.tag, cancelamento)?;
        let versao = versao.ok_or_else(|| {
            format!(
                "o GitHub não tem a versão {} em {}/{}, ou o repositório não é público",
                lido.tag, lido.dono, lido.repositorio
            )
        })?;
        let escolhido = match arquivo.or(lido.arquivo.as_deref()) {
            Some(nome) => {
                let achado = versao.apks.iter().find(|a| a.nome == nome);
                Some(achado.ok_or_else(|| {
                    format!("a versão {} não tem o arquivo {}", lido.tag, termo(nome))
                })?)
            }
            None => escolher(&versao, comeco, None)?,
        };
        let escolhido =
            escolhido.ok_or_else(|| format!("a versão {} não tem um APK", versao.tag))?;
        Ok(Origem {
            arquivo: modelo(&escolhido.nome, &lido.tag[inicio..]),
            comeco: comeco.to_owned(),
            dono: lido.dono,
            repositorio: lido.repositorio,
        })
    }

    fn repositorio(&self) -> (&str, &str) {
        (&self.dono, &self.repositorio)
    }

    /// O número da tag, se ela é de uma versão deste app.
    fn numero(&self, tag: &str) -> Option<Numero> {
        Numero::ler(tag.strip_prefix(&self.comeco)?)
    }
}

/// Uma versão mais nova que a instalada, pronta para baixar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Novidade {
    pub tag: String,
    /// A tag sem o começo.
    pub versao: String,
    /// Marcada no GitHub como prévia. Muitos apps só publicam assim, e por isso não a deixa de fora.
    pub previa: bool,
    pub arquivo: Arquivo,
    /// De onde ela sai.
    pub origem: Origem,
}

/// Como uma procura terminou.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Procurada<N> {
    Nova(N),
    /// Não há nenhuma mais nova.
    #[default]
    Nenhuma,
    /// Há uma mais nova, que não serve aqui.
    Recusada {
        versao: String,
        motivo: String,
    },
    /// Há uma mais nova publicada, ainda sem o arquivo para este computador.
    SemArquivo {
        versao: String,
    },
}

/// O que dizer de uma versão que há e não serve aqui.
pub fn recusada(versao: &str, de_quem: &str, motivo: &str) -> String {
    format!(
        "saiu a versão {} {de_quem}, e ela não serve aqui: {motivo}",
        termo(versao)
    )
}

/// O que dizer de uma versão publicada que ainda não dá para baixar.
pub fn sem_arquivo(versao: &str, de_quem: &str) -> String {
    format!(
        "a versão {} {de_quem} foi publicada, e ainda não tem o arquivo para este computador",
        termo(versao)
    )
}

impl<N> Procurada<N> {
    /// O que se faz com a nova, se há uma.
    pub fn seguir<T, E>(self, fazer: impl FnOnce(N) -> Result<T, E>) -> Result<Procurada<T>, E> {
        Ok(match self {
            Procurada::Nova(nova) => Procurada::Nova(fazer(nova)?),
            Procurada::Nenhuma => Procurada::Nenhuma,
            Procurada::Recusada { versao, motivo } => Procurada::Recusada { versao, motivo },
            Procurada::SemArquivo { versao } => Procurada::SemArquivo { versao },
        })
    }

    pub fn nova(self) -> Option<N> {
        match self {
            Procurada::Nova(nova) => Some(nova),
            _ => None,
        }
    }
}

impl<N> Procurada<Option<N>> {
    /// A que se achou e não foi preciso pôr conta como nenhuma.
    pub(crate) fn se_houve(self) -> Procurada<N> {
        match self {
            Procurada::Nova(Some(nova)) => Procurada::Nova(nova),
            Procurada::Nova(None) | Procurada::Nenhuma => Procurada::Nenhuma,
            Procurada::Recusada { versao, motivo } => Procurada::Recusada { versao, motivo },
            Procurada::SemArquivo { versao } => Procurada::SemArquivo { versao },
        }
    }
}

/// O que a procura de um app achou.
pub type Achada = Result<Procurada<Novidade>, Falha>;

/// A origem de um app instalado, como está guardada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ligada {
    pub origem: Origem,
    /// As últimas versões baixadas que não serviam.
    recusadas: Vec<Recusada>,
    /// A última procura, em segundos desde 1970, com ou sem resposta.
    procurada_em: Option<i64>,
    /// A tag mais nova que a última procura achou.
    achada: Option<String>,
    /// O nome da versão de que a pessoa voltou. A procura que a janela faz sozinha só anuncia uma maior.
    dispensada: Option<String>,
}

/// Uma versão que não é oferecida de novo, a não ser que o arquivo dela mude.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Recusada {
    tag: String,
    /// A `Arquivo::marca` do que foi baixado.
    arquivo: String,
    /// Por que ela não serviu.
    motivo: String,
}

impl Ligada {
    fn ler(texto: &str) -> Resultado<Ligada> {
        let lida = json::valor(texto)?;
        let opcional = |nome: &str| {
            let texto = lida.campo(nome).and_then(Valor::como_texto);
            texto.map(str::to_owned)
        };
        let campo = |nome: &str| opcional(nome).ok_or_else(|| format!("sem {nome}"));
        let inteiro = |nome: &str| lida.campo(nome).and_then(Valor::como_inteiro);
        if campo("formato")? != FORMATO {
            return Err("não é uma origem de versões guardada pelo Instalador".into());
        }
        let recusadas = lida.campo("recusadas").and_then(Valor::como_lista);
        let recusadas = recusadas.unwrap_or_default().iter().filter_map(|r| {
            let texto = |nome| r.campo(nome)?.como_texto().map(str::to_owned);
            Some(Recusada {
                tag: texto("tag")?,
                arquivo: texto("arquivo")?,
                // As recusadas por uma versão antiga do APK Runtime não o têm.
                motivo: texto("motivo").unwrap_or_else(|| "não serviu quando foi baixada".into()),
            })
        });
        Ok(Ligada {
            origem: Origem {
                dono: campo("dono")?,
                repositorio: campo("repositorio")?,
                comeco: campo("comeco")?,
                arquivo: campo("arquivo")?,
            },
            recusadas: recusadas.collect(),
            procurada_em: inteiro("procurada_em"),
            achada: opcional("achada"),
            dispensada: opcional("dispensada"),
        })
    }

    fn escrever(&self) -> String {
        let recusadas = self.recusadas.iter().map(|r| {
            let [tag, arquivo, motivo] = [&r.tag, &r.arquivo, &r.motivo].map(|t| json::texto(t));
            format!("{{\"tag\": {tag}, \"arquivo\": {arquivo}, \"motivo\": {motivo}}}")
        });
        let recusadas = recusadas.collect::<Vec<_>>().join(", ");
        let texto = |t: &str| Some(json::texto(t));
        let numero = |n: Option<i64>| n.map(|n| n.to_string());
        let campos = [
            ("formato", texto(FORMATO)),
            ("dono", texto(&self.origem.dono)),
            ("repositorio", texto(&self.origem.repositorio)),
            ("comeco", texto(&self.origem.comeco)),
            ("arquivo", texto(&self.origem.arquivo)),
            ("recusadas", Some(format!("[{recusadas}]"))),
            ("procurada_em", numero(self.procurada_em)),
            ("achada", self.achada.as_deref().and_then(texto)),
            ("dispensada", self.dispensada.as_deref().and_then(texto)),
        ];
        let campos: Vec<String> = campos
            .into_iter()
            .filter_map(|(nome, valor)| Some(format!("  \"{nome}\": {}", valor?)))
            .collect();
        format!("{{\n{}\n}}\n", campos.join(",\n"))
    }

    /// Se já passou um dia da última procura. Uma data no futuro é de quando o relógio estava errado.
    fn na_hora(&self, agora: i64) -> bool {
        self.procurada_em
            .is_none_or(|ultima| !(ultima..ultima.saturating_add(UM_DIA)).contains(&agora))
    }

    /// Se a tag é da versão de que a pessoa voltou, ou de uma mais velha.
    fn dispensou(&self, tag: &str) -> bool {
        let dispensada = self.dispensada.as_deref().and_then(Numero::achar);
        let numero = self.origem.numero(tag);
        dispensada.is_some_and(|dispensada| numero.is_some_and(|n| n <= dispensada))
    }

    /// A versão que a última procura achou, sem o começo da tag, se ainda é mais nova que a instalada.
    fn versao_nova(&self, instalado: &Registro) -> Option<String> {
        let tag = self.achada.as_ref()?;
        let numero = self.origem.numero(tag)?;
        let nova = Numero::achar(&instalado.nome_da_versao).is_none_or(|i| numero > i);
        nova.then(|| tag[self.origem.comeco.len()..].to_owned())
    }
}

/// O que a lista de apps mostra da origem de um deles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ligacao {
    pub origem: Origem,
    /// A que a última procura achou, se ainda é mais nova que a instalada.
    pub versao_nova: Option<String>,
}

/// A ligação do app instalado nesta pasta; nada se ele não está ligado, e erro se o arquivo não se lê.
pub(crate) fn ligacao(instalado: &Registro, pasta: &Path) -> Option<Resultado<Ligacao>> {
    let ligada = ler_ligada(pasta).transpose()?;
    Some(ligada.map(|ligada| Ligacao {
        versao_nova: ligada.versao_nova(instalado),
        origem: ligada.origem,
    }))
}

/// Um APK baixado para um app instalado, do mesmo pacote, e já examinado. Só serve para atualizar esse
/// app: a primeira instalação fixa a chave, e é sempre de um arquivo que a pessoa escolheu.
pub struct Baixada {
    exame: Exame,
    origem: Origem,
}

impl Baixada {
    /// O que mostrar antes de atualizar.
    pub fn exame(&self) -> &Exame {
        &self.exame
    }
}

impl From<Baixada> for (Exame, Origem) {
    fn from(baixada: Baixada) -> (Exame, Origem) {
        (baixada.exame, baixada.origem)
    }
}

impl Instalador {
    /// Guarda a origem na Instalação do app, no lugar da que houver. O cancelamento vale até ela ser guardada.
    pub fn ligar(
        &self,
        pacote: &str,
        origem: Origem,
        cancelamento: &Cancelamento,
    ) -> Resultado<()> {
        self.instalacao(pacote)?;
        let raiz = self.travar()?;
        cancelamento.conferir()?;
        let (_, pasta) = self.instalacao(pacote)?;
        let ligada = Ligada {
            origem,
            recusadas: Vec::new(),
            procurada_em: None,
            achada: None,
            dispensada: None,
        };
        guardar(&raiz, &pasta, &ligada)
    }

    /// Esquece a origem do app. Devolve a que havia. O cancelamento vale até ela sair.
    pub fn desligar(&self, pacote: &str, cancelamento: &Cancelamento) -> Resultado<Origem> {
        self.instalacao(pacote)?;
        let _raiz = self.travar()?;
        cancelamento.conferir()?;
        let (_, pasta) = self.instalacao(pacote)?;
        // O arquivo que não se lê também sai: senão não haveria como desfazer.
        let ligada = ler_ligada(&pasta);
        let arquivo = pasta.join(ARQUIVO);
        if arquivo.symlink_metadata().is_ok() {
            fs::remove_file(&arquivo).map_err(em(&arquivo))?;
        }
        ligada?
            .map(|ligada| ligada.origem)
            .ok_or_else(|| sem_origem(pacote))
    }

    /// A origem do app, se ele está ligado a uma. Não usa a rede.
    pub fn origem(&self, pacote: &str) -> Resultado<Option<Origem>> {
        let (_, pasta) = self.instalacao(pacote)?;
        Ok(ler_ligada(&pasta)?.map(|ligada| ligada.origem))
    }

    /// A versão que a última procura achou, sem o começo da tag, se ainda é mais nova que a instalada. É o
    /// sinal da lista de apps, e não usa a rede.
    pub fn versao_achada(&self, pacote: &str) -> Resultado<Option<String>> {
        let (registro, pasta) = self.instalacao(pacote)?;
        Ok(ler_ligada(&pasta)?.and_then(|ligada| ligada.versao_nova(&registro)))
    }

    /// Procura agora, a pedido da pessoa, uma versão mais nova do app. Nada é baixado.
    pub fn procurar<R: Rede>(
        &self,
        pacote: &str,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
    ) -> Achada {
        self.procurar_como(true, pacote, github, cancelamento)
    }

    fn procurar_como<R: Rede>(
        &self,
        a_pedido: bool,
        pacote: &str,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
    ) -> Achada {
        self.instalacao(pacote)?;
        github.conferir_a_espera()?;
        let mudar = |mudanca: &dyn Fn(&mut Ligada)| {
            let raiz = self.travar()?;
            let (registro, pasta) = self.instalacao(pacote)?;
            let mut ligada = ler_ligada(&pasta)?.ok_or_else(|| sem_origem(pacote))?;
            mudanca(&mut ligada);
            guardar(&raiz, &pasta, &ligada)?;
            Ok::<_, String>((registro, ligada))
        };
        // A procura conta antes de sair: a que falha, com a rede fora, também é a do dia.
        let (registro, ligada) = mudar(&|ligada| ligada.procurada_em = Some(agora()))?;
        let mut achada = github.procurar(&ligada, &registro.nome_da_versao, cancelamento);
        if let Ok(Procurada::Nova(nova)) = &achada
            && !a_pedido
            && ligada.dispensou(&nova.tag)
        {
            achada = Ok(Procurada::Nenhuma);
        }
        let guardado = mudar(&|atual| {
            // Enquanto a rede respondia, a pessoa pode ter ligado o app a outro endereço.
            if atual.origem != ligada.origem {
                return;
            }
            match &achada {
                Ok(Procurada::Nova(nova)) => atual.achada = Some(nova.tag.clone()),
                Ok(_) => atual.achada = None,
                Err(_) => {}
            }
        });
        let achada = achada?;
        guardado?;
        Ok(achada)
    }

    /// Procura nos apps ligados a uma origem que não foram procurados neste dia, para a janela aberta
    /// mostrar o sinal. Nada é baixado, e a versão de que a pessoa voltou não é anunciada. Devolve o que houve com cada app procurado, e para no primeiro
    /// limite do GitHub, que vale para todos.
    pub fn procurar_as_do_dia<R: Rede>(
        &self,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
    ) -> Resultado<Vec<(String, Achada)>> {
        let mut procurados = Vec::new();
        if github.conferir_a_espera().is_err() {
            return Ok(procurados);
        }
        for registro in self.listar()? {
            let pacote = registro.app.pacote;
            // O arquivo que não se lê aparece quando a pessoa pede a procura.
            let ligada = ler_ligada(&self.raiz.join(&pacote)).ok().flatten();
            if !ligada.is_some_and(|ligada| ligada.na_hora(agora())) {
                continue;
            }
            let achada = self.procurar_como(false, &pacote, github, cancelamento);
            let parar = matches!(achada, Err(Falha::Cancelada | Falha::Limite { .. }));
            procurados.push((pacote, achada));
            if parar {
                break;
            }
        }
        Ok(procurados)
    }

    /// Procura a versão mais nova do app e, se há uma, a baixa e examina, sem mexer no app. É para um pedido
    /// da pessoa. O que volta segue para `atualizar_baixada`; `ao_andar` recebe o andamento, na thread de
    /// quem chamou, e `cancelamento` vale até o fim. A que não serve é um erro com o motivo, e a próxima
    /// procura diz que ela foi recusada, se não há outra.
    pub fn baixar_da_origem<R: Rede>(
        &self,
        pacote: &str,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
        ao_andar: &mut dyn FnMut(Passo),
    ) -> Result<Procurada<Baixada>, Falha> {
        // Com o app aberto a atualização seria recusada no fim, depois do download inteiro.
        drop(self.fechada(pacote)?);
        ao_andar(Passo::Procurando);
        let achada = self.procurar(pacote, github, cancelamento)?;
        achada.seguir(|nova| {
            let dados = github.baixar(&nova, cancelamento, ao_andar)?;
            let exame =
                self.examinar_a_baixada(pacote, &nova, dados)
                    .map_err(|motivo| match self.recusar(pacote, &nova, &motivo) {
                        Ok(()) => format!("{motivo}. Ela não é oferecida de novo"),
                        Err(_) => motivo,
                    })?;
            cancelamento.conferir()?;
            Ok(Baixada {
                exame,
                origem: nova.origem,
            })
        })
    }

    /// O exame do que foi baixado, se é mesmo a versão nova do app: a assinatura diz de quem o APK é, e o que
    /// ele diz de si, e não a tag, diz qual ele é.
    fn examinar_a_baixada(
        &self,
        pacote: &str,
        nova: &Novidade,
        dados: Vec<u8>,
    ) -> Resultado<Exame> {
        let lido = Lido::dos_dados(PathBuf::from(&nova.arquivo.nome), dados)?;
        let (instalado, _) = self.instalacao(pacote)?;
        lido.conferir_que_atualiza(&instalado)?;
        let (tag, nome) = (&nova.versao, termo(&lido.apk.nome_da_versao));
        let numero = Numero::achar(&lido.apk.nome_da_versao);
        if numero.as_ref().map(|n| &n.partes) != Numero::ler(tag).as_ref().map(|n| &n.partes) {
            return Err(format!(
                "a versão {tag} de lá traz um APK que diz ser a {nome}. Se o app se numera de outro jeito \
                 nesse endereço, a versão nova tem de vir de um arquivo"
            ));
        }
        if numero <= Numero::achar(&instalado.nome_da_versao) {
            return Err(format!(
                "a versão {tag} de lá traz o APK da {nome}, que não é mais nova que a instalada"
            ));
        }
        self.examinar_lido(lido)
    }

    fn recusar(&self, pacote: &str, nova: &Novidade, motivo: &str) -> Resultado<()> {
        let raiz = self.travar()?;
        let (_, pasta) = self.instalacao(pacote)?;
        let Some(mut ligada) = ler_ligada(&pasta)? else {
            return Ok(());
        };
        ligada.recusadas.retain(|r| r.tag != nova.tag);
        ligada.recusadas.insert(
            0,
            Recusada {
                tag: nova.tag.clone(),
                arquivo: nova.arquivo.marca(),
                motivo: limpo(motivo, MAIOR_MENSAGEM),
            },
        );
        ligada.recusadas.truncate(MAIS_RECUSADAS);
        ligada.achada = None;
        guardar(&raiz, &pasta, &ligada)
    }

    /// Atualiza o app com o que foi baixado para ele, como `atualizar_examinado`.
    pub fn atualizar_baixada(
        &self,
        baixada: &Baixada,
        cancelamento: &Cancelamento,
    ) -> Resultado<Feito<Troca>> {
        self.atualizar_examinado(&baixada.exame, cancelamento)
    }
}

/// A pessoa voltou de uma versão para outra: a de que ela saiu deixa de ser anunciada sozinha. Sem conseguir
/// anotar isso, o sinal volta, e nada mais muda.
pub(crate) fn voltou(raiz: &Raiz, pasta: &Path, de: &Registro, para: &Registro) {
    let Ok(Some(mut ligada)) = ler_ligada(pasta) else {
        return;
    };
    let numero = |r: &Registro| Numero::achar(&r.nome_da_versao);
    ligada.dispensada = (numero(de) > numero(para)).then(|| de.nome_da_versao.clone());
    if ligada
        .achada
        .as_deref()
        .is_some_and(|a| ligada.dispensou(a))
    {
        ligada.achada = None;
    }
    let _ = guardar(raiz, pasta, &ligada);
}

fn sem_origem(pacote: &str) -> String {
    format!("{pacote} não está ligado a um endereço de versões")
}

fn ler_ligada(pasta: &Path) -> Resultado<Option<Ligada>> {
    let arquivo = pasta.join(ARQUIVO);
    match fs::read_to_string(&arquivo) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(em(&arquivo)(e)),
        Ok(texto) => Ligada::ler(&texto)
            .map(Some)
            .map_err(|e| format!("{}: {e}", arquivo.display())),
    }
}

fn guardar(_raiz: &Raiz, pasta: &Path, ligada: &Ligada) -> Resultado<()> {
    let provisorio = pasta.join(PROVISORIO);
    gravar(&provisorio, ligada.escrever().as_bytes())?;
    let arquivo = pasta.join(ARQUIVO);
    fs::rename(&provisorio, &arquivo).map_err(em(&arquivo))
}

#[cfg(test)]
pub(crate) mod testes;
