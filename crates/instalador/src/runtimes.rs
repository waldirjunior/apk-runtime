// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os Runtimes instalados na máquina, um por versão, e qual deles está em vigor (ADR 0047).
//!
//! Cada versão é uma pasta que não muda depois de aparecer. Um link, `atual`, diz qual vale, e é por ele
//! que os Lançadores acham o Runtime: renomear um link novo por cima do velho passa todos de uma vez, sem
//! tocar neles. A versão que estava em vigor fica para `voltar`; as outras saem quando nenhum app as usa.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

use instalacao::runtime::{conferir, tomar};
use sha2::{Digest, Sha256};

use crate::{Resultado, TEMPORARIA, em, gravar};

/// O link para a versão em vigor.
const ATUAL: &str = "atual";
/// O arquivo com o nome da versão que estava em vigor antes.
const ANTERIOR: &str = "anterior";
/// O que uma troca de versão ainda tem a fazer: a versão que sai e a que entra, uma por linha.
const TROCA: &str = "troca";
/// O programa do pacote que faz o macOS conferir o código de uma pasta, sem executar nada dela.
const PREPARADOR: &str = "system/bin/preparar-codigo";
/// O arquivo do pacote que diz de que commit ele saiu.
const COMMIT: &str = "commit";
/// Quantas letras do commit e do resumo do conteúdo vão no nome da versão.
const LETRAS: usize = 12;

pub struct Runtimes {
    pasta: PathBuf,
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

impl Runtimes {
    pub fn novo(pasta: PathBuf) -> Runtimes {
        Runtimes { pasta }
    }

    /// O caminho do Runtime em vigor, que é o mesmo para todas as versões, se há uma.
    pub fn em_vigor(&self) -> Option<PathBuf> {
        let atual = self.pasta.join(ATUAL);
        atual.is_dir().then_some(atual)
    }

    pub fn versao_em_vigor(&self) -> Option<String> {
        self.atual()
    }

    /// Instala o Runtime do pacote e o põe em vigor. Devolve a versão dele e a que saiu, se saiu uma.
    pub fn instalar(&self, pacote: &Path) -> Resultado<(String, Option<String>)> {
        let _trava = self.travar()?;
        conferir(pacote)?;
        let versao = versao_do(pacote)?;
        let destino = self.pasta.join(&versao);
        // O nome sai do conteúdo: se ele não confere, a pasta foi mexida depois de instalada.
        if destino.is_dir() && !versao_do(&destino).is_ok_and(|v| v == versao) {
            self.apagar(&versao)?;
        }
        if !destino.is_dir() {
            let nova = self
                .pasta
                .join(format!("{TEMPORARIA}{}", std::process::id()));
            let copiada = copiar(pacote, &nova).and_then(|()| {
                if versao_do(&nova)? != versao {
                    return Err(format!("{}: mudou durante a cópia", pacote.display()));
                }
                preparar(&nova);
                fs::rename(&nova, &destino).map_err(em(&destino))
            });
            if let Err(erro) = copiada {
                // O que importa é por que não copiou. O resto sai no próximo comando.
                let _ = fs::remove_dir_all(&nova);
                return Err(erro);
            }
        }
        let saiu = self.trocar(&versao)?;
        self.limpar()?;
        Ok((versao, saiu))
    }

    /// Põe em vigor a versão anterior, e a que estava em vigor passa a ser a anterior.
    pub fn voltar(&self) -> Resultado<(String, String)> {
        let _trava = self.travar()?;
        let anterior = self
            .anterior()
            .ok_or("não há Runtime anterior guardado para voltar a ele")?;
        conferir(&self.pasta.join(&anterior))?;
        let saiu = self.trocar(&anterior)?.unwrap_or_default();
        Ok((saiu, anterior))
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

    /// Um comando por vez mexe nos Runtimes. Quem chega conclui a troca e apaga a cópia que outro deixou
    /// no meio.
    fn travar(&self) -> Resultado<File> {
        fs::create_dir_all(&self.pasta).map_err(em(&self.pasta))?;
        let trava = File::open(&self.pasta).map_err(em(&self.pasta))?;
        trava.lock().map_err(em(&self.pasta))?;
        for item in fs::read_dir(&self.pasta).map_err(em(&self.pasta))? {
            let item = item.map_err(em(&self.pasta))?.path();
            if nome_de(&item).starts_with(TEMPORARIA) {
                let apagado = if item.is_dir() && !item.is_symlink() {
                    fs::remove_dir_all(&item)
                } else {
                    fs::remove_file(&item)
                };
                apagado.map_err(em(&item))?;
            }
        }
        self.concluir_troca()?;
        Ok(trava)
    }

    /// A troca vale quando o link novo toma o lugar do velho. O que falta depois, dizer qual é a anterior,
    /// está anotado antes, para quem vier concluir se parar no meio.
    fn trocar(&self, entra: &str) -> Resultado<Option<String>> {
        let sai = self.atual();
        if sai.as_deref() == Some(entra) {
            return Ok(None);
        }
        let anotacao = format!("{}\n{entra}\n", sai.as_deref().unwrap_or_default());
        self.gravar_inteiro(TROCA, &anotacao)?;
        let novo = self.pasta.join(format!("{TEMPORARIA}{ATUAL}"));
        let ln = Command::new("/bin/ln")
            .args(["-s", entra])
            .arg(&novo)
            .output()
            .map_err(|e| format!("/bin/ln: {e}"))?;
        if !ln.status.success() {
            return Err(format!(
                "/bin/ln: {}",
                String::from_utf8_lossy(&ln.stderr).trim()
            ));
        }
        let atual = self.pasta.join(ATUAL);
        fs::rename(&novo, &atual).map_err(em(&atual))?;
        self.sincronizar()?;
        self.concluir_troca()?;
        Ok(sai)
    }

    fn concluir_troca(&self) -> Resultado<()> {
        let troca = self.pasta.join(TROCA);
        let anotacao = match fs::read_to_string(&troca) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            outro => outro.map_err(em(&troca))?,
        };
        let (sai, entra) = anotacao.trim_end().split_once('\n').unwrap_or_default();
        if !sai.is_empty() && self.atual().as_deref() == Some(entra) {
            self.gravar_inteiro(ANTERIOR, sai)?;
        }
        fs::remove_file(&troca).map_err(em(&troca))
    }

