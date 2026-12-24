// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::os::unix::fs::PermissionsExt;

use super::do_sistema::{PROGRAMA, iniciar};
use super::*;

#[test]
fn a_linha_do_outro_processo() {
    let esperado = |idiomas: &str, hora| {
        Some(Preferencias {
            idiomas: idiomas.to_owned(),
            hora,
        })
    };
    for (linha, lida) in [
        ("pt-BR,en-US\t24", esperado("pt-BR,en-US", Hora::De24)),
        ("pt-BR-u-fw-mon\t12", esperado("pt-BR-u-fw-mon", Hora::De12)),
        ("ja-JP\t0", esperado("ja-JP", Hora::DoIdioma)),
        // Quem nunca escolheu idioma.
        ("\t0", esperado("en-US", Hora::DoIdioma)),
        ("pt-BR\t13", None),
        ("pt-BR", None),
    ] {
        assert_eq!(Preferencias::ler(linha), lida, "{linha:?}");
    }
}

#[test]
fn as_dos_testes_sao_fixas_ate_o_teste_mudar() {
    assert_eq!(esperar_mudanca(0), (1, Preferencias::dos_testes()));
    let outras = Preferencias {
        idiomas: "pt-BR,en-US".to_owned(),
        hora: Hora::De12,
    };
    assert!(sintetizar(outras.clone()));
    assert_eq!(esperar_mudanca(1), (2, outras));
}

/// No lugar do programa, um que manda duas mudanças e espera, como ele, a entrada fechar.
#[test]
fn as_do_mac_vem_do_outro_processo_que_termina_com_este() {
    let runtime = std::env::temp_dir().join(format!("idioma-{}", std::process::id()));
    let programa = runtime.join(PROGRAMA);
    assert!(iniciar(&runtime).unwrap_err().contains(PROGRAMA));
    std::fs::create_dir_all(programa.parent().unwrap()).unwrap();
    let roteiro = "#!/bin/sh\nprintf 'ja-JP\\t0\\npt-BR,en-US\\t24\\n'\ncat\n";
    std::fs::write(&programa, roteiro).unwrap();
    std::fs::set_permissions(&programa, PermissionsExt::from_mode(0o755)).unwrap();
    let mut filho = iniciar(&runtime).unwrap();
    let vigia = Vigia::novo();
    let saida = filho.stdout.take().unwrap();
    std::thread::scope(|escopo| {
        escopo.spawn(|| acompanhar(saida, &vigia));
        let (versao, lidas) = vigia.esperar(1, Preferencias::clone);
        assert_eq!((versao, lidas.hora), (2, Hora::De24));
        assert_eq!(lidas.idiomas, "pt-BR,en-US");
        drop(filho.stdin.take());
    });
    assert!(filho.wait().unwrap().success());
    std::fs::remove_dir_all(&runtime).unwrap();

    let sem_resposta = Vigia::novo();
    acompanhar(std::io::empty(), &sem_resposta);
    assert_eq!(
        sem_resposta.ler(Preferencias::clone),
        Preferencias::dos_testes()
    );
}
