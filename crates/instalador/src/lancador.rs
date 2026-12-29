// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O Lançador de uma Instalação: o pacote `.app` do macOS com o nome e o ícone do app, que abre o
//! Runtime instalado com ela (ADR 0027).
//!
//! O executável é uma cópia do `lancador` do Runtime. Ele e o `Info.plist`, que só tem o que nunca
//! muda para aquele app, são assinados juntos: é a identidade pela qual o Keychain reconhece o app,
//! e ela não muda quando o nome, o ícone, a versão ou uma pasta mudam. Esses ficam nos recursos,
//! postos depois da assinatura: o nome em `InfoPlist.strings`, que o macOS mostra no lugar do que
//! o `Info.plist` diria, e em `abertura.plist` onde estão o Runtime e a Instalação. Só apaga ou
//! troca um `.app` que diz ser daquela Instalação.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use instalacao::identificador_do_lancador;
use sha2::{Digest, Sha256};

use crate::icones::Icones;
use crate::{Lancadores, Resultado, apps_do_mac, em, gravar, quarentena, rodar};

/// Os ícones de um arquivo ICNS: o tipo e o lado, em pixels, da imagem PNG dele.
pub const ICONES: [(&[u8; 4], u32); 8] = [
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic13", 256),
    (b"ic08", 256),
    (b"ic14", 512),
    (b"ic09", 512),
    (b"ic10", 1024),
];

const EXECUTAVEL: &str = "lancador";
const ICONE: &str = "icone.icns";
/// Onde estão o Runtime e a Instalação, que o executável do Lançador lê.
const ABERTURA: &str = "Contents/Resources/abertura.plist";
const ABERTURA_NO_CONTEUDO: &str = "Resources/abertura.plist";
const CHAVE_DO_RUNTIME: &str = "runtime";
const CHAVE_DA_INSTALACAO: &str = "instalacao";
/// O nome com que o arquivo do Lançador foi criado.
const CHAVE_DO_ARQUIVO: &str = "arquivo";
/// O nome do app. A pasta é a do idioma que o `Info.plist` declara, que vale para todos os outros.
const NOME: &str = "Contents/Resources/en.lproj/InfoPlist.strings";
/// O que segue o nome de um app que tem o mesmo nome que um app do Mac.
const DO_ANDROID: &str = " (Android)";
const CONTEUDO: &str = "Contents";
/// O começo do nome do Lançador que ainda está sendo montado, escondido ao lado do lugar dele.
const EM_MONTAGEM: &str = ".lancador-";
/// Dentro do que está sendo montado, o conteúdo que sai. Existe desde que o novo está inteiro.
const ANTERIOR: &str = "anterior";
const LISTA: &str = "Contents/Info.plist";
/// Tamanho máximo do nome do pacote, em bytes, com folga para o sufixo e o `.app`.
const MAIOR_NOME: usize = 120;

/// O que o Lançador mostra e abre.
pub struct Descricao<'a> {
    pub pacote: &'a str,
    /// O nome que o macOS mostra, o do `Lugar`.
    pub nome: &'a str,
    pub runtime: &'a Path,
    pub instalacao: &'a Path,
    /// O PNG de cada lado de `ICONES`. Sem eles fica o ícone que o Lançador já tem, se tem um.
    pub icones: Option<&'a Icones>,
    /// O nome com que o arquivo é criado, se não foi o usuário que o deu.
    pub arquivo: &'a str,
}

/// Onde o Lançador fica e o nome que ele mostra.
#[derive(Debug, PartialEq, Eq)]
pub struct Lugar {
    pub app: PathBuf,
    /// O nome que o arquivo tem, se não foi o usuário que o deu.
    pub arquivo: String,
    pub nome: String,
}

