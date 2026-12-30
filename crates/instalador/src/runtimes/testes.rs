// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Um cenário de cada vez: o processo que um teste abre nasce, por um instante, com os arquivos de todos
/// os outros, e uma trava já solta continuaria presa por ele.
static VEZ: Mutex<()> = Mutex::new(());

pub(crate) struct Cenario {
    pub(crate) pasta: PathBuf,
    pub(crate) runtimes: Runtimes,
    _vez: MutexGuard<'static, ()>,
}

impl Drop for Cenario {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.pasta);
    }
}

impl Cenario {
    pub(crate) fn novo() -> Cenario {
        let vez = VEZ.lock().unwrap_or_else(PoisonError::into_inner);
        static QUANTOS: AtomicU32 = AtomicU32::new(0);
        let pasta = std::env::temp_dir().join(format!(
            "runtimes-{}-{}",
            std::process::id(),
            QUANTOS.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&pasta).unwrap();
        let runtimes = Runtimes::novo(pasta.join("APK Runtime/Runtime"));
        Cenario {
            pasta,
            runtimes,
            _vez: vez,
        }
    }

    /// Um pacote com um arquivo no lugar de cada item essencial e o conteúdo dado num deles.
    pub(crate) fn pacote(&self, commit: &str, conteudo: &str) -> PathBuf {
        let pacote = self.pasta.join("pacote");
        let _ = fs::remove_dir_all(&pacote);
        for item in [
            "system/lib64/libhost.dylib",
            "system/lib64/libprocesso-do-app.dylib",
            "system/lib64/libart.dylib",
            "system/lib64/libjanela.dylib",
            "system/bin/lancador",
            "system/framework/framework.jar",
            "system/framework/servicos.jar",
            "apex/com.android.art/javalib/core-oj.jar",
        ] {
            let arquivo = pacote.join(item);
            fs::create_dir_all(arquivo.parent().unwrap()).unwrap();
            fs::write(arquivo, conteudo).unwrap();
        }
        fs::write(pacote.join("commit"), format!("{commit}\n")).unwrap();
        let programa = File::open(pacote.join(PROGRAMA)).unwrap();
        host::permissoes::permitir(&programa, true).unwrap();
        pacote
    }

    /// O mesmo, com este roteiro no lugar do programa que prepara o código. Só quem trata do preparo o usa: o
    /// macOS confere cada programa novo que roda, e isso leva mais que o resto da instalação.
    fn pacote_que_prepara(&self, commit: &str, conteudo: &str, roteiro: &str) -> PathBuf {
        let pacote = self.pacote(commit, conteudo);
        let preparador = pacote.join(PREPARADOR);
        fs::write(&preparador, format!("#!/bin/sh\n{roteiro}\n")).unwrap();
        let preparador = File::open(preparador).unwrap();
        host::permissoes::permitir(&preparador, true).unwrap();
        pacote
    }

    /// Volta à guardada. Diz a que saiu e a que entrou.
    pub(crate) fn voltar(&self) -> Resultado<(String, String)> {
        let guardada = self.runtimes.guardada().ok_or("sem guardada")?;
        let saiu = self.runtimes.voltar(&guardada)?;
        Ok((saiu.ok_or("já em vigor")?.feito, guardada))
    }

    fn instalar(&self, commit: &str, conteudo: &str) -> String {
        let pacote = self.pacote(commit, conteudo);
        self.runtimes.instalar(&pacote).unwrap().feito.0
    }

    pub(crate) fn em_vigor(&self) -> String {
        let atual = self.runtimes.em_vigor().unwrap();
        fs::read_to_string(atual.join("system/lib64/libhost.dylib")).unwrap()
    }

    pub(crate) fn papeis(&self) -> Vec<(String, Papel)> {
        let versoes = self.runtimes.listar().unwrap();
        versoes.into_iter().map(|v| (v.nome, v.papel)).collect()
    }
}

/// O arquivo do pacote de mentira com a marca de executável.
const PROGRAMA: &str = "system/bin/lancador";
pub(crate) const COMMIT_A: &str = "aaaaaaaaaaaa1111111111111111111111111111";
pub(crate) const COMMIT_B: &str = "bbbbbbbbbbbb2222222222222222222222222222";

#[test]
fn a_versao_sai_do_commit_e_do_conteudo() {
    let c = Cenario::novo();
    let versao = |commit: &str, conteudo: &str| versao_do(&c.pacote(commit, conteudo));
    let a = versao(COMMIT_A, "1").unwrap();
    assert!(a.starts_with("aaaaaaaaaaaa-") && a.len() == 25, "{a}");
    assert_eq!(versao(COMMIT_A, "1"), Ok(a.clone()));
    assert_ne!(versao(COMMIT_A, "2").unwrap(), a);
    assert_ne!(versao(COMMIT_B, "1").unwrap(), a);
    let modificado = versao(&format!("{COMMIT_A}-modificado"), "1").unwrap();
    assert!(
        modificado.starts_with("aaaaaaaaaaaa-modificado-"),
        "{modificado}"
    );
    for errado in ["", "curto", "../../../../fora", "AAAAAAAAAAAA"] {
        assert!(versao(errado, "1").is_err(), "{errado:?}");
    }
    let pacote = c.pacote(COMMIT_A, "1");
    fs::rename(pacote.join("system/bin/lancador"), pacote.join("lancador")).unwrap();
    assert_ne!(versao_do(&pacote).unwrap(), a, "o lugar do arquivo conta");
}

#[test]
fn instalar_atualiza_o_caminho_que_nao_muda_e_guarda_a_anterior() {
    let c = Cenario::novo();
    assert_eq!(c.runtimes.em_vigor(), None);
    let a = c.instalar(COMMIT_A, "1");
    let caminho = c.runtimes.em_vigor().unwrap();
    assert_eq!(c.em_vigor(), "1");
    let pacote = c.pacote(COMMIT_B, "2");
    let (b, saiu) = c.runtimes.instalar(&pacote).unwrap().feito;
    assert_eq!(saiu.as_ref(), Some(&a));
    assert_eq!(c.runtimes.em_vigor(), Some(caminho));
    assert_eq!(c.em_vigor(), "2");
    fs::remove_dir_all(&pacote).unwrap();
    assert_eq!(c.em_vigor(), "2", "não depende do pacote");
    let esperado = [(b.clone(), Papel::EmVigor), (a.clone(), Papel::Anterior)];
    assert_eq!(c.papeis(), esperado);

    assert_eq!(c.voltar(), Ok((b.clone(), a.clone())));
    assert_eq!(c.em_vigor(), "1");
    assert_eq!(c.voltar(), Ok((a, b)));
    assert_eq!(c.em_vigor(), "2");
}

#[test]
fn instalar_de_novo_a_que_esta_em_vigor_nao_muda_nada() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let b = c.instalar(COMMIT_B, "2");
    let pacote = c.pacote(COMMIT_B, "2");
    let de_novo = c.runtimes.instalar(&pacote).unwrap();
    assert_eq!((de_novo.feito, de_novo.ressalva), ((b.clone(), None), None));
    assert_eq!(c.papeis(), [(b, Papel::EmVigor), (a, Papel::Anterior)]);
}

