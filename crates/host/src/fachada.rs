// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A fachada de sistema de arquivos do processo do Runtime ([ADR 0012]): todo o código que veio do
//! Android enxerga só caminhos do Android, e cada um vira um caminho do hospedeiro por uma tabela de
//! raízes que o lançador entrega, ou é recusado. É o único lugar do processo que conhece caminho do
//! hospedeiro; a libc de fachada (`glue/libc`) chama este módulo de cada função da libc que recebe
//! ou devolve caminho.
//!
//! - Cada raiz liga um prefixo do Android a uma pasta (ou a um arquivo) do hospedeiro, só para
//!   leitura (`EROFS` na escrita) ou para leitura e escrita; vale a raiz de prefixo mais longo.
//! - A Instalação de um app (`instalacao.json`, `base.apk`, `lib/arm64/`, `dados/`,
//!   `dados-de-aparelho/`) dá as raízes dele: `/data/user/0/<pacote>` e `/data/data/<pacote>`, `/data/user_de/0/<pacote>` e
//!   `/data/app/<pacote>/base.apk` e `/data/app/<pacote>/lib/arm64`, estes só para leitura, e o uid
//!   do app.
//! - Todo caminho fora das raízes, inclusive os do hospedeiro, é recusado com `EACCES`, o que o
//!   Android responde a um app fora das pastas dele.
//! - As pastas do Android acima de uma raiz (`/`, `/data`, `/data/user/0`) existem para quem pergunta
//!   por elas (`stat`, `lstat`, `access`) ou pelo volume delas (`statfs`, `statvfs`), como no Android, em que
//!   o app passa por elas e não as lê: listar, abrir ou escrever continua recusado.
//! - O mapa de fontes do sistema e a pasta das fontes de reserva (`fontes`) são raízes que ficam
//!   prontas depois do início do processo.
//!
//! O caminho é normalizado pelo texto (`.` some, `..` sobe sem passar da raiz, como no kernel), o
//! relativo é relativo ao diretório de trabalho do Android (começa em `/`), e o prefixo é comparado
//! com distinção de caixa, como no Android. Depois de traduzido, a parte que existe é resolvida no
//! hospedeiro (`realpath`): um link simbólico que leva para fora da raiz é recusado. A fachada não é
//! a fronteira de isolamento, que é do sandbox do sistema (Degrau 2): a troca de um link entre a
//! conferência e a abertura não é coberta, e dentro da raiz valem as regras do sistema de arquivos
//! do hospedeiro (no APFS padrão, `a` e `A` são o mesmo arquivo).
//!
//! [ADR 0012]: ../../../docs/adr/0012-caminhos-do-android-no-processo-inteiro.md

use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;

use crate::{fuso, rede};

mod configuracao;
pub use configuracao::{
    ErroDeConfiguracao, VARIAVEIS_DO_HOSPEDEIRO, VARIAVEL_DA_CONFIGURACAO, ler_configuracao,
};

/// O maior nome de um arquivo no Android, em bytes. O APFS conta 255 caracteres, e um nome maior não
/// caberia no `dirent` do app.
const MAIOR_NOME: usize = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recusa {
    /// Fora das raízes: `EACCES`.
    ForaDasRaizes,
    /// Escrita em raiz só para leitura: `EROFS`.
    SomenteLeitura,
    /// Caminho abaixo de uma raiz que é arquivo: `ENOTDIR`.
    NaoEDiretorio,
    /// O caminho não cabe onde foi pedido, ou um nome dele passa do limite: `ENAMETOOLONG`.
    LongoDemais,
}

impl Recusa {
    /// O errno do hospedeiro da recusa, que a libc de fachada devolve como a libc devolveria.
    pub fn errno(self) -> i32 {
        match self {
            Recusa::ForaDasRaizes => libc::EACCES,
            Recusa::SomenteLeitura => libc::EROFS,
            Recusa::NaoEDiretorio => libc::ENOTDIR,
            Recusa::LongoDemais => libc::ENAMETOOLONG,
        }
    }
}