/// O lugar do Lançador da Instalação, dado o que ela já tem: com o nome do app; com "(Android)" junto, se
/// um app do Mac já mostra esse nome; ou com o pacote, se quem o tem é o Lançador de outro app Android.
/// Fica na pasta em que o usuário o pôs e, se ele o renomeou, com o nome que ele deu.
pub fn escolher_lugar(
    lancadores: &Lancadores,
    (rotulo, pacote): (&str, &str),
    instalacao: &Path,
    atual: Option<&Atual>,
) -> Resultado<Lugar> {
    let pasta = match atual.and_then(|a| a.app.parent()) {
        Some(pasta) => pasta.to_owned(),
        None => {
            let pasta = &lancadores.pasta;
            fs::create_dir_all(pasta).map_err(em(pasta))?;
            pasta.canonicalize().map_err(em(pasta))?
        }
    };
    let nome = so_o_visivel(rotulo);
    let nome = if nome.is_empty() { pacote } else { &nome };
    let nomes = ["", DO_ANDROID, &format!(" ({pacote})")].map(|sufixo| format!("{nome}{sufixo}"));
    let apps = apps_do_mac::achar(
        lancadores
            .vizinhas
            .iter()
            .chain([&lancadores.pasta, &pasta]),
    );
    let do_mac: Vec<&Path> = apps
        .iter()
        .map(PathBuf::as_path)
        .filter(|app| !vago(app) && !eh_lancador(app))
        .collect();
    let em_uso = apps_do_mac::nomes_em_uso(&nomes, &do_mac)?;
    // "(Android)" só distingue o app de um do Mac, e não de outro app Android.
    let candidatos = if em_uso[0] { [1, 2] } else { [0, 2] };
    let (arquivo, nome) = candidatos
        .into_iter()
        .filter(|i| !em_uso[*i])
        .map(|i| (arquivo_do(&nomes[i], pacote), &nomes[i]))
        .find(|(arquivo, _)| {
            let app = pasta.join(arquivo);
            vago(&app) || eh_de(&app, instalacao)
        })
        .ok_or_else(|| format!("{}: já há outro app com o nome {nome}", pasta.display()))?;
    Ok(Lugar {
        app: match atual {
            Some(atual) if atual.renomeado => atual.app.clone(),
            _ => pasta.join(&arquivo),
        },
        arquivo,
        nome: nome.clone(),
    })
}

/// O Lançador que uma Instalação já tem.
pub struct Atual {
    pub app: PathBuf,
    /// O usuário deu outro nome a ele.
    renomeado: bool,
}

/// Os Lançadores da Instalação, onde quer que o usuário os tenha posto: ao lado do que o registro diz e
/// nas pastas de apps. O do registro, se ainda está lá, vem primeiro.
pub fn achar(
    registrado: Option<&Path>,
    lancadores: Option<&Lancadores>,
    instalacao: &Path,
) -> Vec<Atual> {
    let ao_lado = registrado.and_then(Path::parent).map(Path::to_owned);
    let pastas = lancadores
        .into_iter()
        .flat_map(|l| [&l.pasta].into_iter().chain(&l.vizinhas))
        .chain(&ao_lado);
    let mut achados: Vec<PathBuf> = apps_do_mac::achar(pastas)
        .into_iter()
        .filter(|app| !eh_montagem(app) && eh_de(app, instalacao))
        .filter_map(|app| app.canonicalize().ok())
        .collect();
    achados.sort_by_key(|app| (Some(app.as_path()) != registrado, app.clone()));
    achados.dedup();
    let atual = |app: PathBuf| Atual {
        renomeado: renomeado(&app).unwrap_or(Some(app.as_path()) != registrado),
        app,
    };
    achados.into_iter().map(atual).collect()
}

/// Se o arquivo não tem mais o nome com que foi criado, que o Lançador guarda; nulo no que não guarda.
fn renomeado(app: &Path) -> Option<bool> {
    let abertura = fs::read_to_string(app.join(ABERTURA)).ok()?;
    let nome = app.file_name()?.to_string_lossy();
    abertura
        .contains(&format!("<key>{CHAVE_DO_ARQUIVO}</key>"))
        .then(|| !abertura.contains(&item_de_texto(CHAVE_DO_ARQUIVO, &nome)))
}

/// Leva o Lançador para o lugar novo, com a mesma pasta: quem o fixou no Dock continua a achá-lo.
pub fn mudar(antigo: &Path, novo: &Path) -> Resultado<()> {
    if antigo == novo {
        return Ok(());
    }
    // Entre dois discos, ou com um Lançador já no lugar novo, fica só o de lá, que é refeito.
    fs::rename(antigo, novo).or_else(|_| apagar(antigo))
}