/// A estragada sai do disco assim que nenhum app a usa, e a boa continua a ser a que `voltar` põe em vigor.
#[test]
fn uma_versao_estragada_nunca_fica_guardada() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let b = c.instalar(COMMIT_B, "2");
    let estragar = |nome: &str| {
        let arquivo = c.runtimes.pasta.join(nome).join("system/bin/lancador");
        fs::write(arquivo, "").unwrap();
    };
    estragar(&b);
    let app = instalacao::runtime::usar(&c.runtimes.pasta.join(&b)).unwrap();
    let d = c.instalar(COMMIT_B, "3");
    let mut esperado = vec![
        (d.clone(), Papel::EmVigor),
        (a.clone(), Papel::Anterior),
        (b, Papel::DeSaida),
    ];
    assert_eq!(c.papeis(), esperado);
    drop(app);
    c.instalar(COMMIT_B, "3");
    esperado.pop();
    assert_eq!(c.papeis(), esperado);

    // Quem volta de uma estragada também não a guarda.
    estragar(&d);
    c.voltar().unwrap();
    assert_eq!(c.papeis(), [(a, Papel::EmVigor)]);
    assert!(c.voltar().is_err());
}

/// Quem usa a versão pode ser a janela. Ela mesma sabe que não é, porque solta a versão para olhar.
#[test]
fn a_versao_em_uso_diz_quem_pode_a_estar_usando() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let em_vigor = c.runtimes.pasta.join(&a);
    let janela = Runtimes::novo(c.runtimes.pasta.clone());
    janela.prender().unwrap();
    let do_terminal = c.runtimes.conferir_que_da_para_consertar().unwrap_err();
    assert!(
        do_terminal.contains("pela janela do APK Runtime")
            && do_terminal.contains("feche os apps e a janela"),
        "{do_terminal}"
    );
    janela.conferir_que_da_para_consertar().unwrap();
    let app = usar(&em_vigor).unwrap();
    let da_janela = janela.conferir_que_da_para_consertar().unwrap_err();
    assert!(
        da_janela.contains("por um app aberto; feche os apps e tente"),
        "{da_janela}"
    );
    drop(app);
}

/// Dois comandos leem qual é a guardada, e o segundo só anda depois de o primeiro trocar.
#[test]
fn quem_volta_diz_a_que_versao_e_nao_desfaz_a_volta_do_outro() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let b = c.instalar(COMMIT_B, "2");
    let guardada = c.runtimes.guardada().unwrap();
    let saiu = c.runtimes.voltar(&guardada).unwrap().unwrap();
    assert_eq!((saiu.feito, saiu.ressalva), (b.clone(), None));
    assert_eq!(c.runtimes.voltar(&guardada), Ok(None));
    assert_eq!(
        c.papeis(),
        [(a, Papel::EmVigor), (b.clone(), Papel::Anterior)]
    );
    // Um terceiro pôs outra no meio.
    c.instalar(COMMIT_B, "3");
    let erro = c.runtimes.voltar(&b).unwrap_err();
    assert!(erro.contains("não é mais o guardado"), "{erro}");
    assert_eq!(c.em_vigor(), "3");
}

#[test]
fn a_guardada_estragada_nao_volta() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    c.instalar(COMMIT_B, "2");
    let arquivo = c.runtimes.pasta.join(&a).join("AVISOS.txt");
    fs::write(&arquivo, "a mais").unwrap();
    let erro = c.voltar().unwrap_err();
    assert!(erro.contains("mudaram depois de instalados"), "{erro}");
    assert_eq!(c.em_vigor(), "2");
    fs::remove_file(&arquivo).unwrap();
    c.voltar().unwrap();
    assert_eq!(c.em_vigor(), "1");
}

