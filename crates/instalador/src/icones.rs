// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O ícone de um APK, desenhado pelo Runtime (ADR 0027).
//!
//! O desenho é um programa que quem fez o APK escreve: pode não terminar e pode pedir memória sem fim. Por
//! isso ele tem prazo e limite de memória, para quando a pessoa desiste, e é feito numa Instalação
//! temporária fora da raiz, sem prender nenhum outro comando.

use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use host::grupo::Grupo;
use host::pastas;
use instalacao::{APK, REGISTRO, UIDS_DE_APLICATIVO};

use crate::origem::Cancelamento;
use crate::{Lido, Resultado, criar_pastas, em, gravar, registro_novo};
use instalacao::de_fora::limpo;

/// O lado, em pixels, e o PNG de cada tamanho.
pub type Icones = Vec<(u32, Vec<u8>)>;

/// Um desenho comum leva de dois a três segundos, quase todos da VM começando.
const PRAZO: Duration = Duration::from_secs(30);
const MAIOR_MEMORIA: u64 = 1 << 30;
const PASSO: Duration = Duration::from_millis(20);
/// Quanto se guarda do que a VM diz, para achar nele o motivo de uma falha.
const MAIOR_LOG: u64 = 1 << 20;

const MAIOR_MOTIVO: usize = 300;

const TEMPORARIA: &str = "apk-runtime-icone-";
/// A pasta temporária mais velha que isto é de um processo que foi morto.
const ABANDONADA: Duration = Duration::from_secs(10 * 60);

/// O heap do Java de um app, o das medições do Degrau 1.
const HEAP: &str = "-Xmx128m";
/// Se quem pediu o desenho morrer, a entrada fecha e a VM termina.
const COM_A_ENTRADA: &str = "-Dapkruntime.termina_com_a_entrada=sim";
const SERVICOS: &str = "/system/framework/servicos.jar";
const DESENHO: &str = "apkruntime.servicos.IconeDoApp";
const NO_ANDROID: &str = "/data/local/icone";

/// O ícone do APK, com cada um destes lados.
pub fn desenhar(
    runtime: &Path,
    lido: &Lido,
    lados: &[u32],
    cancelamento: &Cancelamento,
) -> Resultado<Icones> {
    static NUMERO: AtomicU32 = AtomicU32::new(0);
    apagar_abandonadas();
    let numero = NUMERO.fetch_add(1, Ordering::Relaxed);
    let nome = format!("{TEMPORARIA}{}-{numero}", std::process::id());
    let pasta = std::env::temp_dir().join(nome);
    let desenhado = (|| {
        criar_pastas(&pasta)?;
        gravar(&pasta.join(APK), &lido.dados)?;
        let registro = registro_novo(&lido.apk, *UIDS_DE_APLICATIVO.start());
        gravar(&pasta.join(REGISTRO), registro.escrever().as_bytes())?;
        let pasta = pasta.canonicalize().map_err(em(&pasta))?;
        rodar(
            &mut comando(runtime, &pasta, &lido.apk.pacote, lados),
            PRAZO,
            cancelamento,
        )?;
        let ler = |lado: &u32| {
            let png = pasta.join(format!("{lado}.png"));
            Ok((*lado, fs::read(&png).map_err(em(&png))?))
        };
        lados.iter().map(ler).collect()
    })();
    // O que não sair agora sai quando for velha.
    let _ = pastas::apagar(&pasta);
    desenhado
}

fn apagar_abandonadas() {
    let itens = fs::read_dir(std::env::temp_dir()).into_iter().flatten();
    for item in itens.flatten() {
        let velha = || {
            let mudada = item.metadata().and_then(|m| m.modified()).ok()?;
            let idade = SystemTime::now().duration_since(mudada).ok()?;
            Some(idade > ABANDONADA)
        };
        if item.file_name().to_string_lossy().starts_with(TEMPORARIA) && velha() == Some(true) {
            let _ = pastas::apagar(&item.path());
        }
    }
}

fn comando(runtime: &Path, instalacao: &PathBuf, pacote: &str, lados: &[u32]) -> Command {
    let mut raiz = OsString::from(format!("{NO_ANDROID}="));
    raiz.push(instalacao);
    let mut comando = Command::new(runtime.join("executar"));
    comando
        .arg("--instalacao")
        .arg(instalacao)
        .args(["--framework", "--raiz"])
        .arg(raiz)
        .args([HEAP, COM_A_ENTRADA, "-cp", SERVICOS, DESENHO])
        .args([&format!("/data/app/{pacote}/{APK}"), NO_ANDROID])
        .args(lados.iter().map(u32::to_string));
    comando
}

