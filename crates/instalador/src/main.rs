// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O comando `apk-runtime`, na raiz do pacote do Runtime.
#![forbid(unsafe_code)]

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use instalacao::de_fora::{citado, limpo, termo};
use instalacao::runtime::usar;
use instalador::lugares::{Lugares, Opcoes};
use instalador::origem::runtime::{self, Passo as PassoDoRuntime};
use instalador::origem::{
    Cancelamento, Falha as FalhaDaOrigem, GitHub, Origem, Passo, Procurada, RedeDoSistema,
    recusada, sem_arquivo,
};
use instalador::runtimes::{Papel, Runtimes, versao_do};
use instalador::{Feito, Instalador, Resultado, Troca};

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

  origem ligar PACOTE ENDEREÇO [ARQUIVO]
                      liga um app instalado ao endereço de uma versão dele no GitHub, como
                      github.com/DONO/REPOSITORIO/releases/tag/v1.0, e mostra o que entendeu; ARQUIVO é o
                      nome do APK, para quando a versão tem mais de um
  origem procurar PACOTE
                      diz se saiu uma versão mais nova que a instalada, sem baixar nada
  origem atualizar PACOTE
                      baixa a versão mais nova e atualiza o app, com as regras de atualizar
  origem desligar PACOTE
                      esquece o endereço

  runtime instalar    instala o Runtime da pasta deste comando e o põe em vigor: os apps passam a
                      abrir com ele, e os que estão abertos seguem com o deles até fechar
  runtime voltar      põe em vigor o Runtime guardado, depois de conferir cada arquivo dele: o que estava
                      em uso antes da última troca ou, se ele estava estragado, o que já estava guardado
  runtime listar      mostra os Runtimes instalados
  runtime procurar    diz se saiu uma versão mais nova do APK Runtime, sem baixar nada
  runtime atualizar   baixa a versão mais nova, confere a assinatura e a põe em vigor

--raiz diz onde ficam as Instalações; o padrão é a pasta APK Runtime/Instalacoes do Application
Support do usuário. --lancadores diz onde ficam os Lançadores; o padrão é a pasta Applications do
usuário. --runtimes diz onde ficam os Runtimes instalados; o padrão é a pasta APK Runtime/Runtime do
Application Support do usuário. Com --raiz e sem --lancadores, nenhum Lançador é criado; com --raiz e
sem --runtimes, os apps usam o Runtime da pasta deste comando.

Para os testes, --chaveiro ARQUIVO diz o chaveiro das credenciais; com --raiz e sem ele, o do usuário
não é tocado. --github http://127.0.0.1:PORTA põe um servidor deste computador no lugar do GitHub.
executar aceita as opções do Lançador (--janela-de-teste, --sem-janela,
--raiz-leitura PREFIXO=PASTA) e, depois de --, outro programa para o processo do app, com as opções
da VM. Sem Lançador, aceita também --acessibilidade, que deixa outros programas do Mac lerem e
acionarem a janela.";

/// O erro que sai com a ajuda e o código 2: o comando foi escrito errado.
struct Uso(String);

/// O erro cita caminhos, que podem ser longos.
const MAIOR_ERRO: usize = 4000;

enum Falha {
    Uso(Uso),
    Comando(String),
}

impl From<Uso> for Falha {
    fn from(uso: Uso) -> Falha {
        Falha::Uso(uso)
    }
}

