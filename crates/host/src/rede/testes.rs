// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

const APP: Regras = Regras {
    internet: true,
    fora: true,
    aqui: true,
    app: true,
};
const PROGRAMA: Regras = Regras { app: false, ..APP };

fn wifi(interface: &str) -> Rede {
    Rede {
        interface: interface.to_owned(),
        transporte: Transporte::WiFi,
        tarifada: false,
        enderecos: vec![endereco("192.0.2.7", 24)],
        roteadores: vec![ip("192.0.2.1")],
    }
}

fn ip(texto: &str) -> IpAddr {
    texto.parse().unwrap()
}

fn endereco(texto: &str, prefixo: u8) -> Endereco {
    Endereco {
        ip: ip(texto),
        prefixo,
    }
}

#[test]
fn sem_a_permissao_nenhum_socket_de_internet() {
    assert_eq!(APP.criar(), Ok(()));
    let sem = Regras {
        internet: false,
        ..APP
    };
    assert_eq!(sem.criar(), Err(libc::EPERM));
}

#[test]
fn para_fora_so_com_rede() {
    let sem_rede = Regras { fora: false, ..APP };
    assert_eq!(APP.alcancar(Lugar::Fora), Ok(()));
    assert_eq!(sem_rede.alcancar(Lugar::Fora), Err(libc::ENETUNREACH));
    assert_eq!(sem_rede.alcancar(Lugar::EsteComputador), Ok(()));
    // A rede dos testes passa por este computador, e cai com ele.
    let dos_testes = Regras {
        aqui: false,
        ..sem_rede
    };
    assert_eq!(
        dos_testes.alcancar(Lugar::EsteComputador),
        Err(libc::ENETUNREACH)
    );
}

#[test]
fn o_app_nao_escolhe_porta_e_o_programa_da_vm_so_neste_computador() {
    use Ligacao::{Ligar, NoPrimeiroEnvio, Recusar};
    use Lugar::{EsteComputador, Fora};
    let recusar = Recusar(libc::EACCES);
    for (lugar, qualquer, porta, do_app, do_programa) in [
        (EsteComputador, true, 0, NoPrimeiroEnvio, NoPrimeiroEnvio),
        (EsteComputador, true, 8080, recusar, recusar),
        (EsteComputador, false, 0, recusar, Ligar),
        (EsteComputador, false, 8080, recusar, Ligar),
        (Fora, false, 0, recusar, recusar),
        (Fora, false, 8080, recusar, recusar),
    ] {
        let caso = format!("{lugar:?} qualquer={qualquer} porta={porta}");
        assert_eq!(APP.ligar(lugar, qualquer, porta), do_app, "app: {caso}");
        assert_eq!(
            PROGRAMA.ligar(lugar, qualquer, porta),
            do_programa,
            "{caso}"
        );
    }
}

#[test]
fn o_app_nao_escuta_e_o_programa_da_vm_so_neste_computador() {
    for (lugar, qualquer, programa) in [
        (Lugar::EsteComputador, false, Ok(())),
        (Lugar::EsteComputador, true, Err(libc::EACCES)),
        (Lugar::Fora, false, Err(libc::EACCES)),
    ] {
        assert_eq!(APP.escutar(lugar, qualquer), Err(libc::EACCES));
        assert_eq!(PROGRAMA.escutar(lugar, qualquer), programa);
    }
}

