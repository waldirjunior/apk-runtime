// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A conformidade dos shims com o Android (Degrau 2): a biblioteca de
//! `tests/degrau-2-biblioteca-nativa/conformidade`, compilada com o NDK, chama cada função que o Orca
//! Mobile importa e compara com o valor do Android. O loader a carrega, como carrega as do app.
//!
//! O programa roda a si mesmo para cada caso que acaba com o processo, com o nome dele de argumento.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};
use std::sync::Mutex;

use loader::arquivos::ArquivosDaInstalacao;
use loader::carregador::{Aberta, Carregador, Modo};
use loader::libdl;
use shims::Ligacoes;

const BIBLIOTECA: &str = "libconformidade.so";

/// Os casos que acabam com o processo: o nome, como ele acaba e o que fica na saída de
/// erro.
const FATAIS: &[(&str, Fim, &str)] = &[
    ("exit", Fim::Codigo(5), "registro de fim executado"),
    ("_exit", Fim::Codigo(7), ""),
    ("abort", Fim::Aborto, "Abort message: 'motivo do fim'"),
    (
        "__assert2",
        Fim::Aborto,
        "arquivo.c:12: funcao: assertion \"x > 0\" failed",
    ),
    (
        "__stack_chk_fail",
        Fim::Aborto,
        "stack corruption detected (-fstack-protector)",
    ),
    ("__android_log_assert", Fim::Aborto, "valor -3"),
    (
        "__memcpy_chk",
        Fim::Aborto,
        "FORTIFY: memcpy: prevented 9-byte write into 4-byte buffer",
    ),
    (
        "__read_chk",
        Fim::Aborto,
        "FORTIFY: read: prevented 9-byte write into 4-byte buffer",
    ),
];

#[derive(Debug, PartialEq, Eq)]
enum Fim {
    Codigo(i32),
    Aborto,
}

#[repr(C)]
struct Caso {
    nome: *const c_char,
    executar: extern "C" fn() -> *const c_char,
}

fn raiz_do_projeto() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Uma ferramenta do NDK: o de `ANDROID_NDK`, que scripts/lib/ambiente.sh dá, ou o instalado.
fn do_ndk(nome: &str) -> PathBuf {
    if let Some(ndk) = std::env::var_os("ANDROID_NDK") {
        return PathBuf::from(ndk)
            .join("toolchains/llvm/prebuilt/darwin-x86_64/bin")
            .join(nome);
    }
    let sdk = std::env::var_os("ANDROID_HOME").map_or_else(
        || Path::new(&std::env::var_os("HOME").expect("HOME")).join("Library/Android/sdk"),
        PathBuf::from,
    );
    let ndk = std::fs::read_dir(sdk.join("ndk"))
        .expect("NDK instalado")
        .map(|entrada| entrada.expect("pasta do NDK").path())
        .max()
        .expect("NDK instalado");
    ndk.join("toolchains/llvm/prebuilt/darwin-x86_64/bin")
        .join(nome)
}

fn rodar(comando: &mut Command) -> Output {
    let saida = comando
        .output()
        .unwrap_or_else(|e| panic!("{comando:?}: {e}"));
    assert!(
        saida.status.success(),
        "{comando:?}: {}",
        String::from_utf8_lossy(&saida.stderr)
    );
    saida
}

/// Compila a biblioteca como a de um app. Sem `-fno-builtin`, o compilador resolveria parte das
/// chamadas sozinho.
fn compilar(destino: &Path) {
    let pasta = raiz_do_projeto().join("tests/degrau-2-biblioteca-nativa/conformidade");
    let mut fontes: Vec<PathBuf> = std::fs::read_dir(pasta)
        .expect("fontes da conformidade")
        .map(|entrada| entrada.expect("fonte").path())
        .filter(|fonte| fonte.extension().is_some_and(|e| e == "c"))
        .collect();
    fontes.sort();
    rodar(
        Command::new(do_ndk("clang"))
            .args(["--target=aarch64-linux-android24", "-shared", "-fPIC"])
            .args(["-std=gnu17", "-O1", "-fno-builtin", "-U_FORTIFY_SOURCE"])
            .arg("-fstack-protector-strong")
            .args([
                "-Wall",
                "-Wextra",
                "-Werror",
                "-Wno-deprecated-declarations",
            ])
            .arg(format!("-Wl,-soname,{BIBLIOTECA}"))
            .arg("-o")
            .arg(destino)
            .args(fontes)
            .args(["-llog", "-landroid", "-ljnigraphics", "-lm"]),
    );
}