#[test]
fn voltar_sem_runtime_instalado_falha() {
    assert!(Cenario::novo().voltar().is_err());
}

#[test]
fn versao_em_uso_so_sai_depois_que_o_app_fecha() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let app = instalacao::runtime::usar(&c.runtimes.em_vigor().unwrap()).unwrap();
    let outro = instalacao::runtime::usar(&c.runtimes.em_vigor().unwrap()).unwrap();
    let b = c.instalar(COMMIT_B, "2");
    let d = c.instalar(COMMIT_B, "3");
    let esperado = [
        (d.clone(), Papel::EmVigor),
        (b.clone(), Papel::Anterior),
        (a.clone(), Papel::DeSaida),
    ];
    assert_eq!(c.papeis(), esperado);
    assert!(c.runtimes.listar().unwrap()[2].em_uso);
    drop(app);
    let e = c.instalar(COMMIT_B, "4");
    assert_eq!(c.papeis().len(), 3, "o outro app ainda a usa");
    drop(outro);
    c.instalar(COMMIT_B, "4");
    assert_eq!(c.papeis(), [(e, Papel::EmVigor), (d, Papel::Anterior)]);
}

#[test]
fn versao_mexida_depois_de_instalada_e_refeita() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let mexido = c.runtimes.pasta.join(&a).join("system/lib64/libart.dylib");
    fs::write(&mexido, "outro").unwrap();
    let app = instalacao::runtime::usar(&c.runtimes.pasta.join(&a)).unwrap();
    let pacote = c.pacote(COMMIT_A, "1");
    let erro = c.runtimes.instalar(&pacote).unwrap_err();
    assert!(erro.contains("está em uso por um app aberto"), "{erro}");
    drop(app);
    assert_eq!(c.instalar(COMMIT_A, "1"), a);
    assert_eq!(fs::read_to_string(&mexido).unwrap(), "1");
}

#[test]
fn troca_interrompida_e_concluida_ou_desfeita() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let b = c.instalar(COMMIT_B, "2");
    let anotar = |sai: &str, entra: &str| {
        fs::write(c.runtimes.pasta.join(TROCA), format!("{sai}\n{entra}\n")).unwrap();
    };
    // Parou depois de o link mudar: a anterior ainda não foi dita.
    fs::remove_file(c.runtimes.pasta.join(ANTERIOR)).unwrap();
    anotar(&a, &b);
    drop(c.runtimes.travar().unwrap());
    assert_eq!(c.papeis()[1], (a.clone(), Papel::Anterior));
    // Parou antes: vale o que valia.
    anotar(&b, &a);
    fs::create_dir(c.runtimes.pasta.join(".temporaria-9")).unwrap();
    fs::write(c.runtimes.pasta.join(".temporaria-atual"), "").unwrap();
    drop(c.runtimes.travar().unwrap());
    let esperado = [(b, Papel::EmVigor), (a, Papel::Anterior)];
    assert_eq!(c.papeis(), esperado);
    let sobras: Vec<_> = fs::read_dir(&c.runtimes.pasta)
        .unwrap()
        .map(|i| nome_de(&i.unwrap().path()))
        .filter(|n| n.starts_with('.') || n == TROCA)
        .collect();
    assert_eq!(sobras, Vec::<String>::new());
}

#[test]
fn pacote_incompleto_ou_com_link_nao_entra() {
    let c = Cenario::novo();
    c.instalar(COMMIT_A, "1");
    let pacote = c.pacote(COMMIT_B, "2");
    fs::remove_file(pacote.join("system/framework/framework.jar")).unwrap();
    let erro = c.runtimes.instalar(&pacote).unwrap_err();
    assert!(
        erro.contains("falta system/framework/framework.jar"),
        "{erro}"
    );
    let pacote = c.pacote(COMMIT_B, "2");
    let ln = Command::new("/bin/ln")
        .args(["-s", "/etc/hosts"])
        .arg(pacote.join("system/hosts"))
        .status();
    assert!(ln.unwrap().success());
    let erro = c.runtimes.instalar(&pacote).unwrap_err();
    assert!(erro.contains("não é arquivo nem pasta"), "{erro}");
    assert_eq!(c.em_vigor(), "1");
    assert_eq!(c.papeis().len(), 1);
}

/// O que o macOS confere é a cópia, e não o pacote, e antes de ela entrar em vigor.
#[test]
fn cada_versao_nova_e_preparada_uma_vez_antes_de_entrar_em_vigor() {
    let c = Cenario::novo();
    let preparos = c.pasta.join("preparos");
    let anotar = format!("echo \"$1\" >> '{}'", preparos.display());
    let instalar = |commit: &str, conteudo: &str, roteiro: &str| {
        let pacote = c.pacote_que_prepara(commit, conteudo, roteiro);
        c.runtimes.instalar(&pacote).unwrap();
    };
    let preparados = || fs::read_to_string(&preparos).unwrap_or_default();
    instalar(COMMIT_A, "1", &anotar);
    instalar(COMMIT_A, "1", &anotar);
    let nova = c.runtimes.pasta.join(TEMPORARIA);
    let vistos = preparados();
    assert_eq!(vistos.lines().count(), 1, "{vistos}");
    assert!(vistos.starts_with(&nova.display().to_string()), "{vistos}");
    c.voltar().unwrap_err();
    instalar(COMMIT_B, "2", &anotar);
    c.voltar().unwrap();
    assert_eq!(preparados().lines().count(), 2);

    // Um preparador que falha não impede a instalação.
    instalar(COMMIT_B, "3", "exit 1");
    assert_eq!(c.em_vigor(), "3");
}

