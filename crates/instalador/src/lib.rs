// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O Instalador: cria, lista, atualiza e remove Instalações a partir de um APK que o usuário dá, e
//! abre um app pelo nome do pacote. Não inicia a VM para nada além de abrir o app: o que precisa do
//! APK ele lê do arquivo, com a assinatura conferida contra o conteúdo.
//!
//! Cada Instalação é uma pasta com o nome do pacote na raiz das Instalações. Ela é montada numa
//! pasta temporária ao lado e aparece inteira, por renomeação; some do mesmo jeito, antes de ser
//! apagada. O processo do app mantém a trava da Instalação (`em-uso`) enquanto roda: com o app
//! aberto, ele não abre outra vez, não é atualizado nem removido. Um comando por vez mexe na raiz
//! (`Raiz`); a troca do APK de uma Instalação está em `troca`.
//!
//! A versão nova de um app pode vir também de um endereço do GitHub ligado a ele (`origem`).
//!
//! Fora da raiz, um app tem o Lançador (`lancador`) e as credenciais no Keychain (`credenciais`). O
//! Instalador só mexe neles se quem o cria diz onde ficam.
#![forbid(unsafe_code)]

mod apk;
mod apps_do_mac;
mod assinatura;
mod bibliotecas;
pub mod credenciais;
mod icones;
mod lancador;
mod leitura;
pub mod lugares;
pub mod origem;
pub mod painel;
mod quarentena;
mod recursos;
pub mod runtimes;
mod troca;
mod zip;

use std::cmp::Ordering;
use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use host::pastas;
use instalacao::uso::{aberto, concluir_troca, recusar_links, registro_em_vigor, travar};
use instalacao::{
    APK, APK_ANTERIOR, App, CHAVES_DO_COFRE, PASTA_DE_DADOS, PASTA_DE_DADOS_DE_APARELHO,
    PASTA_DO_COFRE, REGISTRO, Registro, TRAVA, UIDS_DE_APLICATIVO, conferir_pacote,
};

pub use crate::apk::Apk;
use crate::credenciais::Chaveiro;
use crate::icones::Icones;
use crate::origem::{Cancelamento, DESISTIU, Ligacao};
use crate::troca::Guardar;
use crate::zip::Zip;
use instalacao::de_fora::{MAIOR_NOME, limpo, termo};

pub type Resultado<T> = Result<T, String>;

/// O começo do nome das pastas que ainda não são, ou não são mais, uma Instalação.
const TEMPORARIA: &str = ".temporaria-";

/// O intervalo com que se olha se outro comando já terminou.
const ESPERA: Duration = Duration::from_millis(50);

/// Os primeiros bytes de um ZIP com algum arquivo.
const COMECO_DE_ZIP: [u8; 4] = *b"PK\x03\x04";
/// Quanto de um APK se lê antes de ver de novo se a pessoa desistiu.
const PEDACO_LIDO: u64 = 16 << 20;

pub struct Instalador {
    raiz: PathBuf,
    lancadores: Option<Lancadores>,
    chaveiro: Option<Chaveiro>,
}

/// Onde ficam os Lançadores e a pasta do Runtime que eles abrem.
pub struct Lancadores {
    pub pasta: PathBuf,
    /// Outras pastas de apps do Mac: um Lançador não repete o nome de um app delas, e o usuário pode tê-lo
    /// levado para uma.
    pub vizinhas: Vec<PathBuf>,
    pub runtime: PathBuf,
}

/// Um APK examinado, que ainda não foi instalado. A instalação sai destes bytes, e não de outra leitura do
/// arquivo: o que a pessoa viu é o que entra.
pub struct Exame {
    lido: Lido,
    pub situacao: Situacao,
}

impl Exame {
    pub fn apk(&self) -> &Apk {
        &self.lido.apk
    }
}

/// O que o APK examinado é para o app instalado com o mesmo pacote, se há um.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Situacao {
    Novo,
    /// De versão maior que a instalada, que é a dada.
    MaisNovo(Registro),
    /// Da mesma versão.
    Igual(Registro),
    MaisAntigo(Registro),
    /// Assinado por outra chave, com qualquer versão.
    DeOutraChave(Registro),
}

/// O que um comando fez e, se uma parte que vem depois não deu certo, o que ficou por fazer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feito<T> {
    pub feito: T,
    pub ressalva: Option<String>,
}

/// O registro de antes e o de depois de uma troca de APK.
pub type Troca = (Registro, Registro);

/// Um app instalado, como a lista o mostra.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instalado {
    pub registro: Registro,
    /// O app está aberto: não atualiza, não volta nem é removido.
    pub aberto: bool,
    /// Há uma versão anterior guardada.
    pub tem_anterior: bool,
    /// O PNG do ícone do Lançador dele, se ele tem um.
    pub icone: Option<Vec<u8>>,
    /// De onde saem as versões novas dele, se está ligado a um endereço.
    pub ligacao: Option<Resultado<Ligacao>>,
}