/// Cria o Lançador no lugar escolhido, ao lado do qual ele é montado para aparecer inteiro. Se já há um
/// ali, só o conteúdo dele é trocado. Com `assinado`, a parte assinada é a desse Lançador, e não outra
/// feita do Runtime.
pub fn gerar(destino: &Path, descricao: &Descricao, assinado: Option<&Path>) -> Resultado<()> {
    let novo = destino.with_file_name(format!("{EM_MONTAGEM}{}.app", std::process::id()));
    apagar(&novo)?;
    let pronto = montar(&novo, destino, descricao, assinado).and_then(|()| {
        if !destino.is_dir() {
            return fs::rename(&novo, destino).map_err(em(destino));
        }
        let conteudo = destino.join(CONTEUDO);
        let anterior = novo.join(ANTERIOR);
        fs::create_dir(&anterior).map_err(em(&anterior))?;
        let tinha = conteudo.exists();
        if tinha {
            fs::rename(&conteudo, &anterior).map_err(em(&conteudo))?;
        }
        fs::rename(novo.join(CONTEUDO), &conteudo).map_err(|e| {
            if tinha {
                let _ = fs::rename(&anterior, &conteudo);
            }
            em(&conteudo)(e)
        })
    });
    // O que importa é se ele ficou pronto. O resto, se houver, sai no próximo.
    let _ = apagar(&novo);
    pronto
}

/// Os Lançadores da Instalação que pararam no meio da montagem, ao lado do lugar deles.
pub fn em_montagem(destino: &Path, instalacao: &Path) -> Vec<PathBuf> {
    let itens = destino.parent().and_then(|pasta| fs::read_dir(pasta).ok());
    itens
        .into_iter()
        .flatten()
        .flatten()
        .filter(|item| eh_montagem(&item.path()))
        .map(|item| item.path())
        .filter(|app| {
            let anterior = app.join(ANTERIOR).join(ABERTURA_NO_CONTEUDO);
            eh_de(app, instalacao) || diz_ser_de(&anterior, instalacao)
        })
        .collect()
}

fn eh_montagem(app: &Path) -> bool {
    let nome = app.file_name().unwrap_or_default().to_string_lossy();
    nome.starts_with(EM_MONTAGEM)
}

/// Termina uma montagem que parou entre tirar o conteúdo antigo do Lançador e pôr o novo, quando ele fica
/// vazio e some do Mac. A que parou em outro ponto não fez falta, e sai.
pub fn concluir(destino: &Path, montagem: &Path) -> Resultado<()> {
    let conteudo = destino.join(CONTEUDO);
    let novo = montagem.join(CONTEUDO);
    if montagem.join(ANTERIOR).exists() && novo.exists() && destino.is_dir() && !conteudo.exists() {
        fs::rename(&novo, &conteudo).map_err(em(&conteudo))?;
    }
    apagar(montagem)
}

/// Apaga um Lançador.
pub fn remover(lancador: &Atual) -> Resultado<()> {
    apagar(&lancador.app)
}

/// Faz o Lançador abrir o Runtime dado, se ele abre outro.
pub fn apontar(lancador: &Atual, runtime: &Path) -> Resultado<bool> {
    let arquivo = lancador.app.join(ABERTURA);
    let abertura = fs::read_to_string(&arquivo).map_err(em(&arquivo))?;
    let chave = format!("<key>{CHAVE_DO_RUNTIME}</key>");
    let fim = "</string>\n";
    let trecho = abertura.find(&chave).and_then(|i| {
        let inicio = abertura[..i].rfind('\n')? + 1;
        Some(inicio..i + abertura[i..].find(fim)? + fim.len())
    });
    let trecho = trecho.ok_or_else(|| format!("{}: não diz um Runtime", arquivo.display()))?;
    let novo = item_de_texto(CHAVE_DO_RUNTIME, texto(runtime)?);
    if abertura[trecho.clone()] == novo {
        return Ok(false);
    }
    let mudada = [&abertura[..trecho.start], &novo, &abertura[trecho.end..]].concat();
    let provisorio = arquivo.with_extension("nova");
    gravar(&provisorio, mudada.as_bytes())?;
    fs::rename(&provisorio, &arquivo).map_err(em(&arquivo))?;
    Ok(true)
}

