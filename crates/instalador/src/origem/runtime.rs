// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A versão nova do próprio APK Runtime (ADR 0049, DI.8): a mesma procura da origem de um app, no
//! repositório do projeto, e um download que só vale com a lista de arquivos assinada.
//!
//! **Quem manda é a assinatura e o número.** A lista é conferida com as chaves do Runtime em vigor, e o
//! número dela tem de passar do de todos os que já estão no computador. Quem tomar o repositório consegue,
//! no máximo, anunciar uma versão que é recusada depois do clique.

use std::fs::{self, File};
use std::io::{ErrorKind, Seek, Write};
use std::path::Path;
use std::time::Duration;

use instalacao::json::{self, Valor};
use sha2::{Digest, Sha256};

use super::{
    Cancelamento, Falha, GitHub, MAIOR_ESPERA, Numero, Rede, UM_DIA, VERSOES_CONFERIDAS, agora,
    arquivo_temporario, codificar, malformada,
};
use crate::runtimes::lista::{
    self, ChavePublica, Fonte, Lista, MAIOR_LISTA, Parte, eh_numero, sistema,
};
use crate::runtimes::{self, Runtimes};
use crate::{Feito, Resultado, em};

/// O repositório do projeto, e o começo das tags das versões dele.
const PROJETO: &str = "https://github.com/waldirjunior/apk-runtime";
const COMECO: &str = "v";

/// O arquivo do Runtime com as chaves públicas que assinam as versões seguintes.
pub const CHAVES: &str = "chaves-das-versoes";
/// O que ficou da última procura, na pasta dos Runtimes.
const PROCURA: &str = "procura.json";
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

/// Uma versão publicada do Runtime. O que ela diz só se sabe com a lista na mão.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publicada {
    pub numero: String,
    lista: String,
    /// O nome e o endereço de cada arquivo publicado com ela.
    anexos: Vec<(String, String)>,
}

/// O que se guarda da procura.
#[derive(Debug, Default)]
struct Procura {
    /// Em segundos desde 1970, com ou sem resposta.
    em: Option<i64>,
    achada: Option<String>,
    /// Até quando o GitHub pediu para esperar.
    espera_ate: Option<i64>,
}

impl Procura {
    /// O arquivo que não se lê conta como nenhum: a procura seguinte o refaz.
    fn ler(arquivo: &Path) -> Procura {
        let texto = fs::read_to_string(arquivo).unwrap_or_default();
        let Ok(lida) = json::valor(&texto) else {
            return Procura::default();
        };
        let inteiro = |nome: &str| lida.campo(nome).and_then(Valor::como_inteiro);
        let achada = lida.campo("achada").and_then(Valor::como_texto);
        Procura {
            em: inteiro("em"),
            achada: achada.filter(|n| eh_numero(n)).map(str::to_owned),
            espera_ate: inteiro("espera_ate"),
        }
    }

    fn escrever(&self) -> String {
        let campos = [
            Some(format!("\"formato\": \"{FORMATO}\"")),
            self.em.map(|em| format!("\"em\": {em}")),
            self.achada.as_ref().map(|n| format!("\"achada\": \"{n}\"")),
            self.espera_ate.map(|ate| format!("\"espera_ate\": {ate}")),
        ];
        let campos: Vec<String> = campos.into_iter().flatten().collect();
        format!("{{{}}}\n", campos.join(", "))
    }

    /// Se já passou um dia da última. Uma data no futuro é de quando o relógio estava errado.
    fn na_hora(&self, agora: i64) -> bool {
        self.em
            .is_none_or(|em| !(em..em.saturating_add(UM_DIA)).contains(&agora))
    }

    fn falta_esperar(&self, agora: i64) -> Option<i64> {
        let falta = self.espera_ate?.saturating_sub(agora);
        (1..=MAIOR_ESPERA).contains(&falta).then_some(falta)
    }
}

impl<R: Rede> GitHub<R> {
    /// A versão mais nova do Runtime que passa das deste computador e já tem a lista.
    fn do_runtime(
        &self,
        serve: &dyn Fn(&str) -> bool,
        cancelamento: &Cancelamento,
    ) -> Result<Option<Publicada>, Falha> {
        let caminho = format!("git/matching-refs/tags/{COMECO}");
        let Some(lidas) = self.api(do_projeto(), &caminho, cancelamento)? else {
            return Err(Falha::Outra(
                "o repositório do APK Runtime não está mais no GitHub".into(),
            ));
        };
        let lidas = lidas
            .como_lista()
            .ok_or_else(|| malformada("não é uma lista"))?;
        let mut novas: Vec<(Numero, String)> = lidas
            .iter()
            .filter_map(|tag| tag.campo("ref")?.como_texto())
            .filter_map(|tag| tag.strip_prefix("refs/tags/")?.strip_prefix(COMECO))
            .filter(|numero| eh_numero(numero) && serve(numero))
            .filter_map(|numero| Some((Numero::ler(numero)?, numero.to_owned())))
            .collect();
        novas.sort_by(|a, b| b.cmp(a));
        for (_, numero) in novas.into_iter().take(VERSOES_CONFERIDAS) {
            if let Some(publicada) = self.publicada(numero, cancelamento)? {
                return Ok(Some(publicada));
            }
        }
        Ok(None)
    }