#[test]
fn quem_espera_acorda_so_quando_a_rede_muda() {
    let vigia = Arc::new(Vigia::novo());
    let (avisar, avisos) = mpsc::channel();
    let quem_espera = std::thread::spawn({
        let vigia = Arc::clone(&vigia);
        move || {
            let mut versao = 0;
            while versao < 3 {
                let vista = vigia.esperar(versao).clone();
                versao = vista.versao;
                avisar.send(vista.rede).unwrap();
            }
        }
    });
    let prazo = Duration::from_secs(10);
    vigia.definir(Some(wifi("en0")));
    assert_eq!(avisos.recv_timeout(prazo), Ok(Some(wifi("en0"))));
    // A mesma rede de novo não é uma mudança.
    vigia.definir(Some(wifi("en0")));
    vigia.definir(None);
    assert_eq!(avisos.recv_timeout(prazo), Ok(None));
    assert!(!vigia.ha_rede());
    vigia.definir(Some(wifi("en1")));
    assert_eq!(avisos.recv_timeout(prazo), Ok(Some(wifi("en1"))));
    quem_espera.join().unwrap();
    assert!(vigia.ha_rede());
}

#[test]
fn a_mesma_rede_mantem_o_numero() {
    let primeira = Situacao::default().seguinte(Some(wifi("en0"))).unwrap();
    assert_eq!((primeira.versao, primeira.numero), (1, 100));
    assert_eq!(primeira.seguinte(Some(wifi("en0"))), None);
    let tarifada = Rede {
        tarifada: true,
        ..wifi("en0")
    };
    let paga = primeira.seguinte(Some(tarifada)).unwrap();
    assert_eq!((paga.versao, paga.numero), (2, 100));
    let caiu = paga.seguinte(None).unwrap();
    assert_eq!((caiu.versao, caiu.numero), (3, 100));
    let voltou = caiu.seguinte(Some(wifi("en0"))).unwrap();
    assert_eq!((voltou.versao, voltou.numero), (4, 101));
    let outra = voltou.seguinte(Some(wifi("en1"))).unwrap();
    assert_eq!((outra.versao, outra.numero), (5, 102));
    // Um computador que já começa sem rede também responde.
    assert_eq!(Situacao::default().seguinte(None).unwrap().versao, 1);
}

/// A mesma interface pode estar em outra rede: outro Wi-Fi, ou o mesmo depois de dormir.
#[test]
fn outro_endereco_ou_outro_roteador_e_outra_rede() {
    let com = |enderecos: &[&str], roteadores: &[&str]| Rede {
        enderecos: enderecos.iter().map(|e| endereco(e, 24)).collect(),
        roteadores: roteadores.iter().map(|r| ip(r)).collect(),
        ..wifi("en0")
    };
    let antes = com(&["192.0.2.7", "fe80::1", "2001:db8::1"], &["192.0.2.1"]);
    let primeira = Situacao::default().seguinte(Some(antes)).unwrap();
    for (agora, numero) in [
        // O IPv6 troca o endereço temporário, e o roteador dele aparece depois.
        (com(&["192.0.2.7", "2001:db8::2"], &["192.0.2.1"]), 100),
        (com(&["192.0.2.7"], &["192.0.2.1", "fe80::9"]), 100),
        // O roteador entrega outro endereço IPv4, e o IPv6 é o de antes.
        (com(&["192.0.2.8", "2001:db8::1"], &["192.0.2.1"]), 100),
        (com(&["192.0.2.8", "fe80::1"], &["192.0.2.1"]), 101),
        (com(&["192.0.2.7"], &["192.0.2.254"]), 101),
        (com(&["198.51.100.7", "fe80::1"], &["198.51.100.1"]), 101),
    ] {
        let seguinte = primeira.seguinte(Some(agora.clone())).unwrap();
        assert_eq!((seguinte.versao, seguinte.numero), (2, numero), "{agora:?}");
    }
}

