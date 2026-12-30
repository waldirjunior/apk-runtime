// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os Runtimes instalados na máquina, um por versão, e qual deles está em vigor (ADR 0047).
//!
//! Cada versão é uma pasta que não muda depois de aparecer. Um link, `atual`, diz qual vale, e é por ele
//! que os Lançadores acham o Runtime: renomear um link novo por cima do velho passa todos de uma vez, sem
//! tocar neles. A versão que estava em vigor fica para `voltar`; as outras saem quando nenhum app as usa.

pub(crate) mod estado;
pub(crate) mod leitura;
pub mod lista;

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Mutex, PoisonError};

use host::pastas;
use host::permissoes::executavel;
use instalacao::runtime::{JANELA, conferir, tomar, usar};
use sha2::{Digest, Sha256};

use self::estado::Estado;
use self::leitura::Leitura;
use self::lista::{Fonte, Lista, Parte, hexadecimal};
use crate::origem::runtime::PROCURA;
use crate::origem::{DESISTIU, Numero};
use crate::{Feito, Resultado, TEMPORARIA, em, escrever, quarentena};

/// O link para a versão em vigor.
const ATUAL: &str = "atual";
/// O arquivo com o nome da versão que estava em vigor antes.
const ANTERIOR: &str = "anterior";
/// O que uma troca de versão ainda tem a fazer: a versão que sai e a que entra, uma por linha.
const TROCA: &str = "troca";
/// O que se sabe dos Runtimes que já entraram, e o que se saberá quando a troca anotada valer.
const ESTADO: &str = "estado";
const ESTADO_DA_TROCA: &str = "estado-da-troca";
/// O programa do pacote que faz o macOS conferir o código de uma pasta, sem executar nada dela.
const PREPARADOR: &str = "system/bin/preparar-codigo";
/// O arquivo do pacote que diz de que commit ele saiu.
const COMMIT: &str = "commit";
/// O arquivo do pacote com o número dele, que diz qual de dois é mais novo (ADR 0049).
const NUMERO: &str = "versao";
/// Quantas letras do commit e do resumo do conteúdo vão no nome da versão.
const LETRAS: usize = 12;

pub struct Runtimes {
    pasta: PathBuf,
    /// A versão que este processo segura, com o que a segura.
    uso: Mutex<Option<(PathBuf, File)>>,
}

/// Uma versão instalada.
#[derive(Debug, PartialEq, Eq)]
pub struct Versao {
    pub nome: String,
    pub papel: Papel,
    pub em_uso: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Papel {
    EmVigor,
    /// A que `voltar` põe em vigor.
    Anterior,
    /// Só está aqui porque um app aberto a usa.
    DeSaida,
}

/// Quem mais, além deste processo, pode estar usando uma versão.
#[derive(Clone, Copy)]
enum Outros {
    /// Este processo é a janela.
    Apps,
    AppsOuJanela,
}

/// Para que uma versão entra em vigor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Para {
    Atualizar,
    /// Só porque a em vigor tem arquivos mudados.
    Consertar,
    /// Porque a pessoa pediu a guardada.
    Voltar,
    /// Porque a pessoa pediu a que tinha escolhido, e que um conserto trocou por outra.
    Repor,
}

/// O nome da versão que entrou em vigor e o da que saiu, se saiu uma.
pub type Entrada = (String, Option<String>);

/// O que uma instalação está fazendo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passo {
    Copiando,
    /// O macOS confere o código da cópia.
    Conferindo,
}

/// Por que o Runtime que vem com o programa da janela tem de ser instalado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falta {
    /// Não há nenhum em vigor.
    Nenhum,
    /// Falta um pedaço do que está em vigor.
    Incompleto,
    /// O que está em vigor é mais velho, e a pessoa não voltou a ele de um tão novo quanto este.
    MaisVelho,
}

/// Quanto da instalação cada parte costuma levar, para o andamento não parar nem correr: ler o pacote,
/// copiá-lo, ler a cópia e a conferência do macOS.
const PESOS: [f64; 4] = [0.15, 0.25, 0.1, 0.5];

/// Diz a que ponto a instalação chegou, de 0 a 1.
struct Andamento<'a> {
    dizer: &'a dyn Fn(Passo, f64),
    /// Se a pessoa desistiu.
    cancelado: &'a dyn Fn() -> bool,
    /// O tamanho do pacote, em bytes.
    total: u64,
}

impl Andamento<'_> {
    /// Erro se a pessoa desistiu.
    fn seguir(&self) -> Resultado<()> {
        match (self.cancelado)() {
            true => Err(DESISTIU.into()),
            false => Ok(()),
        }
    }

    /// Quem conta os bytes de uma das partes, e para nela se a pessoa desistiu.
    fn parte(&self, qual: usize) -> impl FnMut(u64) -> Resultado<()> {
        let antes: f64 = PESOS[..qual].iter().sum();
        let mut feitos = 0;
        move |bytes| {
            feitos += bytes;
            let fracao = feitos as f64 / self.total.max(1) as f64;
            (self.dizer)(Passo::Copiando, antes + PESOS[qual] * fracao.min(1.0));
            self.seguir()
        }
    }

    fn conferencia(&self, fracao: f64) {
        let antes: f64 = PESOS[..3].iter().sum();
        (self.dizer)(Passo::Conferindo, antes + PESOS[3] * fracao.clamp(0.0, 1.0));
    }
}

impl Runtimes {
    pub fn novo(pasta: PathBuf) -> Runtimes {
        Runtimes {
            pasta,
            uso: Mutex::default(),
        }
    }

    /// Segura a versão em vigor, se há uma, até este processo terminar: a janela carregou o código dela, e outro
    /// comando não a apaga. Quem já segura uma continua com ela, porque a que entrou depois não é a que carregou.
    pub fn prender(&self) -> Resultado<()> {
        let mut uso = self.uso.lock().unwrap_or_else(PoisonError::into_inner);
        if uso.is_none()
            && let Some(atual) = self.atual()
        {
            let pasta = self.pasta.join(atual);
            let posse = usar(&pasta)?;
            *uso = Some((pasta, posse));
        }
        Ok(())
    }

