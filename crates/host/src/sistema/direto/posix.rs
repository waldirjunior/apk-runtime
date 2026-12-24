// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As funções diretas da libc e da libm no macOS e no Linux.

use std::ffi::c_void;

macro_rules! direto {
    ($($nome:ident),+ $(,)?) => {
        unsafe extern "C" {
            $(fn $nome();)+
        }

        /// O nome e o endereço de cada função.
        pub fn funcoes() -> Vec<(&'static str, usize)> {
            vec![$((stringify!($nome), $nome as *const c_void as usize)),+]
        }
    };
}

pub mod da_libc {
    use super::c_void;

    direto!(
        bsearch, free, ldexp, lldiv, memchr, memcmp, memcpy, memmove, memset, qsort, strchr,
        strcmp, strlen, strncat, strncmp, strncpy, strnlen, strrchr, strstr,
    );
}

pub mod da_libm {
    use super::c_void;

    direto!(
        acos, acosf, acosh, asin, asinh, atan, atan2, atan2f, atanf, atanh, cbrt, ceil, cos, cosf,
        cosh, erfcf, exp, exp2, expf, expm1, expm1f, floor, fmod, fmodf, frexp, hypot, hypotf, log,
        log10, log1p, log2, logf, modf, nan, nanf, nextafter, nextafterf, pow, powf, remainder,
        remainderf, sin, sinf, sinh, sqrt, tan, tanf, tanh, tanhf, trunc,
    );
}
