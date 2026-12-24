// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O calendário do UTC na libc.

/// Os campos de `struct tm` até o dia do ano; `None` se o ano não couber.
pub fn campos_do_utc(segundos: i64) -> Option<[i32; 8]> {
    let mut tm = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: entrada e saída são locais; com retorno não nulo, a estrutura foi preenchida.
    let tm = unsafe {
        if libc::gmtime_r(&segundos, tm.as_mut_ptr()).is_null() {
            return None;
        }
        tm.assume_init()
    };
    Some([
        tm.tm_sec, tm.tm_min, tm.tm_hour, tm.tm_mday, tm.tm_mon, tm.tm_year, tm.tm_wday, tm.tm_yday,
    ])
}

/// Os segundos desde 1970 de uma data em UTC, com os campos fora da faixa normalizados; `None` se ela
/// não couber.
pub fn utc_dos_campos([segundo, minuto, hora, dia, mes, ano]: [i32; 6]) -> Option<i64> {
    // SAFETY: a estrutura só tem números e um ponteiro, que pode ser nulo.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_sec = segundo;
    tm.tm_min = minuto;
    tm.tm_hour = hora;
    tm.tm_mday = dia;
    tm.tm_mon = mes;
    tm.tm_year = ano;
    // SAFETY: a estrutura é local, e o timegm a normaliza.
    let segundos = unsafe { libc::timegm(&mut tm) };
    // -1 também é o último segundo de 1969.
    (segundos != -1 || (tm.tm_year, tm.tm_yday) == (69, 364)).then_some(segundos)
}