    /// Faz isto com a versão que este processo segura solta: presa por ele, ela não poderia ser refeita no lugar. É
    /// só para a troca, com a trava na mão, e assim nenhum outro comando a apaga enquanto isso. `fazer` recebe quem
    /// mais pode estar usando uma versão.
    fn soltando(&self, fazer: impl FnOnce(Outros) -> Resultado<()>) -> Resultado<()> {
        let mut uso = self.uso.lock().unwrap_or_else(PoisonError::into_inner);
        let pasta = uso.take().map(|(pasta, _)| pasta);
        let feito = fazer(match pasta {
            Some(_) => Outros::Apps,
            None => Outros::AppsOuJanela,
        });
        *uso = pasta.and_then(|pasta| {
            let posse = usar(&pasta).ok()?;
            Some((pasta, posse))
        });
        feito
    }

    /// O caminho do Runtime em vigor, que é o mesmo para todas as versões, se há uma.
    pub fn em_vigor(&self) -> Option<PathBuf> {
        let atual = self.pasta.join(ATUAL);
        atual.is_dir().then_some(atual)
    }

    /// Um arquivo do Instalador ao lado dos Runtimes.
    pub(crate) fn caminho(&self, nome: &str) -> PathBuf {
        self.pasta.join(nome)
    }

    /// Grava esse arquivo inteiro, na vez deste comando, com o que `conteudo` diz quando ela chega. Nada se ele
    /// não diz nada.
    pub(crate) fn guardar(
        &self,
        nome: &str,
        conteudo: impl FnOnce() -> Option<String>,
    ) -> Resultado<()> {
        let _trava = self.travar()?;
        match conteudo() {
            Some(conteudo) => self.gravar_inteiro(nome, &conteudo),
            None => Ok(()),
        }
    }

    /// O mesmo caminho, também enquanto não há nenhum.
    pub fn caminho_do_em_vigor(&self) -> PathBuf {
        self.pasta.join(ATUAL)
    }

    /// Se o Runtime dado, que vem com o programa da janela, tem de tomar o lugar do que está em vigor.
    pub fn falta(&self, do_programa: &Path) -> Option<Falta> {
        let Some(em_vigor) = self.em_vigor() else {
            return Some(Falta::Nenhum);
        };
        if !tem_tudo(&em_vigor) {
            return Some(Falta::Incompleto);
        }
        let estado = self.estado();
        let deste = numero_do(do_programa);
        let passa = |de: &Option<String>| ordem(&deste) > ordem(de);
        // Quem voltou não recebe a de que saiu por abrir o programa, mas abrir a que escolheu a traz de novo.
        let escolhida = estado.escolhida.is_some() && ordem(&deste) == ordem(&estado.escolhida);
        let serve = passa(&estado.numero) && (escolhida || passa(&estado.voltou_de));
        serve.then_some(Falta::MaisVelho)
    }

    /// O que se sabe dos Runtimes que já entraram, escrito numa troca. Não lê os Runtimes, a não ser na primeira
    /// vez, ou se o arquivo se estragou: aí ele é refeito, se nenhum comando está mexendo neles.
    pub(crate) fn estado(&self) -> Estado {
        if let Some(estado) = self.estado_escrito() {
            return estado;
        }
        let vez = File::open(&self.pasta).ok();
        let Some(_vez) = vez.filter(|pasta| pasta.try_lock().is_ok()) else {
            return self.deduzir();
        };
        // Um comando que parou no meio pode ter deixado a troca, e o estado, por concluir.
        let concluida = self.concluir_troca();
        self.estado_escrito().unwrap_or_else(|| {
            let estado = self.deduzir();
            // Sem conseguir, ele é deduzido de novo da próxima vez.
            let _ = concluida.and_then(|()| self.gravar_inteiro(ESTADO, &estado.escrever()));
            estado
        })
    }

    /// O estado, se o que está em vigor é o que ele diz.
    fn estado_escrito(&self) -> Option<Estado> {
        let estado = Estado::ler(&self.pasta.join(ESTADO));
        estado.filter(|estado| estado.em_vigor == self.atual())
    }

    /// O estado que os Runtimes mostram. O maior número e as chaves só saem dos que estão inteiros, somados ao
    /// que estava escrito, se dá para ler. Um guardado inteiro e mais novo é o de que a pessoa voltou.
    fn deduzir(&self) -> Estado {
        let escrito = Estado::ler(&self.pasta.join(ESTADO)).unwrap_or_default();
        let atual = self.atual();
        let numero = |nome: &String| numero_do(&self.pasta.join(nome));
        let mut estado = Estado {
            numero: atual.as_ref().and_then(numero),
            em_vigor: atual.clone(),
            voltou_de: None,
            escolhida: None,
            ..escrito
        };
        let guardado = self.anterior().filter(|nome| self.confere(nome));
        let inteiro = atual.filter(|nome| self.confere(nome));
        for nome in [&guardado, &inteiro].into_iter().flatten() {
            estado.contar(&self.pasta.join(nome));
        }
        // De uma que já estava aqui, valem as marcas de agora.
        for nome in [self.atual(), self.anterior()].into_iter().flatten() {
            if let Ok(marcas) = marcas(&self.pasta.join(&nome)) {
                estado.marcas.entry(nome).or_insert(marcas);
            }
        }
        let do_guardado = guardado.as_ref().and_then(numero);
        estado.voltou_de = do_guardado.filter(|n| Numero::ler(n) > ordem(&estado.numero));
        estado
    }

    /// O número do Runtime em vigor, se ele diz: os de antes do ADR 0049 não dizem.
    pub fn numero_em_vigor(&self) -> Option<String> {
        self.estado().numero
    }

    pub fn versao_em_vigor(&self) -> Option<String> {
        self.atual()
    }

    /// Instala o Runtime do pacote e o põe em vigor. Devolve a versão dele e a que saiu, se saiu uma; a
    /// ressalva diz o que da que saiu ficou no disco.
    pub fn instalar(&self, pacote: &Path) -> Resultado<Feito<Entrada>> {
        self.instalar_dizendo(pacote, &|_, _| ())
    }

