// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Prepara uma versão do APK Runtime para publicar (ADR 0049, DI.8): as partes do Runtime e a lista delas,
//! assinada com a chave do chaveiro de quem publica. Não envia nada, e não vai no pacote.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use host::cofre::{self, Chaveiro, TAMANHO};
use instalador::Resultado;
use instalador::origem::runtime::{CHAVES, arquivo_da_lista, arquivo_da_parte, e_mais_nova};
use instalador::runtimes::conferir_com_a_janela;
use instalador::runtimes::lista::{ChavePublica, Lista, Retrato, chaves, retratos_do_pacote};

const AJUDA: &str = "\
uso: publicar [--chaveiro ARQUIVO] [--sem-perguntar] COMANDO

  chave-nova          cria no chaveiro a chave que assina as versões e mostra a pública dela, que entra
                      em compilacao/pacote/chaves-das-versoes; recusa se o chaveiro já tem uma
  chave               mostra a pública da chave que o chaveiro tem
  registrar PACOTE    anota em PACOTE.sha256 o que o pacote tem agora; é scripts/empacotar que chama
  versao PACOTE PASTA --anterior LISTA [--chaves-de-antes ARQUIVO]
                      põe em PASTA os arquivos da versão do PACOTE: as partes do Runtime, comprimidas, e a
                      lista delas, assinada; LISTA é a da última versão publicada, e o número novo tem de passar
                      do dela
  versao PACOTE PASTA --primeira
                      o mesmo, para a primeira versão de todas
  conferir PACOTE LISTA
                      falha se a LISTA não foi assinada por uma das chaves do PACOTE, ou mudou depois

A árvore do projeto, que é a da pasta atual, tem de estar sem mudanças e no commit do pacote, e o pacote,
como scripts/empacotar o deixou.
--chaves-de-antes é para quando a chave que assinou a LISTA saiu do Runtime: o arquivo de chaves da versão
em que ela ainda estava.

A chave privada nunca é mostrada nem gravada fora do chaveiro. O padrão é o chaveiro do usuário;
--chaveiro diz outro, como o da chave nova, numa troca. O macOS pode pedir a senha do
chaveiro; com --sem-perguntar, que é para os testes, isso vira erro.";

enum Falha {
    Uso(String),
    Comando(String),
}

impl From<String> for Falha {
    fn from(motivo: String) -> Falha {
        Falha::Comando(motivo)
    }
}

/// O que o comando `versao` recebe.
struct Versao<'a> {
    pacote: &'a Path,
    pasta: &'a Path,
    /// A lista da última versão, e o arquivo de chaves dela, se não é o do pacote.
    anterior: Option<(&'a Path, Option<&'a Path>)>,
}

fn main() -> ExitCode {
    let mut argumentos: Vec<String> = env::args().skip(1).collect();
    match executar(&mut argumentos) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Falha::Comando(motivo)) => {
            eprintln!("publicar: {motivo}");
            ExitCode::FAILURE
        }
        Err(Falha::Uso(motivo)) => {
            eprintln!("publicar: {motivo}\n\n{AJUDA}");
            ExitCode::from(2)
        }
    }
}