/// O que falta não é chamado: abrir um programa que não existe cria por um instante um processo, com as travas
/// deste.
#[test]
fn sem_o_preparador_ou_com_ele_barrado_a_instalacao_segue_e_diz_por_que() {
    let c = Cenario::novo();
    let andamento = Andamento {
        dizer: &|_, _| (),
        cancelado: &|| false,
        total: 1,
    };
    let falha = |pacote: &Path| tentar_o_preparo(pacote, &andamento).unwrap_err();
    let sem_ele = c.pacote(COMMIT_A, "1");
    assert_eq!(falha(&sem_ele), format!("falta {PREPARADOR}"));
    c.runtimes.instalar(&sem_ele).unwrap();
    assert_eq!(c.em_vigor(), "1");

    let barrado = c.pacote_que_prepara(COMMIT_B, "2", "exit 1");
    assert!(falha(&barrado).contains("exit status: 1"));
    let preparador = File::open(barrado.join(PREPARADOR)).unwrap();
    host::permissoes::permitir(&preparador, false).unwrap();
    assert!(falha(&barrado).contains("Permission denied"));
    c.runtimes.instalar(&barrado).unwrap();
    assert_eq!(c.em_vigor(), "2");
}

/// Um pacote baixado pelo navegador traz a marca, e a cópia dele a herda. Ela sai antes de o macOS conferir
/// o código. O preparador do teste não a tem: rodar um programa marcado abriria um aviso na tela.
#[cfg(target_os = "macos")]
#[test]
fn o_runtime_de_um_pacote_baixado_fica_sem_a_quarentena() {
    let c = Cenario::novo();
    let no_preparo = c.pasta.join("marcas");
    let roteiro = format!("/usr/bin/xattr -r \"$1\" >'{}'", no_preparo.display());
    let pacote = c.pacote_que_prepara(COMMIT_A, "1", &roteiro);
    let marcados = [
        "system/lib64/libhost.dylib",
        "system/framework/framework.jar",
    ];
    for arquivo in marcados {
        let marcar = Command::new("/usr/bin/xattr")
            .args(["-w", "com.apple.quarantine", "0083;00000000;teste;"])
            .arg(pacote.join(arquivo))
            .status();
        assert!(marcar.unwrap().success());
    }
    c.runtimes.instalar(&pacote).unwrap();
    let marcas = |pasta: &Path| {
        let saida = Command::new("/usr/bin/xattr").arg("-r").arg(pasta).output();
        String::from_utf8(saida.unwrap().stdout).unwrap()
    };
    let instalado = c.runtimes.em_vigor().unwrap().canonicalize().unwrap();
    for vistas in [fs::read_to_string(&no_preparo).unwrap(), marcas(&instalado)] {
        assert!(!vistas.contains("quarantine"), "{vistas}");
    }
    // O pacote é da pessoa, e fica como estava.
    assert!(marcas(&pacote).contains("quarantine"));
}

/// O pacote de um commit, com o número dado, instalado.
pub(crate) fn com_numero(c: &Cenario, commit: &str, numero: &str) -> PathBuf {
    let pacote = c.pacote(commit, numero);
    fs::write(pacote.join(NUMERO), format!("{numero}\n")).unwrap();
    pacote
}

#[test]
fn o_runtime_do_programa_entra_quando_falta_um_ou_ele_e_mais_novo() {
    let c = Cenario::novo();
    let instalar = |numero: &str| {
        let pacote = com_numero(&c, COMMIT_A, numero);
        c.runtimes.instalar(&pacote).unwrap();
    };
    let falta = |numero: &str| c.runtimes.falta(&com_numero(&c, COMMIT_B, numero));
    assert_eq!(falta("0.1.0"), Some(Falta::Nenhum));
    // O que está em vigor não diz o número: é de antes de os pacotes o terem.
    c.instalar(COMMIT_A, "sem número");
    assert_eq!(falta("0.1.0"), Some(Falta::MaisVelho));

    instalar("0.9.0");
    assert_eq!(falta("0.9.0"), None);
    assert_eq!(falta("0.8.5"), None);
    assert_eq!(falta("0.10.0"), Some(Falta::MaisVelho));

    // Quem voltou de uma versão não a recebe de novo só por abrir o programa.
    instalar("0.10.0");
    c.voltar().unwrap();
    assert_eq!(numero_do(&c.runtimes.em_vigor().unwrap()).unwrap(), "0.9.0");
    assert_eq!(falta("0.10.0"), None);
    assert_eq!(falta("0.11.0"), Some(Falta::MaisVelho));

    let em_vigor = c.runtimes.em_vigor().unwrap();
    for item in [JANELA, "system/framework/framework.jar"] {
        let conteudo = fs::read(em_vigor.join(item)).unwrap();
        fs::remove_file(em_vigor.join(item)).unwrap();
        assert_eq!(falta("0.8.5"), Some(Falta::Incompleto), "{item}");
        fs::write(em_vigor.join(item), conteudo).unwrap();
    }
    fs::remove_dir_all(em_vigor.canonicalize().unwrap()).unwrap();
    assert_eq!(falta("0.8.5"), Some(Falta::Nenhum));
}