    /// O mesmo, dizendo o passo e quanto já foi, de 0 a 1. Pode parar em qualquer ponto: o que ficar pela
    /// metade não entra em vigor, e o próximo comando o apaga.
    pub fn instalar_dizendo(
        &self,
        pacote: &Path,
        dizer: &dyn Fn(Passo, f64),
    ) -> Resultado<Feito<Entrada>> {
        let trava = self.travar()?;
        self.instalar_na_vez(&trava, pacote, Para::Atualizar, &|| false, dizer)
    }

    /// Instala o Runtime do pacote só se ele ainda falta, como `falta` diz. Isso é visto na vez deste comando:
    /// enquanto ele esperava, outro pode ter posto em vigor um mais novo. Nada se não falta mais.
    pub fn instalar_se_falta(
        &self,
        pacote: &Path,
        dizer: &dyn Fn(Passo, f64),
    ) -> Resultado<Option<Feito<Entrada>>> {
        let trava = self.travar()?;
        let para = match self.falta(pacote) {
            None => return Ok(None),
            Some(Falta::Incompleto) => Para::Consertar,
            Some(Falta::Nenhum | Falta::MaisVelho) => Para::Atualizar,
        };
        self.instalar_na_vez(&trava, pacote, para, &|| false, dizer)
            .map(Some)
    }

    /// Põe o Runtime do pacote no lugar do que está em vigor e tem arquivos mudados. Isso é visto de novo na vez
    /// deste comando: nada se outro já o consertou, e erro se um app o usa.
    pub fn instalar_no_conserto(
        &self,
        pacote: &Path,
        cancelado: &dyn Fn() -> bool,
        dizer: &dyn Fn(Passo, f64),
    ) -> Resultado<Option<Feito<Entrada>>> {
        let trava = self.travar()?;
        if !self.falta_consertar(&trava, cancelado)? {
            return Ok(None);
        }
        self.instalar_na_vez(&trava, pacote, Para::Consertar, cancelado, dizer)
            .map(Some)
    }

    /// Põe o Runtime do pacote no lugar do que está em vigor, se ele é a versão que a pessoa tinha escolhido. Nada se
    /// não há mais uma escolhida.
    pub fn instalar_a_escolhida(
        &self,
        pacote: &Path,
        cancelado: &dyn Fn() -> bool,
        dizer: &dyn Fn(Passo, f64),
    ) -> Resultado<Option<Feito<Entrada>>> {
        let trava = self.travar()?;
        let escolhida = self.estado().escolhida;
        if escolhida.is_none() || escolhida != numero_do(pacote) {
            return Ok(None);
        }
        self.instalar_na_vez(&trava, pacote, Para::Repor, cancelado, dizer)
            .map(Some)
    }

    /// Se o Runtime em vigor ainda tem arquivos mudados. Erro se um app o usa.
    fn falta_consertar(&self, trava: &File, cancelado: &dyn Fn() -> bool) -> Resultado<bool> {
        if self.em_vigor_confere(cancelado)? {
            return Ok(false);
        }
        self.sem_nenhum_app(trava).map(|()| true)
    }

    /// Erro se um app usa o Runtime em vigor.
    fn sem_nenhum_app(&self, _trava: &File) -> Resultado<()> {
        match self.atual() {
            Some(atual) => {
                self.soltando(|outros| tomar_versao(&self.pasta.join(atual), outros).map(drop))
            }
            None => Ok(()),
        }
    }

    fn instalar_na_vez(
        &self,
        _trava: &File,
        pacote: &Path,
        para: Para,
        cancelado: &dyn Fn() -> bool,
        dizer: &dyn Fn(Passo, f64),
    ) -> Resultado<Feito<Entrada>> {
        conferir(pacote)?;
        let andamento = Andamento {
            dizer,
            cancelado,
            total: tamanho(pacote)?,
        };
        let versao = versao_dizendo(pacote, &mut andamento.parte(0))?;
        let destino = self.pasta.join(&versao);
        // O nome sai do conteúdo: se ele não confere, ou se a marca de executável de um arquivo mudou, a pasta foi
        // mexida depois de instalada. Ela serve aos apps até a nova ficar pronta.
        let mexida = destino.is_dir() && !mesmo_runtime(&destino, &versao, pacote);
        if mexida {
            self.soltando(|outros| tomar_versao(&destino, outros).map(drop))?;
        }
        if mexida || !destino.is_dir() {
            self.montar(|nova| {
                copiar(pacote, nova, &andamento)?;
                if versao_dizendo(nova, &mut andamento.parte(2))? != versao {
                    return Err(format!("{}: mudou durante a cópia", pacote.display()));
                }
                quarentena::tirar(nova)?;
                preparar(nova, &andamento);
                andamento.seguir()?;
                self.soltando(|outros| por_no_lugar(nova, &destino, outros))
            })?;
        }
        self.por_em_vigor(versao, para)
    }

    /// A pasta de um Runtime deste computador que tem a parte inteira, igual à da lista. Nenhuma, se `cancelado`
    /// no meio da leitura.
    pub fn que_tem(&self, parte: &Parte, cancelado: &dyn Fn() -> bool) -> Option<PathBuf> {
        let instaladas = [self.atual(), self.anterior()].into_iter().flatten();
        let mut pastas = instaladas.map(|nome| self.pasta.join(nome));
        pastas.find(|pasta| parte.esta_em(pasta, cancelado))
    }