/// Roda o desenho até ele terminar, passar de um limite ou a pessoa desistir. Na volta não sobra nenhum
/// processo dele.
fn rodar(comando: &mut Command, prazo: Duration, cancelamento: &Cancelamento) -> Resultado<()> {
    let programa = PathBuf::from(comando.get_program());
    comando
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut grupo = Grupo::abrir(comando).map_err(em(&programa))?;
    let erros = grupo.primeiro.stderr.take();
    let erros = thread::spawn(move || erros.map(comeco_do_log).unwrap_or_default());
    let inicio = Instant::now();
    let fim = loop {
        if let Some(estado) = grupo.primeiro.try_wait().map_err(em(&programa))? {
            break Ok(estado);
        }
        if cancelamento.cancelado() {
            break Err("cancelado".to_owned());
        }
        if inicio.elapsed() > prazo {
            break Err(format!("demorou mais de {} segundos", prazo.as_secs()));
        }
        if grupo.memoria()? > MAIOR_MEMORIA {
            break Err(format!(
                "pediu mais de {} MB de memória",
                MAIOR_MEMORIA >> 20
            ));
        }
        thread::sleep(PASSO);
    };
    drop(grupo);
    let erros = erros.join().unwrap_or_default();
    let estado = fim?;
    if estado.success() {
        return Ok(());
    }
    // As exceções do Java, com a causa, e não as linhas da pilha nem o log da VM.
    let motivo: Vec<&str> = erros
        .lines()
        .filter(|l| l.contains("Exception: ") || l.contains("Error: ") || l.contains("executar: "))
        .collect();
    // Elas citam o APK.
    let motivo = limpo(&motivo.join("; "), MAIOR_MOTIVO);
    Err(format!("{estado}: {motivo}"))
}

/// O começo do que o programa diz. O resto é lido e jogado fora, para ele não parar com a saída cheia.
fn comeco_do_log(mut saida: impl Read) -> String {
    let mut comeco = Vec::new();
    let lido = saida.by_ref().take(MAIOR_LOG).read_to_end(&mut comeco);
    if lido.is_ok() {
        let _ = std::io::copy(&mut saida, &mut std::io::sink());
    }
    String::from_utf8_lossy(&comeco).into_owned()
}

#[cfg(all(test, target_os = "macos"))]
mod testes {
    use super::*;

    fn shell(texto: &str) -> Command {
        let mut comando = Command::new("/bin/bash");
        comando.args(["-c", texto]);
        comando
    }

    const UM_SEGUNDO: Duration = Duration::from_secs(1);

    #[test]
    fn o_que_nao_termina_acaba_no_prazo_ou_quando_a_pessoa_desiste() {
        let sem_fim = "while :; do /bin/sleep 0.1; done";
        let inicio = Instant::now();
        let erro = rodar(&mut shell(sem_fim), UM_SEGUNDO, &Cancelamento::default()).unwrap_err();
        assert_eq!(erro, "demorou mais de 1 segundos");
        let desistir = Cancelamento::default();
        thread::scope(|escopo| {
            let desenho = escopo.spawn(|| rodar(&mut shell(sem_fim), PRAZO, &desistir));
            thread::sleep(PASSO * 5);
            desistir.cancelar();
            assert_eq!(desenho.join().unwrap(), Err("cancelado".into()));
        });
        assert!(inicio.elapsed() < UM_SEGUNDO * 5);
    }

    #[test]
    fn o_que_pede_memoria_sem_fim_e_parado() {
        let guloso = "a=xxxxxxxxxxxxxxxx; while :; do a=$a$a; done";
        let erro = rodar(&mut shell(guloso), PRAZO, &Cancelamento::default()).unwrap_err();
        assert_eq!(erro, "pediu mais de 1024 MB de memória");
    }

    #[test]
    fn a_falha_diz_as_excecoes_mesmo_com_o_log_enorme() {
        let texto = "echo 'java.lang.Error: sem ícone' >&2; echo '  at a.b' >&2
                     /usr/bin/head -c 3000000 /dev/zero >&2; exit 3";
        let erro = rodar(&mut shell(texto), PRAZO, &Cancelamento::default()).unwrap_err();
        assert_eq!(erro, "exit status: 3: java.lang.Error: sem ícone");
    }
}