/// Duas janelas, ou uma janela e um comando: quem espera a vez decide de novo quando ela chega.
#[test]
fn quem_esperou_a_vez_nao_poe_o_runtime_velho_por_cima_do_novo() {
    let c = Cenario::novo();
    let instalar = |numero: &str| {
        let pacote = com_numero(&c, COMMIT_A, numero);
        c.runtimes.instalar(&pacote).unwrap();
    };
    instalar("0.1.0");
    let guardado = c.pasta.join("do-programa");
    fs::rename(com_numero(&c, COMMIT_B, "0.2.0"), &guardado).unwrap();
    assert_eq!(c.runtimes.falta(&guardado), Some(Falta::MaisVelho));

    let vez = File::open(c.runtimes.caminho("")).unwrap();
    vez.lock().unwrap();
    std::thread::scope(|s| {
        let janela = s.spawn(|| c.runtimes.instalar_se_falta(&guardado, &|_, _| ()));
        // O que o outro comando faz, com a vez dele: a 0.3.0 já está no disco, e só falta trocar.
        let nova = versao_do(&com_numero(&c, COMMIT_A, "0.3.0")).unwrap();
        fs::rename(c.pasta.join("pacote"), c.runtimes.caminho(&nova)).unwrap();
        c.runtimes.por_em_vigor(nova, Para::Atualizar).unwrap();
        assert!(!janela.is_finished());
        drop(vez);
        assert_eq!(janela.join().unwrap(), Ok(None));
    });
    assert_eq!(c.em_vigor(), "0.3.0");

    let entrou = c
        .runtimes
        .instalar_se_falta(&com_numero(&c, COMMIT_B, "0.4.0"), &|_, _| ());
    assert!(entrou.unwrap().is_some());
    assert_eq!(c.em_vigor(), "0.4.0");
}

#[test]
fn a_instalacao_diz_o_andamento_do_comeco_ao_fim() {
    let c = Cenario::novo();
    let roteiro = "echo '1 4'; echo 'outra coisa'; echo '4 4'";
    let pacote = c.pacote_que_prepara(COMMIT_A, "1", roteiro);
    let ditos = Mutex::new(Vec::new());
    let dizer = |passo, fracao| ditos.lock().unwrap().push((passo, fracao));
    c.runtimes.instalar_dizendo(&pacote, &dizer).unwrap();
    let ditos = ditos.into_inner().unwrap();
    assert!(ditos.is_sorted_by(|a, b| a.1 <= b.1), "{ditos:?}");
    assert_eq!(ditos[0].0, Passo::Copiando);
    let conferindo: Vec<f64> = ditos
        .iter()
        .filter(|d| d.0 == Passo::Conferindo)
        .map(|d| d.1)
        .collect();
    assert_eq!(conferindo, [0.5, 0.625, 1.0]);
}

#[test]
fn instalacao_interrompida_nao_deixa_nada_em_vigor_e_a_seguinte_a_refaz() {
    let c = Cenario::novo();
    let pacote = c.pacote(COMMIT_A, "1");
    let parada = std::panic::AssertUnwindSafe(|| {
        c.runtimes.instalar_dizendo(&pacote, &|passo, _| {
            assert_eq!(passo, Passo::Copiando, "parou aqui");
        })
    });
    assert!(std::panic::catch_unwind(parada).is_err());
    let restos = || {
        let itens = fs::read_dir(&c.runtimes.pasta).unwrap();
        let nomes = itens.map(|i| nome_de(&i.unwrap().path()));
        nomes.filter(|n| n.starts_with(TEMPORARIA)).count()
    };
    assert_eq!((c.runtimes.em_vigor(), restos()), (None, 1));
    c.runtimes.instalar(&pacote).unwrap();
    assert_eq!((c.em_vigor(), restos()), ("1".to_owned(), 0));
}

/// O Finder escreve na pasta que mostra, e isso basta para o nome dela não conferir mais.
#[test]
fn reinstalar_a_mesma_versao_nunca_deixa_os_apps_sem_runtime() {
    let c = Cenario::novo();
    let versao = c.instalar(COMMIT_A, "1");
    let mexido = c.runtimes.pasta.join(&versao).join(".DS_Store");
    fs::write(&mexido, "x").unwrap();
    let pacote = c.pacote(COMMIT_A, "1");

    // Parada depois da cópia, com a nova ainda por conferir.
    let parada = std::panic::AssertUnwindSafe(|| {
        c.runtimes.instalar_dizendo(&pacote, &|passo, _| {
            assert_eq!(c.em_vigor(), "1");
            assert_eq!(passo, Passo::Copiando, "parou aqui");
        })
    });
    assert!(std::panic::catch_unwind(parada).is_err());
    assert_eq!(c.em_vigor(), "1");

    let vistos = std::cell::Cell::new(0);
    let instalada = c.runtimes.instalar_dizendo(&pacote, &|_, _| {
        vistos.set(vistos.get() + 1);
        assert_eq!(c.em_vigor(), "1");
    });
    assert_eq!(instalada.unwrap().feito, (versao.clone(), None));
    assert!(vistos.get() > 0);
    assert!(!mexido.exists(), "a pasta mexida ficou no lugar");
    assert_eq!(c.papeis(), [(versao.clone(), Papel::EmVigor)]);
    let restos = fs::read_dir(&c.runtimes.pasta).unwrap();
    let restos = restos.filter(|i| nome_de(&i.as_ref().unwrap().path()).starts_with(TEMPORARIA));
    assert_eq!(restos.count(), 0);

    // Com um app aberto nela, ela fica como está, e isso é dito antes de copiar.
    fs::write(&mexido, "x").unwrap();
    let em_uso = instalacao::runtime::usar(&c.runtimes.pasta.join(&versao)).unwrap();
    let erro = c.runtimes.instalar_dizendo(&pacote, &|_, fracao| {
        assert!(fracao <= PESOS[0], "copiou com a pasta em uso");
    });
    assert!(erro.unwrap_err().contains("em uso por um app aberto"));
    assert!(mexido.exists());
    drop(em_uso);
}