/// Os bytes de um APK e o que ele diz. É destes bytes, já conferidos, que sai a cópia da Instalação.
struct Lido {
    /// De onde ele veio, para as mensagens.
    arquivo: PathBuf,
    dados: Vec<u8>,
    apk: Apk,
}

impl Lido {
    fn ler(arquivo: &Path) -> Resultado<Lido> {
        Lido::ler_ou_desistir(arquivo, &Cancelamento::default())
    }

    /// O arquivo pode ser grande e estar num disco lento, e a pessoa não espera até o fim para desistir.
    fn ler_ou_desistir(arquivo: &Path, cancelamento: &Cancelamento) -> Resultado<Lido> {
        let atributos = fs::metadata(arquivo).map_err(em(arquivo))?;
        if !atributos.is_file() {
            return Err(format!("{}: não é um arquivo", arquivo.display()));
        }
        // O arquivo vai inteiro para a memória. O que nem é um ZIP, como um filme, não chega a ir.
        if atributos.len() > u32::MAX.into() {
            return Err(format!("{}: grande demais para um APK", arquivo.display()));
        }
        let mut aberto = File::open(arquivo).map_err(em(arquivo))?;
        let mut comeco = [0; COMECO_DE_ZIP.len()];
        if aberto.read_exact(&mut comeco).is_err() || comeco != COMECO_DE_ZIP {
            return Err(format!("{}: não é um arquivo ZIP", arquivo.display()));
        }
        let mut dados = comeco.to_vec();
        loop {
            cancelamento.conferir()?;
            let mut pedaco = (&mut aberto).take(PEDACO_LIDO);
            if pedaco.read_to_end(&mut dados).map_err(em(arquivo))? == 0 {
                break;
            }
        }
        let lido = Lido::dos_dados(arquivo.to_owned(), dados);
        cancelamento.conferir()?;
        lido
    }

    fn dos_dados(arquivo: PathBuf, dados: Vec<u8>) -> Resultado<Lido> {
        let apk = Apk::ler(&dados).map_err(|e| format!("{}: {e}", arquivo.display()))?;
        Ok(Lido {
            arquivo,
            dados,
            apk,
        })
    }

    fn conferir_o_pacote(&self, pacote: &str) -> Resultado<()> {
        if self.apk.pacote == pacote {
            return Ok(());
        }
        Err(format!(
            "{}: é o APK de {}, e não de {pacote}",
            self.arquivo.display(),
            self.apk.pacote
        ))
    }

    /// Erro se ele não é do app instalado, da mesma chave e de versão igual ou maior.
    fn conferir_que_atualiza(&self, atual: &Registro) -> Resultado<()> {
        self.conferir_o_pacote(&atual.app.pacote)?;
        let (arquivo, lido) = (self.arquivo.display(), &self.apk);
        if lido.assinatura != atual.assinatura {
            return Err(format!(
                "{arquivo}: assinado por outra chave, e não pela do {} instalado",
                atual.app.pacote
            ));
        }
        if lido.codigo_da_versao < atual.codigo_da_versao {
            return Err(format!(
                "{arquivo}: versão {} ({}), mais antiga que a instalada, {} ({})",
                termo(&lido.nome_da_versao),
                lido.codigo_da_versao,
                termo(&atual.nome_da_versao),
                atual.codigo_da_versao
            ));
        }
        Ok(())
    }

    /// Erro se algo impede o app de abrir. `voltar` não passa por aqui: o APK que ele repõe já foi o
    /// instalado, e recusá-lo deixaria a pessoa sem a saída da atualização que não deu certo.
    fn conferir_que_abre(&self) -> Resultado<()> {
        if self.apk.impedimentos.is_empty() {
            return Ok(());
        }
        Err(format!(
            "{}: {}",
            self.arquivo.display(),
            self.apk.impedimentos.join("; ")
        ))
    }
}

/// A raiz das Instalações enquanto um comando mexe nela: a trava, na própria pasta, vale até este
/// valor sumir.
struct Raiz<'a> {
    pasta: &'a Path,
    _trava: File,
}

