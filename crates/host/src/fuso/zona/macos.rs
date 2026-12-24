// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As regras dos fusos da base do macOS, pela CoreFoundation.

use std::ffi::{CStr, c_char, c_int, c_void};

use block2::{Block, RcBlock};
use objc2_core_foundation::{CFLocale, CFRetained, CFString, CFTimeZone, CFTimeZoneNameStyle};

pub use super::posix::*;

/// Os segundos de 1970 a 2001, a época da CoreFoundation.
const DE_1970_A_2001: i64 = 978_307_200;
/// O aviso do macOS de que o fuso é outro, o mesmo que a libc dele acompanha.
const AVISO_DO_MAC: &CStr = c"com.apple.system.timezone";

unsafe extern "C" {
    fn dispatch_queue_create(nome: *const c_char, atributos: *mut c_void) -> *mut c_void;
    fn notify_register_dispatch(
        nome: *const c_char,
        registro: *mut c_int,
        fila: *mut c_void,
        tratar: &Block<dyn Fn(c_int)>,
    ) -> u32;
}

pub struct Regras(CFRetained<CFTimeZone>);

// SAFETY: um CFTimeZone não muda depois de criado, e a CoreFoundation o deixa usar em qualquer thread.
unsafe impl Send for Regras {}

impl Regras {
    /// As do fuso com o nome da base da IANA.
    pub fn de_nome(nome: &str) -> Option<Regras> {
        CFTimeZone::with_name(None, Some(&CFString::from_str(nome)), false).map(Regras)
    }

    pub fn nome(&self) -> String {
        self.0.name().map(|n| n.to_string()).unwrap_or_default()
    }

    /// As siglas do horário padrão e do de verão, em inglês, como as da libc do Android: na língua do
    /// Mac, o mesmo fuso teria outra.
    pub fn siglas(&self) -> [String; 2] {
        let ingles = CFLocale::new(None, Some(&CFString::from_static_str("en_US")));
        [
            CFTimeZoneNameStyle::ShortStandard,
            CFTimeZoneNameStyle::ShortDaylightSaving,
        ]
        .map(|estilo| {
            let texto = self.0.localized_name(estilo, ingles.as_deref());
            texto.map(|t| t.to_string()).unwrap_or_default()
        })
    }

    pub fn diferenca_do_utc(&self, segundos: i64) -> i64 {
        self.0.seconds_from_gmt((segundos - DE_1970_A_2001) as f64) as i64
    }

    pub fn de_verao(&self, segundos: i64) -> bool {
        self.0
            .is_daylight_saving_time((segundos - DE_1970_A_2001) as f64)
    }
}

/// Chama `mudou` com as regras do fuso do Mac, antes de voltar, e a cada mudança, até o fim do
/// processo.
pub fn acompanhar(mudou: impl Fn(Regras) + Clone + 'static) {
    let avisar = move || {
        CFTimeZone::reset_system();
        if let Some(regras) = CFTimeZone::system() {
            mudou(Regras(regras));
        }
    };
    let tratar = RcBlock::new({
        let avisar = avisar.clone();
        move |_: c_int| avisar()
    });
    let mut registro = 0;
    // SAFETY: a fila e o registro vivem até o fim do processo; o sistema copia o bloco, que só usa
    // valores que são dele.
    unsafe {
        notify_register_dispatch(
            AVISO_DO_MAC.as_ptr(),
            &mut registro,
            dispatch_queue_create(c"apkruntime.fuso".as_ptr(), std::ptr::null_mut()),
            &tratar,
        );
    }
    avisar();
}