fn executar(argumentos: &mut Vec<String>) -> Result<(), Falha> {
    let mut chaveiro = Chaveiro::DoUsuario;
    let mut pergunta = true;
    if argumentos.len() > 1 && argumentos[0] == "--chaveiro" {
        chaveiro = Chaveiro::Arquivo(PathBuf::from(
            argumentos.drain(..2).nth(1).unwrap_or_default(),
        ));
    }
    if argumentos.first().is_some_and(|a| a == "--sem-perguntar") {
        argumentos.remove(0);
        pergunta = false;
    }
    let privada = DoChaveiro { chaveiro, pergunta };
    let argumentos: Vec<&str> = argumentos.iter().map(String::as_str).collect();
    match argumentos[..] {
        ["chave-nova"] => {
            let publica = privada.criar(ChavePublica::da_privada);
            println!("{}", publica?.escrever());
        }
        ["chave"] => {
            let publica = privada.usar(ChavePublica::da_privada);
            println!("{}", publica?.escrever());
        }
        ["registrar", pacote] => {
            let registro = registro_de(Path::new(pacote));
            let linhas = retratos_do_pacote(Path::new(pacote))?
                .into_iter()
                .map(|(nome, retrato)| format!("{}  {nome}\n", retrato.escrever()));
            fs::write(&registro, linhas.collect::<String>()).map_err(em(&registro))?;
        }
        ["versao", pacote, pasta, ref resto @ ..] => {
            let anterior = match *resto {
                ["--primeira"] => None,
                ["--anterior", lista] => Some((Path::new(lista), None)),
                ["--anterior", lista, "--chaves-de-antes", chaves] => {
                    Some((Path::new(lista), Some(Path::new(chaves))))
                }
                _ => {
                    let motivo = "falta --anterior LISTA, com a da última versão, ou --primeira";
                    return Err(Falha::Uso(motivo.into()));
                }
            };
            preparar(
                &Versao {
                    pacote: Path::new(pacote),
                    pasta: Path::new(pasta),
                    anterior,
                },
                &privada,
            )?;
        }
        ["conferir", pacote, lista] => {
            conferir_a_lista(
                Path::new(lista),
                &ler_chaves(&Path::new(pacote).join(CHAVES))?,
            )?;
        }
        [] => return Err(Falha::Uso("falta o comando".into())),
        [comando, ..] => return Err(Falha::Uso(format!("comando desconhecido: {comando}"))),
    }
    Ok(())
}

/// A chave privada, que só sai do chaveiro para ser usada, e cujos bytes são zerados logo depois (`cofre::Chave`
/// diz o que isso não alcança).
struct DoChaveiro {
    chaveiro: Chaveiro,
    /// Se o macOS pode pedir a senha a quem está no Mac.
    pergunta: bool,
}

impl DoChaveiro {
    fn criar<T>(&self, com: impl FnOnce(&[u8; TAMANHO]) -> Resultado<T>) -> Resultado<T> {
        com(&*cofre::criar_a_das_versoes(&self.chaveiro, self.pergunta)?)
    }

    fn usar<T>(&self, com: impl FnOnce(&[u8; TAMANHO]) -> Resultado<T>) -> Resultado<T> {
        com(&*cofre::ler_a_das_versoes(&self.chaveiro, self.pergunta)?)
    }
}

fn preparar(versao: &Versao, privada: &DoChaveiro) -> Resultado<()> {
    conferir_a_arvore(versao.pacote)?;
    conferir_com_a_janela(versao.pacote)?;
    conferir_o_registro(versao.pacote, &retratos_do_pacote(versao.pacote)?)?;
    let aceitas = ler_chaves(&versao.pacote.join(CHAVES))?;
    let publica = privada.usar(ChavePublica::da_privada)?;
    if !aceitas.contains(&publica) {
        return Err(format!(
            "a chave do chaveiro não está no {CHAVES} do pacote: quem instalasse esta versão não \
             aceitaria a seguinte"
        ));
    }
    let numero = instalador::runtimes::numero_do(versao.pacote)
        .ok_or_else(|| format!("{}: sem o número da versão", versao.pacote.display()))?;
    if let Some((lista, de_antes)) = versao.anterior {
        let da_lista = de_antes.map_or_else(|| Ok(aceitas.clone()), ler_chaves)?;
        let anterior = conferir_a_lista(lista, &da_lista)?;
        if !e_mais_nova(&numero, &anterior.numero) {
            return Err(format!(
                "o número {numero} não passa do da última versão, {}: mude compilacao/pacote/versao",
                anterior.numero
            ));
        }
    }
    let lista = versao.pasta.join(arquivo_da_lista(&numero));
    if lista.exists() {
        return Err(format!("{}: já existe", lista.display()));
    }
    let mut criados = Vec::new();
    let escrita: Resultado<Lista> = (|| {
        let montada = Lista::empacotar(versao.pacote, &mut |parte| {
            let arquivo = versao.pasta.join(arquivo_da_parte(&numero, parte));
            let saida = File::create_new(&arquivo).map_err(em(&arquivo))?;
            criados.push(arquivo);
            Ok(Box::new(BufWriter::new(saida)))
        })?;
        // De novo, agora com o que foi lido para as partes, que é o que vai ser assinado.
        conferir_o_registro(versao.pacote, &montada.retratos())?;
        let assinada = privada.usar(|c| montada.assinar(c))?;
        // Como o Runtime de quem recebe a lê.
        Lista::conferir(&assinada, &aceitas)?;
        criados.push(lista.clone());
        fs::write(&lista, assinada).map_err(em(&lista))?;
        Ok(montada)
    })();
    let montada = escrita.inspect_err(|_| {
        // Um sem os outros não serve. O que já estava na pasta fica.
        for arquivo in &criados {
            let _ = fs::remove_file(arquivo);
        }
    })?;
    println!("versão {numero}; envie a lista por último, porque é ela que anuncia a versão:");
    let tamanhos = montada.partes.iter().map(|parte| parte.tamanho);
    for (arquivo, tamanho) in criados.iter().zip(tamanhos) {
        println!("{:7.1} MB  {}", tamanho as f64 / 1e6, arquivo.display());
    }
    println!("            {}", lista.display());
    Ok(())
}