impl Raiz<'_> {
    /// Espera a vez e apaga o que um comando interrompido deixou: uma Instalação que não chegou a
    /// aparecer, ou uma que já tinha sido removida.
    fn travar(pasta: &Path) -> Resultado<Raiz<'_>> {
        fs::create_dir_all(pasta).map_err(em(pasta))?;
        let trava = File::open(pasta).map_err(em(pasta))?;
        trava.lock().map_err(em(pasta))?;
        for item in fs::read_dir(pasta).map_err(em(pasta))? {
            let item = item.map_err(em(pasta))?;
            if item.file_name().to_string_lossy().starts_with(TEMPORARIA) {
                // O que não sai não segura os outros apps: fica para o próximo comando.
                let _ = pastas::apagar(&item.path());
            }
        }
        Ok(Raiz {
            pasta,
            _trava: trava,
        })
    }

    /// Um caminho novo para uma pasta temporária. O nome não leva o pacote, que pode ocupar sozinho
    /// quase todo o tamanho que um nome de arquivo aceita.
    fn temporaria(&self) -> PathBuf {
        (0..)
            .map(|n| {
                self.pasta
                    .join(format!("{TEMPORARIA}{}-{n}", std::process::id()))
            })
            .find(|pasta| fs::symlink_metadata(pasta).is_err())
            .expect("os números não acabam")
    }
}

/// O erro de arquivo com o caminho.
fn em(caminho: &Path) -> impl Fn(io::Error) -> String + '_ {
    move |e| format!("{}: {e}", caminho.display())
}

/// Roda uma ferramenta do sistema; na falha, o erro é o que ela disse.
fn rodar(comando: &mut Command) -> Resultado<()> {
    let programa = comando.get_program().to_string_lossy().into_owned();
    let saida = comando.output().map_err(|e| format!("{programa}: {e}"))?;
    if saida.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{programa}: {}",
            String::from_utf8_lossy(&saida.stderr).trim()
        ))
    }
}

impl Instalador {
    /// O Instalador das Instalações da pasta `raiz`, criada na primeira instalação.
    pub fn novo(raiz: PathBuf) -> Instalador {
        Instalador {
            raiz,
            lancadores: None,
            chaveiro: None,
        }
    }

    /// Com um Lançador para cada Instalação criada ou atualizada.
    pub fn com_lancadores(mut self, lancadores: Lancadores) -> Instalador {
        self.lancadores = Some(lancadores);
        self
    }

    /// Com as credenciais dos apps, que a remoção apaga, no chaveiro dado.
    pub fn com_chaveiro(mut self, chaveiro: Chaveiro) -> Instalador {
        self.chaveiro = Some(chaveiro);
        self
    }

