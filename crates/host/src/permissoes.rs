// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A permissão de executar um arquivo, que num sistema é dele e noutro é do nome.

#[cfg_attr(unix, path = "permissoes/posix.rs")]
#[cfg_attr(target_os = "windows", path = "permissoes/windows.rs")]
mod do_sistema;

pub use do_sistema::{executavel, permitir};

#[cfg(all(test, unix))]
mod testes {
    use super::*;
    use std::fs::{self, File};

    #[test]
    fn a_permissao_dada_e_a_lida() {
        let arquivo = std::env::temp_dir().join(format!("permissoes-{}", std::process::id()));
        let aberto = File::create_new(&arquivo).unwrap();
        for sim in [true, false] {
            permitir(&aberto, sim).unwrap();
            assert_eq!(executavel(&arquivo).unwrap(), sim);
        }
        fs::remove_file(&arquivo).unwrap();
        assert!(executavel(&arquivo).is_err());
    }
}