    /// Instala a versão da lista, já conferida, com uma fonte para cada parte, e a põe em vigor. É o mesmo
    /// caminho de `instalar`: até o fim, o que está em vigor não muda. `cancelado` vale até a versão nova
    /// ficar pronta. Devolve a versão dela e a que saiu; nada se outro comando já a tinha posto ou, no conserto, se
    /// já tinha consertado a em vigor.
    pub fn instalar_publicada(
        &self,
        lista: &Lista,
        fontes: Vec<Fonte>,
        para: Para,
        cancelado: &dyn Fn() -> bool,
        dizer: &dyn Fn(Passo, f64),
    ) -> Resultado<Option<Feito<Entrada>>> {
        let trava = self.travar()?;
        // De novo, agora que ninguém mais instala nada.
        if para == Para::Consertar && !self.falta_consertar(&trava, cancelado)? {
            return Ok(None);
        }
        let leitura = Leitura::nova(self, cancelado);
        // Refazer a que a pessoa usa, ou usava, não traz uma mais velha, mesmo se outra maior já entrou.
        let a_dela = match para {
            Para::Consertar => leitura.e_a_da_pessoa(&lista.numero),
            Para::Repor => leitura.e_a_escolhida(&lista.numero),
            Para::Atualizar | Para::Voltar => false,
        };
        if !a_dela && let Some(motivo) = leitura.por_que_nao(&lista.numero)? {
            let ja_entrou =
                leitura.e_a_em_vigor(&lista.numero) && self.em_vigor_confere(cancelado)?;
            return if ja_entrou { Ok(None) } else { Err(motivo) };
        }
        let andamento = Andamento {
            dizer,
            cancelado,
            total: lista.tamanho_instalado(),
        };
        let versao = self.montar(|nova| {
            lista.montar(fontes, nova, &mut andamento.parte(1))?;
            conferir_com_a_janela(nova)?;
            if numero_do(nova).as_ref() != Some(&lista.numero) {
                return Err("a versão nova diz outro número que não o da lista dela".into());
            }
            let versao = versao_dizendo(nova, &mut andamento.parte(2))?;
            quarentena::tirar(nova)?;
            preparar(nova, &andamento);
            andamento.seguir()?;
            let destino = self.pasta.join(&versao);
            // Uma que saiu de vigor e ainda espera um app fechar.
            if destino.is_dir() && mesmo_runtime(&destino, &versao, nova) {
                pastas::apagar(nova)?;
            } else {
                self.soltando(|outros| por_no_lugar(nova, &destino, outros))?;
            }
            Ok(versao)
        })?;
        self.por_em_vigor(versao, para).map(Some)
    }

    fn por_em_vigor(&self, versao: String, para: Para) -> Resultado<Feito<Entrada>> {
        let Feito { feito, ressalva } = self.trocar(&versao, para)?;
        Ok(Feito {
            feito: (versao, feito),
            ressalva,
        })
    }

    fn esquecer_a_procura(&self) {
        // Sem conseguir, a procura do dia seguinte a refaz.
        let _ = fs::remove_file(self.pasta.join(PROCURA));
    }

    /// Erro se a versão com este número tem de tomar o lugar da em vigor, e um app a usa.
    pub fn conferir_que_da_para_por(&self, numero: &str) -> Resultado<()> {
        let trava = self.travar()?;
        match self.numero_em_vigor().as_deref() == Some(numero) {
            true => self.sem_nenhum_app(&trava),
            false => Ok(()),
        }
    }

    /// Erro se um app usa o Runtime em vigor. Refazê-lo pede os apps fechados, e isso é dito antes do download.
    pub fn conferir_que_da_para_consertar(&self) -> Resultado<()> {
        self.sem_nenhum_app(&self.travar()?)
    }

    /// Se todos os arquivos do Runtime em vigor são os que foram instalados. Lê o Runtime inteiro; erro se
    /// `cancelado` no meio.
    pub fn em_vigor_confere(&self, cancelado: &dyn Fn() -> bool) -> Resultado<bool> {
        match self.atual() {
            Some(nome) => self.confere_ou_para(&nome, cancelado),
            None => Ok(false),
        }
    }

    /// Se a versão está como foi instalada: o nome dela sai do conteúdo, e as marcas de executável são as de quando
    /// ela entrou.
    fn confere(&self, nome: &str) -> bool {
        self.confere_ou_para(nome, &|| false) == Ok(true)
    }

    fn confere_ou_para(&self, nome: &str, cancelado: &dyn Fn() -> bool) -> Resultado<bool> {
        let versao = versao_ou_para(&self.pasta.join(nome), cancelado)?;
        Ok(versao.as_deref() == Some(nome) && self.tem_as_marcas(nome))
    }

    fn tem_as_marcas(&self, nome: &str) -> bool {
        let estado = Estado::ler(&self.pasta.join(ESTADO)).unwrap_or_default();
        let de_quando_entrou = estado.marcas.get(nome);
        de_quando_entrou.is_none_or(|m| marcas(&self.pasta.join(nome)).as_ref() == Ok(m))
    }

    /// Se o pacote é a versão em vigor como ela foi instalada, e serve para a refazer. Lê o pacote inteiro.
    pub(crate) fn e_o_em_vigor(
        &self,
        pacote: &Path,
        cancelado: &dyn Fn() -> bool,
    ) -> Resultado<bool> {
        let Some(atual) = self.atual() else {
            return Ok(false);
        };
        let versao = versao_ou_para(pacote, cancelado)?;
        let de_quando_entrou = self.estado().marcas.remove(&atual);
        Ok(versao == Some(atual) && de_quando_entrou.is_none_or(|m| marcas(pacote) == Ok(m)))
    }

    /// Dá a `fazer` o caminho de uma pasta temporária, e apaga o que ele deixar nela se falhar.
    fn montar<T>(&self, fazer: impl FnOnce(&Path) -> Resultado<T>) -> Resultado<T> {
        let nova = self.temporaria();
        fazer(&nova).inspect_err(|_| {
            // O que importa é por que não montou. O resto sai no próximo comando.
            let _ = pastas::apagar(&nova);
        })
    }

    /// Um caminho novo para um arquivo ou uma pasta que ainda não vale nada.
    fn temporaria(&self) -> PathBuf {
        (0..)
            .map(|n| format!("{TEMPORARIA}{}-{n}", std::process::id()))
            .map(|nome| self.pasta.join(nome))
            .find(|caminho| fs::symlink_metadata(caminho).is_err())
            .expect("os números não acabam")
    }