    /// Prende a raiz e termina o que um comando interrompido deixou pela metade.
    fn travar(&self) -> Resultado<Raiz<'_>> {
        let raiz = Raiz::travar(&self.raiz)?;
        for (destino, montagem) in self.lancadores_em_montagem()? {
            // Se não der, o Lançador continua como estava, e os outros apps não esperam por ele.
            let _ = lancador::concluir(&destino, &montagem);
        }
        Ok(raiz)
    }

    /// O lugar e a montagem de cada Lançador que está sendo trocado, ou cuja troca parou no meio.
    fn lancadores_em_montagem(&self) -> Resultado<Vec<(PathBuf, PathBuf)>> {
        let mut achados = Vec::new();
        for registro in self.listar()? {
            let Some(destino) = registro.lancador.map(PathBuf::from) else {
                continue;
            };
            let pasta = self.raiz.join(&registro.app.pacote);
            // Sem a trava, outro comando pode ter removido o app depois da lista.
            let Ok(instalacao) = pasta.canonicalize() else {
                continue;
            };
            let montagens = lancador::em_montagem(&destino, &instalacao);
            achados.extend(montagens.into_iter().map(|m| (destino.clone(), m)));
        }
        Ok(achados)
    }

    /// Para quem só usa o Lançador: se a troca de um parou no meio, ela termina antes.
    fn com_os_lancadores_no_lugar(&self) -> Resultado<()> {
        if !self.lancadores_em_montagem()?.is_empty() {
            self.travar()?;
        }
        Ok(())
    }

    /// Lê e confere um APK, sem instalar nem deixar nada no disco. Erro se ele não é um app inteiro e
    /// assinado, ou se a pessoa desistiu; o que só o impede de abrir aqui vem no exame.
    pub fn examinar(&self, apk: &Path, cancelamento: &Cancelamento) -> Resultado<Exame> {
        self.examinar_lido(Lido::ler_ou_desistir(apk, cancelamento)?)
    }

    fn examinar_lido(&self, lido: Lido) -> Resultado<Exame> {
        let situacao = if self.raiz.join(&lido.apk.pacote).exists() {
            let (instalado, _) = self
                .instalacao(&lido.apk.pacote)
                .map_err(|_| self.por_que_ja_existe(&lido.apk.pacote))?;
            if lido.apk.assinatura != instalado.assinatura {
                Situacao::DeOutraChave(instalado)
            } else {
                match lido.apk.codigo_da_versao.cmp(&instalado.codigo_da_versao) {
                    Ordering::Greater => Situacao::MaisNovo(instalado),
                    Ordering::Equal => Situacao::Igual(instalado),
                    Ordering::Less => Situacao::MaisAntigo(instalado),
                }
            }
        } else {
            Situacao::Novo
        };
        Ok(Exame { lido, situacao })
    }

    /// O ícone do APK examinado, em PNG, desenhado pelo Runtime. Não mexe na raiz das Instalações.
    pub fn icone(
        &self,
        exame: &Exame,
        lado: u32,
        cancelamento: &Cancelamento,
    ) -> Resultado<Vec<u8>> {
        let lancadores = self.lancadores.as_ref();
        let runtime = &lancadores
            .ok_or("sem Runtime para desenhar o ícone")?
            .runtime;
        let mut icones = icones::desenhar(runtime, &exame.lido, &[lado], cancelamento)?;
        Ok(icones.remove(0).1)
    }

    /// Os ícones do Lançador do APK, feitos antes de prender a raiz e de mudar qualquer coisa. A falha não
    /// impede o resto; erro só se a pessoa desistiu. Nada se não há Lançadores.
    fn icones_do_lancador(
        &self,
        lido: &Lido,
        cancelamento: &Cancelamento,
    ) -> Resultado<Option<Resultado<Icones>>> {
        let desenhados = self.lancadores.as_ref().map(|lancadores| {
            let mut lados: Vec<u32> = lancador::ICONES.iter().map(|(_, lado)| *lado).collect();
            lados.dedup();
            icones::desenhar(&lancadores.runtime, lido, &lados, cancelamento)
        });
        if cancelamento.cancelado() {
            return Err(format!("{DESISTIU}, e nada mudou"));
        }
        Ok(desenhados)
    }

    /// Cria a Instalação do APK e devolve o registro e a pasta dela. O APK que não abriria é recusado. A
    /// ressalva diz por que o Lançador não ficou pronto.
    pub fn instalar(&self, apk: &Path) -> Resultado<Feito<(Registro, PathBuf)>> {
        self.instalar_lido(&Lido::ler(apk)?, &Cancelamento::default())
    }

    /// O mesmo, com o APK já examinado. O cancelamento vale até a Instalação começar a ser criada.
    pub fn instalar_examinado(
        &self,
        exame: &Exame,
        cancelamento: &Cancelamento,
    ) -> Resultado<Feito<(Registro, PathBuf)>> {
        self.instalar_lido(&exame.lido, cancelamento)
    }

    fn instalar_lido(
        &self,
        lido: &Lido,
        cancelamento: &Cancelamento,
    ) -> Resultado<Feito<(Registro, PathBuf)>> {
        lido.conferir_que_abre()?;
        let destino = self.raiz.join(&lido.apk.pacote);
        let ainda_nao_existe = || {
            if destino.exists() {
                return Err(self.por_que_ja_existe(&lido.apk.pacote));
            }
            Ok(())
        };
        ainda_nao_existe()?;
        let icones = self.icones_do_lancador(lido, cancelamento)?;
        let raiz = self.travar()?;
        ainda_nao_existe()?;
        let mut registro = registro_novo(&lido.apk, self.uid_livre()?);
        let nova = raiz.temporaria();
        let montada = montar(&nova, &lido.dados, &registro)
            .and_then(|()| fs::rename(&nova, &destino).map_err(em(&destino)));
        if let Err(erro) = montada {
            // O que importa é por que não montou. O que a limpeza não apagar sai no próximo comando.
            let _ = pastas::apagar(&nova);
            return Err(erro);
        }
        let ressalva = self
            .refazer_lancador(&raiz, &destino, &mut registro, icones)
            .err();
        Ok(Feito {
            feito: (registro, destino),
            ressalva,
        })
    }

    /// Troca o APK da Instalação por outro do mesmo app e devolve o registro de antes e o novo. Os
    /// dados do app não são tocados, e o APK que sai fica guardado para `voltar`, a não ser que o novo
    /// seja da mesma versão e já haja um guardado, ou que seja o mesmo arquivo. A ressalva diz por que o
    /// Lançador não ficou pronto; a troca já vale.
    pub fn atualizar(&self, pacote: &str, apk: &Path) -> Resultado<Feito<Troca>> {
        conferir_pacote(pacote)?;
        self.atualizar_com(pacote, &Lido::ler(apk)?, &Cancelamento::default())
    }

    /// O mesmo, com o APK já examinado, no app do pacote dele. O cancelamento vale até a troca começar.
    pub fn atualizar_examinado(
        &self,
        exame: &Exame,
        cancelamento: &Cancelamento,
    ) -> Resultado<Feito<Troca>> {
        self.atualizar_com(&exame.lido.apk.pacote, &exame.lido, cancelamento)
    }

    fn atualizar_com(
        &self,
        pacote: &str,
        novo: &Lido,
        cancelamento: &Cancelamento,
    ) -> Resultado<Feito<Troca>> {
        novo.conferir_que_abre()?;
        drop(self.que_aceita(pacote, novo)?);
        let icones = self.icones_do_lancador(novo, cancelamento)?;
        let raiz = self.travar()?;
        let (atual, pasta, _trava) = self.que_aceita(pacote, novo)?;
        let lido = &novo.apk;
        let mut registro = com_o_apk(&atual, lido);
        let da_mesma_versao = lido.codigo_da_versao == atual.codigo_da_versao;
        let em_uso = pasta.join(APK);
        let guardar = if da_mesma_versao
            && (pasta.join(APK_ANTERIOR).exists()
                || fs::read(&em_uso).map_err(em(&em_uso))? == novo.dados)
        {
            Guardar::OQueJaEsta
        } else {
            Guardar::OQueSai
        };
        troca::trocar(&pasta, &novo.dados, &registro, guardar)?;
        let ressalva = self
            .refazer_lancador(&raiz, &pasta, &mut registro, icones)
            .err();
        Ok(Feito {
            feito: (atual, registro),
            ressalva,
        })
    }

    /// A Instalação do pacote, fechada, se o APK serve para atualizá-la.
    fn que_aceita(&self, pacote: &str, novo: &Lido) -> Resultado<(Registro, PathBuf, File)> {
        let (atual, pasta, trava) = self.fechada(pacote)?;
        recusar_links(&pasta)?;
        novo.conferir_que_atualiza(&atual)?;
        Ok((atual, pasta, trava))
    }

    /// O APK que `voltar` poria em uso, lido e conferido.
    pub fn anterior(&self, pacote: &str) -> Resultado<Apk> {
        let (atual, pasta) = self.instalacao(pacote)?;
        recusar_links(&pasta)?;
        Ok(ler_anterior(&atual, &pasta)?.apk)
    }

    /// Troca o APK em uso pelo que estava antes dele e devolve o registro de antes e o novo. O que
    /// sai fica guardado no lugar do que volta. Os dados do app não são tocados. A ressalva é a de
    /// `atualizar`.
    pub fn voltar(&self, pacote: &str, cancelamento: &Cancelamento) -> Resultado<Feito<Troca>> {
        let que_volta = || {
            let (atual, pasta, trava) = self.fechada(pacote)?;
            recusar_links(&pasta)?;
            let anterior = ler_anterior(&atual, &pasta)?;
            Ok::<_, String>((atual, pasta, trava, anterior))
        };
        let desenhado = que_volta()?.3;
        let icones = self.icones_do_lancador(&desenhado, cancelamento)?;
        let raiz = self.travar()?;
        let (atual, pasta, _trava, anterior) = que_volta()?;
        if anterior.dados != desenhado.dados {
            return Err(format!(
                "outro comando trocou a versão de {pacote} ao mesmo tempo: tente de novo"
            ));
        }
        let mut novo = com_o_apk(&atual, &anterior.apk);
        troca::trocar(&pasta, &anterior.dados, &novo, Guardar::OQueSai)?;
        origem::voltou(&raiz, &pasta, &atual, &novo);
        let ressalva = self
            .refazer_lancador(&raiz, &pasta, &mut novo, icones)
            .err();
        Ok(Feito {
            feito: (atual, novo),
            ressalva,
        })
    }

    /// As Instalações da raiz, por pacote. Pasta que não é do Instalador não entra.
    pub fn listar(&self) -> Resultado<Vec<Registro>> {
        let pastas = match fs::read_dir(&self.raiz) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            outro => outro.map_err(em(&self.raiz))?,
        };
        let mut registros = Vec::new();
        for pasta in pastas {
            let nome = pasta.map_err(em(&self.raiz))?.file_name();
            if let Some(Ok((registro, _))) = nome.to_str().map(|n| self.instalacao(n)) {
                registros.push(registro);
            }
        }
        registros.sort_by(|a, b| a.app.pacote.cmp(&b.app.pacote));
        Ok(registros)
    }

    /// Se outro comando está mexendo nas Instalações.
    pub fn ocupado(&self) -> bool {
        File::open(&self.raiz)
            .is_ok_and(|raiz| matches!(raiz.try_lock(), Err(TryLockError::WouldBlock)))
    }

    /// Espera o comando que está mexendo nas Instalações terminar, ou a pessoa desistir.
    pub fn esperar_a_vez(&self, cancelamento: &Cancelamento) {
        while self.ocupado() && !cancelamento.cancelado() {
            thread::sleep(ESPERA);
        }
    }

    /// As Instalações da raiz com o que a lista de apps mostra de cada uma.
    pub fn instalados(&self) -> Resultado<Vec<Instalado>> {
        let mut instalados = Vec::new();
        for registro in self.listar()? {
            let pasta = self.raiz.join(&registro.app.pacote);
            // Um comando pode ter removido a pasta depois da lista: ela só fica sem ícone.
            let lancadores = self.lancadores_de(&registro, &pasta).unwrap_or_default();
            instalados.push(Instalado {
                aberto: aberto(&pasta),
                tem_anterior: pasta.join(APK_ANTERIOR).is_file(),
                icone: lancadores.first().and_then(lancador::icone),
                ligacao: origem::ligacao(&registro, &pasta),
                registro,
            });
        }
        Ok(instalados)
    }

    /// O Lançador do app, que é o que se abre para abrir o app.
    pub fn lancador(&self, pacote: &str) -> Resultado<PathBuf> {
        self.com_os_lancadores_no_lugar()?;
        let (registro, pasta) = self.instalacao(pacote)?;
        let lancadores = self.lancadores_de(&registro, &pasta)?;
        let primeiro = lancadores.into_iter().next();
        primeiro
            .map(|l| l.app)
            .ok_or_else(|| format!("o Lançador de {pacote} não está mais no lugar"))
    }

    /// Apaga tudo do app: as credenciais, o Lançador e, por último, a Instalação, com os dados. Se
    /// parar no meio, a Instalação ainda está lá para remover de novo. Devolve a pasta que era dela; a
    /// ressalva diz o que dela não saiu do disco.
    pub fn remover(&self, pacote: &str) -> Resultado<Feito<PathBuf>> {
        conferir_pacote(pacote)?;
        self.instalacao(pacote)?;
        let raiz = self.travar()?;
        let (registro, pasta, _trava) = self.fechada(pacote)?;
        // O que pode falhar vem antes: sem o Lançador, o app ainda instalado não teria como ser aberto, e sem
        // as senhas ele já não seria o mesmo.
        let lancadores = self.lancadores_de(&registro, &pasta)?;
        for lancador in &lancadores {
            lancador::conferir_que_sai(&lancador.app)?;
        }
        pastas::conferir_que_sai(&pasta).map_err(em(&pasta))?;
        if let Some(chaveiro) = &self.chaveiro {
            credenciais::apagar(chaveiro, pacote)?;
        }
        for lancador in &lancadores {
            lancador::remover(lancador)?;
        }
        let retirada = raiz.temporaria();
        fs::rename(&pasta, &retirada).map_err(em(&pasta))?;
        let ressalva = pastas::apagar(&retirada).err().map(|e| {
            format!(
                "parte dos dados ficou em {}, e sai no próximo comando que conseguir apagá-la: {e}",
                retirada.display()
            )
        });
        Ok(Feito {
            feito: pasta,
            ressalva,
        })
    }

    /// Abre o app pelo Lançador dele, que é a quem o Keychain entrega a chave do cofre, ou, se não há
    /// um, com o Runtime da pasta dada e sem cofre, e espera ele terminar. As
    /// opções, entre elas outro programa no lugar do que abre o app, são para os testes. Quem prende a
    /// Instalação é o processo do app; aqui só se confere, para dizer logo que ele está aberto.
    pub fn executar(
        &self,
        pacote: &str,
        runtime: &Path,
        opcoes: &[String],
    ) -> Resultado<ExitStatus> {
        self.com_os_lancadores_no_lugar()?;
        let (registro, pasta, trava) = self.fechada(pacote)?;
        drop(trava);
        let (processo, mut comando) = match self.lancadores_de(&registro, &pasta)?.first() {
            Some(lancador) => {
                let programa = lancador::executavel(lancador);
                (programa.clone(), Command::new(programa))
            }
            None => {
                let processo = runtime.join("system/bin/processo-do-app");
                let mut comando = Command::new(&processo);
                comando.arg("--abrir").args([runtime, &pasta]);
                (processo, comando)
            }
        };
        comando
            .args(opcoes)
            .stdin(Stdio::null())
            .status()
            .map_err(em(&processo))
    }

    /// A Instalação do pacote com o app fechado: a trava dela, que vale até o arquivo ser fechado, o
    /// registro e a pasta, com a troca de APK que tiver ficado no meio já concluída.
    fn fechada(&self, pacote: &str) -> Resultado<(Registro, PathBuf, File)> {
        let (_, pasta) = self.instalacao(pacote)?;
        let trava = travar(&pasta, pacote)?;
        concluir_troca(&pasta)?;
        let (registro, _) = self.instalacao(pacote)?;
        Ok((registro, pasta, trava))
    }

    /// Os Lançadores da Instalação que estão no disco; o que vale é o primeiro.
    fn lancadores_de(&self, registro: &Registro, pasta: &Path) -> Resultado<Vec<lancador::Atual>> {
        let instalacao = pasta.canonicalize().map_err(em(pasta))?;
        let registrado = registro.lancador.as_ref().map(Path::new);
        Ok(lancador::achar(
            registrado,
            self.lancadores.as_ref(),
            &instalacao,
        ))
    }

    /// Faz os Lançadores de todas as Instalações abrirem o Runtime dado. Só muda onde eles o procuram, que
    /// fica fora da assinatura. Devolve quantos mudaram. O que não muda não segura os outros: o erro, que é o
    /// do primeiro assim, vem depois de todos.
    pub fn apontar_lancadores(&self, runtime: &Path) -> Resultado<usize> {
        let _raiz = self.travar()?;
        let (mut mudados, mut erro) = (0, None);
        for registro in self.listar()? {
            let pasta = self.raiz.join(&registro.app.pacote);
            for lancador in self.lancadores_de(&registro, &pasta)? {
                match lancador::apontar(&lancador, runtime) {
                    Ok(mudou) => mudados += usize::from(mudou),
                    Err(motivo) => erro = erro.or(Some(motivo)),
                }
            }
        }
        erro.map_or(Ok(mudados), Err)
    }

    /// Cria o Lançador da Instalação, ou o refaz com o nome e o ícone do APK em uso, e anota no
    /// registro onde ele está. Sem o ícone ele fica com o que tinha, e o erro diz por quê.
    fn refazer_lancador(
        &self,
        _raiz: &Raiz,
        pasta: &Path,
        registro: &mut Registro,
        icones: Option<Resultado<Icones>>,
    ) -> Resultado<()> {
        let Some(lancadores) = &self.lancadores else {
            return Ok(());
        };
        let (icones, sem_icone) = match icones {
            Some(Ok(icones)) => (Some(icones), None),
            Some(Err(motivo)) => (None, Some(motivo)),
            None => (None, None),
        };
        let feito = (|| {
            let instalacao = pasta.canonicalize().map_err(em(pasta))?;
            let runtime = &lancadores.runtime;
            // O registro diz onde o Lançador fica antes de ele existir: se parar no meio, a remoção
            // ainda o acha.
            let app = (registro.rotulo.as_str(), registro.app.pacote.as_str());
            let atuais = self.lancadores_de(registro, pasta)?;
            let lugar = lancador::escolher_lugar(lancadores, app, &instalacao, atuais.first())?;
            // O que ele não vai poder fazer não fica anotado: o registro continua a dizer onde ele está.
            if let Some(atual) = atuais.first().filter(|a| a.app != lugar.app) {
                lancador::conferir_que_sai(&atual.app)?;
            }
            let anotado = Registro {
                lancador: Some(lugar.app.to_string_lossy().into_owned()),
                ..registro.clone()
            };
            let provisorio = pasta.join(".instalacao.json");
            gravar(&provisorio, anotado.escrever().as_bytes())?;
            let arquivo = pasta.join(REGISTRO);
            fs::rename(&provisorio, &arquivo).map_err(em(&arquivo))?;
            if let Some(atual) = atuais.first() {
                lancador::mudar(&atual.app, &lugar.app)?;
            }
            let descricao = lancador::Descricao {
                pacote: &registro.app.pacote,
                nome: &lugar.nome,
                runtime,
                instalacao: &instalacao,
                icones: icones.as_ref(),
                arquivo: &lugar.arquivo,
            };
            // Trocar o programa do Lançador muda quem ele é para o Keychain, e o app com chaves no cofre
            // as perderia (ADR 0047).
            let com_chaves = pasta.join(PASTA_DO_COFRE).join(CHAVES_DO_COFRE).exists();
            let assinado = atuais.first().filter(|_| com_chaves).map(|_| &*lugar.app);
            lancador::gerar(&lugar.app, &descricao, assinado)?;
            for repetido in atuais.iter().skip(1).filter(|a| a.app != lugar.app) {
                lancador::remover(repetido)?;
            }
            registro.lancador = anotado.lancador;
            Ok(())
        })();
        const DE_NOVO: &str = "Para tentar outra vez, instale de novo o APK desta versão";
        feito.map_err(|e: String| {
            format!("o Lançador dele, o app que se abre no Mac, não ficou pronto: {e}. {DE_NOVO}")
        })?;
        sem_icone.map_or(Ok(()), |e| {
            Err(format!("o ícone dele não foi desenhado: {e}. {DE_NOVO}"))
        })
    }

    /// O registro e a pasta da Instalação do pacote.
    fn instalacao(&self, pacote: &str) -> Resultado<(Registro, PathBuf)> {
        conferir_pacote(pacote)?;
        let pasta = self.raiz.join(pacote);
        let arquivo = registro_em_vigor(&pasta);
        let texto = match fs::read_to_string(&arquivo) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !pasta.exists() => {
                return Err(format!("{pacote} não está instalado"));
            }
            outro => outro.map_err(em(&arquivo))?,
        };
        let mut registro =
            Registro::ler(&texto).map_err(|e| format!("{}: {e}", arquivo.display()))?;
        // Um app instalado por uma versão antiga pode ter o texto do APK como veio.
        registro.rotulo = limpo(&registro.rotulo, MAIOR_NOME);
        registro.nome_da_versao = limpo(&registro.nome_da_versao, MAIOR_NOME);
        if registro.app.pacote.eq_ignore_ascii_case(pacote) && registro.app.pacote != pacote {
            return Err(format!(
                "{pacote} não está instalado; {} está",
                registro.app.pacote
            ));
        }
        if registro.app.pacote != pacote {
            return Err(format!(
                "{}: é o registro de {}",
                arquivo.display(),
                registro.app.pacote
            ));
        }
        Ok((registro, pasta))
    }

    /// O menor uid de aplicativo que nenhuma Instalação usa.
    fn uid_livre(&self) -> Resultado<u32> {
        let usados: Vec<u32> = self.listar()?.iter().map(|r| r.app.uid).collect();
        UIDS_DE_APLICATIVO
            .into_iter()
            .find(|uid| !usados.contains(uid))
            .ok_or_else(|| "não há uid de aplicativo livre".into())
    }

    /// O motivo de não dar para instalar com a pasta do pacote já na raiz.
    fn por_que_ja_existe(&self, pacote: &str) -> String {
        let registro = fs::read_to_string(self.raiz.join(pacote).join(REGISTRO))
            .map_err(|e| e.to_string())
            .and_then(|texto| Registro::ler(&texto));
        match registro {
            Ok(r) if r.app.pacote == pacote => {
                format!("{pacote} já está instalado: para trocar o APK dele, use atualizar")
            }
            Ok(r) => format!(
                "{} já está instalado, e este disco não separa maiúsculas de minúsculas no nome das \
                 pastas: {pacote} não pode ficar ao lado dele",
                r.app.pacote
            ),
            Err(_) => format!(
                "{} já existe e não é uma Instalação",
                self.raiz.join(pacote).display()
            ),
        }
    }
}