    /// Apaga as versões que não são a em vigor nem a anterior e que nenhum processo usa.
    fn limpar(&self) -> Resultado<()> {
        let ficam = [self.atual(), self.anterior()];
        for nome in self.nomes()? {
            if !ficam.contains(&Some(nome.clone())) && tomar(&self.pasta.join(&nome)).is_some() {
                self.apagar(&nome)?;
            }
        }
        Ok(())
    }

    /// Tira a versão do lugar, inteira, e depois a apaga; erro se um app a usa.
    fn apagar(&self, versao: &str) -> Resultado<()> {
        let pasta = self.pasta.join(versao);
        let _posse = tomar(&pasta)
            .ok_or_else(|| format!("o Runtime {versao} está em uso por um app aberto"))?;
        let retirada = self.pasta.join(format!("{TEMPORARIA}{versao}"));
        fs::rename(&pasta, &retirada).map_err(em(&pasta))?;
        fs::remove_dir_all(&retirada).map_err(em(&retirada))
    }

    fn atual(&self) -> Option<String> {
        let alvo = fs::read_link(self.pasta.join(ATUAL)).ok()?;
        let nome = nome_de(&alvo);
        self.pasta.join(&nome).is_dir().then_some(nome)
    }

    fn anterior(&self) -> Option<String> {
        let nome = fs::read_to_string(self.pasta.join(ANTERIOR)).ok()?;
        (eh_versao(&nome) && self.pasta.join(&nome).is_dir()).then_some(nome)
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

    /// Põe o arquivo no lugar já com o conteúdo todo.
    fn gravar_inteiro(&self, nome: &str, conteudo: &str) -> Resultado<()> {
        let novo = self.pasta.join(format!("{TEMPORARIA}{nome}"));
        gravar(&novo, conteudo.as_bytes())?;
        let arquivo = self.pasta.join(nome);
        fs::rename(&novo, &arquivo).map_err(em(&arquivo))?;
        self.sincronizar()
    }

    fn sincronizar(&self) -> Resultado<()> {
        File::open(&self.pasta)
            .and_then(|p| p.sync_all())
            .map_err(em(&self.pasta))
    }
}

/// O macOS confere cada arquivo com código na primeira vez que ele é usado, e o usuário esperaria por isso
/// na primeira abertura. Aqui ele espera antes, com a versão nova ainda fora de vigor. Sem o preparo, o
/// Runtime funciona do mesmo jeito.
fn preparar(runtime: &Path) {
    eprintln!("apk-runtime: o macOS está conferindo o Runtime novo; leva alguns segundos");
    let programa = runtime.join(PREPARADOR);
    let falha = match Command::new(&programa).arg(runtime).status() {
        Ok(estado) if estado.success() => return,
        Ok(estado) => estado.to_string(),
        Err(erro) => format!("{}: {erro}", programa.display()),
    };
    eprintln!(
        "apk-runtime: a primeira abertura vai demorar mais, porque o preparo falhou: {falha}"
    );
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
        let mut arquivo = File::open(&caminho).map_err(em(&caminho))?;
        let mut resumo = Sha256::new();
        let mut parte = vec![0; 1 << 20];
        loop {
            match arquivo.read(&mut parte).map_err(em(&caminho))? {
                0 => break,
                lidos => resumo.update(&parte[..lidos]),
            }
        }
        // O nome não tem NUL, e o resumo tem tamanho fixo: duas listas diferentes não dão os mesmos bytes.
        tudo.update(relativo.to_string_lossy().as_bytes());
        tudo.update([0]);
        tudo.update(resumo.finalize());
    }
    let conteudo: String = tudo
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let versao = format!("{commit}{modificado}-{}", &conteudo[..LETRAS]);
    if commit.is_empty() || !eh_versao(&versao) {
        return Err(format!("{}: não diz um commit", arquivo.display()));
    }
    Ok(versao)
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
fn copiar(pacote: &Path, destino: &Path) -> Resultado<()> {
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
        fs::copy(pacote.join(&relativo), &copia).map_err(em(&copia))?;
        File::open(&copia)
            .and_then(|a| a.sync_all())
            .map_err(em(&copia))?;
    }
    for pasta in pastas {
        File::open(&pasta)
            .and_then(|p| p.sync_all())
            .map_err(em(&pasta))?;
    }
    Ok(())
}

#[cfg(test)]
mod testes;