fn conferir_a_lista(lista: &Path, aceitas: &[ChavePublica]) -> Resultado<Lista> {
    let assinada = fs::read(lista).map_err(em(lista))?;
    Lista::conferir(&assinada, aceitas).map_err(|e| format!("{}: a lista {e}", lista.display()))
}

/// O arquivo ao lado do pacote com o que `scripts/empacotar` pôs nele.
fn registro_de(pacote: &Path) -> PathBuf {
    let mut nome = pacote.as_os_str().to_owned();
    nome.push(".sha256");
    nome.into()
}

/// Erro se estes não são, arquivo por arquivo, os que `scripts/empacotar` gerou.
///
/// Isto pega o pacote mudado depois, por engano ou por um programa que só mexa nele. Não pega um programa que
/// rode com a conta de quem publica e saiba disto: ele alcança também o registro, os fontes e as ferramentas do
/// build. Nem um binário compilado antes, de outra árvore: `scripts/empacotar` leva o que o build deixou.
fn conferir_o_registro(pacote: &Path, lidos: &BTreeMap<String, Retrato>) -> Resultado<()> {
    let registro = registro_de(pacote);
    let texto = fs::read_to_string(&registro)
        .map_err(|e| format!("{}: {e}: rode scripts/empacotar", registro.display()))?;
    let gerados: BTreeMap<&str, &str> = texto
        .lines()
        .filter_map(|linha| linha.split_once("  "))
        .map(|(resumo, nome)| (nome, resumo))
        .collect();
    let mudou = |nome: &str, como: &str| {
        Err(format!(
            "{}: {nome} {como} depois de scripts/empacotar: rode-o de novo",
            pacote.display()
        ))
    };
    if let Some(nome) = gerados.keys().find(|n| !lidos.contains_key(**n)) {
        return mudou(nome, "saiu");
    }
    for (nome, retrato) in lidos {
        match gerados.get(nome.as_str()) {
            None => return mudou(nome, "entrou"),
            Some(gerado) if *gerado != retrato.escrever() => return mudou(nome, "mudou"),
            Some(_) => {}
        }
    }
    Ok(())
}

/// Erro se a árvore não é, sem tirar nem pôr, a de que o pacote diz ter saído.
fn conferir_a_arvore(pacote: &Path) -> Resultado<()> {
    if !git(&["status", "--porcelain"])?.is_empty() {
        return Err("a árvore tem mudanças sem commit".into());
    }
    let arquivo = pacote.join("commit");
    let do_pacote = fs::read_to_string(&arquivo).map_err(em(&arquivo))?;
    if do_pacote.trim() != git(&["rev-parse", "HEAD"])? {
        return Err(
            "o pacote não é o do commit em que a árvore está: rode scripts/empacotar".into(),
        );
    }
    Ok(())
}

fn git(argumentos: &[&str]) -> Resultado<String> {
    let saida = Command::new("git").args(argumentos).output();
    let saida = saida.map_err(|e| format!("git: {e}"))?;
    if !saida.status.success() {
        return Err(format!(
            "git: {}",
            String::from_utf8_lossy(&saida.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&saida.stdout).trim().to_owned())
}

fn ler_chaves(arquivo: &Path) -> Resultado<Vec<ChavePublica>> {
    let texto = fs::read_to_string(arquivo).map_err(em(arquivo))?;
    chaves(&texto).map_err(|e| format!("{}: {e}", arquivo.display()))
}

fn em(caminho: &Path) -> impl Fn(io::Error) -> String + '_ {
    move |e| format!("{}: {e}", caminho.display())
}