fn chmod(modo: &str, caminho: &Path) {
    let chmod = Command::new("/bin/chmod")
        .args(modo.split('|'))
        .arg(caminho)
        .status();
    assert!(chmod.unwrap().success());
}

/// Outro programa mexeu na pasta de uma versão que sai: o que dá para apagar sai mesmo assim.
#[test]
fn a_versao_de_saida_sem_permissao_sai_do_disco() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    c.instalar(COMMIT_B, "2");
    chmod("000", &c.runtimes.caminho(&a).join("system/framework"));
    let pacote = c.pacote(COMMIT_B, "3");
    assert_eq!(c.runtimes.instalar(&pacote).unwrap().ressalva, None);
    assert_eq!((c.em_vigor(), c.papeis().len()), ("3".into(), 2));
}

/// Um disco montado numa pasta, que assim não se apaga. O macOS não o mostra, e ele sai no fim do teste.
#[cfg(target_os = "macos")]
struct Preso(String);

#[cfg(target_os = "macos")]
impl Preso {
    fn em(pasta: &Path, imagem: &Path) -> Preso {
        let hdiutil = |argumentos: &[&str]| {
            let saida = Command::new("/usr/bin/hdiutil")
                .args(argumentos)
                .arg(imagem)
                .output()
                .unwrap();
            assert!(saida.status.success(), "{saida:?}");
            String::from_utf8(saida.stdout).unwrap()
        };
        hdiutil(&["create", "-size", "1m", "-layout", "NONE", "-fs", "HFS+"]);
        let onde = pasta.to_str().unwrap();
        let opcoes = [
            "attach",
            "-readonly",
            "-nobrowse",
            "-noautoopen",
            "-mountpoint",
        ];
        let montado = hdiutil(&[&opcoes[..], &[onde]].concat());
        Preso(montado.split_whitespace().next().unwrap().to_owned())
    }
}

