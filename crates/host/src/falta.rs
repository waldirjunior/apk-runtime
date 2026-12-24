// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que um sistema ainda não tem ([ADR 0050]). A função existe em todos, para o Runtime compilar, e
//! falha com o nome dela quando é chamada: nunca responde como se tivesse feito.
//!
//! [ADR 0050]: ../../../docs/adr/0050-host-em-parte-comum-e-uma-por-sistema.md

use std::io;

const SISTEMA: &str = if cfg!(target_os = "windows") {
    "Windows"
} else if cfg!(target_os = "linux") {
    "Linux"
} else {
    "macOS"
};

/// O erro de uma função que falta e leva texto no erro.
pub trait Falta {
    fn falta(funcao: &str) -> Self;
}

impl Falta for String {
    fn falta(funcao: &str) -> String {
        format!("{funcao}: não existe no {SISTEMA} nesta versão do Runtime")
    }
}

impl Falta for io::Error {
    fn falta(funcao: &str) -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, String::falta(funcao))
    }
}

/// Para a thread que chamou uma função que falta e não tem como dizer isso no erro. Numa função
/// chamada por C, encerra o processo.
pub fn parar(funcao: &str) -> ! {
    panic!("{}", String::falta(funcao))
}

/// Como [`parar`], para o que depende do processador, e não do sistema.
pub fn parar_no_processador(funcao: &str) -> ! {
    panic!(
        "{funcao}: não existe em {} nesta versão do Runtime",
        std::env::consts::ARCH
    )
}

/// Funções da área que faltam no sistema: `falta! { "area"; pub fn nome(a: Tipo) -> Retorno; }`. As que
/// levam texto no erro vêm depois de `com_erro`, e devolvem o erro; as outras param.
#[cfg(any(test, not(target_os = "macos")))]
macro_rules! falta {
    ($area:literal $(com_erro)?;) => {};
    ($area:literal; $v:vis unsafe fn $nome:ident($($a:ident: $t:ty),* $(,)?) $(-> $r:ty)?; $($resto:tt)*) => {
        $v unsafe fn $nome($($a: $t),*) $(-> $r)? {
            $(let _ = $a;)*
            $crate::falta::parar(concat!($area, "::", stringify!($nome)))
        }
        falta! { $area; $($resto)* }
    };
    ($area:literal; $v:vis fn $nome:ident($($a:ident: $t:ty),* $(,)?) $(-> $r:ty)?; $($resto:tt)*) => {
        $v fn $nome($($a: $t),*) $(-> $r)? {
            $(let _ = $a;)*
            $crate::falta::parar(concat!($area, "::", stringify!($nome)))
        }
        falta! { $area; $($resto)* }
    };
    ($area:literal com_erro; $v:vis unsafe fn $nome:ident($($a:ident: $t:ty),* $(,)?) -> $r:ty; $($resto:tt)*) => {
        $v unsafe fn $nome($($a: $t),*) -> $r {
            $(let _ = $a;)*
            Err($crate::falta::Falta::falta(concat!($area, "::", stringify!($nome))))
        }
        falta! { $area com_erro; $($resto)* }
    };
    ($area:literal com_erro; $v:vis fn $nome:ident($($a:ident: $t:ty),* $(,)?) -> $r:ty; $($resto:tt)*) => {
        $v fn $nome($($a: $t),*) -> $r {
            $(let _ = $a;)*
            Err($crate::falta::Falta::falta(concat!($area, "::", stringify!($nome))))
        }
        falta! { $area com_erro; $($resto)* }
    };
}
#[cfg(any(test, not(target_os = "macos")))]
pub(crate) use falta;

#[cfg(test)]
mod testes {
    use super::*;

    falta! {
        "area com_nome";
        fn sem_texto(numero: i32) -> Result<(), i32>;
        unsafe fn insegura(ponteiro: *const u8);
    }

    falta! {
        "area com_nome" com_erro;
        fn de_io(numero: i32) -> io::Result<()>;
        unsafe fn de_texto() -> Result<u8, String>;
    }

    fn motivo(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
        *std::panic::catch_unwind(f)
            .unwrap_err()
            .downcast::<String>()
            .unwrap()
    }

    #[test]
    fn o_que_falta_diz_o_nome_e_o_sistema() {
        let texto = |nome: &str| {
            format!("area com_nome::{nome}: não existe no {SISTEMA} nesta versão do Runtime")
        };
        assert_eq!(motivo(|| sem_texto(1).unwrap()), texto("sem_texto"));
        // SAFETY: a função que falta não usa o ponteiro.
        let insegura = motivo(|| unsafe { insegura(std::ptr::null()) });
        assert_eq!(insegura, texto("insegura"));
        let erro = de_io(1).unwrap_err();
        assert_eq!(erro.kind(), io::ErrorKind::Unsupported);
        assert_eq!(erro.to_string(), texto("de_io"));
        // SAFETY: não há pré-condição.
        assert_eq!(unsafe { de_texto() }, Err(texto("de_texto")));
        let no_processador = motivo(|| parar_no_processador("entrada"));
        assert!(no_processador.starts_with("entrada: não existe em "));
    }
}