/// A parte assinada do Lançador, com que o macOS o reconhece: o programa, o `Info.plist` e a assinatura.
fn assinar_de_novo(app: &Path, descricao: &Descricao) -> Resultado<()> {
    let identificador = identificador_do_lancador(descricao.pacote);
    let pasta = app.join("Contents/MacOS");
    fs::create_dir_all(&pasta).map_err(em(&pasta))?;
    let lista = app.join(LISTA);
    fs::write(&lista, info_plist(&identificador)).map_err(em(&lista))?;
    let origem = descricao.runtime.join("system/bin").join(EXECUTAVEL);
    let executavel = pasta.join(EXECUTAVEL);
    fs::copy(&origem, &executavel).map_err(em(&origem))?;
    let mut programa = fs::read(&executavel).map_err(em(&executavel))?;
    dar_uuid(&mut programa, &identificador)
        .ok_or_else(|| format!("{}: não é um programa do macOS", origem.display()))?;
    fs::write(&executavel, programa).map_err(em(&executavel))?;
    assinar(app, &identificador)
}

/// A mesma parte, copiada de um Lançador que já existe.
fn manter_assinado(app: &Path, assinado: &Path) -> Resultado<()> {
    const ASSINATURA: &str = "Contents/_CodeSignature/CodeResources";
    let programa = format!("Contents/MacOS/{EXECUTAVEL}");
    for item in [LISTA, &programa, ASSINATURA] {
        let copia = app.join(item);
        copia
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::copy(assinado.join(item), &copia))
            .map_err(em(&copia))?;
    }
    Ok(())
}

fn montar(
    app: &Path,
    destino: &Path,
    descricao: &Descricao,
    assinado: Option<&Path>,
) -> Resultado<()> {
    match assinado {
        Some(assinado) => manter_assinado(app, assinado)?,
        None => assinar_de_novo(app, descricao)?,
    }
    let gravar = |nome: &str, conteudo: &[u8]| {
        let arquivo = app.join(nome);
        arquivo
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&arquivo, conteudo))
            .map_err(em(&arquivo))
    };
    let nomes = [
        ("CFBundleName", Valor::Texto(descricao.nome)),
        ("CFBundleDisplayName", Valor::Texto(descricao.nome)),
    ];
    gravar(NOME, lista_de_propriedades(&nomes).as_bytes())?;
    let (runtime, instalacao) = (texto(descricao.runtime)?, texto(descricao.instalacao)?);
    let abertura = [
        (CHAVE_DO_RUNTIME, Valor::Texto(runtime)),
        (CHAVE_DA_INSTALACAO, Valor::Texto(instalacao)),
        (CHAVE_DO_ARQUIVO, Valor::Texto(descricao.arquivo)),
    ];
    gravar(ABERTURA, lista_de_propriedades(&abertura).as_bytes())?;
    let icone = format!("Contents/Resources/{ICONE}");
    let imagens = match descricao.icones {
        Some(icones) => Some(icns(icones)?),
        None => fs::read(destino.join(&icone)).ok(),
    };
    if let Some(imagens) = imagens {
        gravar(&icone, &imagens)?;
    }
    quarentena::tirar(app)
}

