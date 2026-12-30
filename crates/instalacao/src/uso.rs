// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O uso de uma Instalação por um processo de cada vez, e a troca de APK que ficou no meio.
//!
//! O app que o usuário fechou ainda grava por um instante, sem janela (ADR 0046). Ele continua com a
//! Instalação presa e prende também a trava do fechamento: para quem pergunta, já não está aberto, e quem
//! quer a Instalação espera por ele. São duas travas, e não uma que muda de tipo, porque a troca solta
//! antes de prender. Um Runtime de antes da segunda trava nunca a prende, e o app dele conta como aberto
//! até sair.
//!
//! A troca do APK é montada pelo Instalador numa pasta dentro da Instalação e vale quando essa pasta
//! ganha o nome `troca`. Falta então só levar cada item para o lugar, e quem abre, atualiza ou
//! remove a Instalação conclui isso antes, se um comando parou no meio.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use crate::{REGISTRO, TRAVA, TRAVA_DO_FECHAMENTO};

/// A pasta com o que uma troca de APK muda na Instalação.
pub const TROCA: &str = "troca";

fn em(caminho: &Path) -> impl Fn(io::Error) -> String + '_ {
    move |e| format!("{}: {e}", caminho.display())
}

/// Confere que a Instalação e o que há nela são pastas e arquivos, e não links simbólicos: quem lê
/// ou escreve fora do sandbox do app não pode ser levado para outro lugar por um que ele tenha
/// deixado.
pub fn recusar_links(pasta: &Path) -> Result<(), String> {
    let de_link = |caminho: &Path| {
        fs::symlink_metadata(caminho)
            .map(|m| m.is_symlink())
            .map_err(em(caminho))
    };
    let mut caminhos = vec![pasta.to_owned()];
    for lida in [pasta.to_owned(), pasta.join(TROCA)] {
        if lida.is_dir() {
            for item in fs::read_dir(&lida).map_err(em(&lida))? {
                caminhos.push(item.map_err(em(&lida))?.path());
            }
        }
    }
    for caminho in caminhos {
        if de_link(&caminho)? {
            return Err(format!(
                "{}: é um link simbólico, e uma Instalação não tem nenhum",
                caminho.display()
            ));
        }
    }
    Ok(())
}

/// Quanto se espera por um app que está fechando. Ele sai antes, em 3,3 s
/// (`host::hospedeiro::fechamento::PRAZO_DO_FIM`), a não ser que o Mac o tenha parado.
const ESPERA_DO_FIM: Duration = Duration::from_secs(6);
const ENTRE_TENTATIVAS: Duration = Duration::from_millis(10);

/// Quantas vezes se tenta de novo uma trava presa, 50 ms ao todo. É muita folga para quem só a prende por um
/// instante: a consulta de `aberto`, e o processo que nasce, ou falha ao nascer, com os arquivos abertos de quem
/// o criou, que a segura depois de solta por até 0,3 ms.
const OUTRAS_TENTATIVAS: usize = 5;

/// Tenta tomar uma trava, e de novo se ela está presa: na primeira recusa ainda não se sabe se há um app aberto.
pub(crate) fn insistir<T>(
    mut tentar: impl FnMut() -> Result<T, TryLockError>,
    mut esperar: impl FnMut(Duration),
) -> Result<T, TryLockError> {
    let mut tentativa = tentar();
    for _ in 0..OUTRAS_TENTATIVAS {
        if !matches!(tentativa, Err(TryLockError::WouldBlock)) {
            break;
        }
        esperar(ENTRE_TENTATIVAS);
        tentativa = tentar();
    }
    tentativa
}

/// A trava da Instalação, que o processo do app mantém enquanto roda e que vale até o arquivo ser
/// fechado; erro se o app está aberto. Espera o que está fechando.
pub fn travar(pasta: &Path, pacote: &str) -> Result<File, String> {
    travar_esperando(pasta, pacote, thread::sleep)
}

/// `travar`, com a espera entre as tentativas à mão do teste.
fn travar_esperando(
    pasta: &Path,
    pacote: &str,
    mut esperar: impl FnMut(Duration),
) -> Result<File, String> {
    let caminho = pasta.join(TRAVA);
    let trava = File::open(&caminho).map_err(em(&caminho))?;
    let limite = Instant::now() + ESPERA_DO_FIM;
    let mut tentativa = trava.try_lock();
    while matches!(tentativa, Err(TryLockError::WouldBlock))
        && fechando(pasta)
        && Instant::now() < limite
    {
        esperar(ENTRE_TENTATIVAS);
        tentativa = trava.try_lock();
    }
    if matches!(tentativa, Err(TryLockError::WouldBlock)) {
        tentativa = insistir(|| trava.try_lock(), esperar);
    }
    match tentativa {
        Ok(()) => Ok(trava),
        Err(TryLockError::WouldBlock) => Err(format!("{pacote} está aberto")),
        Err(TryLockError::Error(e)) => Err(em(&caminho)(e)),
    }
}

