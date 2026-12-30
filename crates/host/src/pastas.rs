// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que a biblioteca padrão não faz com uma pasta: trocar duas de uma vez, e apagar uma com tudo o que há nela, também o que está protegido contra o próprio dono: sem
//! permissão, com uma lista de acesso que nega, ou travado. É o que um app pode deixar nos dados dele.

use std::fs::{self, FileType};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

#[cfg_attr(target_os = "macos", path = "pastas/macos.rs")]
#[cfg_attr(target_os = "linux", path = "pastas/linux.rs")]
#[cfg_attr(target_os = "windows", path = "pastas/windows.rs")]
mod do_sistema;

/// Cada uma fica com o nome da outra. Quem abre um dos dois nomes acha sempre uma pasta inteira, e parar no
/// meio deixa como estava ou como ficaria. As duas são do mesmo disco.
pub fn trocar(uma: &Path, outra: &Path) -> io::Result<()> {
    do_sistema::trocar(uma, outra)
}

/// Faz de `link` um link para `alvo`, que é relativo à pasta dele.
pub fn ligar(alvo: &Path, link: &Path) -> io::Result<()> {
    do_sistema::ligar(alvo, link)
}

/// Se o sistema deixa tirar o item do lugar, sem tirar: ele pode estar travado, ou a pasta em que está pode não
/// aceitar mudança. Não segue link.
pub fn conferir_que_sai(caminho: &Path) -> io::Result<()> {
    do_sistema::conferir_que_sai(caminho)
}

/// Apaga a pasta, sem seguir link nenhum. O que não sai não impede o resto de sair: o erro é o do primeiro
/// que ficou.
///
/// Cada pasta de dentro sobe para esta antes de ser esvaziada. Assim, pastas umas dentro das outras em
/// qualquer quantidade não passam do maior caminho nem dos arquivos abertos que o sistema aceita. Num disco
/// cheio, em que ela não pode mudar de lugar, a pasta é apagada onde está.
pub fn apagar(raiz: &Path) -> Result<(), String> {
    apagar_subindo(raiz, |de, para| fs::rename(de, para))
}

fn apagar_subindo(raiz: &Path, subir: fn(&Path, &Path) -> io::Result<()>) -> Result<(), String> {
    let tipo = match fs::symlink_metadata(raiz) {
        Ok(atributos) => atributos.file_type(),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(em(raiz, &e)),
    };
    let mut limpeza = Limpeza {
        raiz,
        subir,
        por_esvaziar: Vec::new(),
        subidas: 0,
        erro: None,
    };
    if !tipo.is_dir() {
        limpeza.tirar(raiz, tipo);
    } else {
        do_sistema::liberar(raiz, true);
        limpeza.esvaziar(raiz);
        while let Some(pasta) = limpeza.por_esvaziar.pop() {
            limpeza.esvaziar(&pasta);
            limpeza.anotar(&pasta, fs::remove_dir(&pasta));
        }
        limpeza.anotar(raiz, fs::remove_dir(raiz));
    }
    limpeza.erro.map_or(Ok(()), Err)
}

struct Limpeza<'a> {
    raiz: &'a Path,
    subir: fn(&Path, &Path) -> io::Result<()>,
    por_esvaziar: Vec<PathBuf>,
    subidas: u64,
    erro: Option<String>,
}

impl Limpeza<'_> {
    /// Tira tudo da pasta, que já está liberada: o que é pasta sobe para a raiz, para ser esvaziado depois.
    fn esvaziar(&mut self, pasta: &Path) {
        let itens: Vec<_> = match fs::read_dir(pasta) {
            Ok(itens) => itens.collect(),
            Err(e) => return self.anotar(pasta, Err(e)),
        };
        for item in itens {
            match item.and_then(|i| Ok((i.path(), i.file_type()?))) {
                Ok((caminho, tipo)) => self.tirar(&caminho, tipo),
                Err(e) => self.anotar(pasta, Err(e)),
            }
        }
    }

    fn tirar(&mut self, caminho: &Path, tipo: FileType) {
        if !tipo.is_dir() {
            let feito = fs::remove_file(caminho).or_else(|_| {
                do_sistema::liberar(caminho, false);
                fs::remove_file(caminho)
            });
            return self.anotar(caminho, feito);
        }
        do_sistema::liberar(caminho, true);
        let subida = loop {
            self.subidas += 1;
            let livre = self.raiz.join(format!(".apagar-{}", self.subidas));
            if fs::symlink_metadata(&livre).is_err() {
                break livre;
            }
        };
        match (self.subir)(caminho, &subida) {
            Ok(()) => self.por_esvaziar.push(subida),
            Err(e) if e.kind() == ErrorKind::StorageFull => {
                self.anotar(caminho, fs::remove_dir_all(caminho));
            }
            Err(e) => self.anotar(caminho, Err(e)),
        }
    }

    fn anotar(&mut self, caminho: &Path, feito: io::Result<()>) {
        if let Err(e) = feito {
            self.erro.get_or_insert_with(|| em(caminho, &e));
        }
    }
}