    /// Os endereços dos arquivos da versão; nada se ela é prévia ou ainda não tem a lista, que é a última a
    /// ser enviada.
    fn publicada(
        &self,
        numero: String,
        cancelamento: &Cancelamento,
    ) -> Result<Option<Publicada>, Falha> {
        let caminho = format!("releases/tags/{}", codificar(&format!("{COMECO}{numero}")));
        let Some(lida) = self.api(do_projeto(), &caminho, cancelamento)? else {
            return Ok(None);
        };
        if lida.campo("prerelease") != Some(&Valor::Logico(false)) {
            return Ok(None);
        }
        let anexos = lida.campo("assets").and_then(Valor::como_lista);
        let anexos = anexos.ok_or_else(|| malformada("sem assets"))?;
        let texto = |de: &Valor, nome: &str| de.campo(nome)?.como_texto().map(str::to_owned);
        let anexos: Vec<(String, String)> = anexos
            .iter()
            .filter(|anexo| texto(anexo, "state").as_deref() == Some("uploaded"))
            .filter_map(|anexo| {
                Some((texto(anexo, "name")?, texto(anexo, "browser_download_url")?))
            })
            .collect();
        let lista = endereco(&anexos, &arquivo_da_lista(&numero));
        Ok(lista.map(|lista| Publicada {
            numero,
            lista,
            anexos,
        }))
    }

    fn lista(
        &self,
        publicada: &Publicada,
        chaves: &[ChavePublica],
        cancelamento: &Cancelamento,
    ) -> Result<Lista, Falha> {
        let mut assinada = Vec::new();
        let como = (&CABECALHOS[..], PRAZO_DA_LISTA, MAIOR_LISTA);
        let endereco = publicada.lista.clone();
        let resposta = self.pedir(endereco, como, cancelamento, &mut |pedaco| {
            assinada.extend_from_slice(pedaco);
            Ok(())
        })?;
        conferir_estado(resposta.estado)?;
        let lista = Lista::conferir(&assinada, chaves)
            .map_err(|e| format!("a lista de arquivos da versão nova não serve: {e}"))?;
        // Uma lista verdadeira, de outra versão, no lugar da desta.
        if lista.numero != publicada.numero {
            return Err(Falha::Outra(format!(
                "a lista de arquivos da versão {} é a da {}",
                publicada.numero, lista.numero
            )));
        }
        Ok(lista)
    }

