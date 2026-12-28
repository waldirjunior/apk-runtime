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
//! Fora da raiz, um app tem o Lançador (`lancador`) e as credenciais no Keychain (`credenciais`). O
//! Instalador só mexe neles se quem o cria diz onde ficam.
#![forbid(unsafe_code)]

mod apk;
mod apps_do_mac;
mod assinatura;
mod bibliotecas;
pub mod credenciais;
mod lancador;
mod leitura;
mod quarentena;
mod recursos;
pub mod runtimes;
mod troca;
mod zip;

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use instalacao::uso::{concluir_troca, recusar_links, registro_em_vigor, travar};
use instalacao::{
    APK, APK_ANTERIOR, App, CHAVES_DO_COFRE, PASTA_DE_DADOS, PASTA_DE_DADOS_DE_APARELHO,
    PASTA_DO_COFRE, REGISTRO, Registro, TRAVA, UIDS_DE_APLICATIVO, conferir_pacote,
};

use crate::apk::Apk;
use crate::credenciais::Chaveiro;
use crate::zip::Zip;

pub type Resultado<T> = Result<T, String>;

/// O começo do nome das pastas que ainda não são, ou não são mais, uma Instalação.
const TEMPORARIA: &str = ".temporaria-";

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
                let resto = item.path();
                fs::remove_dir_all(&resto).map_err(em(&resto))?;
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
        self.pasta
            .join(format!("{TEMPORARIA}{}", std::process::id()))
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

    /// Cria a Instalação do APK e devolve o registro e a pasta dela. O APK que não abriria é recusado.
    pub fn instalar(&self, apk: &Path) -> Resultado<(Registro, PathBuf)> {
        let (dados, lido) = ler_apk_que_abre(apk)?;
        let raiz = Raiz::travar(&self.raiz)?;
        let destino = self.raiz.join(&lido.pacote);
        if destino.exists() {
            return Err(self.por_que_ja_existe(&lido.pacote));
        }
        let mut registro = Registro {
            app: App {
                uid: self.uid_livre()?,
                pacote: lido.pacote,
            },
            rotulo: lido.rotulo,
            nome_da_versao: lido.nome_da_versao,
            codigo_da_versao: lido.codigo_da_versao,
            assinatura: lido.assinatura,
            instalado_em: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64),
            lancador: None,
        };
        let nova = raiz.temporaria();
        let montada = montar(&nova, &dados, &registro)
            .and_then(|()| fs::rename(&nova, &destino).map_err(em(&destino)));
        if let Err(erro) = montada {
            // O que importa é por que não montou. O que a limpeza não apagar sai no próximo comando.
            let _ = fs::remove_dir_all(&nova);
            return Err(erro);
        }
        self.refazer_lancador(&raiz, &destino, &mut registro)?;
        Ok((registro, destino))
    }

    /// Troca o APK da Instalação por outro do mesmo app e devolve o registro de antes e o novo. Os
    /// dados do app não são tocados, e o APK que sai fica guardado para `voltar`.
    pub fn atualizar(&self, pacote: &str, apk: &Path) -> Resultado<(Registro, Registro)> {
        conferir_pacote(pacote)?;
        let (dados, lido) = ler_apk_que_abre(apk)?;
        let raiz = Raiz::travar(&self.raiz)?;
        let (atual, pasta, _trava) = self.fechada(pacote)?;
        recusar_links(&pasta)?;
        if lido.pacote != pacote {
            return Err(format!(
                "{}: é o APK de {}, e não de {pacote}",
                apk.display(),
                lido.pacote
            ));
        }
        if lido.assinatura != atual.assinatura {
            return Err(format!(
                "{}: assinado por outra chave, e não pela do {pacote} instalado",
                apk.display()
            ));
        }
        if lido.codigo_da_versao < atual.codigo_da_versao {
            return Err(format!(
                "{}: versão {} ({}), mais antiga que a instalada, {} ({})",
                apk.display(),
                lido.nome_da_versao,
                lido.codigo_da_versao,
                atual.nome_da_versao,
                atual.codigo_da_versao
            ));
        }
        let mut novo = com_o_apk(&atual, lido);
        troca::trocar(&pasta, &dados, &novo)?;
        self.refazer_lancador(&raiz, &pasta, &mut novo)?;
        Ok((atual, novo))
    }

    /// Troca o APK em uso pelo que estava antes dele e devolve o registro de antes e o novo. O que
    /// sai fica guardado no lugar do que volta. Os dados do app não são tocados.
    pub fn voltar(&self, pacote: &str) -> Resultado<(Registro, Registro)> {
        let raiz = Raiz::travar(&self.raiz)?;
        let (atual, pasta, _trava) = self.fechada(pacote)?;
        recusar_links(&pasta)?;
        let anterior = pasta.join(APK_ANTERIOR);
        if !anterior.exists() {
            return Err(format!("{pacote} não tem versão anterior guardada"));
        }
        let (dados, lido) = ler_apk(&anterior)?;
        if lido.pacote != pacote || lido.assinatura != atual.assinatura {
            return Err(format!("{}: não é de {pacote}", anterior.display()));
        }
        let mut novo = com_o_apk(&atual, lido);
        troca::trocar(&pasta, &dados, &novo)?;
        self.refazer_lancador(&raiz, &pasta, &mut novo)?;
        Ok((atual, novo))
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

    /// Apaga tudo do app: o Lançador, as credenciais e, por último, a Instalação, com os dados. Se
    /// parar no meio, a Instalação ainda está lá para remover de novo. Devolve a pasta que era dela.
    pub fn remover(&self, pacote: &str) -> Resultado<PathBuf> {
        conferir_pacote(pacote)?;
        self.instalacao(pacote)?;
        let raiz = Raiz::travar(&self.raiz)?;
        let (registro, pasta, _trava) = self.fechada(pacote)?;
        for lancador in self.lancadores_de(&registro, &pasta)? {
            lancador::remover(&lancador)?;
        }
        if let Some(chaveiro) = &self.chaveiro {
            credenciais::apagar(chaveiro, pacote)?;
        }
        let retirada = raiz.temporaria();
        fs::rename(&pasta, &retirada).map_err(em(&pasta))?;
        fs::remove_dir_all(&retirada).map_err(em(&retirada))?;
        Ok(pasta)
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
    /// fica fora da assinatura. Devolve quantos mudaram.
    pub fn apontar_lancadores(&self, runtime: &Path) -> Resultado<usize> {
        let _raiz = Raiz::travar(&self.raiz)?;
        let mut mudados = 0;
        for registro in self.listar()? {
            let pasta = self.raiz.join(&registro.app.pacote);
            for lancador in self.lancadores_de(&registro, &pasta)? {
                mudados += usize::from(lancador::apontar(&lancador, runtime)?);
            }
        }
        Ok(mudados)
    }

    /// Cria o Lançador da Instalação, ou o refaz com o nome e o ícone do APK em uso, e anota no
    /// registro onde ele está.
    fn refazer_lancador(
        &self,
        raiz: &Raiz,
        pasta: &Path,
        registro: &mut Registro,
    ) -> Resultado<()> {
        let Some(lancadores) = &self.lancadores else {
            return Ok(());
        };
        let icones = raiz.temporaria();
        let feito = (|| {
            let instalacao = pasta.canonicalize().map_err(em(pasta))?;
            let runtime = &lancadores.runtime;
            fs::create_dir(&icones).map_err(em(&icones))?;
            desenhar_icones(runtime, &instalacao, &registro.app.pacote, &icones)?;
            // O registro diz onde o Lançador fica antes de ele existir: se parar no meio, a remoção
            // ainda o acha.
            let app = (registro.rotulo.as_str(), registro.app.pacote.as_str());
            let atuais = self.lancadores_de(registro, pasta)?;
            let lugar = lancador::escolher_lugar(lancadores, app, &instalacao, atuais.first())?;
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
                icones: &icones,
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
        // O que ficar da pasta temporária sai no próximo comando.
        let _ = fs::remove_dir_all(&icones);
        feito.map_err(|e: String| {
            format!(
                "{} está instalado, mas o Lançador dele não ficou pronto: {e}",
                registro.app.pacote
            )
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
        let registro = Registro::ler(&texto).map_err(|e| format!("{}: {e}", arquivo.display()))?;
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

/// Pede ao Runtime o ícone do APK da Instalação, nos lados de que o Lançador precisa.
fn desenhar_icones(runtime: &Path, instalacao: &Path, pacote: &str, pasta: &Path) -> Resultado<()> {
    const NO_ANDROID: &str = "/data/local/icone";
    let executar = runtime.join("executar");
    let mut raiz = OsString::from(format!("{NO_ANDROID}="));
    raiz.push(pasta);
    let mut lados: Vec<u32> = lancador::ICONES.iter().map(|(_, lado)| *lado).collect();
    lados.dedup();
    let saida = Command::new(&executar)
        .arg("--instalacao")
        .arg(instalacao)
        .args(["--framework", "--raiz"])
        .arg(raiz)
        .args([HEAP, "-cp", SERVICOS, DESENHO_DO_ICONE])
        .args([&format!("/data/app/{pacote}/{APK}"), NO_ANDROID])
        .args(lados.iter().map(u32::to_string))
        .stdin(Stdio::null())
        .output()
        .map_err(em(&executar))?;
    if saida.status.success() {
        return Ok(());
    }
    // As exceções do Java, com a causa, e não as linhas da pilha nem o log da VM.
    let erros = String::from_utf8_lossy(&saida.stderr);
    let motivo: Vec<&str> = erros
        .lines()
        .filter(|l| l.contains("Exception: ") || l.contains("Error: ") || l.contains("executar: "))
        .collect();
    Err(format!(
        "o ícone não foi desenhado ({}): {}",
        saida.status,
        motivo.join("; ")
    ))
}

/// O heap do Java de um app, o das medições do Degrau 1.
const HEAP: &str = "-Xmx128m";
const SERVICOS: &str = "/system/framework/servicos.jar";
const DESENHO_DO_ICONE: &str = "apkruntime.servicos.IconeDoApp";

/// Os bytes do APK e o que ele diz. É destes bytes, já conferidos, que sai a cópia da Instalação.
fn ler_apk(apk: &Path) -> Resultado<(Vec<u8>, Apk)> {
    if !fs::metadata(apk).map_err(em(apk))?.is_file() {
        return Err(format!("{}: não é um arquivo", apk.display()));
    }
    let dados = fs::read(apk).map_err(em(apk))?;
    let lido = Apk::ler(&dados).map_err(|e| format!("{}: {e}", apk.display()))?;
    Ok((dados, lido))
}

/// O mesmo, com erro se algo impede o app de abrir. `voltar` não passa por aqui: o APK que ele repõe já
/// foi o instalado, e recusá-lo deixaria a pessoa sem a saída da atualização que não deu certo.
fn ler_apk_que_abre(apk: &Path) -> Resultado<(Vec<u8>, Apk)> {
    let (dados, lido) = ler_apk(apk)?;
    if lido.impedimentos.is_empty() {
        return Ok((dados, lido));
    }
    Err(format!(
        "{}: {}",
        apk.display(),
        lido.impedimentos.join("; ")
    ))
}

/// O registro da mesma Instalação com outro APK.
fn com_o_apk(atual: &Registro, lido: Apk) -> Registro {
    Registro {
        rotulo: lido.rotulo,
        nome_da_versao: lido.nome_da_versao,
        codigo_da_versao: lido.codigo_da_versao,
        ..atual.clone()
    }
}

fn montar(pasta: &Path, apk: &[u8], registro: &Registro) -> Resultado<()> {
    fs::create_dir(pasta).map_err(em(pasta))?;
    for dados in [PASTA_DE_DADOS, PASTA_DE_DADOS_DE_APARELHO] {
        let dados = pasta.join(dados);
        fs::create_dir(&dados).map_err(em(&dados))?;
    }
    let trava = pasta.join(TRAVA);
    File::create(&trava).map_err(em(&trava))?;
    gravar_app(pasta, apk, registro)
}

/// O que muda numa Instalação quando o APK muda: o APK, as bibliotecas nativas dele e o registro.
fn gravar_app(pasta: &Path, apk: &[u8], registro: &Registro) -> Resultado<()> {
    gravar(&pasta.join(APK), apk)?;
    bibliotecas::extrair(&Zip::ler(apk)?, pasta)?;
    gravar(&pasta.join(REGISTRO), registro.escrever().as_bytes())
}

/// Grava o arquivo e espera ele chegar ao disco.
fn gravar(caminho: &Path, conteudo: &[u8]) -> Resultado<()> {
    let gravado = File::create(caminho).and_then(|mut arquivo| {
        arquivo.write_all(conteudo)?;
        arquivo.sync_all()
    });
    gravado.map_err(em(caminho))
}

#[cfg(test)]
mod testes;
