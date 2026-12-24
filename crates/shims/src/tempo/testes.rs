// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::mem::offset_of;

use super::*;
use crate::de_teste;

#[test]
fn relogios_do_android() {
    // SAFETY: destinos locais.
    unsafe {
        for relogio in 0..=7 {
            let mut antes = Instante::default();
            let mut depois = Instante::default();
            assert_eq!(clock_gettime(relogio, &mut antes), 0, "{relogio}");
            assert_eq!(clock_gettime(relogio, &mut depois), 0);
            assert!((antes.segundos, antes.nanos) <= (depois.segundos, depois.nanos));
        }
        let mut instante = Instante::default();
        errno::definir(0);
        assert_eq!(clock_gettime(99, &mut instante), -1);
        assert_eq!(errno::atual(), EINVAL);
    }
}

#[test]
fn hora_com_microssegundos_de_oito_bytes() {
    assert_eq!(size_of::<Tempo>(), 16);
    let mut agora = Tempo {
        segundos: -1,
        micros: -1,
    };
    let mut fuso = [7, 7];
    let mut pelo_time = 0;
    // SAFETY: destinos locais.
    unsafe {
        assert_eq!(gettimeofday(&mut agora, &mut fuso), 0);
        assert_eq!(gettimeofday(std::ptr::null_mut(), std::ptr::null_mut()), 0);
        assert!(time(&mut pelo_time) >= agora.segundos);
    }
    assert!((0..1_000_000).contains(&agora.micros));
    assert_eq!(fuso, [0, 0]);
    assert!(pelo_time - agora.segundos <= 1);
}

#[test]
fn espera() {
    let pedido = |segundos, nanos| Instante { segundos, nanos };
    // SAFETY: estruturas locais.
    unsafe {
        assert_eq!(nanosleep(&pedido(0, 1000), std::ptr::null_mut()), 0);
        for invalido in [pedido(-1, 0), pedido(0, 1_000_000_000), pedido(0, -1)] {
            errno::definir(0);
            assert_eq!(nanosleep(&invalido, std::ptr::null_mut()), -1);
            assert_eq!(errno::atual(), EINVAL);
        }
    }
}

/// 2026-12-22 17:05:09, uma terça, dia 356 do ano, no fuso de três horas a menos.
fn data() -> datas::Tm {
    datas::Tm {
        segundo: 9,
        minuto: 5,
        hora: 17,
        dia: 22,
        mes: 11,
        ano: 126,
        dia_da_semana: 2,
        dia_do_ano: 355,
        horario_de_verao: 0,
        diferenca_do_utc: -10800,
        sigla: c"-03".as_ptr(),
    }
}

fn por_extenso(formato: &str, tm: &datas::Tm) -> String {
    // SAFETY: a sigla é uma string C.
    String::from_utf8(unsafe { datas::formatar(formato.as_bytes(), tm) }).unwrap()
}

#[test]
fn datas_por_extenso() {
    assert_eq!(size_of::<datas::Tm>(), 56);
    assert_eq!(offset_of!(datas::Tm, diferenca_do_utc), 40);
    let tm = data();
    for (formato, esperado) in [
        ("%A %a %B %b %h", "Tuesday Tue December Dec Dec"),
        ("%Y-%m-%d %F", "2026-12-22 2026-12-22"),
        ("%H:%M:%S %T %R", "17:05:09 17:05:09 17:05"),
        ("%I %l %k %p %P", "05  5 17 PM pm"),
        ("%c", "Tue Dec 22 17:05:09 2026"),
        ("%x %X %D", "12/22/26 17:05:09 12/22/26"),
        ("%r", "05:05:09 PM"),
        ("%v %+", "22-Dec-2026 Tue Dec 22 17:05:09 -03 2026"),
        ("%C %y %j %u %w", "20 26 356 2 2"),
        ("%U %W %V %G %g", "51 51 52 2026 26"),
        ("%z %Z", "-0300 -03"),
        ("%-m %_H %-M %0e %_j", "12 17 5 22 356"),
        ("%^a %#b %^B", "TUE dEC DECEMBER"),
        ("%Ey %Od", "26 22"),
        ("%n%t%%%q%", "\n\t%q%"),
    ] {
        assert_eq!(por_extenso(formato, &tm), esperado, "{formato}");
    }
    let fora = datas::Tm {
        mes: 12,
        dia_da_semana: 7,
        ..tm
    };
    assert_eq!(por_extenso("%a %B", &fora), "? ?");
}

