// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::apk::testes::{apk, apk_com, apk_com_rotulo, apk_de, apk_dividido};
use crate::assinatura::testes::Chave;

const PACOTE: &str = "br.com.exemplo";

/// Uma raiz de Instalações numa pasta própria, apagada no fim.
struct Cenario {
    pasta: PathBuf,
    instalador: Instalador,
}

impl Cenario {
    fn novo() -> Cenario {
        static NUMERO: AtomicU32 = AtomicU32::new(0);
        let pasta = std::env::temp_dir().join(format!(
            "instalador-{}-{}",
            std::process::id(),
            NUMERO.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&pasta).unwrap();
        Cenario {
            instalador: Instalador::novo(pasta.join("Instalacoes")),
            pasta,
        }
    }

    fn arquivo(&self, nome: &str, conteudo: &[u8]) -> PathBuf {
        let caminho = self.pasta.join(nome);
        fs::write(&caminho, conteudo).unwrap();
        caminho
    }

    fn instalar(&self, pacote: &str) -> Resultado<(Registro, PathBuf)> {
        sem_ressalva(
            self.instalador
                .instalar(&self.arquivo("app.apk", &apk(pacote))),
        )
    }

    fn atualizar(&self, versao: u32, chave: &Chave) -> Resultado<Troca> {
        let apk = self.arquivo("novo.apk", &apk_de(PACOTE, versao, chave));
        sem_ressalva(self.instalador.atualizar(PACOTE, &apk))
    }

    /// O que há na raiz das Instalações.
    fn na_raiz(&self) -> Vec<String> {
        let mut nomes: Vec<String> = fs::read_dir(self.pasta.join("Instalacoes"))
            .map(|itens| {
                itens
                    .map(|i| i.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        nomes.sort();
        nomes
    }
}

impl Drop for Cenario {
    fn drop(&mut self) {
        let _ = pastas::apagar(&self.pasta);
    }
}

/// O que o comando fez; erro também se ele deixou algo por fazer.
fn sem_ressalva<T>(feito: Resultado<Feito<T>>) -> Resultado<T> {
    let Feito { feito, ressalva } = feito?;
    ressalva.map_or(Ok(feito), Err)
}

#[test]
fn instalar_cria_a_pasta_com_o_apk_o_registro_e_os_dados() {
    let c = Cenario::novo();
    let (registro, pasta) = c.instalar(PACOTE).unwrap();
    assert_eq!(pasta, c.pasta.join("Instalacoes").join(PACOTE));
    assert_eq!(registro.app.uid, 10000);
    assert_eq!(registro.rotulo, "Olá");
    let mut itens: Vec<String> = fs::read_dir(&pasta)
        .unwrap()
        .map(|i| i.unwrap().file_name().into_string().unwrap())
        .collect();
    itens.sort();
    assert_eq!(
        itens,
        [
            "base.apk",
            "dados",
            "dados-de-aparelho",
            "em-uso",
            "instalacao.json"
        ]
    );
    assert_eq!(fs::read(pasta.join("base.apk")).unwrap(), apk(PACOTE));
    assert_eq!(c.na_raiz(), [PACOTE], "nenhuma pasta temporária");
    assert_eq!(c.instalador.listar(), Ok(vec![registro]));
}

#[test]
fn as_bibliotecas_nativas_vao_para_a_instalacao() {
    let c = Cenario::novo();
    let app = apk_com(
        PACOTE,
        7,
        &[
            ("lib/arm64-v8a/liba.so", b"a de arm64"),
            ("lib/arm64-v8a/libc++_shared.so+", b"a biblioteca padrao"),
            ("lib/arm64-v8a/../../fora.so", b"fora"),
            ("lib/x86_64/liba.so", b"a de x86"),
        ],
    );
    let (_, pasta) = c
        .instalador
        .instalar(&c.arquivo("app.apk", &app))
        .unwrap()
        .feito;
    let bibliotecas = pasta.join("lib/arm64");
    assert_eq!(
        fs::read(bibliotecas.join("liba.so")).unwrap(),
        b"a de arm64"
    );
    assert_eq!(
        fs::read(bibliotecas.join("libc++_shared.so")).unwrap(),
        b"a biblioteca padrao"
    );
    assert_eq!(fs::read_dir(&bibliotecas).unwrap().count(), 2);

    let so_x86 = apk_com("a.b", 7, &[("lib/x86/liba.so", b"x")]);
    let erro = c
        .instalador
        .instalar(&c.arquivo("x86.apk", &so_x86))
        .unwrap_err();
    assert!(erro.contains("são para x86"), "{erro}");
    assert_eq!(c.na_raiz(), [PACOTE]);
}

#[test]
fn cada_instalacao_tem_o_proprio_uid_e_o_de_uma_removida_volta() {
    let c = Cenario::novo();
    let uid = |pacote| c.instalar(pacote).unwrap().0.app.uid;
    assert_eq!((uid("a.a"), uid("a.b"), uid("a.c")), (10000, 10001, 10002));
    c.instalador.remover("a.b").unwrap();
    assert_eq!(uid("a.d"), 10001);
    let pacotes: Vec<String> = c
        .instalador
        .listar()
        .unwrap()
        .into_iter()
        .map(|r| r.app.pacote)
        .collect();
    assert_eq!(pacotes, ["a.a", "a.c", "a.d"]);
}

#[test]
fn pacote_ja_instalado_e_recusado_sem_mexer_nos_dados() {
    let c = Cenario::novo();
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    fs::write(pasta.join("dados/preferencia"), "minha").unwrap();
    let erro = c.instalar(PACOTE).unwrap_err();
    assert!(
        erro.contains("já está instalado") && erro.contains("atualizar"),
        "{erro}"
    );
    assert_eq!(fs::read(pasta.join("dados/preferencia")).unwrap(), b"minha");
    assert_eq!(c.na_raiz(), [PACOTE]);
}

#[test]
fn apk_invalido_nao_deixa_nada() {
    let c = Cenario::novo();
    for (nome, dados) in [
        ("texto.apk", b"nada".to_vec()),
        ("vazio.apk", Vec::new()),
        ("fora.apk", apk("../../fora.daqui")),
    ] {
        assert!(c.instalador.instalar(&c.arquivo(nome, &dados)).is_err());
    }
    assert!(c.instalador.instalar(&c.pasta).is_err(), "pasta");
    assert!(
        c.instalador
            .instalar(Path::new("https://exemplo.com/a.apk"))
            .is_err()
    );
    assert_eq!(c.na_raiz(), Vec::<String>::new());
    assert!(!c.pasta.join("fora.daqui").exists());
}

#[test]
fn apk_que_nao_abriria_nao_instala_nem_atualiza_mas_volta() {
    let c = Cenario::novo();
    let dividido = c.arquivo("dividido.apk", &apk_dividido(PACOTE));
    let erro = c.instalador.instalar(&dividido).unwrap_err();
    assert!(
        erro.starts_with(&format!("{}: é só a parte principal", dividido.display())),
        "{erro}"
    );
    assert_eq!(c.na_raiz(), Vec::<String>::new());

    let pasta = com_dados(&c);
    let antes = retrato(&pasta);
    let erro = c.instalador.atualizar(PACOTE, &dividido).unwrap_err();
    assert!(erro.contains("app publicado em pedaços"), "{erro}");
    assert_eq!(retrato(&pasta), antes);

    // Instalado antes de o Instalador o recusar, ele ainda é a volta de quem atualizou.
    fs::write(pasta.join("anterior.apk"), apk_dividido(PACOTE)).unwrap();
    let (_, voltou) = c
        .instalador
        .voltar(PACOTE, &Cancelamento::default())
        .unwrap()
        .feito;
    assert_eq!(voltou.codigo_da_versao, 9);
}

#[test]
fn o_exame_diz_o_que_o_apk_e_para_o_instalado_e_nao_deixa_nada() {
    let c = Cenario::novo();
    let examinar = |versao, chave: &Chave| {
        let arquivo = c.arquivo("a.apk", &apk_de(PACOTE, versao, chave));
        c.instalador
            .examinar(&arquivo, &Cancelamento::default())
            .unwrap()
    };
    let exame = examinar(7, &MINHA);
    assert_eq!(exame.situacao, Situacao::Novo);
    assert_eq!(exame.apk().assinatura, MINHA.impressao());
    assert!(!c.pasta.join("Instalacoes").exists());

    let pasta = com_dados(&c);
    let antes = retrato(&c.pasta.join("Instalacoes"));
    let atual = c.instalador.listar().unwrap().remove(0);
    for (versao, chave, situacao) in [
        (8, &MINHA, Situacao::MaisNovo(atual.clone())),
        (7, &MINHA, Situacao::Igual(atual.clone())),
        (6, &MINHA, Situacao::MaisAntigo(atual.clone())),
        (6, &OUTRA, Situacao::DeOutraChave(atual.clone())),
        (8, &OUTRA, Situacao::DeOutraChave(atual)),
    ] {
        assert_eq!(examinar(versao, chave).situacao, situacao);
    }
    // O que impede vem no exame, e o que não é um app é erro.
    let exame = c.instalador.examinar(
        &c.arquivo("b.apk", &apk_dividido("a.b")),
        &Cancelamento::default(),
    );
    let exame = exame.unwrap();
    assert_eq!(exame.apk().impedimentos.len(), 1);
    let erro = c
        .instalador
        .instalar_examinado(&exame, &Cancelamento::default())
        .unwrap_err();
    assert!(erro.contains("publicado em pedaços"), "{erro}");
    let texto = c.arquivo("texto.apk", b"nada");
    let erro = c
        .instalador
        .examinar(&texto, &Cancelamento::default())
        .map(|_| ())
        .unwrap_err();
    assert!(
        erro.starts_with(&format!("{}: ", texto.display())),
        "{erro}"
    );
    assert_eq!(retrato(&c.pasta.join("Instalacoes")), antes);

    fs::remove_file(pasta.join("instalacao.json")).unwrap();
    let apk = c.arquivo("a.apk", &apk(PACOTE));
    let erro = c
        .instalador
        .examinar(&apk, &Cancelamento::default())
        .map(|_| ())
        .unwrap_err();
    assert!(erro.contains("não é uma Instalação"), "{erro}");
}

#[test]
fn o_que_entra_e_o_que_foi_examinado_e_nao_o_arquivo_de_agora() {
    let c = Cenario::novo();
    let arquivo = c.arquivo("a.apk", &apk_de(PACOTE, 7, &MINHA));
    let trocar_depois = |versao| {
        fs::write(&arquivo, apk_de(PACOTE, versao, &MINHA)).unwrap();
        let exame = c
            .instalador
            .examinar(&arquivo, &Cancelamento::default())
            .unwrap();
        fs::write(&arquivo, apk_de(PACOTE, 99, &OUTRA)).unwrap();
        exame
    };
    let exame = trocar_depois(7);
    let (_, pasta) = c
        .instalador
        .instalar_examinado(&exame, &Cancelamento::default())
        .unwrap()
        .feito;
    let instalado = || fs::read(pasta.join("base.apk")).unwrap();
    assert_eq!(instalado(), apk_de(PACOTE, 7, &MINHA));
    let exame = trocar_depois(8);
    c.instalador
        .atualizar_examinado(&exame, &Cancelamento::default())
        .unwrap();
    assert_eq!(instalado(), apk_de(PACOTE, 8, &MINHA));

    // Entre o exame e a instalação, outro comando pode ter mexido no app: a regra vale na hora.
    let exame = trocar_depois(9);
    c.atualizar(10, &MINHA).unwrap();
    let erro = c
        .instalador
        .atualizar_examinado(&exame, &Cancelamento::default())
        .unwrap_err();
    assert!(erro.contains("mais antiga que a instalada"), "{erro}");
    c.instalador.remover(PACOTE).unwrap();
    let erro = c
        .instalador
        .atualizar_examinado(&exame, &Cancelamento::default())
        .unwrap_err();
    assert_eq!(erro, format!("{PACOTE} não está instalado"));
}

#[test]
fn o_icone_sai_antes_de_instalar_e_nada_fica() {
    let (c, lancadores) = com_lancadores();
    let exame = c
        .instalador
        .examinar(&c.arquivo("a.apk", &apk(PACOTE)), &Cancelamento::default())
        .unwrap();
    assert_eq!(
        c.instalador
            .icone(&exame, 256, &Cancelamento::default())
            .unwrap(),
        b"png 256"
    );
    assert_eq!(c.na_raiz(), Vec::<String>::new());
    assert!(!lancadores.exists());
    let quebrado = "#!/bin/bash\necho 'java.lang.Error: sem ícone' >&2\nexit 3\n";
    fs::write(c.pasta.join("runtime/executar"), quebrado).unwrap();
    let erro = c
        .instalador
        .icone(&exame, 256, &Cancelamento::default())
        .unwrap_err();
    assert!(erro.contains("sem ícone"), "{erro}");
    assert_eq!(c.na_raiz(), Vec::<String>::new());
    assert!(
        Cenario::novo()
            .instalador
            .icone(&exame, 256, &Cancelamento::default())
            .is_err()
    );
}

#[test]
fn a_lista_diz_o_que_da_para_fazer_com_cada_app() {
    let (c, lancadores) = com_lancadores();
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    let unico = || c.instalador.instalados().unwrap().remove(0);
    let app = unico();
    assert_eq!((app.aberto, app.tem_anterior), (false, false));
    assert_eq!(app.icone.as_deref(), Some(&b"png 128"[..]));
    let lancador = lancadores.join("Olá.app");
    assert_eq!(c.instalador.lancador(PACOTE), Ok(lancador.clone()));
    let erro = c.instalador.anterior(PACOTE).unwrap_err();
    assert!(erro.contains("não tem versão anterior"), "{erro}");

    c.atualizar(8, &MINHA).unwrap();
    assert!(unico().tem_anterior);
    let anterior = c.instalador.anterior(PACOTE).unwrap();
    assert_eq!(anterior.codigo_da_versao & 0xffff, 7);
    let aberto = travar(&pasta, PACOTE).unwrap();
    assert!(unico().aberto);
    drop(aberto);
    fs::remove_dir_all(&lancador).unwrap();
    let app = unico();
    assert_eq!((app.aberto, app.icone), (false, None));
    let erro = c.instalador.lancador(PACOTE).unwrap_err();
    assert!(erro.contains("não está mais no lugar"), "{erro}");
}

#[test]
fn da_para_saber_que_outro_comando_esta_mexendo() {
    let c = Cenario::novo();
    assert!(!c.instalador.ocupado(), "ainda sem a raiz");
    c.instalador.esperar_a_vez(&Cancelamento::default());
    let pasta = c.pasta.join("Instalacoes");
    let raiz = Raiz::travar(&pasta).unwrap();
    assert!(c.instalador.ocupado());
    std::thread::scope(|escopo| {
        let espera = escopo.spawn(|| c.instalador.esperar_a_vez(&Cancelamento::default()));
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!espera.is_finished());
        drop(raiz);
    });
    assert!(!c.instalador.ocupado());
}

#[test]
fn remover_apaga_a_instalacao_com_os_dados() {
    let c = Cenario::novo();
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    fs::create_dir_all(pasta.join("dados/files/a")).unwrap();
    fs::write(pasta.join("dados/files/a/b"), "x").unwrap();
    assert_eq!(
        sem_ressalva(c.instalador.remover(PACOTE)),
        Ok(pasta.clone())
    );
    assert!(!pasta.exists());
    assert_eq!(c.na_raiz(), Vec::<String>::new());
    let erro = c.instalador.remover(PACOTE).unwrap_err();
    assert_eq!(erro, format!("{PACOTE} não está instalado"));
}

#[test]
fn so_apaga_pasta_criada_pelo_instalador() {
    let c = Cenario::novo();
    let raiz = c.pasta.join("Instalacoes");
    let preciosa = c.pasta.join("preciosa");
    fs::create_dir_all(&preciosa).unwrap();
    fs::create_dir_all(raiz.join("a.semregistro")).unwrap();
    fs::create_dir_all(raiz.join("a.outroregistro")).unwrap();
    fs::write(
        raiz.join("a.outroregistro/instalacao.json"),
        r#"{"pacote": "a.outroregistro", "uid": 10000}"#,
    )
    .unwrap();
    let (registro, _) = c.instalar(PACOTE).unwrap();
    fs::create_dir_all(raiz.join("a.trocado")).unwrap();
    fs::write(raiz.join("a.trocado/instalacao.json"), registro.escrever()).unwrap();
    for pacote in [
        "a.semregistro",
        "a.outroregistro",
        "a.trocado",
        "../preciosa",
        "..",
        "",
        "/",
    ] {
        assert!(c.instalador.remover(pacote).is_err(), "{pacote:?}");
    }
    assert!(preciosa.exists() && raiz.join("a.semregistro").exists());
    assert_eq!(c.instalador.listar().unwrap().len(), 1);
}

/// Um Runtime de teste, cujo processo do app prende a Instalação como o de verdade, grava os
/// argumentos, avisa que começou e espera um arquivo para sair com 7.
fn runtime_que_espera(c: &Cenario) -> PathBuf {
    let runtime = c.pasta.join("runtime");
    fs::create_dir_all(runtime.join("system/bin")).unwrap();
    let base = c.pasta.display();
    let processo = runtime.join("system/bin/processo-do-app");
    let texto = format!(
        "#!/bin/bash\nif [[ $1 == --abrir ]]; then exec /usr/bin/lockf -k \"$3/em-uso\" \"$0\" preso \"$@\"; fi\n\
         shift; printf '%s\\n' \"$@\" >'{base}/argumentos'\n: >'{base}/comecou'\n\
         while [[ ! -e '{base}/sair' ]]; do sleep 0.02; done\nexit 7\n"
    );
    fs::write(&processo, texto).unwrap();
    executavel(&processo);
    runtime
}

fn executavel(caminho: &Path) {
    let chmod = Command::new("/bin/chmod").arg("+x").arg(caminho).status();
    assert!(chmod.unwrap().success());
}

#[test]
fn com_o_app_aberto_nao_abre_de_novo_nem_remove() {
    let c = Cenario::novo();
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    let runtime = runtime_que_espera(&c);
    let opcoes = ["--janela".to_owned()];
    std::thread::scope(|escopo| {
        let aberto = escopo.spawn(|| c.instalador.executar(PACOTE, &runtime, &opcoes).unwrap());
        while !c.pasta.join("comecou").exists() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let esperado = Err(format!("{PACOTE} está aberto"));
        assert_eq!(c.instalador.remover(PACOTE).map(|r| r.feito), esperado);
        assert_eq!(c.atualizar(8, &MINHA).map(|_| PathBuf::new()), esperado);
        assert_eq!(
            c.instalador
                .voltar(PACOTE, &Cancelamento::default())
                .map(|_| PathBuf::new()),
            esperado
        );
        let outro = c.instalador.executar(PACOTE, &runtime, &opcoes);
        assert_eq!(outro.map(|_| PathBuf::new()), esperado);
        c.arquivo("sair", b"");
        assert_eq!(aberto.join().unwrap().code(), Some(7));
    });
    let argumentos = fs::read_to_string(c.pasta.join("argumentos")).unwrap();
    assert_eq!(
        argumentos.lines().collect::<Vec<_>>(),
        [
            "--abrir",
            runtime.to_str().unwrap(),
            pasta.to_str().unwrap(),
            "--janela",
        ]
    );
    assert_eq!(sem_ressalva(c.instalador.remover(PACOTE)), Ok(pasta));
}

const MINHA: Chave = Chave(1);
const OUTRA: Chave = Chave(2);

/// Tudo o que há na Instalação, com o conteúdo dos arquivos.
fn retrato(pasta: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut itens = Vec::new();
    let mut pendentes = vec![pasta.to_owned()];
    while let Some(atual) = pendentes.pop() {
        for item in fs::read_dir(&atual).unwrap() {
            let caminho = item.unwrap().path();
            if caminho.is_dir() {
                pendentes.push(caminho.clone());
                itens.push((caminho, None));
            } else {
                let conteudo = fs::read(&caminho).unwrap();
                itens.push((caminho, Some(conteudo)));
            }
        }
    }
    itens.sort();
    itens
}

/// Uma Instalação da versão 7 com dados do app.
fn com_dados(c: &Cenario) -> PathBuf {
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    fs::create_dir(pasta.join("dados/files")).unwrap();
    fs::write(pasta.join("dados/files/a"), "meu").unwrap();
    fs::write(pasta.join("dados-de-aparelho/b"), "aparelho").unwrap();
    pasta
}

fn dados_do_app(pasta: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut dados = retrato(&pasta.join("dados"));
    dados.extend(retrato(&pasta.join("dados-de-aparelho")));
    dados
}

#[test]
fn atualizar_troca_o_apk_guarda_o_anterior_e_nao_toca_nos_dados() {
    let c = Cenario::novo();
    let pasta = com_dados(&c);
    let dados = dados_do_app(&pasta);
    let pasta_dos_dados = fs::metadata(pasta.join("dados")).unwrap();
    // A mesma versão de novo não toma o lugar da guardada para voltar.
    for (de, para, guardada) in [(7, 8, 7), (8, 8, 7), (8, 30, 8)] {
        let (antes, depois) = c.atualizar(para, &MINHA).unwrap();
        assert_eq!(antes.codigo_da_versao & 0xffff, i64::from(de));
        assert_eq!(depois.codigo_da_versao & 0xffff, i64::from(para));
        assert_eq!(
            (depois.app.clone(), depois.instalado_em),
            (antes.app, antes.instalado_em)
        );
        let guardada = apk_de(PACOTE, guardada, &MINHA);
        assert_eq!(fs::read(pasta.join("anterior.apk")).unwrap(), guardada);
        let para = apk_de(PACOTE, para, &MINHA);
        assert_eq!(fs::read(pasta.join("base.apk")).unwrap(), para);
        assert_eq!(c.instalador.listar(), Ok(vec![depois]));
    }
    assert_eq!(dados_do_app(&pasta), dados);
    let depois = fs::metadata(pasta.join("dados")).unwrap();
    assert_eq!(
        depois.modified().unwrap(),
        pasta_dos_dados.modified().unwrap()
    );
    let mut itens: Vec<_> = fs::read_dir(&pasta)
        .unwrap()
        .map(|i| i.unwrap().file_name().into_string().unwrap())
        .collect();
    itens.sort();
    assert_eq!(
        itens,
        [
            "anterior.apk",
            "base.apk",
            "dados",
            "dados-de-aparelho",
            "em-uso",
            "instalacao.json",
            "lib"
        ]
    );
}

#[test]
fn as_bibliotecas_nativas_trocam_com_o_apk() {
    let c = Cenario::novo();
    let com = |versao: u32, mais: &[(&str, &[u8])]| {
        c.arquivo(&format!("{versao}.apk"), &apk_com(PACOTE, versao, mais))
    };
    let (_, pasta) = c
        .instalador
        .instalar(&com(
            7,
            &[
                ("lib/arm64-v8a/liba.so", b"a 7"),
                ("lib/arm64-v8a/libvelha.so", b"velha"),
            ],
        ))
        .unwrap()
        .feito;
    let bibliotecas = || retrato(&pasta.join("lib"));
    let da_7 = bibliotecas();

    let nova = com(8, &[("lib/arm64-v8a/liba.so", b"a 8")]);
    c.instalador.atualizar(PACOTE, &nova).unwrap();
    let arm64 = pasta.join("lib/arm64");
    assert_eq!(nomes(&arm64), ["liba.so"]);
    assert_eq!(fs::read(arm64.join("liba.so")).unwrap(), b"a 8");

    c.instalador
        .voltar(PACOTE, &Cancelamento::default())
        .unwrap();
    assert_eq!(bibliotecas(), da_7);

    c.instalador.atualizar(PACOTE, &com(9, &[])).unwrap();
    assert!(
        nomes(&arm64).is_empty(),
        "ficou biblioteca de um APK que saiu"
    );
}

#[test]
fn atualizacao_invalida_e_recusada_com_o_motivo_e_nada_muda() {
    let c = Cenario::novo();
    let pasta = com_dados(&c);
    let antes = retrato(&pasta);
    let outro_app = apk_de("br.com.outro", 9, &MINHA);
    let mut corrompido = apk_de(PACOTE, 9, &MINHA);
    corrompido[40] ^= 1;
    for (apk, motivo) in [
        (
            outro_app,
            "é o APK de br.com.outro, e não de br.com.exemplo",
        ),
        (apk_de(PACOTE, 9, &OUTRA), "assinado por outra chave"),
        (apk_de(PACOTE, 6, &MINHA), "mais antiga que a instalada"),
        (corrompido, "não é o que foi assinado"),
        (b"nada".to_vec(), "não é um arquivo ZIP"),
    ] {
        let apk = c.arquivo("novo.apk", &apk);
        let erro = c.instalador.atualizar(PACOTE, &apk).unwrap_err();
        assert!(erro.contains(motivo), "{erro}");
        assert_eq!(retrato(&pasta), antes, "{motivo}");
    }
    let apk = c.arquivo("novo.apk", &apk_de("a.b", 9, &MINHA));
    let erro = c.instalador.atualizar("a.b", &apk).unwrap_err();
    assert_eq!(erro, "a.b não está instalado");
    assert_eq!(c.na_raiz(), [PACOTE]);
}

#[test]
fn voltar_restaura_o_apk_anterior_e_desfaz_a_volta() {
    let c = Cenario::novo();
    let pasta = com_dados(&c);
    let erro = c
        .instalador
        .voltar(PACOTE, &Cancelamento::default())
        .unwrap_err();
    assert!(erro.contains("não tem versão anterior"), "{erro}");
    let (sete, oito) = c.atualizar(8, &MINHA).unwrap();
    let dados = dados_do_app(&pasta);
    for (de, para, versao) in [(&oito, &sete, 7), (&sete, &oito, 8)] {
        assert_eq!(
            sem_ressalva(c.instalador.voltar(PACOTE, &Cancelamento::default())),
            Ok((de.clone(), para.clone()))
        );
        let apk = apk_de(PACOTE, versao, &MINHA);
        assert_eq!(fs::read(pasta.join("base.apk")).unwrap(), apk);
        assert_eq!(c.instalador.listar(), Ok(vec![para.clone()]));
    }
    assert_eq!(dados_do_app(&pasta), dados);
    fs::write(pasta.join("anterior.apk"), apk_de(PACOTE, 1, &OUTRA)).unwrap();
    assert!(
        c.instalador
            .voltar(PACOTE, &Cancelamento::default())
            .is_err(),
        "de outra chave"
    );
}

#[test]
fn troca_interrompida_antes_de_valer_deixa_a_versao_antiga_inteira() {
    let c = Cenario::novo();
    let pasta = com_dados(&c);
    let antes = c.instalador.listar().unwrap();
    troca::testes::incompleta(&pasta);
    assert_eq!(c.instalador.listar(), Ok(antes));
    assert_eq!(fs::read(pasta.join("base.apk")).unwrap(), apk(PACOTE));
    c.atualizar(8, &MINHA).unwrap();
    assert!(
        retrato(&pasta)
            .iter()
            .all(|(p, _)| !p.ends_with("troca-incompleta"))
    );
}

#[test]
fn troca_interrompida_depois_de_valer_e_concluida_por_quem_usa_a_instalacao() {
    let itens = ["base.apk", "instalacao.json", "anterior.apk"];
    for levados in 0..=itens.len() {
        let c = Cenario::novo();
        let pasta = com_dados(&c);
        let dados = dados_do_app(&pasta);
        let velho = c.instalador.listar().unwrap().remove(0);
        let novo = Registro {
            nome_da_versao: "8".into(),
            codigo_da_versao: 8,
            ..velho
        };
        let apk_novo = apk_de(PACOTE, 8, &MINHA);
        troca::testes::interrompida(&pasta, &apk_novo, &novo, &itens[..levados]);
        assert_eq!(c.instalador.listar(), Ok(vec![novo.clone()]), "{levados}");
        c.arquivo("sair", b"");
        let runtime = runtime_que_espera(&c);
        c.instalador.executar(PACOTE, &runtime, &[]).unwrap();
        assert_eq!(fs::read(pasta.join("base.apk")).unwrap(), apk_novo);
        assert_eq!(fs::read(pasta.join("anterior.apk")).unwrap(), apk(PACOTE));
        assert!(!pasta.join("troca").exists());
        assert_eq!(c.instalador.listar(), Ok(vec![novo]));
        assert_eq!(dados_do_app(&pasta), dados);
    }
}

#[test]
fn falha_ao_gravar_a_troca_deixa_a_instalacao_como_estava() {
    let c = Cenario::novo();
    let pasta = com_dados(&c);
    let antes = retrato(&pasta);
    somente_leitura(&pasta, true);
    let erro = c.atualizar(8, &MINHA).unwrap_err();
    somente_leitura(&pasta, false);
    assert!(erro.contains("Permission denied"), "{erro}");
    assert_eq!(retrato(&pasta), antes);
}

fn somente_leitura(pasta: &Path, sim: bool) {
    chmod(if sim { "a-w" } else { "u+w" }, pasta);
}

fn chmod(modo: &str, caminho: &Path) {
    let chmod = Command::new("/bin/chmod")
        .args(modo.split('|'))
        .arg(caminho)
        .status();
    assert!(chmod.unwrap().success());
}

#[test]
fn instalacoes_ao_mesmo_tempo_recebem_uids_diferentes() {
    let c = Cenario::novo();
    let pacotes: Vec<String> = (0..8).map(|n| format!("a.p{n}")).collect();
    let apks: Vec<PathBuf> = pacotes
        .iter()
        .map(|p| c.arquivo(&format!("{p}.apk"), &apk(p)))
        .collect();
    std::thread::scope(|escopo| {
        for apk in &apks {
            escopo.spawn(|| c.instalador.instalar(apk).unwrap());
        }
    });
    let mut uids: Vec<u32> = c
        .instalador
        .listar()
        .unwrap()
        .iter()
        .map(|r| r.app.uid)
        .collect();
    uids.sort_unstable();
    assert_eq!(uids, (10000..10008).collect::<Vec<_>>());
}

#[test]
fn o_proximo_comando_apaga_o_que_um_interrompido_deixou() {
    let c = Cenario::novo();
    c.instalar(PACOTE).unwrap();
    let resto = c.pasta.join("Instalacoes/.temporaria-1");
    let deixar = || {
        fs::create_dir_all(resto.join("dados")).unwrap();
        fs::write(resto.join("dados/segredo"), "do app").unwrap();
    };
    deixar();
    c.instalar("a.b").unwrap();
    assert_eq!(c.na_raiz(), ["a.b", PACOTE]);
    deixar();
    c.atualizar(8, &MINHA).unwrap();
    assert!(!resto.exists());
    deixar();
    c.instalador.remover(PACOTE).unwrap();
    assert_eq!(c.na_raiz(), ["a.b"]);
}

/// O app manda nos dados dele, e pode tirar dali a permissão de quem o remove.
#[test]
fn pasta_sem_permissao_nos_dados_de_um_app_nao_segura_a_remocao_nem_os_outros() {
    let c = Cenario::novo();
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    let sem_permissao = pasta.join("dados/files");
    fs::create_dir_all(sem_permissao.join("a")).unwrap();
    fs::write(sem_permissao.join("a/segredo"), "do app").unwrap();
    somente_leitura(&sem_permissao.join("a"), true);
    chmod("000", &sem_permissao);
    assert_eq!(sem_ressalva(c.instalador.remover(PACOTE)), Ok(pasta));
    assert_eq!(c.na_raiz(), Vec::<String>::new());
}

/// Na raiz deste teste, cada pasta só pode sair do lugar pela permissão que nasce com ela. A remoção tira
/// todas as listas de acesso do que vai apagar, e aí a raiz não deixa.
#[test]
fn o_resto_que_nao_sai_e_dito_e_nao_segura_os_outros_apps() {
    let c = Cenario::novo();
    let raiz = c.pasta.join("Instalacoes");
    fs::create_dir(&raiz).unwrap();
    chmod("+a|everyone deny delete_child", &raiz);
    chmod(
        "+a|everyone allow delete,directory_inherit,only_inherit",
        &raiz,
    );
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    let removido = c.instalador.remover(PACOTE).unwrap();
    assert_eq!(removido.feito, pasta);
    let ressalva = removido.ressalva.unwrap();
    assert!(ressalva.contains("parte dos dados ficou em"), "{ressalva}");
    c.instalar("a.b").unwrap();
    let sobrou = c.na_raiz();
    assert_eq!((sobrou.len(), sobrou[1].as_str()), (2, "a.b"));
    chmod("-N", &raiz);
    c.instalar("a.c").unwrap();
    assert_eq!(c.na_raiz(), ["a.b", "a.c"]);
}

#[test]
fn a_causa_de_nao_criar_a_instalacao_chega_a_quem_pediu() {
    let c = Cenario::novo();
    c.instalar("a.b").unwrap();
    let raiz = c.pasta.join("Instalacoes");
    somente_leitura(&raiz, true);
    let erro = c.instalar(PACOTE).unwrap_err();
    somente_leitura(&raiz, false);
    assert!(erro.contains("Permission denied"), "{erro}");
}

#[test]
fn o_maior_nome_de_pacote_do_android_cabe() {
    let c = Cenario::novo();
    let pacote = format!("a.{}", "b".repeat(221));
    c.instalar(&pacote).unwrap();
    c.instalador.remover(&pacote).unwrap();
    assert_eq!(c.na_raiz(), Vec::<String>::new());
}

#[test]
fn pacote_que_so_muda_em_maiusculas_diz_o_que_aconteceu() {
    let c = Cenario::novo();
    c.instalar(PACOTE).unwrap();
    let parecido = "br.com.Exemplo";
    if !c.pasta.join("Instalacoes").join(parecido).exists() {
        return c.instalar(parecido).map(|_| ()).unwrap();
    }
    let erro = c.instalar(parecido).unwrap_err();
    assert!(
        erro.starts_with("br.com.exemplo já está instalado") && erro.contains("maiúsculas"),
        "{erro}"
    );
    let erro = c.instalador.remover(parecido).unwrap_err();
    assert_eq!(
        erro,
        "br.com.Exemplo não está instalado; br.com.exemplo está"
    );
    fs::create_dir(c.pasta.join("Instalacoes/a.b")).unwrap();
    let erro = c.instalar("a.b").unwrap_err();
    assert!(erro.contains("não é uma Instalação"), "{erro}");
}

#[test]
fn a_copia_instalada_e_a_conferida_mesmo_com_o_arquivo_trocado_no_meio() {
    let c = Cenario::novo();
    let versoes = [1, 2].map(|v| c.arquivo(&format!("{v}.apk"), &apk_de(PACOTE, v, &MINHA)));
    let apk = c.arquivo("app.apk", &apk_de(PACOTE, 1, &MINHA));
    let parar = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|escopo| {
        escopo.spawn(|| {
            for versao in versoes.iter().cycle() {
                if parar.load(Ordering::Relaxed) {
                    break;
                }
                let copia = c.pasta.join("copia.apk");
                fs::copy(versao, &copia).unwrap();
                fs::rename(&copia, &apk).unwrap();
            }
        });
        for _ in 0..40 {
            let (registro, pasta) = c.instalador.instalar(&apk).unwrap().feito;
            let instalado = Apk::ler(&fs::read(pasta.join("base.apk")).unwrap()).unwrap();
            let igual = instalado.codigo_da_versao == registro.codigo_da_versao;
            c.instalador.remover(PACOTE).unwrap();
            if !igual {
                parar.store(true, Ordering::Relaxed);
            }
            assert!(igual, "o APK instalado não é o conferido");
        }
        parar.store(true, Ordering::Relaxed);
    });
}

/// Um Runtime de teste: o executável do Lançador é um programa qualquer, e o `executar` grava como
/// PNG de cada lado o texto do lado.
fn com_lancadores() -> (Cenario, PathBuf) {
    let mut c = Cenario::novo();
    let runtime = c.pasta.join("runtime");
    fs::create_dir_all(runtime.join("system/bin")).unwrap();
    // Como o do Runtime, um programa de uma arquitetura só.
    let feito = Command::new("/usr/bin/lipo")
        .args(["/usr/bin/true", "-thin", "arm64e", "-output"])
        .arg(runtime.join("system/bin/lancador"))
        .status();
    assert!(feito.unwrap().success());
    let executar = "#!/bin/bash\n[[ $4 == --raiz ]] || exit 9\npasta=${5#*=}\nshift 12\n\
                    for lado; do printf 'png %s' \"$lado\" >\"$pasta/$lado.png\"; done\n";
    fs::write(runtime.join("executar"), executar).unwrap();
    executavel(&runtime.join("executar"));
    let pasta = c.pasta.join("Lancadores");
    c.instalador = Instalador::novo(c.pasta.join("Instalacoes")).com_lancadores(Lancadores {
        pasta: pasta.clone(),
        vizinhas: vec![c.pasta.join("Aplicativos")],
        runtime,
    });
    let pasta = c.pasta.canonicalize().unwrap().join("Lancadores");
    (c, pasta)
}

fn nomes(pasta: &Path) -> Vec<String> {
    let mut nomes: Vec<String> = fs::read_dir(pasta)
        .unwrap()
        .map(|i| i.unwrap().file_name().into_string().unwrap())
        .collect();
    nomes.sort();
    nomes
}

/// O que o macOS diz da assinatura do executável do Lançador.
fn assinatura(app: &Path) -> String {
    let saida = Command::new("/usr/bin/codesign")
        .args(["--display", "--verbose=3"])
        .arg(app.join("Contents/MacOS/lancador"))
        .output()
        .unwrap();
    String::from_utf8(saida.stderr).unwrap()
}

/// A identidade de uma assinatura sem desenvolvedor: o resumo do código.
fn identidade(app: &Path) -> String {
    let texto = assinatura(app);
    let linha = texto.lines().find(|l| l.starts_with("CDHash="));
    linha.unwrap().to_owned()
}

#[test]
fn a_identidade_do_lancador_e_do_app_e_nao_muda_com_a_atualizacao() {
    let (c, lancadores) = com_lancadores();
    c.instalar(PACOTE).unwrap();
    let antes = identidade(&lancadores.join("Olá.app"));
    let apk = c.arquivo("novo.apk", &apk_com_rotulo(PACOTE, 8, &MINHA, "Outro"));
    c.instalador.atualizar(PACOTE, &apk).unwrap();
    assert_eq!(identidade(&lancadores.join("Outro.app")), antes);
    c.instalar("a.b").unwrap();
    assert_ne!(identidade(&lancadores.join("Olá.app")), antes);
    assert_ne!(
        uuid(&lancadores.join("Olá.app/Contents/MacOS/lancador")),
        uuid(&lancadores.join("Outro.app/Contents/MacOS/lancador"))
    );
}

/// O UUID que o macOS lê de um programa.
fn uuid(programa: &Path) -> String {
    let saida = Command::new("/usr/bin/otool")
        .arg("-l")
        .arg(programa)
        .output();
    let texto = String::from_utf8(saida.unwrap().stdout).unwrap();
    let linha = texto.lines().find(|l| l.trim().starts_with("uuid "));
    linha.unwrap().trim().to_owned()
}

#[test]
fn lancador_feito_com_um_runtime_baixado_sai_sem_quarentena() {
    let (c, lancadores) = com_lancadores();
    let executavel = c.pasta.join("runtime/system/bin/lancador");
    let marcar = Command::new("/usr/bin/xattr")
        .args(["-w", "com.apple.quarantine", "0081;00000000;teste;"])
        .arg(&executavel)
        .status();
    assert!(marcar.unwrap().success());
    c.instalar(PACOTE).unwrap();
    let marcas = Command::new("/usr/bin/xattr")
        .args(["-r", "-l"])
        .arg(&lancadores)
        .output();
    let marcas = String::from_utf8(marcas.unwrap().stdout).unwrap();
    assert!(!marcas.contains("quarantine"), "{marcas}");
}

#[test]
fn instalar_cria_o_lancador_com_nome_icone_e_assinatura_do_app() {
    let (c, lancadores) = com_lancadores();
    let (registro, _) = c.instalar("br.com.exemplo_1").unwrap();
    let app = lancadores.join("Olá.app");
    assert_eq!(registro.lancador.as_deref(), app.to_str());
    assert_eq!(c.instalador.listar(), Ok(vec![registro]));
    assert_eq!(nomes(&lancadores), ["Olá.app"], "nada temporário");
    assert_eq!(c.na_raiz(), ["br.com.exemplo_1"]);
    let icone = fs::read(app.join("Contents/Resources/icone.icns")).unwrap();
    assert_eq!(&icone[..4], b"icns");
    assert_eq!(icone[4..8], (icone.len() as u32).to_be_bytes());
    assert_eq!(&icone[8..12], b"ic11");
    assert_eq!(&icone[icone.len() - 8..], b"png 1024");
    let assinatura = assinatura(&app);
    assert!(
        assinatura.contains("Info.plist entries=10\n"),
        "{assinatura}"
    );
    assert!(assinatura.contains("Identifier=apkruntime.app.br.com.exemplo-1\n"));
    assert!(assinatura.contains("(adhoc,runtime)"), "{assinatura}");
    for lista in [
        "Info.plist",
        "Resources/abertura.plist",
        "Resources/en.lproj/InfoPlist.strings",
    ] {
        let conferido = Command::new("/usr/bin/plutil")
            .arg("-lint")
            .arg(app.join("Contents").join(lista))
            .output();
        assert!(conferido.unwrap().status.success(), "{lista}");
    }
}

#[test]
fn atualizar_refaz_o_lancador_com_o_nome_novo_e_voltar_tambem() {
    let (c, lancadores) = com_lancadores();
    c.instalar(PACOTE).unwrap();
    let apk = c.arquivo("novo.apk", &apk_com_rotulo(PACOTE, 8, &MINHA, "Nome/novo"));
    let (_, novo) = c.instalador.atualizar(PACOTE, &apk).unwrap().feito;
    assert_eq!(nomes(&lancadores), ["Nome-novo.app"]);
    let caminho = lancadores.join("Nome-novo.app");
    assert_eq!(novo.lancador.as_deref(), caminho.to_str());
    let (_, velho) = c
        .instalador
        .voltar(PACOTE, &Cancelamento::default())
        .unwrap()
        .feito;
    assert_eq!(nomes(&lancadores), ["Olá.app"]);
    assert_eq!(c.instalador.listar(), Ok(vec![velho]));
}

#[test]
fn dois_apps_com_o_mesmo_nome_e_um_app_alheio_ficam_lado_a_lado() {
    let (c, lancadores) = com_lancadores();
    fs::create_dir_all(lancadores.join("Olá.app/Contents")).unwrap();
    c.instalar("a.b").unwrap();
    c.instalar("a.c").unwrap();
    let todos = ["Olá (Android).app", "Olá (a.c).app", "Olá.app"];
    assert_eq!(nomes(&lancadores), todos);
    assert_eq!(nome_mostrado(&lancadores.join(todos[0])), "Olá (Android)");
    assert_eq!(nome_mostrado(&lancadores.join(todos[1])), "Olá (a.c)");
    c.instalador.remover("a.b").unwrap();
    assert_eq!(nomes(&lancadores), todos[1..]);
    // O usuário pôs outro app no lugar do Lançador: a remoção não o apaga.
    fs::write(
        lancadores.join("Olá (a.c).app/Contents/Resources/abertura.plist"),
        "alheio",
    )
    .unwrap();
    c.instalador.remover("a.c").unwrap();
    assert_eq!(nomes(&lancadores), todos[1..]);
}

/// O nome que o macOS mostra no Dock e no Spotlight.
fn nome_mostrado(app: &Path) -> String {
    let saida = Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleDisplayName", "raw", "-o", "-"])
        .arg(app.join("Contents/Resources/en.lproj/InfoPlist.strings"))
        .output();
    let texto = String::from_utf8(saida.unwrap().stdout).unwrap();
    texto.trim_end().to_owned()
}

/// O número da pasta do Lançador no disco: por ele o Dock segue um app que mudou de nome.
fn no_disco(app: &Path) -> String {
    let saida = Command::new("/usr/bin/stat")
        .args(["-f", "%i"])
        .arg(app)
        .output();
    String::from_utf8(saida.unwrap().stdout).unwrap()
}

#[test]
fn app_do_mac_com_o_mesmo_nome_renomeia_o_lancador_e_ele_continua_o_mesmo() {
    let (c, lancadores) = com_lancadores();
    let com_dados = com_dados(&c);
    let app = lancadores.join("Olá.app");
    c.atualizar(8, &MINHA).unwrap();
    assert_eq!(nomes(&lancadores), ["Olá.app"]);
    let (identidade_antes, no_disco_antes) = (identidade(&app), no_disco(&app));
    let dados = dados_do_app(&com_dados);

    // Sem distinguir maiúsculas, como o disco do Mac.
    let do_mac = c.pasta.join("Aplicativos/olá.app/Contents");
    fs::create_dir_all(&do_mac).unwrap();
    let (_, novo) = c.atualizar(9, &MINHA).unwrap();
    let renomeado = lancadores.join("Olá (Android).app");
    assert_eq!(nomes(&lancadores), ["Olá (Android).app"]);
    assert_eq!(novo.lancador.as_deref(), renomeado.to_str());
    assert_eq!(nome_mostrado(&renomeado), "Olá (Android)");
    assert_eq!(identidade(&renomeado), identidade_antes);
    assert_eq!(no_disco(&renomeado), no_disco_antes);
    assert_eq!(dados_do_app(&com_dados), dados);

    c.atualizar(10, &MINHA).unwrap();
    assert_eq!(no_disco(&renomeado), no_disco_antes);
    fs::remove_dir_all(c.pasta.join("Aplicativos")).unwrap();
    c.atualizar(11, &MINHA).unwrap();
    assert_eq!(nomes(&lancadores), ["Olá.app"]);
    assert_eq!(nome_mostrado(&app), "Olá");
}

#[test]
fn mudanca_so_de_maiusculas_e_troca_interrompida_ficam_na_mesma_pasta() {
    let (c, lancadores) = com_lancadores();
    c.instalar(PACOTE).unwrap();
    let antes = no_disco(&lancadores.join("Olá.app"));
    let apk = c.arquivo("novo.apk", &apk_com_rotulo(PACOTE, 8, &MINHA, "OLÁ"));
    c.instalador.atualizar(PACOTE, &apk).unwrap();
    assert_eq!(nomes(&lancadores), ["OLÁ.app"]);
    assert_eq!(no_disco(&lancadores.join("OLÁ.app")), antes);

    fs::remove_dir_all(lancadores.join("OLÁ.app/Contents")).unwrap();
    c.instalador.atualizar(PACOTE, &apk).unwrap();
    assert_eq!(nomes(&lancadores), ["OLÁ.app"]);
    assert_eq!(nome_mostrado(&lancadores.join("OLÁ.app")), "OLÁ");
}

/// O conteúdo de um Lançador é trocado em duas renomeações. Quem para entre elas deixa o app vazio, e o macOS
/// não o mostra mais.
#[test]
fn a_troca_do_lancador_que_parou_no_meio_termina_no_proximo_comando() {
    let (c, lancadores) = com_lancadores();
    c.instalar(PACOTE).unwrap();
    let app = lancadores.join("Olá.app");
    let montagem = lancadores.join(".lancador-1.app");
    let copiar = |de: &Path, para: &Path| {
        let cp = Command::new("/bin/cp").arg("-R").args([de, para]).status();
        assert!(cp.unwrap().success());
    };
    let parar_no_meio = || {
        fs::create_dir(&montagem).unwrap();
        fs::rename(app.join("Contents"), montagem.join("anterior")).unwrap();
        copiar(&montagem.join("anterior"), &montagem.join("Contents"));
        fs::write(montagem.join("Contents/novo"), "").unwrap();
    };
    let inteiro = || {
        assert_eq!(nomes(&lancadores), ["Olá.app"]);
        assert!(app.join("Contents/novo").exists(), "é o novo");
    };
    parar_no_meio();
    assert_eq!(c.instalador.lancador(PACOTE), Ok(app.clone()));
    inteiro();
    parar_no_meio();
    let aberto = c.instalador.executar(PACOTE, Path::new("/nao/existe"), &[]);
    assert!(aberto.unwrap().success());
    inteiro();
    parar_no_meio();
    c.instalador
        .apontar_lancadores(Path::new("/outro"))
        .unwrap();
    inteiro();

    // Antes da primeira renomeação e depois da segunda, o Lançador está inteiro e o resto só sobra.
    fs::create_dir(&montagem).unwrap();
    copiar(&app.join("Contents"), &montagem.join("Contents"));
    fs::remove_file(montagem.join("Contents/novo")).unwrap();
    c.instalador.apontar_lancadores(Path::new("/r")).unwrap();
    inteiro();
    fs::create_dir(&montagem).unwrap();
    copiar(&app.join("Contents"), &montagem.join("anterior"));
    c.instalador.apontar_lancadores(Path::new("/s")).unwrap();
    inteiro();

    parar_no_meio();
    c.instalador.remover(PACOTE).unwrap();
    assert_eq!(nomes(&lancadores), Vec::<String>::new());
}

/// Um app do Mac com os nomes que o `Info.plist` dele diz.
fn app_do_mac(app: &Path, nomes: &[(&str, &str)]) {
    fs::create_dir_all(app.join("Contents")).unwrap();
    let nomes: String = nomes
        .iter()
        .map(|(chave, nome)| format!("<key>{chave}</key><string>{nome}</string>"))
        .collect();
    let lista = format!("<plist version=\"1.0\"><dict>{nomes}</dict></plist>");
    fs::write(app.join("Contents/Info.plist"), lista).unwrap();
}

#[test]
fn app_do_mac_e_achado_em_subpasta_e_pelo_nome_exibido() {
    let (c, lancadores) = com_lancadores();
    let vizinha = c.pasta.join("Aplicativos");
    let com_o_nome = |app: &str, nomes: &[(&str, &str)]| {
        let app = vizinha.join(app);
        app_do_mac(&app, nomes);
        c.instalar(PACOTE).unwrap();
        let lancador = self::nomes(&lancadores);
        c.instalador.remover(PACOTE).unwrap();
        fs::remove_dir_all(app).unwrap();
        lancador
    };
    let com_android = ["Olá (Android).app"];
    assert_eq!(com_o_nome("Utilitários/Olá.app", &[]), com_android);
    let exibido = [("CFBundleDisplayName", "OLA")];
    assert_eq!(com_o_nome("Outro.app", &exibido), com_android);
    assert_eq!(
        com_o_nome("Outro.app", &[("CFBundleName", "Olá")]),
        com_android
    );
    // O que está dentro de outro app não aparece para o usuário.
    let dentro = com_o_nome("Outro.app/Contents/Library/Olá.app", &[]);
    assert_eq!(dentro, ["Olá.app"]);
}

#[test]
fn app_do_sistema_com_o_mesmo_nome() {
    let (mut c, lancadores) = com_lancadores();
    c.instalador = Instalador::novo(c.pasta.join("Instalacoes")).com_lancadores(Lancadores {
        pasta: lancadores.clone(),
        vizinhas: vec!["/System/Applications".into()],
        runtime: c.pasta.join("runtime"),
    });
    for (pacote, rotulo) in [("a.b", "Terminal"), ("a.c", "Mail")] {
        let apk = apk_com_rotulo(pacote, 1, &MINHA, rotulo);
        c.instalador.instalar(&c.arquivo("a.apk", &apk)).unwrap();
    }
    let esperado = ["Mail (Android).app", "Terminal (Android).app"];
    assert_eq!(nomes(&lancadores), esperado);
}

#[test]
fn caractere_invisivel_no_rotulo_nao_disfarca_o_nome() {
    let (c, lancadores) = com_lancadores();
    app_do_mac(&c.pasta.join("Aplicativos/Orca.app"), &[]);
    for rotulo in [
        "Or\u{200b}ca",
        "\u{202e}Orca",
        "Orca\u{feff}\u{ad}",
        "\u{2003}Orca\u{a0}",
        "Orca\u{fe0f}\u{e0041}",
    ] {
        let apk = c.arquivo("a.apk", &apk_com_rotulo(PACOTE, 1, &MINHA, rotulo));
        c.instalador.instalar(&apk).unwrap();
        assert_eq!(nomes(&lancadores), ["Orca (Android).app"], "{rotulo:?}");
        let app = lancadores.join("Orca (Android).app");
        assert_eq!(nome_mostrado(&app), "Orca (Android)");
        c.instalador.remover(PACOTE).unwrap();
    }
}

#[test]
fn lancador_que_o_usuario_renomeou_ou_mudou_de_pasta_continua_um_so() {
    let (c, lancadores) = com_lancadores();
    let vizinha = c.pasta.canonicalize().unwrap().join("Aplicativos");
    fs::create_dir(&vizinha).unwrap();
    c.instalar(PACOTE).unwrap();
    let antes = no_disco(&lancadores.join("Olá.app"));
    fs::rename(lancadores.join("Olá.app"), lancadores.join("Meu.app")).unwrap();
    for versao in [8, 9] {
        c.atualizar(versao, &MINHA).unwrap();
        assert_eq!(nomes(&lancadores), ["Meu.app"]);
        assert_eq!(no_disco(&lancadores.join("Meu.app")), antes);
    }

    let mudado = vizinha.join("Olá.app");
    fs::rename(lancadores.join("Meu.app"), &mudado).unwrap();
    let (_, novo) = c.atualizar(10, &MINHA).unwrap();
    assert_eq!(nomes(&lancadores), Vec::<String>::new());
    assert_eq!(novo.lancador.as_deref(), mudado.to_str());
    assert_eq!(no_disco(&mudado), antes);

    fs::rename(&mudado, vizinha.join("Meu.app")).unwrap();
    c.instalador.remover(PACOTE).unwrap();
    assert_eq!(nomes(&vizinha), Vec::<String>::new());
}

#[test]
fn lancador_repetido_da_mesma_instalacao_sai_na_atualizacao() {
    let (c, lancadores) = com_lancadores();
    c.instalar(PACOTE).unwrap();
    let copia = Command::new("/bin/cp")
        .arg("-R")
        .args([lancadores.join("Olá.app"), lancadores.join("Meu.app")])
        .status();
    assert!(copia.unwrap().success());
    c.atualizar(8, &MINHA).unwrap();
    assert_eq!(nomes(&lancadores), ["Olá.app"]);
}

/// Outro Runtime de teste, com outro programa de Lançador.
fn outro_runtime(c: &Cenario) -> PathBuf {
    let outro = c.pasta.join("outro-runtime");
    fs::create_dir_all(outro.join("system/bin")).unwrap();
    fs::copy(c.pasta.join("runtime/executar"), outro.join("executar")).unwrap();
    let feito = Command::new("/usr/bin/lipo")
        .args(["/usr/bin/false", "-thin", "arm64e", "-output"])
        .arg(outro.join("system/bin/lancador"))
        .status();
    assert!(feito.unwrap().success());
    outro
}

fn abertura(app: &Path) -> String {
    fs::read_to_string(app.join("Contents/Resources/abertura.plist")).unwrap()
}

#[test]
fn apontar_os_lancadores_para_outro_runtime_nao_muda_quem_eles_sao() {
    let (c, lancadores) = com_lancadores();
    c.instalar(PACOTE).unwrap();
    c.instalar("a.b").unwrap();
    let app = lancadores.join("Olá.app");
    let (antes, texto) = (identidade(&app), abertura(&app));
    let atual = c.pasta.join("APK Runtime & cia/atual");
    assert_eq!(c.instalador.apontar_lancadores(&atual), Ok(2));
    assert_eq!(c.instalador.apontar_lancadores(&atual), Ok(0));
    let runtime = c.pasta.join("runtime");
    let trocado = texto.replace(
        &format!("<string>{}</string>", runtime.display()),
        &format!(
            "<string>{}</string>",
            atual.display().to_string().replace('&', "&amp;")
        ),
    );
    assert_ne!(trocado, texto);
    assert_eq!(abertura(&app), trocado);
    assert_eq!(identidade(&app), antes);
    assert_eq!(nomes(&app.join("Contents/Resources")).len(), 3);
}

#[test]
fn um_lancador_que_nao_muda_nao_segura_os_outros() {
    let (c, lancadores) = com_lancadores();
    for (pacote, rotulo) in [("a.a", "Um"), ("a.b", "Dois")] {
        let apk = c.arquivo("a.apk", &apk_com_rotulo(pacote, 1, &MINHA, rotulo));
        c.instalador.instalar(&apk).unwrap();
    }
    let preso = lancadores.join("Um.app/Contents/Resources");
    somente_leitura(&preso, true);
    let novo = outro_runtime(&c);
    let erro = c.instalador.apontar_lancadores(&novo).unwrap_err();
    somente_leitura(&preso, false);
    assert!(erro.contains("Um.app"), "{erro}");
    assert!(abertura(&lancadores.join("Dois.app")).contains(novo.to_str().unwrap()));
    assert_eq!(c.instalador.apontar_lancadores(&novo), Ok(1));
}

#[test]
fn com_chaves_no_cofre_o_lancador_refeito_continua_o_mesmo_para_o_keychain() {
    let (mut c, lancadores) = com_lancadores();
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    let app = lancadores.join("Olá.app");
    let do_primeiro = identidade(&app);
    let runtime = outro_runtime(&c);
    c.instalador = Instalador::novo(c.pasta.join("Instalacoes")).com_lancadores(Lancadores {
        pasta: lancadores.clone(),
        vizinhas: Vec::new(),
        runtime: runtime.clone(),
    });
    let com_chaves = pasta.join("cofre/chaves.json");
    fs::create_dir_all(com_chaves.parent().unwrap()).unwrap();
    fs::write(&com_chaves, "{}").unwrap();
    c.atualizar(8, &MINHA).unwrap();
    assert_eq!(identidade(&app), do_primeiro);
    assert!(abertura(&app).contains(&runtime.display().to_string()));
    let conferida = Command::new("/usr/bin/codesign")
        .arg("--verify")
        .arg(app.join("Contents/MacOS/lancador"))
        .output();
    let erros = String::from_utf8(conferida.unwrap().stderr).unwrap();
    assert!(!erros.contains("invalid signature"), "{erros}");

    // Sem chave a perder, ele fica com o programa do Runtime novo.
    fs::remove_file(&com_chaves).unwrap();
    c.atualizar(9, &MINHA).unwrap();
    assert_ne!(identidade(&app), do_primeiro);
}

#[test]
fn lancador_de_outro_app_android_nao_conta_como_app_do_mac() {
    let (c, lancadores) = com_lancadores();
    c.instalar("a.b").unwrap();
    let vizinha = c.pasta.join("Aplicativos");
    fs::create_dir(&vizinha).unwrap();
    fs::rename(lancadores.join("Olá.app"), vizinha.join("Olá.app")).unwrap();
    c.instalar("a.c").unwrap();
    assert_eq!(nomes(&lancadores), ["Olá.app"]);
}

#[test]
fn remover_acha_o_lancador_que_mudou_de_nome() {
    let (c, lancadores) = com_lancadores();
    c.instalar(PACOTE).unwrap();
    fs::rename(lancadores.join("Olá.app"), lancadores.join("Meu.app")).unwrap();
    c.instalador.remover(PACOTE).unwrap();
    assert_eq!(nomes(&lancadores), Vec::<String>::new());
}

#[test]
fn lancador_que_nao_fica_pronto_diz_por_que_e_deixa_o_app_instalado() {
    let (c, lancadores) = com_lancadores();
    fs::write(&lancadores, "").unwrap();
    let app = c.arquivo("app.apk", &apk(PACOTE));
    let instalado = c.instalador.instalar(&app).unwrap();
    assert_eq!(instalado.feito.0.app.pacote, PACOTE);
    let ressalva = instalado.ressalva.unwrap();
    assert!(
        ressalva.contains("o Lançador dele") && ressalva.contains("Lancadores: "),
        "{ressalva}"
    );
    assert_eq!(c.na_raiz(), [PACOTE]);
    assert_eq!(c.instalador.listar().unwrap()[0].lancador, None);
}

#[test]
fn sem_o_icone_o_lancador_fica_com_o_que_tinha_e_a_pessoa_sabe() {
    let (c, lancadores) = com_lancadores();
    let executar = c.pasta.join("runtime/executar");
    let que_desenha = fs::read(&executar).unwrap();
    let quebrado = "#!/bin/bash\necho 'java.lang.Error: sem ícone' >&2\nexit 3\n";
    fs::write(&executar, quebrado).unwrap();
    let icone = || c.instalador.instalados().unwrap().remove(0).icone;
    let app = c.arquivo("app.apk", &apk(PACOTE));
    let ressalva = c.instalador.instalar(&app).unwrap().ressalva.unwrap();
    assert!(
        ressalva.contains("o ícone dele não foi desenhado") && ressalva.contains("sem ícone"),
        "{ressalva}"
    );
    assert_eq!(nomes(&lancadores), ["Olá.app"]);
    assert!(assinatura(&lancadores.join("Olá.app")).contains("Identifier="));
    assert_eq!(icone(), None);
    fs::write(&executar, que_desenha).unwrap();
    c.atualizar(8, &MINHA).unwrap();
    assert_eq!(icone().as_deref(), Some(&b"png 128"[..]));
    fs::write(&executar, quebrado).unwrap();
    let nove = c.arquivo("9.apk", &apk_de(PACOTE, 9, &MINHA));
    let trocado = c.instalador.atualizar(PACOTE, &nove).unwrap();
    assert!(trocado.ressalva.is_some());
    assert_eq!(icone().as_deref(), Some(&b"png 128"[..]));
}

/// O ícone é um desenho de quem fez o APK, e pode não terminar.
#[test]
fn quem_desiste_do_exame_nao_espera_o_arquivo_inteiro() {
    let c = Cenario::novo();
    // Lido até o fim, ele diria outra coisa: não é um APK.
    let arquivo = c.arquivo("a.apk", b"PK\x03\x04 e mais nada");
    let desistiu = Cancelamento::default();
    desistiu.cancelar();
    let erro = c.instalador.examinar(&arquivo, &desistiu).err().unwrap();
    assert_eq!(erro, "cancelado");
}

#[test]
fn icone_que_nao_termina_nao_prende_os_outros_e_sai_quando_a_pessoa_desiste() {
    let (c, _) = com_lancadores();
    c.instalar("a.b").unwrap();
    let marca = c.pasta.join("desenhando");
    let sem_fim = format!(
        "#!/bin/bash\necho $$ >>'{}'\nwhile :; do /bin/sleep 0.1; done\n",
        marca.display()
    );
    fs::write(c.pasta.join("runtime/executar"), sem_fim).unwrap();
    let app = c.arquivo("app.apk", &apk(PACOTE));
    let exame = c
        .instalador
        .examinar(&app, &Cancelamento::default())
        .unwrap();
    type Desenho<'a> = &'a (dyn Fn(&Cancelamento) -> Resultado<()> + Sync);
    let desenhos: [Desenho; 2] = [
        &|desistir| c.instalador.icone(&exame, 256, desistir).map(|_| ()),
        &|desistir| {
            c.instalador
                .instalar_examinado(&exame, desistir)
                .map(|_| ())
        },
    ];
    for desenho in desenhos {
        let desistir = Cancelamento::default();
        std::thread::scope(|escopo| {
            let desenhando = escopo.spawn(|| desenho(&desistir));
            while !marca.exists() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(!c.instalador.ocupado(), "a raiz está livre");
            desistir.cancelar();
            let inicio = std::time::Instant::now();
            let erro = desenhando.join().unwrap().unwrap_err();
            assert!(erro.starts_with("cancelado"), "{erro}");
            assert!(inicio.elapsed() < std::time::Duration::from_secs(2));
        });
        let processo = fs::read_to_string(&marca).unwrap();
        let ps = Command::new("/bin/ps")
            .args(["-p", processo.trim()])
            .output();
        assert!(!ps.unwrap().status.success(), "o desenho ainda roda");
        fs::remove_file(&marca).unwrap();
    }
    assert_eq!(c.na_raiz(), ["a.b"]);
    c.instalador.remover("a.b").unwrap();
}

#[test]
fn a_mesma_versao_de_novo_so_guarda_a_que_sai_se_ela_e_outra() {
    let c = Cenario::novo();
    c.instalar(PACOTE).unwrap();
    let em_uso = c.instalador.listar().unwrap().remove(0);
    c.atualizar(7, &MINHA).unwrap();
    assert!(c.instalador.anterior(PACOTE).is_err(), "é o mesmo arquivo");
    let outro = apk_com_rotulo(PACOTE, 7, &MINHA, "Outro");
    let outro = c.arquivo("outro.apk", &outro);
    let (_, novo) = sem_ressalva(c.instalador.atualizar(PACOTE, &outro)).unwrap();
    assert_eq!(novo.codigo_da_versao, em_uso.codigo_da_versao);
    assert_eq!(c.instalador.anterior(PACOTE).unwrap().rotulo, em_uso.rotulo);
}

/// A troca do APK já vale quando o Lançador falha: dizer que não atualizou levaria a pessoa a tentar de
/// novo, e a segunda vez não pode custar a versão guardada para voltar.
#[test]
fn com_o_apk_trocado_e_o_lancador_nao_a_volta_continua_no_lugar() {
    let (c, lancadores) = com_lancadores();
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    let programa = c.pasta.join("runtime/system/bin/lancador");
    let guardado = c.pasta.join("lancador");
    let anterior = || Apk::ler(&fs::read(pasta.join(APK_ANTERIOR)).unwrap()).unwrap();
    fs::rename(&programa, &guardado).unwrap();

    let oito = c.arquivo("8.apk", &apk_de(PACOTE, 8, &MINHA));
    let trocado = c.instalador.atualizar(PACOTE, &oito).unwrap();
    assert!(trocado.ressalva.unwrap().contains("o Lançador dele"));
    let (sete, em_uso) = trocado.feito;
    assert_eq!(
        c.instalador.listar().unwrap()[0].codigo_da_versao,
        em_uso.codigo_da_versao
    );
    assert_eq!(anterior().codigo_da_versao, sete.codigo_da_versao);

    // O mesmo APK, para refazer o Lançador.
    fs::rename(&guardado, &programa).unwrap();
    fs::remove_dir_all(lancadores.join("Olá.app")).unwrap();
    sem_ressalva(c.instalador.atualizar(PACOTE, &oito)).unwrap();
    assert_eq!(nomes(&lancadores), ["Olá.app"]);
    assert_eq!(anterior().codigo_da_versao, sete.codigo_da_versao);

    fs::rename(&programa, &guardado).unwrap();
    let voltou = c
        .instalador
        .voltar(PACOTE, &Cancelamento::default())
        .unwrap();
    assert!(voltou.ressalva.is_some());
    assert_eq!(voltou.feito.1.codigo_da_versao, sete.codigo_da_versao);
}

#[test]
fn lancador_interrompido_no_meio_ainda_e_achado_pela_remocao() {
    let (c, lancadores) = com_lancadores();
    fs::remove_file(c.pasta.join("runtime/system/bin/lancador")).unwrap();
    let ressalva = c.instalar(PACOTE).unwrap_err();
    assert!(ressalva.contains("system/bin/lancador"), "{ressalva}");
    let caminho = lancadores.join("Olá.app");
    let anotado = c.instalador.listar().unwrap().remove(0).lancador;
    assert_eq!(anotado.as_deref(), caminho.to_str());
    assert_eq!(nomes(&lancadores), Vec::<String>::new());
    c.instalador.remover(PACOTE).unwrap();
    assert_eq!(c.na_raiz(), Vec::<String>::new());
}

#[test]
fn remover_apaga_as_credenciais_do_app_e_so_as_dele() {
    let mut c = Cenario::novo();
    let chaveiro = c.pasta.join("teste.keychain-db");
    let security = |argumentos: &[&str]| {
        let mut comando = Command::new("/usr/bin/security");
        let saida = comando.args(argumentos).arg(&chaveiro).output().unwrap();
        saida.status.success()
    };
    assert!(security(&["create-keychain", "-p", "teste"]));
    // O padrão tranca quando o Mac dorme, e com ele trancado o security pede a senha na tela.
    assert!(security(&["set-keychain-settings"]));
    c.instalador = Instalador::novo(c.pasta.join("Instalacoes"))
        .com_chaveiro(Chaveiro::Arquivo(chaveiro.clone()));
    let do_app = "apkruntime.app.br.com.exemplo";
    let de_outro = "apkruntime.app.br.com.exemplo.outro";
    for (servico, conta) in [(do_app, "1"), (do_app, "2"), (de_outro, "1")] {
        let item = ["-s", servico, "-a", conta, "-w", "valor"];
        assert!(security(&[&["add-generic-password"], &item[..]].concat()));
    }
    c.instalar(PACOTE).unwrap();
    c.instalador.remover(PACOTE).unwrap();
    let existe = |servico| security(&["find-generic-password", "-s", servico]);
    assert!(!existe(do_app) && existe(de_outro));
    c.instalar(PACOTE).unwrap();
    c.instalador.remover(PACOTE).unwrap();
    assert!(security(&["delete-keychain"]));
}

/// O app que não saiu continua instalado, e sem o Lançador não haveria como abri-lo.
#[test]
fn com_as_credenciais_presas_a_remocao_nao_leva_o_lancador() {
    let (mut c, lancadores) = com_lancadores();
    let pasta = c.pasta.join("chaveiro");
    fs::create_dir(&pasta).unwrap();
    let chaveiro = pasta.join("teste.keychain-db");
    let security = |argumentos: &[&str]| {
        let mut comando = Command::new("/usr/bin/security");
        let saida = comando.args(argumentos).arg(&chaveiro).output().unwrap();
        assert!(saida.status.success());
    };
    security(&["create-keychain", "-p", "teste"]);
    security(&["set-keychain-settings"]);
    let item = "add-generic-password -s apkruntime.app.br.com.exemplo -a 1 -w valor";
    security(&item.split(' ').collect::<Vec<_>>());
    c.instalador.chaveiro = Some(Chaveiro::Arquivo(chaveiro.clone()));
    c.instalar(PACOTE).unwrap();
    // O chaveiro que não se escreve.
    somente_leitura(&chaveiro, true);
    somente_leitura(&pasta, true);
    let erro = c.instalador.remover(PACOTE).unwrap_err();
    somente_leitura(&pasta, false);
    somente_leitura(&chaveiro, false);
    assert!(erro.contains("no Keychain não foram apagadas"), "{erro}");
    assert_eq!(
        (c.na_raiz(), nomes(&lancadores)),
        (vec![PACOTE.into()], vec!["Olá.app".into()])
    );
    sem_ressalva(c.instalador.remover(PACOTE)).unwrap();
    assert_eq!(nomes(&lancadores), Vec::<String>::new());
    security(&["delete-keychain"]);
}

/// A caixa Bloqueado do Finder põe esta marca na pasta do app.
fn bloquear(app: &Path, sim: bool) {
    let marca = if sim { "uchg" } else { "nouchg" };
    let feito = Command::new("/usr/bin/chflags")
        .arg(marca)
        .arg(app)
        .status();
    assert!(feito.unwrap().success());
}

#[test]
fn com_o_lancador_bloqueado_a_remocao_nao_muda_nada_e_diz_o_que_fazer() {
    let (mut c, lancadores) = com_lancadores();
    let chaveiro = c.pasta.join("teste.keychain-db");
    let security = |argumentos: &[&str]| {
        let mut comando = Command::new("/usr/bin/security");
        let saida = comando.args(argumentos).arg(&chaveiro).output().unwrap();
        saida.status.success()
    };
    assert!(security(&["create-keychain", "-p", "teste"]));
    assert!(security(&["set-keychain-settings"]));
    let item = "add-generic-password -s apkruntime.app.br.com.exemplo -a 1 -w valor";
    assert!(security(&item.split(' ').collect::<Vec<_>>()));
    let tem_senha = || {
        security(&[
            "find-generic-password",
            "-s",
            "apkruntime.app.br.com.exemplo",
        ])
    };
    c.instalador.chaveiro = Some(Chaveiro::Arquivo(chaveiro.clone()));
    let (_, pasta) = c.instalar(PACOTE).unwrap();
    let app = lancadores.join("Olá.app");
    let antes = retrato(&app);
    for bloqueada in [&app, &pasta] {
        bloquear(bloqueada, true);
        let recusa = c.instalador.remover(PACOTE);
        bloquear(bloqueada, false);
        let erro = recusa.unwrap_err();
        assert!(erro.contains("Operation not permitted"), "{erro}");
        assert_eq!(
            erro.contains("desmarque Bloqueado"),
            bloqueada == &app,
            "{erro}"
        );
        assert!(tem_senha());
        assert_eq!(retrato(&app), antes);
        assert_eq!(c.na_raiz(), [PACOTE]);
    }
    // O que está bloqueado dentro dele sai com ele.
    bloquear(&app.join("Contents/Info.plist"), true);
    sem_ressalva(c.instalador.remover(PACOTE)).unwrap();
    assert_eq!((tem_senha(), nomes(&lancadores)), (false, vec![]));
    assert!(security(&["delete-keychain"]));
}

#[test]
fn com_o_lancador_bloqueado_o_nome_novo_fica_para_depois_e_ele_continua_inteiro() {
    let (c, lancadores) = com_lancadores();
    c.instalar(PACOTE).unwrap();
    let app = lancadores.join("Olá.app");
    let antes = retrato(&app);
    bloquear(&app, true);
    let novo = c.arquivo("novo.apk", &apk_com_rotulo(PACOTE, 8, &MINHA, "Outro"));
    let ressalva = c.instalador.atualizar(PACOTE, &novo).unwrap().ressalva;
    let ressalva = ressalva.unwrap();
    assert!(ressalva.contains("desmarque Bloqueado"), "{ressalva}");
    assert_eq!(
        (retrato(&app), nomes(&lancadores)),
        (antes, vec!["Olá.app".into()])
    );
    assert_eq!(c.instalador.lancador(PACOTE), Ok(app.clone()));
    let registrado = c.instalador.listar().unwrap().remove(0).lancador;
    assert_eq!(registrado.as_deref(), app.to_str());
    bloquear(&app, false);
    sem_ressalva(c.instalador.atualizar(PACOTE, &novo)).unwrap();
    assert_eq!(nomes(&lancadores), ["Outro.app"]);
}

#[test]
fn link_deixado_na_instalacao_nao_leva_o_instalador_para_fora() {
    let c = Cenario::novo();
    let pasta = com_dados(&c);
    let alheia = c.pasta.join("alheia");
    fs::create_dir(&alheia).unwrap();
    fs::write(alheia.join("arquivo"), "do usuário").unwrap();
    let ligar = |alvo: &Path, nome: &str| {
        let ln = Command::new("/bin/ln")
            .args(["-sfn"])
            .arg(alvo)
            .arg(pasta.join(nome))
            .status();
        assert!(ln.unwrap().success());
    };
    c.atualizar(8, &MINHA).unwrap();
    fs::remove_file(pasta.join("anterior.apk")).unwrap();
    ligar(&alheia.join("arquivo"), "anterior.apk");
    for erro in [
        c.atualizar(9, &MINHA).unwrap_err(),
        c.instalador
            .voltar(PACOTE, &Cancelamento::default())
            .unwrap_err(),
    ] {
        assert!(erro.contains("anterior.apk: é um link simbólico"), "{erro}");
    }
    fs::remove_file(pasta.join("anterior.apk")).unwrap();
    fs::remove_dir_all(pasta.join("dados")).unwrap();
    ligar(&alheia, "dados");
    // A remoção apaga o link, e não o que está do outro lado.
    c.instalador.remover(PACOTE).unwrap();
    assert_eq!(c.na_raiz(), Vec::<String>::new());
    assert_eq!(
        fs::read(alheia.join("arquivo")).unwrap(),
        "do usuário".as_bytes()
    );
}

/// O rótulo é de quem fez o APK. Um que comece como a opção de um programa, ou que seja um script, é só um
/// nome.
#[test]
fn rotulo_que_parece_opcao_ou_script_e_so_um_nome() {
    let (c, lancadores) = com_lancadores();
    app_do_mac(&c.pasta.join("Aplicativos/Outro.app"), &[]);
    let marca = c.pasta.join("rodou");
    let script = format!(
        "ObjC.import('Foundation');$.NSFileManager.defaultManager.createFileAtPathContentsAttributes('{}',$(),$())",
        marca.display()
    );
    for (versao, rotulo) in [
        format!("-e{script};function run(a){{return 'false\\nfalse\\nfalse'}}//"),
        script,
        "-".into(),
        "--".into(),
        "-l".into(),
        "$(touch rodou)`touch rodou`".into(),
    ]
    .iter()
    .enumerate()
    {
        let apk = apk_com_rotulo(PACOTE, versao as u32 + 1, &MINHA, rotulo);
        let apk = c.arquivo("a.apk", &apk);
        if versao == 0 {
            c.instalador.instalar(&apk).unwrap();
        } else {
            c.instalador.atualizar(PACOTE, &apk).unwrap();
        }
        assert!(!marca.exists(), "{rotulo}");
        let [arquivo] = &nomes(&lancadores)[..] else {
            panic!("{rotulo}: {:?}", nomes(&lancadores));
        };
        let nome = nome_mostrado(&lancadores.join(arquivo));
        assert!(
            !nome.is_empty() && rotulo.starts_with(nome.trim_end_matches('…')),
            "{nome}"
        );
    }
}
