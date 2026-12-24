// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O comando `apk-runtime`, na raiz do pacote do Runtime.
#![forbid(unsafe_code)]

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use instalacao::Registro;
use instalacao::runtime::usar;
use instalador::credenciais::Chaveiro;
use instalador::runtimes::{Papel, Runtimes, versao_do};
use instalador::{Instalador, Lancadores, Resultado};

const AJUDA: &str = "\
uso: apk-runtime [--raiz PASTA] [--lancadores PASTA] [--runtimes PASTA] COMANDO

  instalar APK        cria a Instalação de um APK, que é um arquivo deste computador, e o Lançador
                      dela, o app que aparece no Finder e no Dock
  executar PACOTE     abre o app e espera ele terminar
  listar              mostra as Instalações
  atualizar PACOTE APK
                      troca o APK do app por outro do mesmo app, assinado pela mesma chave e de
                      versão igual ou maior; os dados do app ficam
  voltar PACOTE       troca o APK do app pelo que estava antes da última troca; os dados ficam
  remover PACOTE      apaga o Lançador, as credenciais e a Instalação, com os dados do app

  runtime instalar    instala o Runtime da pasta deste comando e o põe em vigor: os apps passam a
                      abrir com ele, e os que estão abertos seguem com o deles até fechar
  runtime voltar      põe em vigor o Runtime que estava antes da última troca
  runtime listar      mostra os Runtimes instalados

--raiz diz onde ficam as Instalações; o padrão é a pasta APK Runtime/Instalacoes do Application
Support do usuário. --lancadores diz onde ficam os Lançadores; o padrão é a pasta Applications do
usuário. --runtimes diz onde ficam os Runtimes instalados; o padrão é a pasta APK Runtime/Runtime do
Application Support do usuário. Com --raiz e sem --lancadores, nenhum Lançador é criado; com --raiz e
sem --runtimes, os apps usam o Runtime da pasta deste comando.

Para os testes, --chaveiro ARQUIVO diz o chaveiro das credenciais; com --raiz e sem ele, o do usuário
não é tocado. executar aceita as opções do Lançador (--janela-de-teste, --sem-janela,
--raiz-leitura PREFIXO=PASTA) e, depois de --, outro programa para o processo do app, com as opções
da VM. Sem Lançador, aceita também --acessibilidade, que deixa outros programas do Mac lerem e
acionarem a janela.";

/// O erro que sai com a ajuda e o código 2: o comando foi escrito errado.
struct Uso(String);

enum Falha {
    Uso(Uso),
    Comando(String),
}

impl From<Uso> for Falha {
    fn from(uso: Uso) -> Falha {
        Falha::Uso(uso)
    }
}

impl From<String> for Falha {
    fn from(mensagem: String) -> Falha {
        Falha::Comando(mensagem)
    }
}

/// A pasta do Runtime, que é a deste comando.
fn runtime() -> Resultado<PathBuf> {
    let comando = env::current_exe()
        .and_then(|c| c.canonicalize())
        .map_err(|e| format!("a pasta do Runtime: {e}"))?;
    comando
        .parent()
        .map(PathBuf::from)
        .ok_or_else(|| "a pasta do Runtime: o comando não está em uma pasta".into())
}

/// Onde ficam os apps que o usuário vê no Mac, além da pasta dele. Os do sistema estão em mais de uma: o
/// Safari vem com a segunda, e o Finder está na última.
const APPS_DO_MAC: [&str; 4] = [
    "/Applications",
    "/System/Applications",
    "/System/Cryptexes/App/System/Applications",
    "/System/Library/CoreServices",
];

/// Onde o comando mexe, pelas opções que vêm antes dele.
struct Lugares {
    raiz: PathBuf,
    /// A pasta dos Lançadores e as outras de apps.
    lancadores: Option<(PathBuf, Vec<PathBuf>)>,
    chaveiro: Option<Chaveiro>,
    runtimes: Option<Runtimes>,
}

impl Lugares {
    /// O Instalador, com os Lançadores abrindo o Runtime dado.
    fn instalador(self, runtime: PathBuf) -> Instalador {
        let mut instalador = Instalador::novo(self.raiz);
        if let Some((pasta, vizinhas)) = self.lancadores {
            instalador = instalador.com_lancadores(Lancadores {
                pasta,
                vizinhas,
                runtime,
            });
        }
        if let Some(chaveiro) = self.chaveiro {
            instalador = instalador.com_chaveiro(chaveiro);
        }
        instalador
    }
}

