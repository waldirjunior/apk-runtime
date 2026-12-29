// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os nomes dos apps deste computador, para o Lançador de um app Android não repetir o de outro. São
//! chamadas ao sistema, e não um programa dele: um nome vem de quem fez o app, e na linha de comando
//! poderia ser lido como opção ou como script.

use std::path::Path;

#[cfg_attr(target_os = "macos", path = "apps/macos.rs")]
#[cfg_attr(target_os = "linux", path = "apps/linux.rs")]
#[cfg_attr(target_os = "windows", path = "apps/windows.rs")]
mod do_sistema;

#[cfg(test)]
#[path = "apps/linux.rs"]
mod no_linux;

/// Os nomes que o sistema mostra do app, no idioma do usuário: o do arquivo e os que o app diz ter.
pub fn nomes(app: &Path) -> Result<Vec<String>, String> {
    do_sistema::nomes(app)
}

/// O nome sem o que não o distingue de outro para quem lê: maiúsculas, acentos e largura das letras.
pub fn dobrar(nome: &str) -> Result<String, String> {
    do_sistema::dobrar(nome)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sem_os_nomes_do_sistema_a_falta_deles_tem_nome() {
        let erro = no_linux::nomes(Path::new("/a.app")).unwrap_err();
        assert!(erro.starts_with("apps::nomes: não existe"), "{erro}");
        let erro = no_linux::dobrar("a").unwrap_err();
        assert!(erro.starts_with("apps::dobrar: não existe"), "{erro}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn os_nomes_do_macos_sao_so_texto() {
        assert_eq!(dobrar("ＯＬÁ"), Ok("ola".into()));
        for estranho in ["-e", "--", "", "\0", "a\nb", "%@%n"] {
            assert_eq!(dobrar(estranho), Ok(estranho.into()));
        }
        let mail = nomes(Path::new("/System/Applications/Mail.app")).unwrap();
        assert!(mail.iter().any(|n| n == "Mail"), "{mail:?}");
        assert_eq!(
            nomes(Path::new("/nao/existe/-e.app")),
            Ok(vec!["-e.app".into()])
        );
    }
}