/// O que a operação faz com o caminho.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modo {
    /// A operação cria, muda ou apaga o arquivo (ou o diretório dele).
    pub escrita: bool,
    /// A operação segue o link simbólico do último componente (`open`, `stat`); `lstat`,
    /// `readlink`, `unlink` e `rename` não seguem.
    pub segue_link: bool,
    /// A escrita só muda atributos do arquivo (modo, dono, datas, atributos estendidos), sem
    /// criar, apagar, trocar nem mudar o conteúdo: vale também para a pasta da raiz em si.
    pub so_atributos: bool,
}

impl Modo {
    pub const LEITURA: Modo = Modo {
        escrita: false,
        segue_link: true,
        so_atributos: false,
    };
    pub const ESCRITA: Modo = Modo {
        escrita: true,
        segue_link: true,
        so_atributos: false,
    };
    pub const LEITURA_SEM_SEGUIR: Modo = Modo {
        escrita: false,
        segue_link: false,
        so_atributos: false,
    };
    pub const ESCRITA_SEM_SEGUIR: Modo = Modo {
        escrita: true,
        segue_link: false,
        so_atributos: false,
    };
    pub const ATRIBUTOS: Modo = Modo {
        escrita: true,
        segue_link: true,
        so_atributos: true,
    };
    pub const ATRIBUTOS_SEM_SEGUIR: Modo = Modo {
        escrita: true,
        segue_link: false,
        so_atributos: true,
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raiz {
    prefixo: Vec<String>,
    pasta: PathBuf,
    escrita: bool,
    do_app: bool,
}

impl Raiz {
    /// Raiz do prefixo do Android (absoluto) na pasta ou no arquivo do hospedeiro, que precisa
    /// existir.
    pub fn nova(prefixo: &str, pasta: &Path, escrita: bool) -> Result<Self, ErroDeConfiguracao> {
        if !prefixo.starts_with('/') {
            return Err(ErroDeConfiguracao(format!(
                "prefixo não absoluto: {prefixo}"
            )));
        }
        let componentes = normalizar(&[], prefixo);
        if componentes.is_empty() {
            return Err(ErroDeConfiguracao("a raiz / não é mapeada".into()));
        }
        let pasta = pasta
            .canonicalize()
            .map_err(|e| ErroDeConfiguracao(format!("{}: {e}", pasta.display())))?;
        Ok(Self {
            prefixo: componentes,
            pasta,
            escrita,
            do_app: false,
        })
    }

    /// A mesma raiz, marcada como da Instalação do app: só dela o loader lê bibliotecas (G6).
    fn do_app(self) -> Self {
        Self {
            do_app: true,
            ..self
        }
    }
}

pub struct Fachada {
    /// Da de prefixo mais longo para a de mais curto; entre iguais, na ordem da configuração.
    raizes: Vec<Raiz>,
    uid: u32,
    pasta_de_bibliotecas: Option<String>,
    rede: rede::Modo,
    fuso: fuso::Modo,
    diretorio_atual: Mutex<Vec<String>>,
    tardias: OnceLock<Tardias>,
}

/// Raízes que ficam prontas depois do início do processo. Quem pede um caminho sob um dos prefixos
/// delas espera a tarefa que as faz; os outros caminhos não esperam.
struct Tardias {
    prefixos: Vec<Vec<String>>,
    tarefa: Mutex<Option<JoinHandle<Vec<Raiz>>>>,
    prontas: OnceLock<Vec<Raiz>>,
}

impl Tardias {
    fn atendem(&self, componentes: &[String]) -> bool {
        self.prefixos.iter().any(|p| componentes.starts_with(p))
    }

    fn esperar(&self) -> &[Raiz] {
        self.prontas.get_or_init(|| {
            let tarefa = self.tarefa.lock().unwrap_or_else(|e| e.into_inner()).take();
            tarefa.map_or(Vec::new(), |t| t.join().unwrap_or_default())
        })
    }
}

impl Fachada {
    pub fn nova(mut raizes: Vec<Raiz>, uid: u32) -> Result<Self, ErroDeConfiguracao> {
        for (i, raiz) in raizes.iter().enumerate() {
            if raizes[..i]
                .iter()
                .any(|outra| outra.prefixo == raiz.prefixo)
            {
                return Err(ErroDeConfiguracao(format!(
                    "raiz repetida: /{}",
                    raiz.prefixo.join("/")
                )));
            }
        }
        raizes.sort_by_key(|r| std::cmp::Reverse(r.prefixo.len()));
        Ok(Self {
            raizes,
            uid,
            pasta_de_bibliotecas: None,
            rede: rede::Modo::default(),
            fuso: fuso::Modo::default(),
            diretorio_atual: Mutex::new(Vec::new()),
            tardias: OnceLock::new(),
        })
    }

    /// Acrescenta as raízes que a tarefa vai devolver, todas sob os prefixos dados, uma vez só no
    /// processo. Um caminho sob eles que não estiver nelas continua valendo pelas outras raízes.
    pub fn esperar_raizes(&self, prefixos: &[&str], tarefa: JoinHandle<Vec<Raiz>>) {
        let tardias = Tardias {
            prefixos: prefixos.iter().map(|p| normalizar(&[], p)).collect(),
            tarefa: Mutex::new(Some(tarefa)),
            prontas: OnceLock::new(),
        };
        assert!(
            self.tardias.set(tardias).is_ok(),
            "raízes tardias já definidas"
        );
    }

    /// A raiz do caminho: a tardia, se ele é de uma delas, ou a de prefixo mais longo.
    fn raiz_de(&self, componentes: &[String]) -> Option<&Raiz> {
        let tardia = self
            .tardias
            .get()
            .filter(|t| t.atendem(componentes))
            .and_then(|t| {
                t.esperar()
                    .iter()
                    .find(|r| componentes.starts_with(&r.prefixo))
            });
        tardia.or_else(|| {
            self.raizes
                .iter()
                .find(|r| componentes.starts_with(&r.prefixo))
        })
    }

    /// A pasta do hospedeiro de uma raiz abaixo do caminho, se ele é uma pasta acima de alguma; vale
    /// antes uma em que o app escreve, que é a do volume dos dados. No Android a pasta existe, e um
    /// programa que confere um caminho pasta por pasta, como o SQLite, passa por ela.
    pub fn raiz_abaixo(&self, caminho: &str) -> Option<&Path> {
        let componentes = self.componentes(caminho);
        if self.raiz_de(&componentes).is_some() {
            return None;
        }
        let abaixo = |r: &&Raiz| r.prefixo.starts_with(&componentes);
        self.raizes
            .iter()
            .filter(abaixo)
            .max_by_key(|r| (r.do_app, r.escrita))
            .map(|r| r.pasta.as_path())
    }

    /// O uid do Android do processo: o do app da Instalação, ou o que o lançador deu.
    pub fn uid(&self) -> u32 {
        self.uid
    }

    /// A rede que o lançamento dá ao processo.
    pub fn rede(&self) -> rede::Modo {
        self.rede
    }

    /// De onde vem o fuso horário do processo.
    pub fn fuso(&self) -> fuso::Modo {
        self.fuso
    }

    /// Se o processo é o de um app instalado.
    pub fn de_um_app(&self) -> bool {
        self.raizes.iter().any(|r| r.do_app)
    }

    /// A pasta das bibliotecas nativas do app no Android (`nativeLibraryDir`), se o processo é de
    /// uma Instalação que tem alguma.
    pub fn pasta_de_bibliotecas(&self) -> Option<&str> {
        self.pasta_de_bibliotecas.as_deref()
    }

    /// O arquivo do hospedeiro e o caminho canônico do Android de uma biblioteca nativa do app. Só
    /// valem as raízes da Instalação: o loader não executa código de outro lugar (guardrail G6).
    pub fn biblioteca_do_app(&self, caminho: &str) -> std::io::Result<(PathBuf, String)> {
        let recusado = |recusa: Recusa| std::io::Error::from_raw_os_error(recusa.errno());
        let do_app = self
            .raiz_de(&self.componentes(caminho))
            .is_some_and(|raiz| raiz.do_app);
        if !do_app {
            return Err(recusado(Recusa::ForaDasRaizes));
        }
        let hospedeiro = self
            .para_hospedeiro(caminho, Modo::LEITURA)
            .map_err(recusado)?
            .canonicalize()?;
        let android = self
            .para_android(&hospedeiro)
            .ok_or_else(|| recusado(Recusa::ForaDasRaizes))?;
        Ok((hospedeiro, android))
    }

    fn componentes(&self, caminho: &str) -> Vec<String> {
        let atual = self
            .diretorio_atual
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        normalizar(&atual, caminho)
    }

    /// O caminho do hospedeiro do caminho do Android, ou a recusa.
    pub fn para_hospedeiro(&self, caminho: &str, modo: Modo) -> Result<PathBuf, Recusa> {
        let componentes = self.componentes(caminho);
        if componentes.iter().any(|c| c.len() > MAIOR_NOME) {
            return Err(Recusa::LongoDemais);
        }
        let raiz = self.raiz_de(&componentes).ok_or(Recusa::ForaDasRaizes)?;
        if modo.escrita && !raiz.escrita {
            return Err(Recusa::SomenteLeitura);
        }
        let resto = &componentes[raiz.prefixo.len()..];
        if !resto.is_empty() && !raiz.pasta.is_dir() {
            return Err(Recusa::NaoEDiretorio);
        }
        if resto.is_empty() && modo.escrita && !modo.so_atributos && raiz.pasta.is_dir() {
            // A pasta da raiz em si não é apagada, trocada nem aberta para escrita; os atributos
            // dela mudam, como os da pasta de dados do app no Android.
            return Err(Recusa::ForaDasRaizes);
        }
        let mut hospedeiro = raiz.pasta.clone();
        hospedeiro.extend(resto);
        conferir_dentro(&raiz.pasta, &hospedeiro, modo.segue_link)?;
        Ok(hospedeiro)
    }

    /// O caminho do Android de um caminho do hospedeiro dentro de uma raiz (o que `realpath`,
    /// `readlink` e `dladdr` devolvem); nulo se estiver fora. Entre raízes da mesma pasta vale a
    /// primeira da configuração (`/data/user/0/<pacote>`, o caminho canônico no Android).
    pub fn para_android(&self, hospedeiro: &Path) -> Option<String> {
        let tardias = self.tardias.get().and_then(|t| t.prontas.get());
        self.raizes
            .iter()
            .chain(tardias.into_iter().flatten())
            .filter_map(|raiz| {
                hospedeiro
                    .strip_prefix(&raiz.pasta)
                    .ok()
                    .map(|resto| (raiz, resto))
            })
            .min_by_key(|(raiz, _)| std::cmp::Reverse(raiz.pasta.components().count()))
            .map(|(raiz, resto)| {
                let partes = raiz.prefixo.iter().map(String::as_str);
                let mut android = String::new();
                for parte in partes.chain(resto.iter().filter_map(|p| p.to_str())) {
                    android.push('/');
                    android.push_str(parte);
                }
                android
            })
    }

    /// Troca o diretório de trabalho do Android; o caminho precisa ser um diretório alcançável ou
    /// `/`, em que o processo começa: o app volta para lá, e listar ou criar ali continua recusado.
    pub fn mudar_de_diretorio(&self, caminho: &str) -> Result<(), i32> {
        if self.componentes(caminho).is_empty() {
            self.diretorio_atual
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
            return Ok(());
        }
        let hospedeiro = self
            .para_hospedeiro(caminho, Modo::LEITURA)
            .map_err(Recusa::errno)?;
        match std::fs::metadata(&hospedeiro) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(libc::ENOTDIR),
            Err(e) => return Err(e.raw_os_error().unwrap_or(libc::EIO)),
        }
        let mut atual = self
            .diretorio_atual
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *atual = normalizar(&atual, caminho);
        Ok(())
    }

    /// O diretório de trabalho do Android.
    pub fn diretorio_atual(&self) -> String {
        let atual = self
            .diretorio_atual
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if atual.is_empty() {
            "/".to_owned()
        } else {
            format!("/{}", atual.join("/"))
        }
    }

    /// O uid do Android de um dono de arquivo do hospedeiro: o usuário do hospedeiro é o app.
    pub fn uid_para_android(&self, hospedeiro: u32) -> u32 {
        if hospedeiro == uid_do_hospedeiro() {
            self.uid
        } else {
            hospedeiro
        }
    }

    /// O uid do hospedeiro de um uid do Android (`chown`): o do app é o usuário do hospedeiro.
    pub fn uid_para_hospedeiro(&self, android: u32) -> u32 {
        if android == self.uid {
            uid_do_hospedeiro()
        } else {
            android
        }
    }
}

impl Fachada {
    /// O gid do hospedeiro de um gid do Android (`chown`): os grupos do app no Android, o dele
    /// (igual ao uid) e o de cache (`UserHandle.getCacheAppGid`, em que o Android põe as pastas de
    /// cache), são o grupo do usuário do hospedeiro.
    pub fn gid_para_hospedeiro(&self, android: u32) -> u32 {
        if android == self.uid || Some(android) == gid_de_cache(self.uid) {
            gid_do_hospedeiro()
        } else {
            android
        }
    }
}

/// O gid de cache de um uid de app, como `UserHandle.getCacheAppGid`: no mesmo usuário, o appId
/// passa da faixa dos apps (10000 a 19999) para a de cache (20000 a 29999).
fn gid_de_cache(uid: u32) -> Option<u32> {
    let usuario = uid / 100_000;
    let app = uid % 100_000;
    (10_000..20_000)
        .contains(&app)
        .then(|| usuario * 100_000 + app + 10_000)
}

fn gid_do_hospedeiro() -> u32 {
    // SAFETY: getgid não tem pré-condição.
    unsafe { libc::getgid() }
}

fn uid_do_hospedeiro() -> u32 {
    // SAFETY: getuid não tem pré-condição.
    unsafe { libc::getuid() }
}

/// Os componentes do caminho do Android, sem `.` nem `..`, a partir de `/`; o relativo parte de
/// `atual`.
fn normalizar(atual: &[String], caminho: &str) -> Vec<String> {
    let mut componentes: Vec<String> = if caminho.starts_with('/') {
        Vec::new()
    } else {
        atual.to_vec()
    };
    for parte in caminho.split('/') {
        match parte {
            "" | "." => {}
            ".." => {
                componentes.pop();
            }
            _ => componentes.push(parte.to_owned()),
        }
    }
    componentes
}

/// Confere, no hospedeiro, que a parte existente do caminho continua dentro da raiz depois de
/// resolvidos os links simbólicos.
fn conferir_dentro(pasta: &Path, hospedeiro: &Path, segue_link: bool) -> Result<(), Recusa> {
    if hospedeiro == pasta {
        return Ok(());
    }
    let mut existente = if segue_link {
        hospedeiro
    } else {
        hospedeiro.parent().unwrap_or(hospedeiro)
    };
    loop {
        match existente.canonicalize() {
            Ok(resolvido) => {
                return if resolvido.starts_with(pasta) {
                    Ok(())
                } else {
                    Err(Recusa::ForaDasRaizes)
                };
            }
            Err(_) => match existente.parent() {
                Some(pai) if existente.components().next_back() != Some(Component::RootDir) => {
                    existente = pai
                }
                _ => return Err(Recusa::ForaDasRaizes),
            },
        }
    }
}

static FACHADA: OnceLock<Fachada> = OnceLock::new();

/// A fachada do processo, lida na primeira chamada da configuração que o lançador põe em
/// `APKRUNTIME_FACHADA`. Sem configuração, ou com uma inválida, o processo para: não há modo sem
/// fachada.
pub fn do_processo() -> &'static Fachada {
    FACHADA.get_or_init(|| match configuracao::do_ambiente() {
        Ok(fachada) => fachada,
        Err(erro) => {
            eprintln!("apk-runtime: fachada de sistema de arquivos: {}", erro.0);
            std::process::abort();
        }
    })
}

#[cfg(test)]
mod testes;