    /// Uma parte, num arquivo sem nome, conferida com a lista. `andar` recebe quantos bytes chegaram.
    fn parte(
        &self,
        publicada: &Publicada,
        parte: &Parte,
        cancelamento: &Cancelamento,
        andar: &mut dyn FnMut(u64),
    ) -> Result<File, Falha> {
        let nome = arquivo_da_parte(&publicada.numero, &parte.nome);
        let endereco = endereco(&publicada.anexos, &nome)
            .ok_or_else(|| format!("a versão {} não tem o arquivo {nome}", publicada.numero))?;
        let mut arquivo = arquivo_temporario()?;
        let (mut resumo, mut recebidos) = (Sha256::new(), 0);
        let como = (&CABECALHOS[..], PRAZO_DO_RUNTIME, parte.tamanho);
        let resposta = self.pedir(endereco, como, cancelamento, &mut |pedaco| {
            arquivo.write_all(pedaco).map_err(|e| {
                if e.kind() == ErrorKind::StorageFull {
                    let megas = parte.tamanho.div_ceil(1_000_000);
                    format!("falta espaço no disco para baixar {megas} MB")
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

fn endereco(anexos: &[(String, String)], nome: &str) -> Option<String> {
    let anexo = anexos.iter().find(|(n, _)| n == nome);
    anexo.map(|(_, endereco)| endereco.clone())
}

fn conferir_estado(estado: u16) -> Resultado<()> {
    match estado {
        200 => Ok(()),
        outro => Err(format!("o GitHub respondeu com o erro {outro}")),
    }
}

impl Runtimes {
    /// Se este Runtime sabe conferir uma versão nova. Sem chave nenhuma, não há o que procurar.
    pub fn sabe_atualizar(&self) -> bool {
        self.chaves().is_ok()
    }

    fn chaves(&self) -> Resultado<Vec<ChavePublica>> {
        let em_vigor = self.em_vigor().ok_or("não há Runtime instalado")?;
        let arquivo = em_vigor.join(CHAVES);
        let texto = fs::read_to_string(&arquivo).map_err(em(&arquivo))?;
        let chaves = lista::chaves(&texto).map_err(|e| format!("{}: {e}", arquivo.display()))?;
        if chaves.is_empty() {
            return Err(
                "este APK Runtime ainda não tem a chave que confere as versões novas".into(),
            );
        }
        Ok(chaves)
    }

    /// O número da versão que a última procura achou, se ainda é mais nova que as deste computador. É o sinal
    /// da janela, e não usa a rede.
    pub fn versao_achada(&self) -> Option<String> {
        let achada = Procura::ler(&self.caminho(PROCURA)).achada?;
        self.conferir_que_e_nova(&achada).ok()?;
        self.sabe_atualizar().then_some(achada)
    }

    /// Procura agora, a pedido da pessoa, uma versão mais nova do Runtime. Nada é baixado.
    pub fn procurar<R: Rede>(
        &self,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
    ) -> Result<Option<Publicada>, Falha> {
        self.chaves()?;
        let arquivo = self.caminho(PROCURA);
        let mut procura = Procura::ler(&arquivo);
        if let Some(segundos) = procura.falta_esperar(agora()) {
            return Err(Falha::Limite { segundos });
        }
        // A procura conta antes de sair: a que falha, com a rede fora, também é a do dia.
        procura.em = Some(agora());
        self.guardar(PROCURA, &procura.escrever())?;
        let serve = |numero: &str| self.conferir_que_e_nova(numero).is_ok();
        let achada = github.do_runtime(&serve, cancelamento);
        match &achada {
            Ok(nova) => procura.achada = nova.as_ref().map(|n| n.numero.clone()),
            Err(Falha::Limite { segundos }) => procura.espera_ate = Some(agora() + segundos),
            Err(_) => return achada,
        }
        self.guardar(PROCURA, &procura.escrever())?;
        achada
    }

    /// A procura que a janela aberta faz sozinha, no máximo uma por dia. Nada se não é a hora.
    pub fn procurar_a_do_dia<R: Rede>(
        &self,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
    ) -> Result<Option<Publicada>, Falha> {
        let procura = Procura::ler(&self.caminho(PROCURA));
        let agora = agora();
        if !self.sabe_atualizar()
            || !procura.na_hora(agora)
            || procura.falta_esperar(agora).is_some()
        {
            return Ok(None);
        }
        self.procurar(github, cancelamento)
    }

    /// De onde sai cada parte da versão: do disco, a que é igual à de um Runtime que já está nele, e do GitHub,
    /// as outras.
    fn reunir<R: Rede>(
        &self,
        github: &GitHub<R>,
        publicada: &Publicada,
        lista: &Lista,
        cancelamento: &Cancelamento,
        ao_andar: &mut dyn FnMut(Passo),
    ) -> Result<Vec<Fonte>, Falha> {
        let no_disco: Vec<_> = lista.partes.iter().map(|p| self.que_tem(p)).collect();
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

    /// Procura a versão mais nova do Runtime e, se há uma, a baixa, confere e põe em vigor. Só vêm da rede as
    /// partes que não estão no disco. É para um pedido
    /// da pessoa. Em qualquer falha, o que está em vigor não muda. `ao_andar` recebe o andamento na thread de
    /// quem chamou. Devolve o número da que entrou, com a ressalva de `instalar`; nada se não há versão nova.
    pub fn atualizar<R: Rede>(
        &self,
        github: &GitHub<R>,
        cancelamento: &Cancelamento,
        ao_andar: &mut dyn FnMut(Passo),
    ) -> Result<Option<Feito<String>>, Falha> {
        let chaves = self.chaves()?;
        ao_andar(Passo::Procurando);
        let Some(publicada) = self.procurar(github, cancelamento)? else {
            return Ok(None);
        };
        let lista = github.lista(&publicada, &chaves, cancelamento)?;
        let fontes = self.reunir(github, &publicada, &lista, cancelamento, ao_andar)?;
        let andar = std::cell::RefCell::new(ao_andar);
        let instalada = self.instalar_publicada(
            &lista,
            fontes,
            &|| cancelamento.cancelado(),
            &|passo, fracao| (andar.borrow_mut())(Passo::Instalando(passo, fracao)),
        );
        if instalada.is_err() {
            cancelamento.conferir()?;
        }
        Ok(Some(Feito {
            feito: lista.numero,
            ressalva: instalada?.ressalva,
        }))
    }
}

#[cfg(test)]
#[path = "runtime_testes.rs"]
mod testes;
