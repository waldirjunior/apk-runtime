// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

const VAZIO: Estado = Estado {
    bytes: [0; 4],
    reservado: [0; 4],
};

#[test]
fn um_caractere_por_vez() {
    // Bytes, retorno, caractere e errno.
    let casos: [(&[u8], usize, u32, i32); 12] = [
        (b"a", 1, 0x61, 0),
        (b"\0", 0, 0, 0),
        ("é".as_bytes(), 2, 0xE9, 0),
        ("€".as_bytes(), 3, 0x20AC, 0),
        ("𝄞".as_bytes(), 4, 0x1D11E, 0),
        (b"\xC0\x80", INVALIDO, 7, EILSEQ),
        (b"\xE0\x80\x80", INVALIDO, 7, EILSEQ),
        (b"\xED\xA0\x80", INVALIDO, 7, EILSEQ),
        (b"\xF4\x90\x80\x80", INVALIDO, 7, EILSEQ),
        (b"\x80", INVALIDO, 7, EILSEQ),
        (b"\xFF", INVALIDO, 7, EILSEQ),
        (b"\xE2\x82", INCOMPLETO, 7, 0),
    ];
    for (bytes, retorno, caractere, erro) in casos {
        errno::definir(0);
        let mut estado = VAZIO;
        let mut lido = 7;
        // SAFETY: a fatia tem o tamanho passado, e as saídas são locais.
        let resultado = unsafe { mbrtowc(&mut lido, bytes.as_ptr(), bytes.len(), &mut estado) };
        assert_eq!((resultado, lido), (retorno, caractere), "{bytes:x?}");
        assert_eq!(errno::atual(), erro, "{bytes:x?}");
    }
}

#[test]
fn caractere_partido_entre_chamadas() {
    let bytes = "€".as_bytes();
    let mut estado = VAZIO;
    let mut lido = 0;
    // SAFETY: um byte de cada vez, com saídas locais.
    unsafe {
        assert_eq!(mbrtowc(&mut lido, &bytes[0], 1, &mut estado), INCOMPLETO);
        assert_eq!(mbrtowc(&mut lido, &bytes[1], 1, &mut estado), INCOMPLETO);
        assert_eq!(mbrtowc(&mut lido, &bytes[2], 1, &mut estado), 1);
        assert_eq!((lido, estado), (0x20AC, VAZIO));
        // Um estado no meio não termina com o texto vazio.
        assert_eq!(mbrlen(&bytes[0], 1, &mut estado), INCOMPLETO);
        assert_eq!(
            mbrtowc(std::ptr::null_mut(), std::ptr::null(), 0, &mut estado),
            INVALIDO
        );
        assert_eq!(mbrlen(b"x".as_ptr(), 0, &mut estado), INCOMPLETO);
        assert_eq!(mbtowc(&mut lido, bytes.as_ptr(), 3), 3);
        assert_eq!(mbtowc(&mut lido, bytes.as_ptr(), 2), -1);
        assert_eq!(mbtowc(&mut lido, std::ptr::null(), 0), 0);
    }
}

#[test]
fn textos_inteiros_de_utf8_para_largo() {
    let texto = "a€b\0".as_bytes();
    let mut destino = [9u32; 6];
    let mut origem = texto.as_ptr();
    let mut estado = VAZIO;
    // SAFETY: o texto termina em NUL e as saídas são locais.
    unsafe {
        assert_eq!(
            mbsrtowcs(std::ptr::null_mut(), &mut origem, 0, &mut estado),
            3
        );
        assert_eq!(origem, texto.as_ptr());
        assert_eq!(
            mbsrtowcs(destino.as_mut_ptr(), &mut origem, 6, &mut estado),
            3
        );
        assert!(origem.is_null());
        assert_eq!(destino, [0x61, 0x20AC, 0x62, 0, 9, 9]);
        // Sem espaço para tudo, a origem fica no caractere que faltou.
        origem = texto.as_ptr();
        assert_eq!(
            mbsnrtowcs(destino.as_mut_ptr(), &mut origem, 5, 2, &mut estado),
            2
        );
        assert_eq!(origem, texto.as_ptr().add(4));
        // Um caractere cortado pelo limite de bytes é erro.
        origem = texto.as_ptr();
        assert_eq!(
            mbsnrtowcs(destino.as_mut_ptr(), &mut origem, 2, 6, &mut estado),
            INVALIDO
        );
        assert_eq!(origem, texto.as_ptr().add(2));
    }
}

