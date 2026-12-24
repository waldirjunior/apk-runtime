// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As teclas do macOS como teclas do Android (Degrau 1, D1.7). A tecla que não produz texto (Enter,
//! Backspace, Tab, Esc, setas, funções) é reconhecida pela posição dela no teclado, o código virtual
//! do macOS (`kVK_*`, os do Carbon `HIToolbox/Events.h`). A que produz texto só chega ao app como
//! tecla num atalho (Ctrl+C), e aí vale o caractere do layout em uso, não a posição. Os nomes do
//! Android são os `AKEYCODE_*` do NDK.

use crate::mapa_de_teclas::codigo_do_ndk;

const SEM_TEXTO: &[(u16, &str)] = &[
    (0x24, "ENTER"),
    (0x4c, "NUMPAD_ENTER"),
    (0x30, "TAB"),
    (0x33, "DEL"),
    (0x75, "FORWARD_DEL"),
    (0x35, "ESCAPE"),
    (0x7b, "DPAD_LEFT"),
    (0x7c, "DPAD_RIGHT"),
    (0x7d, "DPAD_DOWN"),
    (0x7e, "DPAD_UP"),
    (0x73, "MOVE_HOME"),
    (0x77, "MOVE_END"),
    (0x74, "PAGE_UP"),
    (0x79, "PAGE_DOWN"),
    // A tecla Help fica no lugar do Insert.
    (0x72, "INSERT"),
    (0x7a, "F1"),
    (0x78, "F2"),
    (0x63, "F3"),
    (0x76, "F4"),
    (0x60, "F5"),
    (0x61, "F6"),
    (0x62, "F7"),
    (0x64, "F8"),
    (0x65, "F9"),
    (0x6d, "F10"),
    (0x67, "F11"),
    (0x6f, "F12"),
    (0x6e, "MENU"),
];

const COM_NOME: &[(char, &str)] = &[
    (' ', "SPACE"),
    (',', "COMMA"),
    ('.', "PERIOD"),
    ('-', "MINUS"),
    ('=', "EQUALS"),
    ('[', "LEFT_BRACKET"),
    (']', "RIGHT_BRACKET"),
    ('\\', "BACKSLASH"),
    (';', "SEMICOLON"),
    ('\'', "APOSTROPHE"),
    ('/', "SLASH"),
    ('`', "GRAVE"),
    ('+', "PLUS"),
    ('*', "STAR"),
    ('#', "POUND"),
    ('@', "AT"),
];

/// O código do Android da tecla que não produz texto, pela posição; nulo se ela produz.
pub fn tecla_sem_texto(codigo_do_macos: u16) -> Option<i32> {
    SEM_TEXTO
        .iter()
        .find(|(macos, _)| *macos == codigo_do_macos)
        .map(|(_, nome)| codigo_do_ndk(nome))
}

/// O código do Android da tecla que produz o caractere no layout em uso; nulo se o Android não tem
/// tecla para ele.
pub fn tecla_do_caractere(caractere: char) -> Option<i32> {
    if caractere.is_ascii_alphanumeric() {
        return Some(codigo_do_ndk(
            caractere.to_ascii_uppercase().encode_utf8(&mut [0; 4]),
        ));
    }
    COM_NOME
        .iter()
        .find(|(c, _)| *c == caractere)
        .map(|(_, nome)| codigo_do_ndk(nome))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn toda_tecla_das_tabelas_existe_no_ndk() {
        for (macos, nome) in SEM_TEXTO {
            assert_eq!(tecla_sem_texto(*macos), Some(codigo_do_ndk(nome)));
        }
        for (caractere, nome) in COM_NOME {
            assert_eq!(tecla_do_caractere(*caractere), Some(codigo_do_ndk(nome)));
        }
    }

    #[test]
    fn os_codigos_do_android() {
        assert_eq!(tecla_sem_texto(0x24), Some(66), "KEYCODE_ENTER");
        assert_eq!(tecla_sem_texto(0x33), Some(67), "KEYCODE_DEL");
        assert_eq!(tecla_sem_texto(0x08), None, "a tecla C produz texto");
        assert_eq!(tecla_sem_texto(0x31), None, "o espaço produz texto");
        assert_eq!(tecla_do_caractere('c'), Some(31), "KEYCODE_C");
        assert_eq!(tecla_do_caractere('C'), Some(31));
        assert_eq!(tecla_do_caractere('0'), Some(7), "KEYCODE_0");
        assert_eq!(tecla_do_caractere('ç'), None);
    }
}