/// Põe no executável o UUID do app, sempre o mesmo para o mesmo app. O macOS guarda por ele, além da
/// assinatura, a permissão de falar com a rede local, e dois Lançadores com o UUID do programa de que
/// são cópia dividiriam a resposta do usuário (ADR 0044).
fn dar_uuid(programa: &mut [u8], identificador: &str) -> Option<()> {
    // Os números de <mach-o/loader.h>, num arquivo de uma arquitetura só.
    const MH_MAGIC_64: u32 = 0xfeed_facf;
    const LC_UUID: u32 = 0x1b;
    const CABECALHO: usize = 32;
    let inteiro = |programa: &[u8], onde: usize| {
        let bytes = programa.get(onde..onde.checked_add(4)?)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    if inteiro(programa, 0)? != MH_MAGIC_64 {
        return None;
    }
    let mut comando = CABECALHO;
    for _ in 0..inteiro(programa, 16)? {
        if inteiro(programa, comando)? == LC_UUID {
            let resumo = Sha256::digest(identificador);
            let uuid = programa.get_mut(comando + 8..comando + 24)?;
            uuid.copy_from_slice(&resumo[..16]);
            // A versão 8, a de um UUID feito como o programa quer, e a variante da RFC 9562.
            uuid[6] = uuid[6] & 0x0f | 0x80;
            uuid[8] = uuid[8] & 0x3f | 0x80;
            return Some(());
        }
        comando = comando.checked_add(inteiro(programa, comando + 4)? as usize)?;
    }
    None
}

/// Assina o pacote na máquina, ainda sem os recursos, com hardened runtime e sem identidade de
/// desenvolvedor. As bibliotecas do Runtime não têm o mesmo Team ID do Lançador, e a validação de
/// bibliotecas precisa ficar desligada.
fn assinar(app: &Path, identificador: &str) -> Resultado<()> {
    let direitos = app.with_extension("direitos");
    let texto = lista_de_propriedades(&[
        ("com.apple.security.cs.allow-jit", Valor::Sim),
        (
            "com.apple.security.cs.disable-library-validation",
            Valor::Sim,
        ),
    ]);
    fs::write(&direitos, texto).map_err(em(&direitos))?;
    let assinado = rodar(
        Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-", "--options", "runtime"])
            .args(["--identifier", identificador, "--entitlements"])
            .args([&direitos, app]),
    );
    fs::remove_file(&direitos).map_err(em(&direitos))?;
    assinado
}

enum Valor<'a> {
    Texto(&'a str),
    Sim,
}

fn info_plist(identificador: &str) -> String {
    lista_de_propriedades(&[
        ("CFBundleIdentifier", Valor::Texto(identificador)),
        ("CFBundleExecutable", Valor::Texto(EXECUTAVEL)),
        ("CFBundleIconFile", Valor::Texto(ICONE)),
        ("CFBundlePackageType", Valor::Texto("APPL")),
        ("CFBundleInfoDictionaryVersion", Valor::Texto("6.0")),
        ("CFBundleDevelopmentRegion", Valor::Texto("en")),
        ("LSMinimumSystemVersion", Valor::Texto("14.4")),
        ("LSHasLocalizedDisplayName", Valor::Sim),
        ("NSHighResolutionCapable", Valor::Sim),
        // O que o macOS mostra ao perguntar se o app pode falar com outro aparelho da rede (ADR 0044).
        (
            "NSLocalNetworkUsageDescription",
            Valor::Texto(
                "Este app Android quer se conectar a outro aparelho ou computador da sua rede.",
            ),
        ),
    ])
}

fn texto(caminho: &Path) -> Resultado<&str> {
    caminho
        .to_str()
        .ok_or_else(|| format!("{}: caminho que não é UTF-8", caminho.display()))
}

fn lista_de_propriedades(itens: &[(&str, Valor)]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST \
         1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n\
         <dict>\n",
    );
    for (chave, valor) in itens {
        xml += &match valor {
            Valor::Texto(texto) => item_de_texto(chave, texto),
            Valor::Sim => format!("\t<key>{chave}</key>\n\t<true/>\n"),
        };
    }
    xml + "</dict>\n</plist>\n"
}

/// O XML não tem como escrever os caracteres de controle, que saem do texto.
fn item_de_texto(chave: &str, texto: &str) -> String {
    let mut escrito = String::with_capacity(texto.len());
    for c in texto.chars() {
        match c {
            '&' => escrito += "&amp;",
            '<' => escrito += "&lt;",
            '>' => escrito += "&gt;",
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => escrito.push(c),
        }
    }
    format!("\t<key>{chave}</key>\n\t<string>{escrito}</string>\n")
}

/// O programa de um Lançador.
pub fn executavel(lancador: &Atual) -> PathBuf {
    lancador.app.join("Contents/MacOS").join(EXECUTAVEL)
}