    /// O nome da versão guardada, a que `voltar` pode pôr em vigor.
    pub fn guardada(&self) -> Option<String> {
        // Uma troca que parou no meio ainda não disse qual é.
        self.estado();
        self.anterior()
    }

    /// Põe em vigor a versão guardada, se ela ainda é esta e está inteira, e a que estava em vigor passa a ser a
    /// guardada. Devolve a que saiu; nada se outro comando já tinha posto esta em vigor.
    pub fn voltar(&self, versao: &str) -> Resultado<Option<Feito<String>>> {
        self.voltar_para(versao, Para::Voltar)
    }

    /// O mesmo. No conserto, nada também se outro comando já consertou a em vigor, e erro se um app a usa.
    pub(crate) fn voltar_para(&self, versao: &str, para: Para) -> Resultado<Option<Feito<String>>> {
        let trava = self.travar()?;
        if self.atual().as_deref() == Some(versao)
            || para == Para::Consertar && !self.falta_consertar(&trava, &|| false)?
        {
            return Ok(None);
        }
        if self.anterior().as_deref() != Some(versao) {
            return Err(format!(
                "outro comando trocou o Runtime, e o {versao} não é mais o guardado: tente de novo"
            ));
        }
        if !self.confere(versao) {
            return Err(format!(
                "arquivos do Runtime guardado, {versao}, mudaram depois de instalados, e ele não pode voltar"
            ));
        }
        let Feito { feito, ressalva } = self.trocar(versao, para)?;
        Ok(Some(Feito {
            feito: feito.unwrap_or_default(),
            ressalva,
        }))
    }

    /// As versões instaladas: a em vigor, a anterior e as que ainda esperam um app fechar.
    pub fn listar(&self) -> Resultado<Vec<Versao>> {
        let (atual, anterior) = (self.atual(), self.anterior());
        let mut versoes: Vec<Versao> = self
            .nomes()?
            .into_iter()
            .map(|nome| Versao {
                papel: if Some(&nome) == atual.as_ref() {
                    Papel::EmVigor
                } else if Some(&nome) == anterior.as_ref() {
                    Papel::Anterior
                } else {
                    Papel::DeSaida
                },
                em_uso: tomar(&self.pasta.join(&nome)).is_none(),
                nome,
            })
            .collect();
        versoes.sort_by_key(|v| (v.papel as u8, v.nome.clone()));
        Ok(versoes)
    }

    /// Um comando por vez mexe nos Runtimes. Quem chega conclui a troca e apaga o que outro deixou no meio. O
    /// que não sai não o segura: fica para o próximo.
    fn travar(&self) -> Resultado<File> {
        fs::create_dir_all(&self.pasta).map_err(|e| nao_gravado(&self.pasta, e))?;
        let trava = File::open(&self.pasta).map_err(em(&self.pasta))?;
        trava.lock().map_err(em(&self.pasta))?;
        let _ = self.varrer();
        self.concluir_troca().map_err(|motivo| {
            format!("nada mudou agora, porque falta terminar a troca de versão anterior: {motivo}")
        })?;
        Ok(trava)
    }

    /// Apaga tudo o que ficou pela metade ou já saiu do lugar. O erro é o do primeiro que não saiu.
    fn varrer(&self) -> Resultado<()> {
        let mut primeiro = Ok(());
        for item in fs::read_dir(&self.pasta).map_err(em(&self.pasta))? {
            let item = item.map_err(em(&self.pasta))?.path();
            if nome_de(&item).starts_with(TEMPORARIA) {
                primeiro = primeiro.and(pastas::apagar(&item));
            }
        }
        primeiro
    }

    /// A troca vale quando o link novo toma o lugar do velho. O que falta depois, dizer qual é a anterior e o
    /// estado, está anotado antes, para quem vier concluir se parar no meio. Uma versão estragada não fica
    /// guardada: a anterior continua a ser a de antes.
    ///
    /// Devolve a que saiu, se saiu uma. O erro é de antes de a versão valer; o que não deu certo depois é a ressalva.
    fn trocar(&self, entra: &str, para: Para) -> Resultado<Feito<Option<String>>> {
        let sai = self.atual();
        let antes = self.estado_escrito().unwrap_or_else(|| self.deduzir());
        let inteira = sai.clone().filter(|nome| self.confere(nome));
        let estado = self.com_ela(entra, &antes, para, inteira.is_some());
        if sai.as_deref() == Some(entra) {
            let gravado = self.gravar_inteiro(ESTADO, &estado.escrever());
            return Ok(self.depois_da_troca(None, gravado));
        }
        self.gravar_inteiro(ESTADO_DA_TROCA, &estado.escrever())?;
        let anotacao = format!("{}\n{entra}\n", inteira.unwrap_or_default());
        self.gravar_inteiro(TROCA, &anotacao)?;
        let (novo, atual) = (self.temporaria(), self.pasta.join(ATUAL));
        let posto = pastas::ligar(Path::new(entra), &novo).and_then(|()| fs::rename(&novo, &atual));
        posto.map_err(|e| {
            let _ = fs::remove_file(&novo);
            let _ = fs::remove_file(self.pasta.join(TROCA));
            nao_gravado(&atual, e)
        })?;
        let concluida = self.sincronizar().and_then(|()| self.concluir_troca());
        Ok(self.depois_da_troca(sai, concluida))
    }

    /// A versão já está em vigor: o que falta não a desfaz. Sem a troca concluída, a guardada ainda não está dita, e
    /// nada é apagado.
    fn depois_da_troca(
        &self,
        saiu: Option<String>,
        concluida: Resultado<()>,
    ) -> Feito<Option<String>> {
        // O que se achou era comparado com o que havia.
        self.esquecer_a_procura();
        Feito {
            feito: saiu,
            ressalva: match concluida {
                Ok(()) => self.limpar(),
                Err(motivo) => Some(format!(
                    "a troca de versão valeu, e falta terminá-la: {motivo}"
                )),
            },
        }
    }