/// Os símbolos das listas do Degrau que são das bibliotecas dos shims.
struct Listados {
    /// Em ordem, a mesma em todos os processos do teste.
    funcoes: Vec<String>,
    variaveis: Vec<String>,
}

fn listados() -> Listados {
    let listas = raiz_do_projeto().join("tests/degrau-2-biblioteca-nativa");
    let (mut funcoes, mut variaveis) = (Vec::new(), Vec::new());
    for lista in [
        "simbolos-do-orca-mobile.txt",
        "simbolos-do-app-do-degrau.txt",
    ] {
        let texto = std::fs::read_to_string(listas.join(lista)).expect(lista);
        for linha in texto.lines().filter(|l| !l.starts_with('#')) {
            let mut campos = linha.split('\t');
            let (Some(de), Some(nome)) = (campos.next(), campos.next()) else {
                continue;
            };
            if shims::bibliotecas().contains(&format!("{de}.so").as_str()) {
                match campos.next() {
                    Some("variável") => variaveis.push(nome.to_owned()),
                    _ => funcoes.push(nome.to_owned()),
                }
            }
        }
    }
    funcoes.sort();
    funcoes.dedup();
    Listados { funcoes, variaveis }
}

/// As variáveis das listas que a biblioteca de conformidade não importa.
fn sem_caso(biblioteca: &Path, variaveis: &[String]) -> Vec<String> {
    let saida = rodar(
        Command::new(do_ndk("llvm-nm"))
            .args(["-D", "--undefined-only", "--format=just-symbols"])
            .arg(biblioteca),
    );
    let importados = String::from_utf8(saida.stdout).expect("nomes de símbolo");
    let importados: Vec<&str> = importados
        .lines()
        .map(|linha| linha.split('@').next().unwrap_or(linha))
        .collect();
    variaveis
        .iter()
        .filter(|nome| !importados.contains(&nome.as_str()))
        .cloned()
        .collect()
}

/// A prova de que cada função listada rodou: a biblioteca de conformidade recebe, no lugar do endereço
/// dela, o de um trecho que marca a chamada e salta para a função, com os registradores e a pilha
/// como estavam. As marcas ficam num arquivo que o programa e os processos dos casos fatais mapeiam:
/// a do caso que derruba o processo também vale.
mod chamadas {
    use super::*;
    use host::imagem::Reserva;
    use host::sistema::arquivos;
    use host::sistema::memoria::{Pedido, mapear};
    use loader::sistema::{BibliotecaDeSistema, Exportado};

    const NO_ANDROID: &CStr = c"/data/local/tmp/chamadas";
    /// O tamanho do trecho de uma função.
    const TRECHO: usize = 40;

    /// Cria o arquivo das marcas, um byte por função.
    pub fn criar(pasta: &Path, funcoes: &[String]) {
        std::fs::write(pasta.join("tmp/chamadas"), vec![0; funcoes.len()]).unwrap();
    }

    fn marcas(quantas: usize) -> usize {
        const LEITURA_E_ESCRITA: i32 = 2;
        let descritor = arquivos::abrir(-100, NO_ANDROID, LEITURA_E_ESCRITA, 0).unwrap();
        let pedido = Pedido {
            endereco: 0,
            tamanho: quantas,
            protecao: 3,
            compartilhado: true,
            fixo: false,
            sem_reserva: false,
            descritor: Some(descritor),
            deslocamento: 0,
        };
        // SAFETY: mapeamento novo, no endereço que o sistema escolher.
        let marcas = unsafe { mapear(&pedido) }.unwrap();
        arquivos::fechar(descritor).unwrap();
        marcas
    }

    /// `x16` e `x17` são de quem liga uma biblioteca a outra: nenhuma função espera valor neles.
    fn trecho(marca: usize, funcao: usize) -> [u8; TRECHO] {
        let instrucoes: [u32; 6] = [
            0x5800_00d0, // ldr x16, a marca, 24 bytes adiante
            0x5280_0031, // mov w17, #1
            0x3900_0211, // strb w17, [x16]
            0x5800_00b0, // ldr x16, a função, 20 bytes adiante
            0xd61f_0200, // br x16
            0xd420_0020, // brk #1
        ];
        let mut bytes = [0; TRECHO];
        for (vaga, instrucao) in bytes.chunks_exact_mut(4).zip(instrucoes) {
            vaga.copy_from_slice(&instrucao.to_le_bytes());
        }
        bytes[24..32].copy_from_slice(&marca.to_le_bytes());
        bytes[32..].copy_from_slice(&funcao.to_le_bytes());
        bytes
    }