fn em(caminho: &Path, erro: &io::Error) -> String {
    format!("{}: {erro}", caminho.display())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nova(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("pastas-{nome}-{}", std::process::id()));
        fs::create_dir(&pasta).unwrap();
        pasta
    }

    #[test]
    fn a_pasta_que_nao_existe_ja_esta_apagada() {
        assert_eq!(apagar(Path::new("/nao/existe")), Ok(()));
    }

    /// Mudar uma pasta de lugar ocupa disco, e apagar um arquivo o devolve.
    #[test]
    fn num_disco_cheio_a_pasta_sai_sem_mudar_de_lugar() {
        let pasta = nova("cheio");
        fs::create_dir_all(pasta.join("a/b/c")).unwrap();
        fs::write(pasta.join("a/b/c/d"), "").unwrap();
        fs::write(pasta.join("e"), "").unwrap();
        let cheio = |_: &Path, _: &Path| Err(ErrorKind::StorageFull.into());
        assert_eq!(apagar_subindo(&pasta, cheio), Ok(()));
        assert!(!pasta.exists());

        // Por outro motivo, a que não sobe fica, e isso é dito.
        let pasta = nova("nao-sobe");
        fs::create_dir(pasta.join("a")).unwrap();
        let barrada = |_: &Path, _: &Path| Err(ErrorKind::PermissionDenied.into());
        assert!(apagar_subindo(&pasta, barrada).is_err());
        fs::remove_dir_all(&pasta).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn o_que_nega_permissao_ao_dono_sai() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let pasta = nova("negadas");
        let alheia = nova("alheia");
        fs::write(alheia.join("a"), "fica").unwrap();
        fs::create_dir_all(pasta.join("a/b/c")).unwrap();
        fs::create_dir(pasta.join(".apagar-1")).unwrap();
        fs::write(pasta.join("a/b/c/d"), "").unwrap();
        symlink(&alheia, pasta.join("a/b/link")).unwrap();
        for (nome, modo) in [("a/b/c/d", 0), ("a/b/c", 0), ("a/b", 0o500), ("a", 0)] {
            let modo = fs::Permissions::from_mode(modo);
            fs::set_permissions(pasta.join(nome), modo).unwrap();
        }
        assert!(fs::remove_dir_all(&pasta).is_err());
        assert_eq!(apagar(&pasta), Ok(()));
        assert!(!pasta.exists());

        symlink(&alheia, &pasta).unwrap();
        assert_eq!(apagar(&pasta), Ok(()));
        assert_eq!(fs::read_to_string(alheia.join("a")).unwrap(), "fica");
        fs::remove_dir_all(&alheia).unwrap();
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn o_travado_e_o_negado_pela_lista_de_acesso_saem() {
        use std::process::Command;

        let pasta = nova("travadas");
        fs::create_dir_all(pasta.join("a/b")).unwrap();
        fs::write(pasta.join("a/arquivo"), "").unwrap();
        fs::write(pasta.join("a/b/arquivo"), "").unwrap();
        for (programa, como, onde) in [
            ("/bin/chmod", ["+a", "everyone deny delete"], "a/arquivo"),
            (
                "/bin/chmod",
                ["+a", "everyone deny delete,list,delete_child"],
                "a/b",
            ),
            ("/usr/bin/chflags", ["-h", "uchg"], "a/b/arquivo"),
            ("/usr/bin/chflags", ["-h", "uchg"], "a/b"),
            ("/usr/bin/chflags", ["-h", "uappnd"], "a"),
        ] {
            let feito = Command::new(programa)
                .args(como)
                .arg(pasta.join(onde))
                .status();
            assert!(feito.unwrap().success(), "{onde}");
        }
        assert!(fs::remove_dir_all(&pasta).is_err());
        assert_eq!(apagar(&pasta), Ok(()));
        assert!(!pasta.exists());
    }

    /// Mais fundo do que o maior caminho e do que os arquivos que um programa pode ter abertos.
    #[cfg(unix)]
    #[test]
    fn mil_pastas_uma_dentro_da_outra_saem() {
        let pasta = nova("fundas");
        let nivel = "n".repeat(100);
        for _ in 0..1000 {
            let topo = pasta.join("topo");
            fs::create_dir(&topo).unwrap();
            if pasta.join(&nivel).exists() {
                fs::rename(pasta.join(&nivel), topo.join(&nivel)).unwrap();
            }
            fs::rename(&topo, pasta.join(&nivel)).unwrap();
        }
        assert_eq!(apagar(&pasta), Ok(()));
        assert!(!pasta.exists());
    }

    #[test]
    fn o_que_nao_sai_nao_segura_o_resto() {
        let mut limpeza = Limpeza {
            raiz: Path::new("/"),
            subir: |de, para| fs::rename(de, para),
            por_esvaziar: Vec::new(),
            subidas: 0,
            erro: None,
        };
        limpeza.anotar(Path::new("/a"), Err(ErrorKind::PermissionDenied.into()));
        limpeza.anotar(Path::new("/b"), Err(ErrorKind::NotFound.into()));
        limpeza.anotar(Path::new("/c"), Ok(()));
        let erro = limpeza.erro.unwrap();
        assert!(erro.starts_with("/a: permission denied"), "{erro}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn o_travado_e_o_da_pasta_que_nao_muda_nao_saem() {
        use std::process::Command;
        let raiz = nova("sai");
        let item = raiz.join("a");
        fs::create_dir_all(item.join("b")).unwrap();
        let rodar = |programa: &str, opcoes: &[&str], onde: &Path| {
            let feito = Command::new(programa).args(opcoes).arg(onde).status();
            assert!(feito.unwrap().success(), "{programa} {opcoes:?}");
        };
        conferir_que_sai(&item).unwrap();
        for (programa, prende, solta, onde) in [
            ("/usr/bin/chflags", "uchg", "nouchg", &item),
            ("/usr/bin/chflags", "uchg", "nouchg", &raiz),
            ("/bin/chmod", "a-w", "u+w", &raiz),
        ] {
            rodar(programa, &[prende], onde);
            let erro = conferir_que_sai(&item).unwrap_err();
            assert_eq!(erro.kind(), ErrorKind::PermissionDenied);
            assert!(fs::rename(&item, raiz.join("c")).is_err());
            rodar(programa, &[solta], onde);
            conferir_que_sai(&item).unwrap();
        }
        // O que está travado dentro dele sai com ele.
        rodar("/usr/bin/chflags", &["uchg"], &item.join("b"));
        conferir_que_sai(&item).unwrap();
        apagar(&raiz).unwrap();
        let erro = conferir_que_sai(&item).unwrap_err();
        assert_eq!(erro.kind(), ErrorKind::NotFound);
    }

    #[cfg(unix)]
    #[test]
    fn cada_uma_fica_com_o_nome_da_outra() {
        let pasta = nova("trocadas");
        let (uma, outra) = (pasta.join("uma"), pasta.join("outra"));
        for (lugar, conteudo) in [(&uma, "1"), (&outra, "2")] {
            fs::create_dir_all(lugar).unwrap();
            fs::write(lugar.join("a"), conteudo).unwrap();
        }
        trocar(&uma, &outra).unwrap();
        assert_eq!(fs::read_to_string(uma.join("a")).unwrap(), "2");
        assert_eq!(fs::read_to_string(outra.join("a")).unwrap(), "1");
        let falta = trocar(&uma, &pasta.join("nenhuma")).unwrap_err();
        assert_eq!(falta.kind(), ErrorKind::NotFound);
        assert!(uma.is_dir());
        fs::remove_dir_all(&pasta).unwrap();
    }
}