/// O ícone do Lançador, num tamanho que serve à lista de apps, em PNG.
pub fn icone(lancador: &Atual) -> Option<Vec<u8>> {
    const DA_LISTA: &[u8] = b"ic07";
    let icones = fs::read(lancador.app.join("Contents/Resources").join(ICONE)).ok()?;
    let mut resto = icones.strip_prefix(b"icns")?.get(4..)?;
    while let Some((cabecalho, imagens)) = resto.split_at_checked(8) {
        let tamanho = u32::from_be_bytes(cabecalho[4..].try_into().ok()?) as usize;
        let (imagem, seguintes) = imagens.split_at_checked(tamanho.checked_sub(8)?)?;
        if &cabecalho[..4] == DA_LISTA {
            return Some(imagem.to_vec());
        }
        resto = seguintes;
    }
    None
}

/// Se não há nada ali, ou só a pasta vazia que uma troca de conteúdo interrompida deixa.
fn vago(app: &Path) -> bool {
    match fs::read_dir(app) {
        Ok(mut itens) => itens.next().is_none(),
        Err(_) => fs::symlink_metadata(app).is_err(),
    }
}

/// Se o `.app` é o Lançador de alguma Instalação.
fn eh_lancador(app: &Path) -> bool {
    let abertura = fs::read_to_string(app.join(ABERTURA)).unwrap_or_default();
    abertura.contains(&format!("<key>{CHAVE_DA_INSTALACAO}</key>"))
}

/// Se o `.app` é o Lançador daquela Instalação, pelo que ele diz que abre.
fn eh_de(app: &Path, instalacao: &Path) -> bool {
    diz_ser_de(&app.join(ABERTURA), instalacao)
}

fn diz_ser_de(abertura: &Path, instalacao: &Path) -> bool {
    let abertura = fs::read_to_string(abertura).unwrap_or_default();
    instalacao
        .to_str()
        .is_some_and(|i| abertura.contains(&item_de_texto(CHAVE_DA_INSTALACAO, i)))
}

/// O texto sem o que não se vê: os caracteres de controle e os de formatação, com que dois nomes
/// diferentes parecem o mesmo ou um aparece ao contrário, e os espaços a mais.
pub fn so_o_visivel(texto: &str) -> String {
    let visivel: String = texto
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !eh_invisivel(*c))
        .collect();
    visivel.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Os caracteres de formatação do Unicode 16 (categoria `Cf`) e os outros que não se desenham
/// (`Default_Ignorable_Code_Point`), com o do braile sem pontos.
fn eh_invisivel(c: char) -> bool {
    matches!(u32::from(c),
        0xad | 0x34f | 0x600..=0x605 | 0x61c | 0x6dd | 0x70f | 0x890..=0x891 | 0x8e2
        | 0x115f..=0x1160 | 0x17b4..=0x17b5 | 0x180b..=0x180f | 0x200b..=0x200f | 0x202a..=0x202e
        | 0x2060..=0x206f | 0x2800 | 0x3164 | 0xfe00..=0xfe0f | 0xfeff | 0xffa0 | 0xfff0..=0xfffb
        | 0x110bd | 0x110cd | 0x13430..=0x1343f | 0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a
        | 0xe0000..=0xe0fff)
}

/// O nome como arquivo de app: sem as barras e os dois-pontos, que separam pastas, sem ponto no começo,
/// que esconde o arquivo, e num tamanho que caiba, sem perder o que vem entre parênteses no fim. Sem nada
/// que sirva, o pacote.
fn arquivo_do(nome: &str, pacote: &str) -> String {
    let fim = [DO_ANDROID.to_owned(), format!(" ({pacote})")]
        .into_iter()
        .find(|sufixo| nome.ends_with(sufixo.as_str()))
        .unwrap_or_default();
    let limpo: String = nome[..nome.len() - fim.len()]
        .chars()
        .map(|c| if matches!(c, '/' | ':') { '-' } else { c })
        .collect();
    let mut curto = String::new();
    for c in limpo.trim_start_matches(['.', ' ']).chars() {
        if curto.len() + c.len_utf8() > MAIOR_NOME {
            break;
        }
        curto.push(c);
    }
    let curto = curto.trim();
    let curto = if curto.is_empty() { pacote } else { curto };
    format!("{curto}{fim}.app")
}