/// Os lugares que as opções antes do comando dizem; elas saem dos argumentos.
fn com_as_opcoes(argumentos: &mut Vec<String>) -> Result<Lugares, Falha> {
    let (mut raiz, mut lancadores, mut chaveiro, mut runtimes) = (None, None, None, None);
    loop {
        let destino = match argumentos.first().map(String::as_str) {
            Some("--raiz") => &mut raiz,
            Some("--lancadores") => &mut lancadores,
            Some("--chaveiro") => &mut chaveiro,
            Some("--runtimes") => &mut runtimes,
            _ => break,
        };
        if argumentos.len() < 2 {
            return Err(Uso(format!("{} pede o caminho", argumentos[0])).into());
        }
        *destino = argumentos.drain(..2).nth(1).map(PathBuf::from);
    }
    // Uma raiz dada à mão não mexe em nada do usuário fora dela, a não ser que se diga onde.
    let padrao = raiz.is_none();
    let casa = env::home_dir().ok_or_else(|| "sem a pasta pessoal do usuário (HOME)".to_owned())?;
    let do_runtime = casa.join("Library/Application Support/APK Runtime");
    let pasta_de_apps = casa.join("Applications");
    Ok(Lugares {
        raiz: raiz.unwrap_or_else(|| do_runtime.join("Instalacoes")),
        lancadores: lancadores
            .or_else(|| padrao.then(|| pasta_de_apps.clone()))
            .map(|pasta| {
                let vizinhas = APPS_DO_MAC.map(PathBuf::from).into_iter();
                let vizinhas = vizinhas.chain([pasta_de_apps]).filter(|_| padrao);
                (pasta, vizinhas.collect())
            }),
        chaveiro: chaveiro
            .map(Chaveiro::Arquivo)
            .or_else(|| padrao.then_some(Chaveiro::DoUsuario)),
        runtimes: runtimes
            .or_else(|| padrao.then(|| do_runtime.join("Runtime")))
            .map(Runtimes::novo),
    })
}

/// O Runtime que os apps usam: o instalado que está em vigor ou, sem lugar para Runtimes instalados, o
/// deste comando. Se ainda não há nenhum instalado, o deste comando é instalado.
fn runtime_dos_apps(runtimes: Option<&Runtimes>) -> Resultado<PathBuf> {
    let deste_comando = runtime()?;
    let Some(runtimes) = runtimes else {
        return Ok(deste_comando);
    };
    if let Some(em_vigor) = runtimes.em_vigor() {
        let outro = em_vigor.canonicalize().is_ok_and(|r| r != deste_comando);
        if outro && versao_do(&deste_comando).ok() != runtimes.versao_em_vigor() {
            eprintln!(
                "apk-runtime: os apps abrem com o Runtime instalado, que não é o desta pasta; para \
                 passar a este, use runtime instalar"
            );
        }
        return Ok(em_vigor);
    }
    let (versao, _) = runtimes.instalar(&deste_comando)?;
    println!("Runtime {versao} instalado");
    runtimes
        .em_vigor()
        .ok_or_else(|| "o Runtime instalado não ficou em vigor".into())
}

fn mexer_nos_runtimes(lugares: Lugares, argumentos: &[String]) -> Result<(), Falha> {
    let comando = um_argumento(argumentos, "instalar, voltar ou listar")?;
    let Some(runtimes) = &lugares.runtimes else {
        return Err(Uso("com --raiz, runtime pede --runtimes PASTA".into()).into());
    };
    match comando.as_str() {
        "instalar" => match runtimes.instalar(&runtime()?)? {
            (versao, None) => println!("Runtime {versao} em vigor"),
            (versao, Some(saiu)) => println!("Runtime {versao} em vigor, no lugar do {saiu}"),
        },
        "voltar" => {
            let (saiu, versao) = runtimes.voltar()?;
            println!("Runtime {versao} de volta, no lugar do {saiu}");
        }
        "listar" => {
            for versao in runtimes.listar()? {
                let papel = match versao.papel {
                    Papel::EmVigor => "em vigor",
                    Papel::Anterior => "anterior",
                    Papel::DeSaida => "de saída",
                };
                let uso = if versao.em_uso { "\tem uso" } else { "" };
                println!("{}\t{papel}{uso}", versao.nome);
            }
            return Ok(());
        }
        outro => return Err(Uso(format!("comando desconhecido: runtime {outro}")).into()),
    }
    // Os Lançadores que ainda abrem o Runtime de outra pasta passam para o caminho que não muda.
    if let Some(em_vigor) = runtimes.em_vigor() {
        let mudados = lugares
            .instalador(em_vigor.clone())
            .apontar_lancadores(&em_vigor)?;
        if mudados > 0 {
            println!("Lançadores que passaram a usar o Runtime instalado: {mudados}");
        }
    }
    Ok(())
}