    /// O estado com esta versão, inteira, em vigor. A pessoa voltou se pediu a guardada, ou se pôs uma mais velha no
    /// lugar de uma `inteira`. Um conserto não é uma volta, nem desfaz a que houve: ela só deixa de valer com uma
    /// versão que não é mais velha que a de que a pessoa voltou. E, se põe outra no lugar da que ela tinha escolhido,
    /// a escolha fica anotada até ela voltar ou a pessoa instalar uma, mesmo a que já está em vigor.
    fn com_ela(&self, entra: &str, antes: &Estado, para: Para, inteira: bool) -> Estado {
        let pasta = self.pasta.join(entra);
        let mut estado = antes.clone();
        estado.contar(&pasta);
        estado.entradas += 1;
        estado
            .marcas
            .retain(|nome, _| self.pasta.join(nome).is_dir());
        if let Ok(marcas) = marcas(&pasta) {
            estado.marcas.insert(entra.to_owned(), marcas);
        }
        if antes.em_vigor.as_deref() == Some(entra) {
            // Pôr de novo a em vigor, sem ser um conserto, é ficar com ela.
            if para == Para::Atualizar {
                estado.escolhida = None;
            }
            return estado;
        }
        estado.em_vigor = Some(entra.to_owned());
        estado.numero = numero_do(&pasta);
        let em_uso =
            (para == Para::Consertar && antes.voltou_de.is_some()).then_some(&antes.numero);
        let escolhida = antes.escolhida.as_ref().or(em_uso.and_then(Option::as_ref));
        let de_volta = escolhida.is_some_and(|e| Numero::ler(e) == ordem(&estado.numero));
        let de_qual = match para {
            _ if de_volta && ordem(&antes.numero) > ordem(&antes.voltou_de) => &antes.numero,
            _ if de_volta => &antes.voltou_de,
            Para::Consertar => &antes.voltou_de,
            Para::Atualizar if !inteira => &None,
            Para::Atualizar | Para::Voltar | Para::Repor => &antes.numero,
        };
        let voltou = ordem(de_qual) > ordem(&estado.numero);
        estado.voltou_de = de_qual.clone().filter(|_| voltou);
        let falta_ela = para == Para::Consertar && !de_volta;
        estado.escolhida = escolhida.cloned().filter(|_| falta_ela);
        estado
    }

    /// Escreve o que falta de uma troca, se ela valeu. Enquanto isso não dá certo, nenhum comando muda nada.
    fn concluir_troca(&self) -> Resultado<()> {
        let troca = self.pasta.join(TROCA);
        let anotacao = match fs::read_to_string(&troca) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            outro => outro.map_err(em(&troca))?,
        };
        let (sai, entra) = anotacao.trim_end().split_once('\n').unwrap_or_default();
        if self.atual().as_deref() == Some(entra) {
            if !sai.is_empty() {
                self.gravar_inteiro(ANTERIOR, sai)?;
            }
            let anotado = self.pasta.join(ESTADO_DA_TROCA);
            if Estado::ler(&anotado).is_some_and(|e| e.em_vigor.as_deref() == Some(entra)) {
                let estado = self.pasta.join(ESTADO);
                fs::rename(&anotado, &estado).map_err(|e| nao_gravado(&estado, e))?;
                self.sincronizar()?;
            }
        }
        fs::remove_file(&troca).map_err(|e| nao_gravado(&troca, e))
    }

    /// Apaga as versões que não são a em vigor nem a anterior e que nenhum processo usa. A que entrou já
    /// vale: o que não sai é dito, e não desfaz nada.
    fn limpar(&self) -> Option<String> {
        let apagadas = self.nomes().and_then(|nomes| {
            let ficam = [self.atual(), self.anterior()];
            let saem = nomes
                .iter()
                .filter(|nome| !ficam.contains(&Some((*nome).clone())));
            let retiradas = saem.map(|nome| self.retirar(nome)).collect::<Vec<_>>();
            retiradas
                .into_iter()
                .collect::<Resultado<()>>()
                .and(self.varrer())
        });
        let motivo = apagadas.err()?;
        Some(format!(
            "uma versão antiga ainda ocupa espaço no disco, e sai na próxima atualização que conseguir \
             apagá-la: {motivo}"
        ))
    }

    /// Tira a versão do lugar, inteira, para ser apagada, se nenhum processo a usa.
    fn retirar(&self, versao: &str) -> Resultado<()> {
        let pasta = self.pasta.join(versao);
        let Some(_posse) = tomar(&pasta) else {
            return Ok(());
        };
        fs::rename(&pasta, self.temporaria()).map_err(|e| nao_gravado(&pasta, e))
    }

    fn atual(&self) -> Option<String> {
        let alvo = fs::read_link(self.pasta.join(ATUAL)).ok()?;
        let nome = nome_de(&alvo);
        self.pasta.join(&nome).is_dir().then_some(nome)
    }

    fn anterior(&self) -> Option<String> {
        let nome = fs::read_to_string(self.pasta.join(ANTERIOR)).ok()?;
        let serve = eh_versao(&nome) && self.pasta.join(&nome).is_dir();
        // Depois de voltar de uma estragada, ela é a em vigor, e não há outra.
        (serve && self.atual().as_ref() != Some(&nome)).then_some(nome)
    }

    fn nomes(&self) -> Resultado<Vec<String>> {
        let itens = match fs::read_dir(&self.pasta) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            outro => outro.map_err(em(&self.pasta))?,
        };
        Ok(itens
            .flatten()
            .filter(|item| item.file_type().is_ok_and(|t| t.is_dir()))
            .map(|item| nome_de(&item.path()))
            .filter(|nome| eh_versao(nome))
            .collect())
    }

    /// Põe o arquivo no lugar já com o conteúdo todo. Se não dá, não sobra nada dele.
    fn gravar_inteiro(&self, nome: &str, conteudo: &str) -> Resultado<()> {
        let (novo, arquivo) = (self.temporaria(), self.pasta.join(nome));
        let gravado = escrever(&novo, conteudo.as_bytes());
        let posto = gravado.and_then(|()| fs::rename(&novo, &arquivo));
        posto.map_err(|e| {
            let _ = fs::remove_file(&novo);
            nao_gravado(&arquivo, e)
        })?;
        self.sincronizar()
    }

    fn sincronizar(&self) -> Resultado<()> {
        File::open(&self.pasta)
            .and_then(|p| p.sync_all())
            .map_err(|e| nao_gravado(&self.pasta, e))
    }
}

