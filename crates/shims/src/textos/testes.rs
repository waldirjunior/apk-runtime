// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

fn texto<'a>(ponteiro: *const u8) -> &'a str {
    // SAFETY: as funções testadas devolvem textos terminados em NUL.
    std::str::from_utf8(unsafe { ate_o_nul(ponteiro) }).unwrap()
}

#[test]
fn mensagens_de_erro_do_android() {
    for (erro, nome, descricao) in [
        (11, "EAGAIN", "Try again"),
        (35, "EDEADLK", "Resource deadlock would occur"),
        (110, "ETIMEDOUT", "Connection timed out"),
        (133, "EHWPOISON", "Memory page has hardware error"),
    ] {
        assert_eq!(nome_do_erro(erro), Some(nome));
        assert_eq!(texto(strerror(erro)), descricao);
    }
    assert_eq!(texto(strerror(9999)), "Unknown error 9999");
    let mut destino = [1u8; 8];
    // SAFETY: destino local com o tamanho passado.
    unsafe {
        assert_eq!(strerror_r(2, destino.as_mut_ptr(), 8), ERANGE);
        assert_eq!(texto(destino.as_ptr()), "No such");
        assert_eq!(texto(gnu_strerror_r(11, destino.as_mut_ptr(), 4)), "Try");
        assert_eq!(strerror_r(0, destino.as_mut_ptr(), 8), 0);
        assert_eq!(texto(destino.as_ptr()), "Success");
    }
}

#[test]
fn erros_em_ordem_e_sem_repeticao() {
    assert!(ERROS.windows(2).all(|p| p[0].0 < p[1].0));
}

#[test]
fn pastas() {
    for (caminho, esperado) in [
        ("/usr/lib", "/usr"),
        ("/usr/", "/"),
        ("usr", "."),
        ("/", "/"),
        ("//", "/"),
        ("", "."),
        ("a//b//", "a"),
        ("/a", "/"),
    ] {
        assert_eq!(pai(caminho.as_bytes()), esperado.as_bytes(), "{caminho:?}");
    }
    // SAFETY: nulo é aceito.
    assert_eq!(texto(unsafe { dirname(std::ptr::null()) }), ".");
}

#[test]
fn comparacao_e_copia() {
    // SAFETY: textos constantes terminados em NUL e destinos locais.
    unsafe {
        let igual = |a: &CStr, b: &CStr| strcasecmp(a.as_ptr().cast(), b.as_ptr().cast());
        assert_eq!(igual(c"AbC", c"aBc"), 0);
        assert!(igual(c"abc", c"abd") < 0);
        assert!(igual(c"abcd", c"ABC") > 0);
        assert!(strcoll(c"a".as_ptr().cast(), c"B".as_ptr().cast()) > 0);
        let mut destino = [9u8; 4];
        assert_eq!(
            strxfrm(destino.as_mut_ptr(), c"abcdef".as_ptr().cast(), 4),
            6
        );
        assert_eq!(&destino, b"abc\0");
        let copia = strdup(c"copia".as_ptr().cast());
        assert_eq!(texto(copia), "copia");
        memoria::liberar(copia.cast());
    }
}

#[test]
fn versoes_conferidas_dentro_do_limite() {
    let mut destino = [0u8; 8];
    // SAFETY: os tamanhos passados são os dos blocos.
    unsafe {
        memcpy_chk(destino.as_mut_ptr().cast(), c"abc".as_ptr().cast(), 4, 8);
        assert_eq!(strlen_chk(destino.as_ptr(), 8), 3);
        // O inteiro vai com lixo acima do byte, que a função ignora.
        assert_eq!(
            strchr_chk(destino.as_ptr(), 0x7F00_0062, 8),
            destino.as_ptr().add(1)
        );
        assert!(strchr_chk(destino.as_ptr(), i32::from(b'z'), 8).is_null());
        strncat_chk(destino.as_mut_ptr(), c"defgh".as_ptr().cast(), 4, 8);
        assert_eq!(&destino, b"abcdefg\0");
        memset_chk(destino.as_mut_ptr().cast(), 0x1234_5641, 3, 8);
        assert_eq!(&destino, b"AAAdefg\0");
    }
}
