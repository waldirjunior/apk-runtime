// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Um cenário de cada vez: o processo que um teste abre nasce, por um instante, com os arquivos de todos
/// os outros, e uma trava já solta continuaria presa por ele.
static VEZ: Mutex<()> = Mutex::new(());

struct Cenario {
    pasta: PathBuf,
    runtimes: Runtimes,
    _vez: MutexGuard<'static, ()>,
}

impl Drop for Cenario {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.pasta);
    }
}

impl Cenario {
    fn novo() -> Cenario {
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
    fn pacote(&self, commit: &str, conteudo: &str) -> PathBuf {
        let pacote = self.pasta.join("pacote");
        let _ = fs::remove_dir_all(&pacote);
        for item in [
            "system/lib64/libhost.dylib",
            "system/lib64/libprocesso-do-app.dylib",
            "system/lib64/libart.dylib",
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
        let preparador = pacote.join(PREPARADOR);
        let roteiro = format!(
            "#!/bin/sh\necho \"$1\" >> '{}'\n",
            self.preparos().display()
        );
        fs::write(&preparador, roteiro).unwrap();
        let executavel = Command::new("/bin/chmod")
            .arg("+x")
            .arg(&preparador)
            .status();
        assert!(executavel.unwrap().success());
        pacote
    }

    /// Onde o preparador de mentira anota cada pasta que recebeu.
    fn preparos(&self) -> PathBuf {
        self.pasta.join("preparos")
    }

    fn instalar(&self, commit: &str, conteudo: &str) -> String {
        let pacote = self.pacote(commit, conteudo);
        self.runtimes.instalar(&pacote).unwrap().0
    }

    fn em_vigor(&self) -> String {
        let atual = self.runtimes.em_vigor().unwrap();
        fs::read_to_string(atual.join("system/lib64/libhost.dylib")).unwrap()
    }

    fn papeis(&self) -> Vec<(String, Papel)> {
        let versoes = self.runtimes.listar().unwrap();
        versoes.into_iter().map(|v| (v.nome, v.papel)).collect()
    }
}

const COMMIT_A: &str = "aaaaaaaaaaaa1111111111111111111111111111";
const COMMIT_B: &str = "bbbbbbbbbbbb2222222222222222222222222222";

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
    let (b, saiu) = c.runtimes.instalar(&pacote).unwrap();
    assert_eq!(saiu.as_ref(), Some(&a));
    assert_eq!(c.runtimes.em_vigor(), Some(caminho));
    assert_eq!(c.em_vigor(), "2");
    fs::remove_dir_all(&pacote).unwrap();
    assert_eq!(c.em_vigor(), "2", "não depende do pacote");
    let esperado = [(b.clone(), Papel::EmVigor), (a.clone(), Papel::Anterior)];
    assert_eq!(c.papeis(), esperado);

    assert_eq!(c.runtimes.voltar(), Ok((b.clone(), a.clone())));
    assert_eq!(c.em_vigor(), "1");
    assert_eq!(c.runtimes.voltar(), Ok((a, b)));
    assert_eq!(c.em_vigor(), "2");
}

#[test]
fn instalar_de_novo_a_que_esta_em_vigor_nao_muda_nada() {
    let c = Cenario::novo();
    let a = c.instalar(COMMIT_A, "1");
    let b = c.instalar(COMMIT_B, "2");
    let pacote = c.pacote(COMMIT_B, "2");
    assert_eq!(c.runtimes.instalar(&pacote), Ok((b.clone(), None)));
    assert_eq!(c.papeis(), [(b, Papel::EmVigor), (a, Papel::Anterior)]);
}

#[test]
fn voltar_sem_runtime_instalado_falha() {
    assert!(Cenario::novo().runtimes.voltar().is_err());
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
    let preparados = || fs::read_to_string(c.preparos()).unwrap_or_default();
    c.instalar(COMMIT_A, "1");
    c.instalar(COMMIT_A, "1");
    let nova = c.runtimes.pasta.join(TEMPORARIA);
    let vistos = preparados();
    assert_eq!(vistos.lines().count(), 1, "{vistos}");
    assert!(vistos.starts_with(&nova.display().to_string()), "{vistos}");
    c.runtimes.voltar().unwrap_err();
    c.instalar(COMMIT_B, "2");
    c.runtimes.voltar().unwrap();
    assert_eq!(preparados().lines().count(), 2);

    // Um preparador que falha não impede a instalação.
    let pacote = c.pacote(COMMIT_B, "3");
    fs::write(pacote.join(PREPARADOR), "#!/bin/sh\nexit 1\n").unwrap();
    c.runtimes.instalar(&pacote).unwrap();
    assert_eq!(c.em_vigor(), "3");
}

/// Um pacote baixado pelo navegador traz a marca, e a cópia dele a herda. Ela sai antes de o macOS conferir
/// o código. O preparador do teste não a tem: rodar um programa marcado abriria um aviso na tela.
#[cfg(target_os = "macos")]
#[test]
fn o_runtime_de_um_pacote_baixado_fica_sem_a_quarentena() {
    let c = Cenario::novo();
    let pacote = c.pacote(COMMIT_A, "1");
    let no_preparo = c.pasta.join("marcas");
    let roteiro = format!(
        "#!/bin/sh\n/usr/bin/xattr -r \"$1\" >'{}'\n",
        no_preparo.display()
    );
    fs::write(pacote.join(PREPARADOR), roteiro).unwrap();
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