/// O que dizer de um arquivo, ou de uma pasta, que não foi gravado.
fn nao_gravado(arquivo: &Path, erro: io::Error) -> String {
    match erro.kind() {
        io::ErrorKind::StorageFull => "falta espaço no disco: libere espaço e tente de novo".into(),
        _ => format!(
            "não deu para gravar {}: confira se ele ou a pasta dele estão bloqueados, ou se há outra coisa com \
             o nome dele, e tente de novo",
            em(arquivo)(erro)
        ),
    }
}

/// Se o Runtime tem um item de cada parte e a janela, sem ler o conteúdo.
fn tem_tudo(runtime: &Path) -> bool {
    conferir_com_a_janela(runtime).is_ok()
}

/// Erro se falta ao Runtime um item de uma das partes, ou a janela, que os apps não usam. Uma versão publicada tem
/// de ter tudo.
pub fn conferir_com_a_janela(runtime: &Path) -> Resultado<()> {
    conferir(runtime)?;
    if !runtime.join(JANELA).is_file() {
        return Err(format!(
            "o APK Runtime em {} está incompleto: falta {JANELA}",
            runtime.display()
        ));
    }
    Ok(())
}

/// Dá à pasta nova o nome dela. Se já há uma com ele, que foi mexida, as duas trocam de uma vez, e a outra
/// fica com o nome temporário, para ser apagada; erro se um app a usa.
fn por_no_lugar(nova: &Path, destino: &Path, outros: Outros) -> Resultado<()> {
    if !destino.is_dir() {
        return fs::rename(nova, destino).map_err(|e| nao_gravado(destino, e));
    }
    let _posse = tomar_versao(destino, outros)?;
    pastas::trocar(nova, destino).map_err(|e| nao_gravado(destino, e))
}

/// A posse da pasta de uma versão; erro se um app a usa.
fn tomar_versao(pasta: &Path, outros: Outros) -> Resultado<File> {
    let (quem, o_que_fechar) = match outros {
        Outros::Apps => ("um app aberto", "os apps"),
        Outros::AppsOuJanela => (
            "um app aberto ou pela janela do APK Runtime",
            "os apps e a janela",
        ),
    };
    tomar(pasta).ok_or_else(|| {
        let versao = nome_de(pasta);
        format!("o Runtime {versao} está em uso por {quem}; feche {o_que_fechar} e tente de novo")
    })
}

/// O macOS confere cada arquivo com código na primeira vez que ele é usado, e o usuário esperaria por isso
/// na primeira abertura. Aqui ele espera antes, com a versão nova ainda fora de vigor. Sem o preparo, o
/// Runtime funciona do mesmo jeito.
fn preparar(runtime: &Path, andamento: &Andamento) {
    if let Err(falha) = tentar_o_preparo(runtime, andamento) {
        eprintln!(
            "apk-runtime: a primeira abertura vai demorar mais, porque o preparo falhou: {falha}"
        );
    }
}

fn tentar_o_preparo(runtime: &Path, andamento: &Andamento) -> Resultado<()> {
    andamento.conferencia(0.0);
    let programa = runtime.join(PREPARADOR);
    if !programa.is_file() {
        return Err(format!("falta {PREPARADOR}"));
    }
    eprintln!("apk-runtime: o macOS está conferindo o Runtime novo; leva alguns segundos");
    let estado = rodar_o_preparador(&programa, runtime, andamento).map_err(em(&programa))?;
    if estado.success() {
        Ok(())
    } else {
        Err(estado.to_string())
    }
}

/// O preparador escreve uma linha por arquivo com código, com quanto já foi, em bytes, e o total. Se quem o
/// chamou termina antes, a linha seguinte não tem para onde ir, e ele também termina.
fn rodar_o_preparador(
    programa: &Path,
    runtime: &Path,
    andamento: &Andamento,
) -> io::Result<ExitStatus> {
    let mut processo = Command::new(programa)
        .arg(runtime)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let linhas = processo.stdout.take().map(BufReader::new);
    for linha in linhas.into_iter().flat_map(BufRead::lines) {
        let linha = linha?;
        let feito = linha.split_once(' ').and_then(|(feitos, total)| {
            let (feitos, total): (f64, f64) = (feitos.parse().ok()?, total.parse().ok()?);
            Some(feitos / total)
        });
        if let Some(fracao) = feito {
            andamento.conferencia(fracao);
        }
    }
    processo.wait()
}

/// O número na ordem das versões. Quem não tem número vem antes de todos.
fn ordem(numero: &Option<String>) -> Option<Numero> {
    Numero::ler(numero.as_deref()?)
}

/// O número da versão de um Runtime, se ele diz: os de antes do ADR 0049 não dizem.
pub fn numero_do(runtime: &Path) -> Option<String> {
    let texto = fs::read_to_string(runtime.join(NUMERO)).ok()?;
    Some(texto.trim().to_owned()).filter(|t| !t.is_empty())
}

/// O tamanho dos arquivos do pacote, em bytes.
fn tamanho(pacote: &Path) -> Resultado<u64> {
    let mut total = 0;
    for relativo in arquivos(pacote)? {
        let arquivo = pacote.join(relativo);
        total += fs::metadata(&arquivo).map_err(em(&arquivo))?.len();
    }
    Ok(total)
}

fn nome_de(caminho: &Path) -> String {
    let nome = caminho.file_name().unwrap_or_default();
    nome.to_string_lossy().into_owned()
}

/// Se o nome é o de uma versão: letras minúsculas e algarismos, em partes separadas por hífen.
fn eh_versao(nome: &str) -> bool {
    nome.contains('-')
        && nome.split('-').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
        })
}