/// O APK de que se atualizou, com a mesma chave do que está em uso.
fn ler_anterior(atual: &Registro, pasta: &Path) -> Resultado<Lido> {
    let pacote = &atual.app.pacote;
    let anterior = pasta.join(APK_ANTERIOR);
    if !anterior.exists() {
        return Err(format!("{pacote} não tem versão anterior guardada"));
    }
    let lido = Lido::ler(&anterior)?;
    if lido.apk.pacote != *pacote || lido.apk.assinatura != atual.assinatura {
        return Err(format!("{}: não é de {pacote}", anterior.display()));
    }
    Ok(lido)
}

/// O registro de um app que ainda não estava instalado.
fn registro_novo(apk: &Apk, uid: u32) -> Registro {
    Registro {
        app: App {
            pacote: apk.pacote.clone(),
            uid,
        },
        rotulo: apk.rotulo.clone(),
        nome_da_versao: apk.nome_da_versao.clone(),
        codigo_da_versao: apk.codigo_da_versao,
        assinatura: apk.assinatura.clone(),
        instalado_em: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64),
        lancador: None,
    }
}

/// O registro da mesma Instalação com outro APK.
fn com_o_apk(atual: &Registro, apk: &Apk) -> Registro {
    Registro {
        rotulo: apk.rotulo.clone(),
        nome_da_versao: apk.nome_da_versao.clone(),
        codigo_da_versao: apk.codigo_da_versao,
        ..atual.clone()
    }
}