impl From<FalhaDaOrigem> for Falha {
    fn from(falha: FalhaDaOrigem) -> Falha {
        Falha::Comando(falha.to_string())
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
    if let Some(instalado) = runtimes.instalar_se_falta(&deste_comando, &|_, _| ())? {
        println!("Runtime {} instalado", instalado.feito.0);
        avisar(instalado.ressalva);
    }
    runtimes
        .em_vigor()
        .ok_or_else(|| "o Runtime instalado não ficou em vigor".into())
}

fn mexer_nos_runtimes(lugares: Lugares, argumentos: &[String]) -> Result<(), Falha> {
    let comando = um_argumento(
        argumentos,
        "instalar, voltar, listar, procurar ou atualizar",
    )?;
    let Some(runtimes) = &lugares.runtimes else {
        return Err(Uso("com --raiz, runtime pede --runtimes PASTA".into()).into());
    };
    match comando.as_str() {
        "instalar" => {
            let instalado = runtimes.instalar(&runtime()?)?;
            match instalado.feito {
                (versao, None) => println!("Runtime {versao} em vigor"),
                (versao, Some(saiu)) => println!("Runtime {versao} em vigor, no lugar do {saiu}"),
            }
            avisar(instalado.ressalva);
        }
        "voltar" => {
            let versao = runtimes
                .guardada()
                .ok_or_else(|| "não há Runtime anterior guardado para voltar a ele".to_owned())?;
            match runtimes.voltar(&versao)? {
                None => println!("Runtime {versao} já em vigor: outro comando voltou a ele"),
                Some(Feito { feito, ressalva }) => {
                    println!("Runtime {versao} de volta, no lugar do {feito}");
                    avisar(ressalva);
                }
            }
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
        "procurar" => {
            let github = lugares.github()?;
            let achada = runtimes.procurar(&github, &Cancelamento::default())?;
            if let Some(nova) = do_runtime(runtimes, achada)? {
                let em_vigor = runtimes.numero_em_vigor();
                let numero = nova.numero();
                if em_vigor.as_deref() == Some(numero) {
                    println!(
                        "arquivos do APK Runtime em uso, {numero}, mudaram depois de instalados; para o \
                         refazer, use runtime atualizar"
                    );
                } else {
                    println!(
                        "saiu a versão {numero} do APK Runtime; para baixar, use runtime atualizar"
                    );
                }
            }
            return Ok(());
        }
        "atualizar" => {
            let github = lugares.github()?;
            let entrou = runtimes.atualizar(
                &github,
                &Cancelamento::default(),
                &mut mostrar_passo_do_runtime,
            )?;
            if let Some(Feito { feito, ressalva }) = do_runtime(runtimes, entrou)? {
                println!(
                    "APK Runtime atualizado para a versão {feito}; os apps abertos seguem com o deles até \
                     fechar"
                );
                avisar(ressalva);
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

/// A versão nova do Runtime ou, se não há uma para baixar, nada, com o motivo já dito. A recusada é um erro.
fn do_runtime<N>(runtimes: &Runtimes, achada: Procurada<N>) -> Resultado<Option<N>> {
    match achada {
        Procurada::Nova(nova) => return Ok(Some(nova)),
        Procurada::Nenhuma => println!(
            "nenhuma versão mais nova do APK Runtime que a em uso, {}",
            runtimes.numero_em_vigor().unwrap_or_default()
        ),
        Procurada::SemArquivo { versao } => println!("{}", sem_arquivo(&versao, "do APK Runtime")),
        Procurada::Recusada { versao, motivo } => {
            return Err(runtime::recusada(&versao, &motivo));
        }
    }
    Ok(None)
}

/// Diz o que ficou por fazer depois de um comando que deu certo.
fn avisar(ressalva: Option<String>) {
    if let Some(ressalva) = ressalva {
        eprintln!("apk-runtime: {ressalva}");
    }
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

/// Diz a troca, que vale mesmo com uma ressalva, e dá a ressalva como erro.
fn mostrar_troca(verbo: &str, troca: Feito<Troca>) -> Resultado<()> {
    let (antes, depois) = troca.feito;
    println!(
        "{} {verbo}: da versão {} para a {}, com os dados preservados",
        depois.app.pacote,
        termo(&antes.nome_da_versao),
        termo(&depois.nome_da_versao)
    );
    troca
        .ressalva
        .map_or(Ok(()), |r| Err(format!("{verbo}, mas {r}")))
}

fn mexer_na_origem(
    instalador: &Instalador,
    github: &GitHub<RedeDoSistema>,
    argumentos: &[String],
) -> Result<(), Falha> {
    // Ctrl+C encerra o processo, e o que estava sendo baixado some com ele.
    let sem_cancelar = Cancelamento::default();
    let Some((comando, argumentos)) = argumentos.split_first() else {
        return Err(Uso("falta ligar, procurar, atualizar ou desligar".into()).into());
    };
    match comando.as_str() {
        "ligar" => {
            let (pacote, endereco, arquivo) = match argumentos {
                [pacote, endereco] => (pacote, endereco, None),
                [pacote, endereco, arquivo] => (pacote, endereco, Some(arquivo.as_str())),
                _ => return Err(Uso("faltam PACOTE e ENDEREÇO".into()).into()),
            };
            // Sem o app instalado, nem se pergunta ao GitHub.
            instalador.origem(pacote)?;
            let origem = Origem::entender(github, endereco, arquivo, &sem_cancelar)?;
            let versoes = match origem.comeco.as_str() {
                "" => "as que são só o número".to_owned(),
                comeco => format!("as que começam com {comeco}"),
            };
            println!(
                "repositório: {}/{}\nversões: {versoes}\narquivo: {}",
                origem.dono, origem.repositorio, origem.arquivo
            );
            instalador.ligar(pacote, origem, &sem_cancelar)?;
            println!("{pacote} ligado a esta origem");
        }
        "procurar" => {
            let pacote = um_argumento(argumentos, "PACOTE")?;
            let achada = instalador.procurar(&pacote, github, &sem_cancelar)?;
            if let Some(nova) = do_app(instalador, &pacote, achada)? {
                println!(
                    "{pacote}: saiu a versão {}{}, em {}, com {:.1} MB; para baixar, use origem atualizar",
                    nova.versao,
                    if nova.previa { " (prévia)" } else { "" },
                    nova.arquivo.nome,
                    nova.arquivo.tamanho as f64 / 1e6
                );
            }
        }
        "atualizar" => {
            let pacote = um_argumento(argumentos, "PACOTE")?;
            let baixada =
                instalador.baixar_da_origem(&pacote, github, &sem_cancelar, &mut mostrar_passo)?;
            if let Some(baixada) = do_app(instalador, &pacote, baixada)? {
                mostrar_troca(
                    "atualizado",
                    instalador.atualizar_baixada(&baixada, &sem_cancelar)?,
                )?;
            }
        }
        "desligar" => {
            let pacote = um_argumento(argumentos, "PACOTE")?;
            let origem = instalador.desligar(&pacote, &sem_cancelar)?;
            println!(
                "{pacote} desligado de {}/{}",
                origem.dono, origem.repositorio
            );
        }
        outro => return Err(Uso(format!("comando desconhecido: origem {outro}")).into()),
    }
    Ok(())
}

/// A versão nova do app ou, se não há uma para baixar, nada, com o motivo já dito. A recusada é um erro.
fn do_app<N>(instalador: &Instalador, pacote: &str, achada: Procurada<N>) -> Resultado<Option<N>> {
    let de_quem = format!("de {pacote}");
    match achada {
        Procurada::Nova(nova) => return Ok(Some(nova)),
        Procurada::Nenhuma => {
            let registros = instalador.listar()?;
            let instalado = registros.iter().find(|r| r.app.pacote == pacote);
            let versao = termo(instalado.map_or("", |r| &r.nome_da_versao));
            println!("{pacote}: nenhuma versão mais nova que a instalada, {versao}");
        }
        Procurada::SemArquivo { versao } => println!("{}", sem_arquivo(&versao, &de_quem)),
        Procurada::Recusada { versao, motivo } => return Err(recusada(&versao, &de_quem, &motivo)),
    }
    Ok(None)
}

/// O andamento vai para a saída de erro, uma linha a cada décimo.
fn mostrar_passo(passo: Passo) {
    match passo {
        Passo::Procurando => eprintln!("procurando a versão mais nova"),
        Passo::Baixando {
            versao,
            recebidos,
            total,
        } => {
            let parte = recebidos * 100 / total;
            if parte.is_multiple_of(10) {
                eprintln!(
                    "baixando a versão {versao}: {parte}% de {:.1} MB",
                    total as f64 / 1e6
                );
            }
        }
        Passo::Conferindo => eprintln!("conferindo o APK"),
    }
}

fn mostrar_passo_do_runtime(passo: PassoDoRuntime) {
    match passo {
        PassoDoRuntime::Procurando => mostrar_passo(Passo::Procurando),
        PassoDoRuntime::Baixando {
            versao,
            recebidos,
            total,
        } => mostrar_passo(Passo::Baixando {
            versao,
            recebidos,
            total,
        }),
        // O Runtime novo é instalado como o de `runtime instalar`, que só diz quando o macOS o confere.
        PassoDoRuntime::Instalando(..) => {}
    }
}

fn rodar(mut argumentos: Vec<String>) -> Result<ExitCode, Falha> {
    let lugares = Opcoes::tirar_de(&mut argumentos).map_err(Uso)?.lugares()?;
    let Some((comando, argumentos)) = argumentos.split_first() else {
        return Err(Uso("falta o comando".into()).into());
    };
    if comando == "runtime" {
        mexer_nos_runtimes(lugares, argumentos)?;
        return Ok(ExitCode::SUCCESS);
    }
    let abre_o_runtime = match comando.as_str() {
        "instalar" | "executar" | "atualizar" | "voltar" => true,
        "origem" => argumentos.first().is_some_and(|a| a == "atualizar"),
        _ => false,
    };
    let runtime = if abre_o_runtime {
        runtime_dos_apps(lugares.runtimes.as_ref())?
    } else {
        PathBuf::new()
    };
    // Enquanto este comando usa o Runtime, outro não o apaga.
    let _uso = usar(&runtime);
    let github = lugares.github()?;
    let instalador = lugares.instalador(runtime.clone());
    match comando.as_str() {
        "instalar" => {
            let apk = um_argumento(argumentos, "APK")?;
            let Feito { feito, ressalva } = instalador.instalar(&PathBuf::from(apk))?;
            let (registro, pasta) = feito;
            println!(
                "{} instalado: {}, versão {}, em {}",
                registro.app.pacote,
                citado(&registro.rotulo),
                termo(&registro.nome_da_versao),
                pasta.display()
            );
            if let Some(ressalva) = ressalva {
                return Err(format!("instalado, mas {ressalva}").into());
            }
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
            )?;
        }
        "voltar" => {
            let pacote = um_argumento(argumentos, "PACOTE")?;
            mostrar_troca(
                "voltou",
                instalador.voltar(&pacote, &Cancelamento::default())?,
            )?;
        }
        "remover" => {
            let pacote = um_argumento(argumentos, "PACOTE")?;
            let Feito { feito, ressalva } = instalador.remover(&pacote)?;
            match ressalva {
                None => println!("{pacote} removido: {} apagada", feito.display()),
                Some(ressalva) => {
                    println!("{pacote} removido");
                    return Err(ressalva.into());
                }
            }
        }
        "origem" => mexer_na_origem(&instalador, &github, argumentos)?,
        "ajuda" | "--help" | "-h" => println!("{AJUDA}"),
        outro => return Err(Uso(format!("comando desconhecido: {outro}")).into()),
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match rodar(env::args().skip(1).collect()) {
        Ok(codigo) => codigo,
        Err(Falha::Comando(mensagem)) => {
            eprintln!("apk-runtime: {}", limpo(&mensagem, MAIOR_ERRO));
            ExitCode::FAILURE
        }
        Err(Falha::Uso(Uso(mensagem))) => {
            eprintln!("apk-runtime: {mensagem}\n\n{AJUDA}");
            ExitCode::from(2)
        }
    }
}