    /// As bibliotecas de sistema do processo, com as funções dadas atrás dos trechos.
    pub fn bibliotecas(funcoes: &[String]) -> Vec<BibliotecaDeSistema> {
        let marcas = marcas(funcoes.len());
        let mut trechos = Reserva::nova(funcoes.len() * TRECHO).unwrap();
        let bibliotecas = loader::processo::bibliotecas_de_sistema()
            .into_iter()
            .map(|original| {
                let exportados: Vec<Exportado> = original
                    .nomes()
                    .into_iter()
                    .map(|nome| {
                        let mut endereco = original.procurar(nome).unwrap();
                        let nome = std::str::from_utf8(nome).unwrap();
                        if let Ok(i) = funcoes.binary_search_by(|f| f.as_str().cmp(nome)) {
                            // SAFETY: o trecho ainda não foi entregue a ninguém.
                            unsafe {
                                trechos.gravar_codigo(i * TRECHO, &trecho(marcas + i, endereco))
                            }
                            .unwrap();
                            endereco = trechos.base() + i * TRECHO;
                        }
                        Exportado { nome, endereco }
                    })
                    .collect();
                BibliotecaDeSistema::nova(original.nome, exportados)
            })
            .collect();
        // Os trechos valem até o fim do processo.
        std::mem::forget(trechos);
        bibliotecas
    }

    /// As funções que nenhum processo do teste chamou.
    pub fn faltaram(pasta: &Path, funcoes: &[String]) -> Vec<String> {
        let marcas = std::fs::read(pasta.join("tmp/chamadas")).unwrap();
        funcoes
            .iter()
            .zip(marcas)
            .filter(|(_, marca)| *marca == 0)
            .map(|(funcao, _)| funcao.clone())
            .collect()
    }
}

/// O papel da cola de JNI: o log vai para a saída de erro e fica guardado, `ola.txt` é o único asset e
/// o bitmap tem 2 por 3 pixels.
mod cola {
    use super::*;

    pub static REGISTRADOS: Mutex<Vec<(c_int, String, String)>> = Mutex::new(Vec::new());
    static LIDOS: Mutex<usize> = Mutex::new(0);
    static TRAVADO: Mutex<bool> = Mutex::new(false);
    static mut PIXELS: [u32; 6] = [0; 6];
    const CONTEUDO: &[u8] = b"ola";

    /// # Safety
    /// `texto` é uma string C.
    unsafe fn em_texto(texto: *const c_char) -> String {
        // SAFETY: pelo contrato da função.
        unsafe { CStr::from_ptr(texto) }
            .to_string_lossy()
            .into_owned()
    }

    unsafe extern "C" fn escrever_log(
        prioridade: c_int,
        etiqueta: *const c_char,
        texto: *const c_char,
    ) -> c_int {
        // SAFETY: como __android_log_write: duas strings C.
        let (etiqueta, texto) = unsafe { (em_texto(etiqueta), em_texto(texto)) };
        eprintln!("{prioridade}/{etiqueta}: {texto}");
        REGISTRADOS
            .lock()
            .unwrap()
            .push((prioridade, etiqueta, texto));
        1
    }

    unsafe extern "C" fn propriedade(nome: *const c_char, valor: *mut c_char) -> c_int {
        // SAFETY: como __system_property_get: uma string C e um bloco de 92 bytes.
        unsafe {
            let achado = if em_texto(nome) == "ro.arch" {
                c"arm64"
            } else {
                c""
            };
            valor.copy_from_nonoverlapping(achado.as_ptr(), achado.count_bytes() + 1);
            achado.count_bytes() as c_int
        }
    }

    extern "C" fn assets_do_java(env: *mut c_void, _gerente: *mut c_void) -> *mut c_void {
        env
    }

    unsafe extern "C" fn abrir_asset(
        gerente: *mut c_void,
        nome: *const c_char,
        modo: c_int,
    ) -> *mut c_void {
        *LIDOS.lock().unwrap() = 0;
        // SAFETY: como AAssetManager_open: o nome é uma string C.
        if unsafe { em_texto(nome) } == "ola.txt" && modo == 3 {
            gerente
        } else {
            std::ptr::null_mut()
        }
    }

    unsafe extern "C" fn ler_asset(_: *mut c_void, destino: *mut c_void, tamanho: usize) -> c_int {
        let mut lidos = LIDOS.lock().unwrap();
        let parte = &CONTEUDO[*lidos..(*lidos + tamanho).min(CONTEUDO.len())];
        // SAFETY: como AAsset_read: o destino tem o tamanho passado.
        unsafe { destino.copy_from_nonoverlapping(parte.as_ptr().cast(), parte.len()) };
        *lidos += parte.len();
        parte.len() as c_int
    }