fn um_argumento(argumentos: &[String], nome: &str) -> Result<String, Uso> {
    match argumentos {
        [unico] => Ok(unico.clone()),
        _ => Err(Uso(format!("falta {nome}, e só ele"))),
    }
}

fn executar(
    instalador: &Instalador,
    runtime: &Path,
    argumentos: &[String],
) -> Result<ExitCode, Falha> {
    let Some((pacote, opcoes)) = argumentos.split_first() else {
        return Err(Uso("falta PACOTE".into()).into());
    };
    let estado = instalador.executar(pacote, runtime, opcoes)?;
    match estado.code() {
        Some(codigo) => Ok(ExitCode::from(u8::try_from(codigo).unwrap_or(1))),
        None => Err(format!("{pacote} terminou por um sinal: {estado}").into()),
    }
}

fn mostrar_troca(verbo: &str, (antes, depois): (Registro, Registro)) {
    println!(
        "{} {verbo}: da versão {} para a {}, com os dados preservados",
        depois.app.pacote, antes.nome_da_versao, depois.nome_da_versao
    );
}

fn rodar(mut argumentos: Vec<String>) -> Result<ExitCode, Falha> {
    let lugares = com_as_opcoes(&mut argumentos)?;
    let Some((comando, argumentos)) = argumentos.split_first() else {
        return Err(Uso("falta o comando".into()).into());
    };
    if comando == "runtime" {
        mexer_nos_runtimes(lugares, argumentos)?;
        return Ok(ExitCode::SUCCESS);
    }
    let runtime = match comando.as_str() {
        "instalar" | "executar" | "atualizar" | "voltar" => {
            runtime_dos_apps(lugares.runtimes.as_ref())?
        }
        _ => PathBuf::new(),
    };
    // Enquanto este comando usa o Runtime, outro não o apaga.
    let _uso = usar(&runtime);
    let instalador = lugares.instalador(runtime.clone());
    match comando.as_str() {
        "instalar" => {
            let apk = um_argumento(argumentos, "APK")?;
            let (registro, pasta) = instalador.instalar(&PathBuf::from(apk))?;
            println!(
                "{} instalado: {}, versão {}, em {}",
                registro.app.pacote,
                registro.rotulo,
                registro.nome_da_versao,
                pasta.display()
            );
            if let Some(lancador) = registro.lancador {
                println!("Lançador em {lancador}");
            }
        }
        "executar" => return executar(&instalador, &runtime, argumentos),
        "listar" if argumentos.is_empty() => {
            for r in instalador.listar()? {
                println!("{}\t{}\t{}", r.app.pacote, r.nome_da_versao, r.rotulo);
            }
        }
        "atualizar" => {
            let [pacote, apk] = argumentos else {
                return Err(Uso("faltam PACOTE e APK, e só eles".into()).into());
            };
            mostrar_troca(
                "atualizado",
                instalador.atualizar(pacote, &PathBuf::from(apk))?,
            );
        }
        "voltar" => {
            let pacote = um_argumento(argumentos, "PACOTE")?;
            mostrar_troca("voltou", instalador.voltar(&pacote)?);
        }
        "remover" => {
            let pacote = um_argumento(argumentos, "PACOTE")?;
            let pasta = instalador.remover(&pacote)?;
            println!("{pacote} removido: {} apagada", pasta.display());
        }
        "ajuda" | "--help" | "-h" => println!("{AJUDA}"),
        outro => return Err(Uso(format!("comando desconhecido: {outro}")).into()),
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match rodar(env::args().skip(1).collect()) {
        Ok(codigo) => codigo,
        Err(Falha::Comando(mensagem)) => {
            eprintln!("apk-runtime: {mensagem}");
            ExitCode::FAILURE
        }
        Err(Falha::Uso(Uso(mensagem))) => {
            eprintln!("apk-runtime: {mensagem}\n\n{AJUDA}");
            ExitCode::from(2)
        }
    }
}
