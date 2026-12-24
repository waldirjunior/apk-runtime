// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! D2.2: o código de uma biblioteca do NDK executa num processo assinado com hardened runtime, com
//! as permissões do pacote, e não sem elas. O programa que o teste assina e roda é uma cópia dele
//! mesmo: com a pasta de uma Instalação de argumento, ele só carrega a biblioteca dela.

mod comum;

use std::path::Path;
use std::process::{Command, Output};

use comum::{Instalacao, abrir, carregador, chamar};

const CARREGAR: &str = "carregar-da-instalacao";

fn carregar(instalacao: &str) {
    let carregador = carregador(Path::new(instalacao), Vec::new());
    let aberta = abrir(&carregador, "librecusada.so");
    println!("{}", chamar(&carregador, &aberta, "usar", 41));
}

/// Assina uma cópia deste programa com hardened runtime e a roda.
fn rodar_assinado(i: &Instalacao, nome: &str, permissoes: Option<&Path>) -> Output {
    let copia = i.base.join(nome);
    std::fs::copy(std::env::current_exe().unwrap(), &copia).unwrap();
    let mut assinar = Command::new("codesign");
    assinar.args(["--force", "--sign", "-", "--options", "runtime"]);
    if let Some(permissoes) = permissoes {
        assinar.arg("--entitlements").arg(permissoes);
    }
    let assinatura = assinar.arg(&copia).output().unwrap();
    assert!(assinatura.status.success(), "{assinatura:?}");
    let conferida = Command::new("codesign")
        .args(["--display", "--verbose"])
        .arg(&copia)
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&conferida.stderr).contains("(adhoc,runtime)"),
        "{conferida:?}"
    );
    Command::new(&copia)
        .arg(CARREGAR)
        .arg(i.app())
        .output()
        .unwrap()
}

fn main() {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    if let [comando, instalacao] = argumentos.as_slice()
        && comando == CARREGAR
    {
        return carregar(instalacao);
    }
    let i = Instalacao::nova();
    i.compilar("librecusada.so", "recusada.c", &[]);
    let permissoes =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../compilacao/pacote/permissoes.plist");
    let com = rodar_assinado(&i, "com", Some(&permissoes));
    assert_eq!(String::from_utf8_lossy(&com.stdout), "42\n", "{com:?}");
    let sem = rodar_assinado(&i, "sem", None);
    assert!(!sem.status.success());
    assert!(
        String::from_utf8_lossy(&sem.stderr).contains("sem memória para a imagem"),
        "{sem:?}"
    );
    println!("hardened runtime: executa com as permissões do pacote, e não sem elas");
}