#[cfg(target_os = "macos")]
impl Drop for Preso {
    fn drop(&mut self) {
        // O hdiutil só o acharia pelo caminho em que ele foi montado, e a pasta mudou de nome.
        for (programa, opcoes) in [
            ("/sbin/umount", &["-f"][..]),
            ("/usr/bin/hdiutil", &["detach", "-quiet"]),
        ] {
            let _ = Command::new(programa).args(opcoes).arg(&self.0).status();
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn o_que_nao_se_apaga_e_dito_e_nao_prende_os_comandos() {
    use crate::lugares::Opcoes;
    use crate::painel::{ComInstalador, Painel};

    let c = Cenario::novo();
    let instalar = |numero: &str| {
        let pacote = com_numero(&c, COMMIT_A, numero);
        c.runtimes.instalar(&pacote).unwrap()
    };
    let primeira = instalar("0.1.0").feito.0;
    assert_eq!(instalar("0.2.0").ressalva, None);
    let pasta = c.runtimes.caminho(&primeira).join("system/framework/preso");
    fs::create_dir(&pasta).unwrap();
    let preso = Preso::em(&pasta, &c.pasta.join("disco.dmg"));

    // A janela abre com o Runtime novo em vigor, e diz o que ficou.
    let mut opcoes = [
        ("--raiz", "Instalacoes"),
        ("--runtimes", "APK Runtime/Runtime"),
    ]
    .into_iter()
    .flat_map(|(opcao, nome)| [opcao.into(), c.pasta.join(nome).display().to_string()])
    .collect();
    let lugares = Opcoes::tirar_de(&mut opcoes).unwrap().lugares().unwrap();
    let do_programa = com_numero(&c, COMMIT_A, "0.3.0");
    let motor = ComInstalador::novo(lugares, Some(do_programa), |_: &Path| Ok(())).unwrap();
    let painel = Painel::novo(motor, None, || ());
    let prazo = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let aviso = loop {
        let tela = painel.tela();
        if let Some(aviso) = tela.aviso {
            break aviso.texto;
        }
        assert!(tela.centro.unwrap().botao.is_none(), "parou no preparo");
        assert!(std::time::Instant::now() < prazo);
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    assert!(
        aviso.starts_with("O APK Runtime está pronto, mas uma versão antiga"),
        "{aviso}"
    );
    assert_eq!(c.em_vigor(), "0.3.0");

    let sobras = || {
        let itens = fs::read_dir(c.runtimes.caminho("")).unwrap();
        let nomes = itens.map(|i| nome_de(&i.unwrap().path()));
        nomes.filter(|n| n.starts_with(TEMPORARIA)).count()
    };
    assert_eq!(sobras(), 1);
    c.voltar().unwrap();
    assert_eq!(c.em_vigor(), "0.2.0");
    drop(preso);
    assert_eq!(instalar("0.4.0").ressalva, None);
    assert_eq!((c.em_vigor(), sobras()), ("0.4.0".into(), 0));
}

/// Entre a versão em uso e a guardada pode haver dezenas no ar, e a pessoa pode desistir enquanto isso.
#[test]
fn uma_procura_le_cada_runtime_uma_vez_e_para_quando_a_pessoa_desiste() {
    let c = Cenario::novo();
    for numero in ["0.1.0", "0.50.0"] {
        let pacote = com_numero(&c, COMMIT_A, numero);
        c.runtimes.instalar(&pacote).unwrap();
    }
    let lidos = AtomicU32::new(0);
    let ate = AtomicU32::new(u32::MAX);
    let cancelado = || lidos.fetch_add(1, Ordering::Relaxed) >= ate.load(Ordering::Relaxed);
    let quantos = || lidos.swap(0, Ordering::Relaxed);
    for voltou in [false, true] {
        let uma = Leitura::nova(&c.runtimes, &cancelado);
        assert!(uma.por_que_nao("0.50.0").unwrap().is_some());
        let de_um = quantos();
        assert!(de_um > 0);
        for n in 2..=50 {
            assert!(uma.por_que_nao(&format!("0.{n}.0")).unwrap().is_some());
        }
        let melhor = uma.guardada_melhor().unwrap().map(|g| g.1);
        assert_eq!(melhor, voltou.then(|| "0.50.0".to_owned()));
        assert_eq!(quantos(), 0, "leu de novo");

        ate.store(3, Ordering::Relaxed);
        let outra = Leitura::nova(&c.runtimes, &cancelado);
        assert_eq!(outra.por_que_nao("0.50.0"), Err(DESISTIU.into()));
        assert!(quantos() < de_um, "leu até o fim");
        assert_eq!(
            c.runtimes.em_vigor_confere(&cancelado),
            Err(DESISTIU.into())
        );
        ate.store(u32::MAX, Ordering::Relaxed);
        quantos();
        if !voltou {
            c.voltar().unwrap();
        }
    }
}

#[test]
fn o_arquivo_que_nao_se_grava_diz_por_que_e_nao_deixa_resto() {
    let c = Cenario::novo();
    c.instalar(COMMIT_A, "1");
    // Uma pasta no lugar dele não sai para ele entrar.
    fs::create_dir_all(c.runtimes.pasta.join("outro/dentro")).unwrap();
    let gravar = || c.runtimes.guardar("outro", || Some("x".into()));
    assert!(gravar().unwrap_err().contains("outro: "));
    let restos = fs::read_dir(&c.runtimes.pasta).unwrap();
    let restos = restos.filter(|i| nome_de(&i.as_ref().unwrap().path()).starts_with(TEMPORARIA));
    assert_eq!(restos.count(), 0);
    let cheio = nao_gravado(Path::new("x"), io::ErrorKind::StorageFull.into());
    assert!(
        cheio.starts_with("falta espaço no disco: libere"),
        "{cheio}"
    );
}

/// Sem a marca, o sistema não executa o arquivo, e o conteúdo dele é o mesmo. A versão não muda de nome por isso.
#[test]
fn a_marca_de_executavel_que_mudou_e_um_arquivo_que_mudou() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let inteiro = || c.runtimes.em_vigor_confere(&|| false).unwrap();
    let em_vigor = c.runtimes.em_vigor().unwrap();
    let (programa, jar) = (
        em_vigor.join(PROGRAMA),
        em_vigor.join("system/framework/framework.jar"),
    );
    for (modo, arquivo) in [("-x", &programa), ("+x", &jar)] {
        assert!(inteiro());
        chmod(modo, arquivo);
        assert!(!inteiro(), "{modo} {}", arquivo.display());
        assert_eq!(c.instalar(COMMIT_A, "1"), a);
    }
    assert!(inteiro());
    assert!(executavel(&programa).unwrap() && !executavel(&jar).unwrap());

    // A guardada também é conferida, e a que já estava aqui antes de as marcas serem escritas vale como está.
    c.instalar(COMMIT_B, "2");
    chmod("-x", &c.runtimes.pasta.join(&a).join(PROGRAMA));
    assert!(c.voltar().is_err());
    fs::remove_file(c.runtimes.pasta.join(ESTADO)).unwrap();
    c.voltar().unwrap();
    assert!(inteiro());
}

/// Uma pasta no lugar de um arquivo não sai para ele entrar.
fn impedir(arquivo: &Path) {
    let _ = fs::remove_file(arquivo);
    fs::create_dir_all(arquivo.join("dentro")).unwrap();
}

const VALEU: &str = "a troca de versão valeu, e falta terminá-la: ";
const DA_ANTERIOR: &str = "nada mudou agora, porque falta terminar a troca de versão anterior: ";

#[track_caller]
fn diz_que_falta_terminar(dito: &str, qual: &str, arquivo: &Path) {
    let certo = dito.starts_with(qual)
        && dito.contains(&format!("não deu para gravar {}", arquivo.display()))
        && dito.contains("tente de novo");
    assert!(certo, "{dito}");
}

/// A versão entra, e o que falta da troca não se grava: um não esconde o outro, e a que saiu não some do disco.
#[test]
fn o_que_nao_se_grava_depois_da_troca_nao_esconde_que_a_versao_entrou() {
    for nome in [ESTADO, ANTERIOR] {
        let c = Cenario::novo();
        c.instalar(COMMIT_A, "1");
        let b = c.instalar(COMMIT_B, "2");
        let arquivo = c.runtimes.pasta.join(nome);
        impedir(&arquivo);
        let entrou = c.runtimes.instalar(&c.pacote(COMMIT_B, "3")).unwrap();
        assert_eq!(c.em_vigor(), "3");
        assert_eq!(entrou.feito.1, Some(b.clone()));
        diz_que_falta_terminar(&entrou.ressalva.unwrap(), VALEU, &arquivo);
        // Até lá nada muda, e quem pede outra coisa não lê que ela valeu.
        let instalar = c.runtimes.instalar(&c.pacote(COMMIT_B, "4")).unwrap_err();
        diz_que_falta_terminar(&instalar, DA_ANTERIOR, &arquivo);
        let voltar = c.runtimes.voltar(&b).unwrap_err();
        diz_que_falta_terminar(&voltar, DA_ANTERIOR, &arquivo);
        assert_eq!(c.em_vigor(), "3");
        assert!(c.runtimes.pasta.join(&b).is_dir(), "{nome}");

        fs::remove_dir_all(&arquivo).unwrap();
        c.runtimes.guardar("outro", || None).unwrap();
        assert_eq!(c.voltar().unwrap().1, b);
    }
}

/// O mesmo ao refazer a que está em vigor, que não troca o link.
#[test]
fn a_versao_refeita_entra_mesmo_se_o_estado_nao_se_grava() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let janela = c.runtimes.pasta.join(&a).join(JANELA);
    let estado = c.runtimes.pasta.join(ESTADO);
    impedir(&estado);
    fs::write(&janela, "").unwrap();
    let refeita = c.runtimes.instalar(&c.pacote(COMMIT_A, "1")).unwrap();
    assert_eq!(refeita.feito, (a, None));
    diz_que_falta_terminar(&refeita.ressalva.unwrap(), VALEU, &estado);
    assert_eq!(fs::read_to_string(janela).unwrap(), "1");
}

/// Sem conseguir trocar o link, como num disco sem lugar para mais nada, nada muda e nada sobra.
#[test]
fn o_link_que_nao_se_troca_nao_deixa_resto() {
    let c = Cenario::novo();
    c.instalar(COMMIT_A, "1");
    // Uma pasta no lugar do link não sai para ele entrar.
    let atual = c.runtimes.pasta.join(ATUAL);
    fs::remove_file(&atual).unwrap();
    fs::create_dir_all(atual.join("dentro")).unwrap();
    let erro = c.runtimes.instalar(&c.pacote(COMMIT_B, "2")).unwrap_err();
    assert!(
        erro.starts_with("não deu para gravar") && erro.contains("atual: "),
        "{erro}"
    );
    let restos = fs::read_dir(&c.runtimes.pasta).unwrap();
    let restos: Vec<String> = restos
        .map(|item| nome_de(&item.unwrap().path()))
        .filter(|nome| nome.starts_with(TEMPORARIA) || nome == TROCA)
        .collect();
    assert_eq!(restos, Vec::<String>::new());
}

/// Os outros pontos em que uma versão nova grava o disco dizem o mesmo que os arquivos dela. A falta de espaço, que
/// `nao_gravado` traduz, só aparece aqui num disco cheio; outra falha passa pelo mesmo lugar.
#[test]
fn a_pasta_que_nao_se_grava_diz_o_que_fazer() {
    let c = Cenario::novo();
    let falta = c.pasta.join("falta");
    let (nova, uma) = (falta.join("nova"), c.pacote(COMMIT_A, "1"));
    let sem_pasta = Runtimes::novo(uma.join("commit/Runtime"));
    c.instalar(COMMIT_A, "1");
    let runtimes = &c.runtimes.pasta;
    fs::write(runtimes.join(TROCA), "\noutra\n").unwrap();
    let de_antes = fs::metadata(runtimes).unwrap().permissions();
    let mut so_leitura = de_antes.clone();
    so_leitura.set_readonly(true);
    fs::set_permissions(runtimes, so_leitura).unwrap();
    let anotacao = c.runtimes.concluir_troca();
    fs::set_permissions(runtimes, de_antes).unwrap();
    let ditos = [
        ("a pasta dos Runtimes", sem_pasta.travar().map(drop)),
        ("a anotação da troca", anotacao),
        ("o nome da nova", por_no_lugar(&uma, &nova, Outros::Apps)),
        ("a troca das duas", por_no_lugar(&falta, &uma, Outros::Apps)),
        ("a pasta no disco", Runtimes::novo(falta).sincronizar()),
    ];
    for (onde, dito) in ditos {
        let dito = dito.unwrap_err();
        assert!(dito.starts_with("não deu para gravar "), "{onde}: {dito}");
    }
}