    extern "C" fn conteudo_do_asset(_: *mut c_void) -> *const c_void {
        CONTEUDO.as_ptr().cast()
    }

    extern "C" fn tamanho_do_asset(_: *mut c_void) -> i64 {
        CONTEUDO.len() as i64
    }

    extern "C" fn fechar_asset(_: *mut c_void) {}

    /// Largura, altura, bytes por linha, formato (RGBA_8888) e marcas de um `AndroidBitmapInfo`.
    unsafe extern "C" fn informacao_do_bitmap(
        _: *mut c_void,
        _: *mut c_void,
        destino: *mut c_void,
    ) -> c_int {
        // SAFETY: como AndroidBitmap_getInfo: o destino é um AndroidBitmapInfo.
        unsafe { destino.cast::<[u32; 5]>().write([2, 3, 8, 1, 0]) };
        0
    }

    unsafe extern "C" fn travar_pixels(
        _: *mut c_void,
        _: *mut c_void,
        pixels: *mut *mut c_void,
    ) -> c_int {
        *TRAVADO.lock().unwrap() = true;
        // SAFETY: como AndroidBitmap_lockPixels: o destino é um ponteiro.
        unsafe { pixels.write((&raw mut PIXELS).cast()) };
        0
    }

    extern "C" fn destravar_pixels(_: *mut c_void, _: *mut c_void) -> c_int {
        if std::mem::take(&mut *TRAVADO.lock().unwrap()) {
            0
        } else {
            -2
        }
    }

    pub fn ligar() {
        let ligacoes = Ligacoes {
            escrever_log,
            propriedade,
            assets_do_java,
            abrir_asset,
            ler_asset,
            conteudo_do_asset,
            tamanho_do_asset,
            fechar_asset,
            informacao_do_bitmap,
            travar_pixels,
            destravar_pixels,
        };
        // SAFETY: a estrutura está preenchida, com funções do programa.
        assert!(unsafe { shims::shims_ligar(&ligacoes) });
    }
}

/// A pasta do teste, com a Instalação e a `/data/local/tmp` do app. Some no fim.
struct Pasta(PathBuf);

impl Pasta {
    fn nova() -> Self {
        let base = std::env::temp_dir().join(format!("conformidade-{}", std::process::id()));
        std::fs::create_dir_all(base.join("app/lib/arm64")).unwrap();
        std::fs::create_dir_all(base.join("tmp")).unwrap();
        std::fs::write(base.join("app/base.apk"), "PK").unwrap();
        std::fs::write(
            base.join("app/instalacao.json"),
            r#"{"pacote": "br.com.conformidade", "uid": 10001}"#,
        )
        .unwrap();
        Self(base.canonicalize().unwrap())
    }

    fn biblioteca(&self) -> PathBuf {
        self.0.join("app/lib/arm64").join(BIBLIOTECA)
    }

    fn configuracao(&self) -> String {
        let base = self.0.display();
        format!(
            "instalacao\t{base}/app\nraiz\tescrita\t/data/local/tmp\t{base}/tmp\n\
             raiz\tleitura\t/dev/urandom\t/dev/urandom\n"
        )
    }
}

impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn abrir(funcoes: &[String]) -> Aberta {
    cola::ligar();
    let arquivos = ArquivosDaInstalacao(host::fachada::do_processo());
    libdl::instalar(
        Carregador::novo(Box::new(arquivos), chamadas::bibliotecas(funcoes))
            .com_codigo_pendente(shims::destrutores_de_thread_pendentes),
    )
    .abrir(BIBLIOTECA, Modo::default())
    .unwrap_or_else(|e| panic!("{e}"))
}

fn endereco(aberta: &Aberta, nome: &str) -> usize {
    libdl::do_processo()
        .procurar(aberta, nome)
        .unwrap_or_else(|| panic!("{nome} ausente"))
}