#[test]
fn as_conexoes_que_a_rede_leva_embora() {
    let situacao = |numero, rede: Option<Rede>| Situacao {
        versao: 1,
        numero,
        rede,
    };
    let em = situacao(100, Some(wifi("en0")));
    let outro_roteador = situacao(
        101,
        Some(Rede {
            roteadores: vec![ip("192.0.2.254")],
            ..wifi("en0")
        }),
    );
    let sem_rede = situacao(100, None);
    let pelo_cabo = situacao(101, Some(wifi("en1")));
    let vivos = [ip("192.0.2.7"), ip("198.51.100.7"), ip("fe80::1")];
    for (local, agora, acabou) in [
        ("192.0.2.7", &em, false),
        // O endereço saiu, mesmo o de outra interface, como a de um túnel.
        ("192.0.2.8", &em, true),
        ("198.51.100.7", &em, false),
        ("fe80:4::1", &em, false),
        ("192.0.2.7", &sem_rede, true),
        ("198.51.100.7", &sem_rede, true),
        ("192.0.2.7", &outro_roteador, true),
        ("198.51.100.7", &outro_roteador, false),
        // O Wi-Fi continua ligado depois de o cabo tomar a frente dele.
        ("192.0.2.7", &pelo_cabo, false),
        // O socket que ainda não foi usado não é de rede nenhuma.
        ("0.0.0.0", &sem_rede, false),
        ("::", &em, false),
    ] {
        let resposta = perdido(ip(local), &em, agora, &vivos);
        assert_eq!(resposta, acabou, "{local} com {agora:?}");
    }
}

fn caminho(estado: i32, interfaces: &[(&str, i32)]) -> do_sistema::Caminho {
    do_sistema::Caminho {
        estado,
        interfaces: interfaces.iter().map(|(n, t)| ((*n).into(), *t)).collect(),
        ..do_sistema::Caminho::default()
    }
}

#[test]
fn a_rede_de_cada_caminho_do_mac() {
    const WI_FI: (&str, i32) = ("en0", 1);
    const TUNEL: (&str, i32) = ("utun4", 0);
    for (lido, esperada) in [
        (caminho(1, &[WI_FI]), Some(("en0", Transporte::WiFi))),
        (
            caminho(1, &[("en5", 3), WI_FI]),
            Some(("en5", Transporte::Cabo)),
        ),
        (
            caminho(1, &[("pdp_ip0", 2)]),
            Some(("pdp_ip0", Transporte::Celular)),
        ),
        // Com a VPN ligada, o caminho traz o túnel e depois a interface por onde ele passa.
        (
            caminho(1, &[TUNEL, WI_FI]),
            Some(("utun4", Transporte::Cabo)),
        ),
        (caminho(2, &[WI_FI]), None),
        // A VPN sob demanda liga quando a conexão é tentada.
        (caminho(3, &[WI_FI]), Some(("en0", Transporte::WiFi))),
        (caminho(3, &[]), Some(("", Transporte::Cabo))),
    ] {
        let rede = lido.rede(|_| Vec::new());
        let achada = rede.as_ref().map(|r| (r.interface.as_str(), r.transporte));
        assert_eq!(achada, esperada, "{lido:?}");
    }
}

#[test]
fn os_enderecos_das_interfaces() {
    let locais = do_sistema::enderecos("lo0");
    assert!(locais.contains(&endereco("127.0.0.1", 8)), "{locais:?}");
    assert!(locais.contains(&endereco("::1", 128)), "{locais:?}");
    // O número da interface não aparece no endereço de enlace.
    assert!(locais.contains(&endereco("fe80::1", 64)), "{locais:?}");
    assert!(do_sistema::todos_os_enderecos().contains(&ip("::1")));
    assert_eq!(do_sistema::enderecos("nenhuma9"), []);
}

/// O monitor responde, com ou sem rede neste Mac; com ela, diz por qual interface e com que endereço.
#[test]
fn o_mac_diz_a_rede_que_tem() {
    let (avisar, avisos) = mpsc::channel();
    do_sistema::acompanhar(move |rede| {
        // Depois do teste, ninguém mais ouve.
        let _ = avisar.send(rede);
    });
    let rede = avisos.recv_timeout(Duration::from_secs(10)).unwrap();
    if let Some(rede) = rede {
        assert!(!rede.interface.is_empty() && !rede.enderecos.is_empty());
    }
}
