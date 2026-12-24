// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::ffi::CStr;
use std::sync::mpsc;

use super::*;

fn zona(nome: &str) -> Zona {
    Zona::de_nome(nome).unwrap()
}

fn sigla(calendario: &Calendario) -> &str {
    // SAFETY: a sigla é um texto terminado em NUL que nunca é solto.
    unsafe { CStr::from_ptr(calendario.sigla) }
        .to_str()
        .unwrap()
}

#[test]
fn a_hora_do_fuso_com_e_sem_horario_de_verao() {
    // 2026-12-22 12:05:09 e 2026-06-21 00:00:00, em UTC.
    for (nome, segundos, dia_hora_minuto, verao, diferenca, esperada) in [
        ("GMT", 1_797_941_109, [22, 12, 5], 0, 0, "GMT"),
        (
            "America/Sao_Paulo",
            1_797_941_109,
            [22, 9, 5],
            0,
            -10_800,
            "GMT-3",
        ),
        (
            "America/New_York",
            1_797_941_109,
            [22, 7, 5],
            0,
            -18_000,
            "EST",
        ),
        (
            "America/New_York",
            1_782_000_000,
            [20, 20, 0],
            1,
            -14_400,
            "EDT",
        ),
        (
            "Asia/Kolkata",
            1_782_000_000,
            [21, 5, 30],
            0,
            19_800,
            "GMT+5:30",
        ),
    ] {
        let visto = zona(nome).no_calendario(segundos).unwrap();
        let [_, minuto, hora, dia, _, _, _, _, de_verao] = visto.campos;
        assert_eq!([dia, hora, minuto], dia_hora_minuto, "{nome}");
        assert_eq!(
            (de_verao, visto.diferenca_do_utc, sigla(&visto)),
            (verao, diferenca, esperada),
            "{nome}"
        );
        assert_eq!(zona(nome).do_calendario(visto.campos), Some(segundos));
    }
    assert!(zona("GMT").no_calendario(i64::MAX).is_none());
    assert!(zona("GMT").no_calendario(i64::MIN).is_none());
    assert!(Zona::de_nome("Lugar/Nenhum").is_none());
}

/// Em Nova York, em 2026, o relógio pula das 2h às 3h em 8 de março e volta das 2h à 1h em 1º de
/// novembro.
#[test]
fn a_hora_que_falta_e_a_que_se_repete() {
    let nova_york = zona("America/New_York");
    let data = |mes, dia, hora, de_verao| [0, 30, hora, dia, mes, 126, 0, 0, de_verao];
    // 07:30 UTC: 3h30, a hora que falta uma hora adiante.
    assert_eq!(
        nova_york.do_calendario(data(2, 8, 2, -1)),
        Some(1_772_955_000)
    );
    let primeira = 1_793_511_000;
    for (de_verao, esperado) in [(1, primeira), (0, primeira + 3600), (-1, primeira)] {
        assert_eq!(
            nova_york.do_calendario(data(10, 1, 1, de_verao)),
            Some(esperado),
            "{de_verao}"
        );
    }
    assert_eq!(
        zona("GMT").do_calendario([59, 59, 23, 31, 11, 69, 0, 0, 0]),
        Some(-1)
    );
}

/// Só confere que o Mac responde antes de a função voltar: qual é o fuso dele não conta.
#[test]
fn o_mac_diz_o_fuso_que_tem() {
    let (avisar, avisos) = mpsc::channel();
    zona::acompanhar(move |zona| {
        // Depois do teste, ninguém mais ouve.
        let _ = avisar.send(zona.nome().to_owned());
    });
    assert!(!avisos.try_recv().unwrap().is_empty());
}
