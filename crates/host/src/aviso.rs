// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Um aviso do Runtime ao usuário, com um botão, que não espera resposta. Só para quem abriu o app sem
//! um terminal, onde a saída de erro não aparece.

#[cfg(target_os = "macos")]
pub fn mostrar(titulo: &str, texto: &str) {
    use std::ffi::c_void;
    use std::ptr;

    use objc2::rc::Retained;
    use objc2_foundation::NSString;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFUserNotificationDisplayNotice(
            prazo: f64,
            sinalizadores: usize,
            icone: *const c_void,
            som: *const c_void,
            traducoes: *const c_void,
            titulo: *const c_void,
            texto: *const c_void,
            botao: *const c_void,
        ) -> i32;
    }

    let [titulo, texto] = [titulo, texto].map(NSString::from_str);
    // SAFETY: os textos vivem até o fim da chamada e são os mesmos objetos para a CoreFoundation; os
    // demais argumentos podem ser nulos.
    unsafe {
        CFUserNotificationDisplayNotice(
            0.0,
            0,
            ptr::null(),
            ptr::null(),
            ptr::null(),
            Retained::as_ptr(&titulo).cast(),
            Retained::as_ptr(&texto).cast(),
            ptr::null(),
        )
    };
}

/// O mesmo, à espera da resposta: para o processo que não tem mais nada a fazer, e cujo fim poderia levar o
/// aviso junto.
#[cfg(target_os = "macos")]
pub fn mostrar_e_esperar(titulo: &str, texto: &str) {
    use std::ffi::c_void;
    use std::ptr;

    use objc2::rc::Retained;
    use objc2_foundation::NSString;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFUserNotificationDisplayAlert(
            prazo: f64,
            sinalizadores: usize,
            icone: *const c_void,
            som: *const c_void,
            traducoes: *const c_void,
            titulo: *const c_void,
            texto: *const c_void,
            botao: *const c_void,
            alternativo: *const c_void,
            outro: *const c_void,
            resposta: *mut usize,
        ) -> i32;
    }

    let [titulo, texto] = [titulo, texto].map(NSString::from_str);
    let mut resposta = 0;
    // SAFETY: os textos vivem até o fim da chamada e são os mesmos objetos para a CoreFoundation, a
    // resposta é gravável, e os demais argumentos podem ser nulos.
    unsafe {
        CFUserNotificationDisplayAlert(
            0.0,
            0,
            ptr::null(),
            ptr::null(),
            ptr::null(),
            Retained::as_ptr(&titulo).cast(),
            Retained::as_ptr(&texto).cast(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            &mut resposta,
        )
    };
}

#[cfg(not(target_os = "macos"))]
pub fn mostrar_e_esperar(_titulo: &str, _texto: &str) {}