#[test]
fn de_largo_para_utf8() {
    let mut bytes = [0u8; 8];
    // SAFETY: destinos locais com espaço para um caractere.
    unsafe {
        assert_eq!(wcrtomb(bytes.as_mut_ptr(), 0x20AC, std::ptr::null_mut()), 3);
        assert_eq!(&bytes[..3], "€".as_bytes());
        assert_eq!(
            wcrtomb(std::ptr::null_mut(), 0x20AC, std::ptr::null_mut()),
            1
        );
        assert_eq!(
            wcrtomb(bytes.as_mut_ptr(), 0x20_0000, std::ptr::null_mut()),
            INVALIDO
        );
        let texto: Vec<u32> = "a€b\0".chars().map(u32::from).collect();
        let mut origem = texto.as_ptr();
        let mut estado = VAZIO;
        assert_eq!(
            wcsnrtombs(std::ptr::null_mut(), &mut origem, 9, 0, &mut estado),
            5
        );
        assert_eq!(
            wcsnrtombs(bytes.as_mut_ptr(), &mut origem, 9, 3, &mut estado),
            1
        );
        assert_eq!(origem, texto.as_ptr().add(1));
        assert_eq!(
            wcsnrtombs(bytes.as_mut_ptr(), &mut origem, 9, 8, &mut estado),
            4
        );
        assert!(origem.is_null());
        assert_eq!(&bytes[..5], "€b\0".as_bytes());
    }
}

#[test]
fn classes_e_caixa() {
    // Caractere e as classes a que pertence: a, b, c, d, l, p (print), t (punct), s, u, x.
    let casos: [(char, &str); 18] = [
        ('a', "alpx"),
        ('Z', "apu"),
        ('7', "dpx"),
        (' ', "bps"),
        ('\t', "bcs"),
        ('\n', "cs"),
        ('$', "pt"),
        ('\u{7F}', "c"),
        ('é', "alp"),
        ('Ç', "apu"),
        ('٣', "dpx"),
        ('€', "p"),
        ('¿', "pt"),
        ('\u{85}', "cs"),
        ('\u{A0}', "bps"),
        ('\u{2028}', "s"),
        ('中', "ap"),
        ('\u{378}', ""),
    ];
    let classes: [(char, extern "C" fn(u32) -> i32); 10] = [
        ('a', iswalpha),
        ('b', iswblank),
        ('c', iswcntrl),
        ('d', iswdigit),
        ('l', iswlower),
        ('p', iswprint),
        ('t', iswpunct),
        ('s', iswspace),
        ('u', iswupper),
        ('x', iswxdigit),
    ];
    for (caractere, esperadas) in casos {
        let achadas: String = classes
            .iter()
            .filter(|(_, funcao)| funcao(u32::from(caractere)) != 0)
            .map(|(letra, _)| *letra)
            .collect();
        let ordenar = |texto: &str| {
            let mut letras: Vec<char> = texto.chars().collect();
            letras.sort_unstable();
            letras
        };
        assert_eq!(ordenar(&achadas), ordenar(esperadas), "{caractere:?}");
    }
    assert_eq!(iswalpha(FIM), 0);
    for (caractere, minuscula, maiuscula) in [
        ('A', 'a', 'A'),
        ('ç', 'ç', 'Ç'),
        ('ß', 'ß', 'ß'),
        ('Я', 'я', 'Я'),
        ('1', '1', '1'),
    ] {
        assert_eq!(towlower(u32::from(caractere)), u32::from(minuscula));
        assert_eq!(towupper(u32::from(caractere)), u32::from(maiuscula));
    }
    assert_eq!(towupper(FIM), FIM);
}

#[test]
fn um_byte_e_um_caractere() {
    assert_eq!(btowc(0x41), 0x41);
    assert_eq!(btowc(0x80), FIM);
    assert_eq!(btowc(-1), FIM);
    assert_eq!(wctob(0x7F), 0x7F);
    assert_eq!(wctob(0x80), -1);
}

#[test]
fn texto_largo() {
    let a: Vec<u32> = vec![1, 0xFFFF_FFFF, 3, 0];
    let b: Vec<u32> = vec![1, 2, 3, 0];
    let mut destino = [9u32; 3];
    // SAFETY: vetores terminados em NUL, lidos no tamanho deles.
    unsafe {
        assert_eq!(wcslen(a.as_ptr()), 3);
        assert_eq!(wmemchr(a.as_ptr(), 3, 4), a.as_ptr().add(2));
        assert!(wmemchr(a.as_ptr(), 7, 4).is_null());
        // Sem sinal: 0xFFFFFFFF é o maior.
        assert_eq!(wmemcmp(a.as_ptr(), b.as_ptr(), 4), 1);
        assert_eq!(wmemcmp(a.as_ptr(), b.as_ptr(), 1), 0);
        assert_eq!(wcscoll(b.as_ptr(), a.as_ptr()), -1);
        assert_eq!(wcsxfrm(destino.as_mut_ptr(), b.as_ptr(), 3), 3);
        assert_eq!(destino, [1, 2, 0]);
    }
}