fn montar(pasta: &Path, apk: &[u8], registro: &Registro) -> Resultado<()> {
    criar_pastas(pasta)?;
    gravar_app(pasta, apk, registro)
}

/// O que há numa Instalação antes de o app rodar, fora o que vem do APK.
fn criar_pastas(pasta: &Path) -> Resultado<()> {
    fs::create_dir(pasta).map_err(em(pasta))?;
    for dados in [PASTA_DE_DADOS, PASTA_DE_DADOS_DE_APARELHO] {
        let dados = pasta.join(dados);
        fs::create_dir(&dados).map_err(em(&dados))?;
    }
    let trava = pasta.join(TRAVA);
    File::create(&trava).map_err(em(&trava))?;
    Ok(())
}

/// O que muda numa Instalação quando o APK muda: o APK, as bibliotecas nativas dele e o registro.
fn gravar_app(pasta: &Path, apk: &[u8], registro: &Registro) -> Resultado<()> {
    gravar(&pasta.join(APK), apk)?;
    bibliotecas::extrair(&Zip::ler(apk)?, pasta)?;
    gravar(&pasta.join(REGISTRO), registro.escrever().as_bytes())
}

/// Grava o arquivo e espera ele chegar ao disco.
fn gravar(caminho: &Path, conteudo: &[u8]) -> Resultado<()> {
    escrever(caminho, conteudo).map_err(em(caminho))
}

fn escrever(caminho: &Path, conteudo: &[u8]) -> io::Result<()> {
    let mut arquivo = File::create(caminho)?;
    arquivo.write_all(conteudo)?;
    arquivo.sync_all()
}

#[cfg(test)]
mod testes;
