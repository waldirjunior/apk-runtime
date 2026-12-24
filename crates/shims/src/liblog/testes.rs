// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use crate::variadicas::de_teste::Lista;

#[test]
fn linha_formatada_e_cortada() {
    let formatar_linha = |formato: &CStr, lista: Lista| {
        // SAFETY: cada caso passa os argumentos do formato.
        lista.com(|lista| unsafe {
            com_linha(formato.as_ptr().cast(), lista, |texto| texto.to_owned())
        })
    };
    let lista = Lista::nova().int(3).ponteiro(c"x".as_ptr());
    assert_eq!(formatar_linha(c"%d %s", lista).as_c_str(), c"3 x");
    let longa = formatar_linha(c"%2000d", Lista::nova().int(1));
    assert_eq!(longa.count_bytes(), MAIOR_LINHA - 1);
    assert!(longa.to_bytes().iter().all(|b| *b == b' '));
}

#[test]
fn etiqueta_nula() {
    // SAFETY: nulo é aceito.
    unsafe {
        assert_eq!(etiqueta(std::ptr::null()), c"");
        // Sem a cola, a linha vai para a saída de erro, e o retorno é o de sucesso.
        assert_eq!(
            log_write(3, std::ptr::null(), c"teste do liblog".as_ptr()),
            1
        );
    }
}