/// Roda os casos no processo e devolve quantos foram e os que falharam.
fn casos(funcoes: &[String]) -> (usize, Vec<String>) {
    let aberta = abrir(funcoes);
    // SAFETY: a função de casos.c tem esta assinatura.
    let caso: extern "C" fn(usize) -> *const Caso =
        unsafe { std::mem::transmute(endereco(&aberta, "conformidade_caso")) };
    let mut falhas = Vec::new();
    for indice in 0.. {
        // SAFETY: a função devolve nulo no fim da lista ou um caso da biblioteca, que fica carregada.
        let Some(caso) = (unsafe { caso(indice).as_ref() }) else {
            return (indice, falhas);
        };
        let falha = (caso.executar)();
        if !falha.is_null() {
            // SAFETY: o nome e a falha são strings C da biblioteca.
            let (nome, falha) = unsafe { (CStr::from_ptr(caso.nome), CStr::from_ptr(falha)) };
            falhas.push(format!(
                "{}: {}",
                nome.to_string_lossy(),
                falha.to_string_lossy()
            ));
        }
    }
    unreachable!("a lista de casos tem fim")
}

fn fatal(nome: &str) {
    let aberta = abrir(&listados().funcoes);
    let nome = std::ffi::CString::new(nome).expect("nome do caso");
    // SAFETY: a função de fatais.c tem esta assinatura.
    let executar: extern "C" fn(*const c_char) =
        unsafe { std::mem::transmute(endereco(&aberta, "conformidade_fatal")) };
    executar(nome.as_ptr());
}

/// Roda um caso fatal num processo próprio e diz o que saiu diferente.
fn conferir_fatal(nome: &str, esperado: &Fim, texto: &str, configuracao: &str) -> Option<String> {
    let saida = Command::new(std::env::current_exe().expect("o próprio programa"))
        .arg(nome)
        .env(host::fachada::VARIAVEL_DA_CONFIGURACAO, configuracao)
        .output()
        .expect("o próprio programa");
    // Sem código de saída, o processo acabou por um sinal, e o texto do estado diz qual.
    let fim = match saida.status.code() {
        Some(codigo) => Some(Fim::Codigo(codigo)),
        None => saida
            .status
            .to_string()
            .contains("SIGABRT")
            .then_some(Fim::Aborto),
    };
    let erro = String::from_utf8_lossy(&saida.stderr);
    let registro_de_fim = erro.contains("registro de fim executado");
    (fim.as_ref() != Some(esperado) || !erro.contains(texto) || registro_de_fim != (nome == "exit"))
        .then(|| format!("fatal {nome}: {}, com {erro:?}", saida.status))
}

/// O que os casos de log mandaram para a cola, com a prioridade do Android.
fn conferir_log() -> Vec<String> {
    let registrados = cola::REGISTRADOS.lock().unwrap();
    [
        (4, "conformidade", "direto"),
        (5, "conformidade", "5 partes"),
        (3, "conformidade", "lista 2.5"),
        (5, "conformidade", "aviso 5"),
    ]
    .into_iter()
    .filter(|(prioridade, etiqueta, texto)| {
        !registrados
            .iter()
            .any(|(p, e, t)| p == prioridade && e == etiqueta && t == texto)
    })
    .map(|falta| format!("log sem {falta:?}"))
    .collect()
}

fn main() -> ExitCode {
    if let Some(nome) = std::env::args().nth(1)
        && FATAIS.iter().any(|(fatal, _, _)| *fatal == nome)
    {
        fatal(&nome);
        return ExitCode::SUCCESS;
    }
    let pasta = Pasta::nova();
    compilar(&pasta.biblioteca());
    let configuracao = pasta.configuracao();
    // SAFETY: o programa tem uma thread só aqui, e a fachada ainda não leu a configuração.
    unsafe { std::env::set_var(host::fachada::VARIAVEL_DA_CONFIGURACAO, &configuracao) };

    let listados = listados();
    chamadas::criar(&pasta.0, &listados.funcoes);
    let mut falhas: Vec<String> = sem_caso(&pasta.biblioteca(), &listados.variaveis)
        .into_iter()
        .map(|nome| format!("{nome} não é lida por nenhum caso"))
        .collect();
    let (executados, dos_casos) = casos(&listados.funcoes);
    falhas.extend(dos_casos);
    falhas.extend(conferir_log());
    falhas.extend(
        FATAIS
            .iter()
            .filter_map(|(nome, fim, texto)| conferir_fatal(nome, fim, texto, &configuracao)),
    );
    falhas.extend(
        chamadas::faltaram(&pasta.0, &listados.funcoes)
            .into_iter()
            .map(|nome| format!("{nome} não foi chamada por nenhum caso")),
    );
    for falha in &falhas {
        println!("FALHA {falha}");
    }
    println!(
        "conformidade: {} casos, {} falhas",
        executados + FATAIS.len(),
        falhas.len()
    );
    ExitCode::from(u8::from(!falhas.is_empty()))
}