/// O arquivo de ícones do macOS: cada imagem com o tipo e o tamanho, depois do tamanho do todo.
fn icns(icones: &Icones) -> Resultado<Vec<u8>> {
    let mut imagens = Vec::new();
    for (tipo, lado) in ICONES {
        let (_, png) = icones
            .iter()
            .find(|(outro, _)| *outro == lado)
            .ok_or_else(|| format!("falta o ícone de {lado} pontos"))?;
        imagens.extend(tipo);
        imagens.extend((png.len() as u32 + 8).to_be_bytes());
        imagens.extend(png);
    }
    let mut dados = b"icns".to_vec();
    dados.extend((imagens.len() as u32 + 8).to_be_bytes());
    dados.extend(imagens);
    Ok(dados)
}

fn apagar(pasta: &Path) -> Resultado<()> {
    match fs::remove_dir_all(pasta) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(em(pasta)(e)),
        _ => Ok(()),
    }
}

#[cfg(test)]
pub mod testes {
    use super::*;

    #[test]
    fn arquivo_de_qualquer_rotulo() {
        for (rotulo, arquivo) in [
            ("Orca", "Orca.app"),
            ("  Olá 😀 ", "Olá 😀.app"),
            ("a/b:c", "a-b-c.app"),
            ("../../fora", "-..-fora.app"),
            ("..", "a.b.app"),
            ("", "a.b.app"),
            ("\n\t\u{200b}", "a.b.app"),
            ("a \n b", "a b.app"),
        ] {
            assert_eq!(
                arquivo_do(&so_o_visivel(rotulo), "a.b"),
                arquivo,
                "{rotulo:?}"
            );
        }
        let longo = arquivo_do(&format!("{} (Android)", "ação ".repeat(100)), "a.b");
        assert!(longo.len() <= MAIOR_NOME + " (Android).app".len());
        assert!(longo.starts_with("ação") && longo.ends_with(" (Android).app"));
    }

    #[test]
    fn cada_app_tem_o_seu_uuid() {
        let comando = |tipo: u32, conteudo: &[u8]| {
            let mut bytes = tipo.to_le_bytes().to_vec();
            bytes.extend((8 + conteudo.len() as u32).to_le_bytes());
            bytes.extend(conteudo);
            bytes
        };
        let programa = |comandos: &[Vec<u8>]| {
            let mut bytes = 0xfeed_facf_u32.to_le_bytes().to_vec();
            bytes.extend([0; 12]);
            bytes.extend((comandos.len() as u32).to_le_bytes());
            bytes.extend([0; 12]);
            bytes.extend(comandos.concat());
            bytes
        };
        let original = programa(&[comando(0x19, &[1; 64]), comando(0x1b, &[2; 16])]);
        let com_uuid = |identificador| {
            let mut dele = original.clone();
            dar_uuid(&mut dele, identificador).unwrap();
            dele
        };
        let (a, b) = (com_uuid("app.a"), com_uuid("app.b"));
        assert_eq!(a, com_uuid("app.a"));
        let onde = original.len() - 16;
        assert_eq!(
            (&a[..onde], &b[..onde]),
            (&original[..onde], &original[..onde])
        );
        assert_ne!(a[onde..], b[onde..]);
        assert_eq!((a[onde + 6] >> 4, a[onde + 8] >> 6), (8, 2));
        for sem_uuid in [
            programa(&[comando(0x19, &[1; 64])]),
            original[..onde + 4].to_vec(),
            b"#!/bin/sh".to_vec(),
            Vec::new(),
        ] {
            assert_eq!(dar_uuid(&mut sem_uuid.clone(), "app.a"), None);
        }
    }

    #[test]
    fn texto_na_lista_de_propriedades() {
        let xml = lista_de_propriedades(&[
            ("nome", Valor::Texto("A <b> & \"c\"\u{1} 😀")),
            ("sim", Valor::Sim),
        ]);
        let itens = "\t<key>nome</key>\n\t<string>A &lt;b&gt; &amp; \"c\" 😀</string>\n\t<key>sim</key>\n\
                     \t<true/>\n</dict>";
        assert!(xml.contains(itens), "{xml}");
    }
}