/// Se o app da Instalação está aberto para o usuário: o que está fechando não conta.
pub fn aberto(pasta: &Path) -> bool {
    preso(&pasta.join(TRAVA)) && !fechando(pasta)
}

/// O arquivo que o processo do app trava quando começa a fechar.
pub fn trava_do_fechamento(pasta: &Path) -> Result<File, String> {
    let caminho = pasta.join(TRAVA_DO_FECHAMENTO);
    File::create(&caminho).map_err(em(&caminho))
}

fn fechando(pasta: &Path) -> bool {
    preso(&pasta.join(TRAVA_DO_FECHAMENTO))
}

/// Se outro processo mantém o arquivo travado. Prende a trava só pelo tempo da pergunta.
fn preso(caminho: &Path) -> bool {
    File::open(caminho)
        .is_ok_and(|trava| matches!(trava.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

/// Leva para o lugar os itens de uma troca que já vale. Pode parar em qualquer ponto e recomeçar.
pub fn concluir_troca(pasta: &Path) -> Result<(), String> {
    let troca = pasta.join(TROCA);
    let itens = match fs::read_dir(&troca) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        outro => outro.map_err(em(&troca))?,
    };
    for item in itens {
        let item = item.map_err(em(&troca))?;
        let destino = pasta.join(item.file_name());
        // A renomeação troca um arquivo por outro, mas não uma pasta com conteúdo.
        if destino.is_dir() {
            fs::remove_dir_all(&destino).map_err(em(&destino))?;
        }
        fs::rename(item.path(), &destino).map_err(em(&destino))?;
    }
    fs::remove_dir(&troca).map_err(em(&troca))
}

/// O registro que vale: o da troca que ainda não foi levado para o lugar, ou o da Instalação.
pub fn registro_em_vigor(pasta: &Path) -> PathBuf {
    let da_troca = pasta.join(TROCA).join(REGISTRO);
    if da_troca.exists() {
        da_troca
    } else {
        pasta.join(REGISTRO)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn perguntar_se_o_app_esta_aberto_nao_o_impede_de_abrir() {
        let pasta = std::env::temp_dir().join(format!("uso-{}", std::process::id()));
        fs::create_dir(&pasta).unwrap();
        assert!(!aberto(&pasta), "sem a trava");
        File::create(pasta.join(TRAVA)).unwrap();
        assert!(!aberto(&pasta));

        // Uma pergunta no meio, no instante em que o app abre. Outra ao mesmo tempo não a toma pelo app.
        let pergunta = File::open(pasta.join(TRAVA)).unwrap();
        pergunta.try_lock_shared().unwrap();
        assert!(!aberto(&pasta));
        // Ela só acaba depois de a primeira tentativa do app falhar.
        let mut pergunta = Some(pergunta);
        let mut esperas = Vec::new();
        let app = travar_esperando(&pasta, "a.b", |quanto| {
            esperas.push(quanto);
            drop(pergunta.take());
        })
        .unwrap();
        assert_eq!(esperas, [ENTRE_TENTATIVAS]);
        assert!(aberto(&pasta));
        assert_eq!(
            travar(&pasta, "a.b").map(|_| ()),
            Err("a.b está aberto".into())
        );
        drop(app);
        assert!(!aberto(&pasta));
        fs::remove_dir_all(&pasta).unwrap();
    }

    #[test]
    fn quem_quer_a_instalacao_espera_o_app_que_esta_fechando() {
        let pasta = std::env::temp_dir().join(format!("fechando-{}", std::process::id()));
        fs::create_dir(&pasta).unwrap();
        File::create(pasta.join(TRAVA)).unwrap();
        let app = travar(&pasta, "a.b").unwrap();
        let fechamento = trava_do_fechamento(&pasta).unwrap();
        // A trava que ninguém prendeu é a de um app aberto, ou a de um Runtime que não a conhece.
        assert!(aberto(&pasta));
        assert!(travar(&pasta, "a.b").is_err());

        fechamento.lock().unwrap();
        assert!(!aberto(&pasta), "para o usuário, ele fechou");
        thread::scope(|escopo| {
            let vivo = escopo.spawn(|| {
                thread::sleep(ENTRE_TENTATIVAS * 20);
                // O fim do processo solta as duas, em qualquer ordem.
                drop(fechamento);
                drop(app);
                Instant::now()
            });
            let novo = travar(&pasta, "a.b").unwrap();
            assert!(Instant::now() >= vivo.join().unwrap());
            assert!(aberto(&pasta), "o novo está aberto");
            drop(novo);
        });
        fs::remove_dir_all(&pasta).unwrap();
    }
}