/// O nome da versão de um pacote: o commit de que ele saiu e o resumo do conteúdo, que separa dois builds
/// do mesmo commit.
pub fn versao_do(pacote: &Path) -> Resultado<String> {
    versao_dizendo(pacote, &mut |_| Ok(()))
}

/// O mesmo; nada se o pacote não diz a versão dele, e erro se `cancelado` no meio.
fn versao_ou_para(pacote: &Path, cancelado: &dyn Fn() -> bool) -> Resultado<Option<String>> {
    let desistiu = || match cancelado() {
        true => Err(DESISTIU.to_owned()),
        false => Ok(()),
    };
    let versao = versao_dizendo(pacote, &mut |_| desistiu());
    desistiu()?;
    Ok(versao.ok())
}

fn versao_dizendo(pacote: &Path, lidos: &mut dyn FnMut(u64) -> Resultado<()>) -> Resultado<String> {
    let arquivo = pacote.join(COMMIT);
    let commit = fs::read_to_string(&arquivo).map_err(em(&arquivo))?;
    let (commit, resto) = commit.trim().split_at_checked(LETRAS).unwrap_or_default();
    let modificado = if resto.ends_with("-modificado") {
        "-modificado"
    } else {
        ""
    };
    let mut tudo = Sha256::new();
    for relativo in arquivos(pacote)? {
        let caminho = pacote.join(&relativo);
        let resumo = resumo_do(&caminho, lidos)?;
        // O nome não tem NUL, e o resumo tem tamanho fixo: duas listas diferentes não dão os mesmos bytes.
        tudo.update(relativo.to_string_lossy().as_bytes());
        tudo.update([0]);
        tudo.update(resumo);
    }
    let conteudo = hexadecimal(&tudo.finalize());
    let versao = format!("{commit}{modificado}-{}", &conteudo[..LETRAS]);
    if commit.is_empty() || !eh_versao(&versao) {
        return Err(format!("{}: não diz um commit", arquivo.display()));
    }
    Ok(versao)
}

/// Se a pasta de um Runtime tem o conteúdo da versão e as marcas de executável do pacote.
fn mesmo_runtime(pasta: &Path, versao: &str, pacote: &Path) -> bool {
    let as_mesmas = || marcas(pasta).is_ok_and(|m| marcas(pacote) == Ok(m));
    versao_do(pasta).is_ok_and(|v| v == versao) && as_mesmas()
}

/// O resumo dos nomes dos arquivos que têm a marca de executável.
fn marcas(pacote: &Path) -> Resultado<String> {
    let mut nomes = Sha256::new();
    for relativo in arquivos(pacote)? {
        let arquivo = pacote.join(&relativo);
        if executavel(&arquivo).map_err(em(&arquivo))? {
            nomes.update(relativo.to_string_lossy().as_bytes());
            nomes.update([0]);
        }
    }
    Ok(hexadecimal(&nomes.finalize()))
}

/// O SHA-256 de um arquivo. `lidos` recebe quantos bytes foram lidos a cada pedaço, e um erro dele para tudo.
fn resumo_do(caminho: &Path, lidos: &mut dyn FnMut(u64) -> Resultado<()>) -> Resultado<[u8; 32]> {
    let mut arquivo = File::open(caminho).map_err(em(caminho))?;
    let mut resumo = Sha256::new();
    let mut parte = vec![0; 1 << 20];
    loop {
        match arquivo.read(&mut parte).map_err(em(caminho))? {
            0 => return Ok(resumo.finalize().into()),
            quantos => {
                resumo.update(&parte[..quantos]);
                lidos(quantos as u64)?;
            }
        }
    }
}

/// Os arquivos do pacote, em ordem, a partir da pasta dele. Um link poderia levar para fora, e o pacote
/// não tem nenhum.
fn arquivos(pacote: &Path) -> Resultado<Vec<PathBuf>> {
    let mut achados = Vec::new();
    let mut a_ver = vec![PathBuf::new()];
    while let Some(relativa) = a_ver.pop() {
        let pasta = pacote.join(&relativa);
        for item in fs::read_dir(&pasta).map_err(em(&pasta))? {
            let item = item.map_err(em(&pasta))?;
            let relativo = relativa.join(item.file_name());
            let tipo = item.file_type().map_err(em(&item.path()))?;
            if tipo.is_dir() {
                a_ver.push(relativo);
            } else if tipo.is_file() {
                achados.push(relativo);
            } else {
                return Err(format!(
                    "{}: não é arquivo nem pasta, e um Runtime só tem isso",
                    item.path().display()
                ));
            }
        }
    }
    achados.sort();
    Ok(achados)
}

/// Copia o pacote, até o disco. No APFS a cópia é um clone, que não ocupa espaço.
fn copiar(pacote: &Path, destino: &Path, andamento: &Andamento) -> Resultado<()> {
    let mut copiados = andamento.parte(1);
    let falta_espaco = |e: &io::Error| {
        (e.kind() == io::ErrorKind::StorageFull).then(|| {
            let megas = andamento.total.div_ceil(1_000_000);
            format!(
                "falta espaço no disco: o APK Runtime ocupa {megas} MB; libere espaço e tente de novo"
            )
        })
    };
    let em = |caminho: &Path| {
        let caminho = caminho.to_owned();
        move |e| falta_espaco(&e).unwrap_or_else(|| em(&caminho)(e))
    };
    fs::create_dir(destino).map_err(em(destino))?;
    let mut pastas = vec![destino.to_owned()];
    for relativo in arquivos(pacote)? {
        let copia = destino.join(&relativo);
        if let Some(pasta) = copia.parent()
            && !pastas.iter().any(|p| p == pasta)
        {
            fs::create_dir_all(pasta).map_err(em(pasta))?;
            pastas.push(pasta.to_owned());
        }
        let bytes = fs::copy(pacote.join(&relativo), &copia).map_err(em(&copia))?;
        File::open(&copia)
            .and_then(|a| a.sync_all())
            .map_err(em(&copia))?;
        copiados(bytes)?;
    }
    for pasta in pastas {
        File::open(&pasta)
            .and_then(|p| p.sync_all())
            .map_err(em(&pasta))?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod testes;