#[test]
fn semana_da_iso_nas_viradas_do_ano() {
    // Ano, dia do ano (de 0) e dia da semana, com a semana e o ano da ISO.
    for (ano, dia_do_ano, dia_da_semana, esperado) in [
        (2021, 0, 5, "2020-53"),
        (2024, 364, 1, "2025-01"),
        (2023, 0, 0, "2022-52"),
        (2020, 0, 3, "2020-01"),
        (2026, 0, 4, "2026-01"),
    ] {
        let tm = datas::Tm {
            ano: ano - 1900,
            dia_do_ano,
            dia_da_semana,
            ..data()
        };
        assert_eq!(por_extenso("%G-%V", &tm), esperado);
    }
}

/// O bionic passa a data pelo `mktime`, que a lê no fuso do processo: a diferença do UTC que veio na
/// data não conta.
#[test]
fn segundos_desde_1970_no_fuso_do_processo() {
    let _fuso = de_teste::fuso();
    for segundos in [0i64, 951_782_400, -86_400, 4_107_542_400, 1_797_969_909] {
        let mut tm = data();
        // SAFETY: entrada e destino locais.
        unsafe { localtime_r(&segundos, &mut tm) };
        for diferenca_do_utc in [tm.diferenca_do_utc, 0, 34_200] {
            let tm = datas::Tm {
                diferenca_do_utc,
                ..tm
            };
            assert_eq!(por_extenso("%s", &tm), segundos.to_string());
        }
    }
}

#[test]
fn texto_que_nao_cabe() {
    let mut destino = [b'#'; 5];
    // SAFETY: o destino tem o tamanho passado.
    unsafe {
        let base = destino.as_mut_ptr();
        assert_eq!(strftime_l(base, 5, c"%Y".as_ptr(), &data()), 4);
        assert_eq!(&destino, b"2026\0");
        errno::definir(0);
        assert_eq!(strftime_l(base, 4, c"%Y".as_ptr(), &data()), 0);
        assert_eq!(errno::atual(), ERANGE);
    }
}

#[test]
fn calendario_local_confere_com_os_segundos() {
    let _fuso = de_teste::fuso();
    tzset();
    let agora = 1_797_969_909i64;
    let mut tm = data();
    // SAFETY: entrada e destino locais.
    unsafe {
        assert_eq!(localtime_r(&agora, &mut tm), &raw mut tm);
        errno::definir(0);
        assert!(localtime_r(&i64::MAX, &mut data()).is_null());
        assert_eq!(errno::atual(), EOVERFLOW);
    }
    assert_eq!(por_extenso("%s", &tm), agora.to_string());
    assert_eq!(tm.ano, 126);
}

/// O fuso é o do processo, que muda com ele aberto, e não o do Mac.
#[test]
fn o_fuso_e_o_do_processo() {
    let _fuso = de_teste::fuso();
    let agora = 1_797_941_109i64;
    let mut tm = data();
    for (fuso, hora, diferenca, sigla) in [
        ("Asia/Tokyo", 21, 32_400, "GMT+9"),
        ("America/New_York", 7, -18_000, "EST"),
        ("GMT", 12, 0, "GMT"),
    ] {
        assert!(host::fuso::sintetizar(fuso));
        tzset();
        // SAFETY: entrada e destino locais.
        unsafe { localtime_r(&agora, &mut tm) };
        assert_eq!((tm.hora, tm.diferenca_do_utc), (hora, diferenca), "{fuso}");
        assert_eq!(por_extenso("%Z", &tm), sigla);
    }
}
