// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os endereços que podem ir ao navegador: http e https, sem credencial, de um servidor público. O
//! navegador leva os cookies do usuário, e nenhum link de app precisa de um serviço deste Mac ou da rede
//! local.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::Recusa;

pub const MAIOR_ENDERECO: usize = 8 * 1024;

/// Os domínios que não saem da rede local.
const LOCAIS: [&str; 5] = ["localhost", "local", "localdomain", "internal", "home.arpa"];

/// O endereço como o sistema o lê, que é o que se abre, se ele pode ir ao navegador. O que dois leitores
/// podem entender de jeitos diferentes, como a barra invertida, não passa.
pub fn conferir(endereco: &str) -> Result<String, Recusa> {
    let (_, resto) = endereco.split_once("://").ok_or(Recusa::Endereco)?;
    let servidor = resto.split(['/', '?', '#']).next().unwrap_or_default();
    let ambiguo = servidor.contains(['@', '%'])
        || endereco
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\');
    if ambiguo || endereco.len() > MAIOR_ENDERECO {
        return Err(Recusa::Endereco);
    }
    let lido = ler(endereco).ok_or(Recusa::Endereco)?;
    let da_web = ["http", "https"]
        .iter()
        .any(|e| lido.esquema.eq_ignore_ascii_case(e));
    if da_web && publico(&lido.servidor) {
        Ok(lido.texto)
    } else {
        Err(Recusa::Endereco)
    }
}

/// O número do servidor, se ele é um, em qualquer das formas que um navegador aceita: `127.1`,
/// `0x7f000001` e `2130706433` são o mesmo.
pub fn numero(servidor: &str) -> Option<IpAddr> {
    let sem_colchetes = servidor.trim_start_matches('[').trim_end_matches(']');
    sem_colchetes
        .parse()
        .ok()
        .map(IpAddr::V6)
        .or_else(|| ipv4(servidor).map(IpAddr::V4))
}

struct Lido {
    esquema: String,
    servidor: String,
    texto: String,
}

/// O sistema põe o servidor em ASCII e na forma simples: `１２７.0.0.1` sai como `127.0.0.1`.
#[cfg(target_os = "macos")]
fn ler(endereco: &str) -> Option<Lido> {
    use objc2::rc::autoreleasepool;
    use objc2_foundation::{NSString, NSURL};

    autoreleasepool(|_| {
        let lido = NSURL::URLWithString(&NSString::from_str(endereco))?;
        if lido.user().is_some() || lido.password().is_some() {
            return None;
        }
        Some(Lido {
            esquema: lido.scheme()?.to_string(),
            servidor: lido.host()?.to_string(),
            texto: lido.absoluteString()?.to_string(),
        })
    })
}

#[cfg(not(target_os = "macos"))]
fn ler(endereco: &str) -> Option<Lido> {
    let (esquema, resto) = endereco.split_once("://")?;
    let servidor = resto.split(['/', '?', '#']).next()?;
    let sem_porta = match servidor.rsplit_once(':') {
        Some((nome, porta)) if porta.bytes().all(|b| b.is_ascii_digit()) => nome,
        _ => servidor,
    };
    Some(Lido {
        esquema: esquema.to_owned(),
        servidor: sem_porta.to_owned(),
        texto: endereco.to_owned(),
    })
}

fn publico(servidor: &str) -> bool {
    if let Some(ip) = numero(servidor) {
        return ip_publico(ip);
    }
    let nome = servidor.strip_suffix('.').unwrap_or(servidor);
    let nome = nome.to_ascii_lowercase();
    let bem_formado = nome
        .split('.')
        .all(|parte| !parte.is_empty() && parte.bytes().all(da_parte_de_um_nome));
    // Um nome sem ponto é procurado na rede local. O que acaba em número e não é um não é nome.
    let ultima = nome.rsplit('.').next().unwrap_or_default();
    bem_formado
        && nome.contains('.')
        && !parece_numero(ultima)
        && !LOCAIS
            .iter()
            .any(|local| nome == *local || nome.ends_with(&format!(".{local}")))
}

fn da_parte_de_um_nome(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
}

fn parece_numero(parte: &str) -> bool {
    parte.bytes().all(|b| b.is_ascii_digit()) || parte.starts_with("0x")
}

/// O IPv4 como o padrão de URL da WHATWG o lê: de uma a quatro partes, cada uma em decimal, octal ou
/// hexadecimal, e a última com os bytes que faltam.
fn ipv4(servidor: &str) -> Option<Ipv4Addr> {
    let servidor = servidor.strip_suffix('.').unwrap_or(servidor);
    let partes: Vec<u64> = servidor
        .split('.')
        .map(|parte| {
            let parte = parte.to_ascii_lowercase();
            let (digitos, base) = match parte.strip_prefix("0x") {
                Some("") => ("0", 16),
                Some(resto) => (resto, 16),
                None if parte.len() > 1 && parte.starts_with('0') => (&parte[1..], 8),
                None => (parte.as_str(), 10),
            };
            let so_digitos = digitos.bytes().all(|b| b.is_ascii_alphanumeric());
            so_digitos
                .then(|| u64::from_str_radix(digitos, base).ok())
                .flatten()
        })
        .collect::<Option<_>>()?;
    let (ultima, primeiras) = partes.split_last()?;
    if primeiras.len() > 3 || primeiras.iter().any(|p| *p > 255) {
        return None;
    }
    let bits_da_ultima = 8 * (4 - primeiras.len() as u32);
    if *ultima >= 1 << bits_da_ultima {
        return None;
    }
    let cabeca = primeiras
        .iter()
        .zip([24, 16, 8])
        .fold(0, |soma, (parte, casas)| soma | parte << casas);
    u32::try_from(cabeca | ultima).ok().map(Ipv4Addr::from)
}

fn ip_publico(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ipv4_publico(ip),
        IpAddr::V6(ip) => ipv6_publico(ip),
    }
}

fn ipv4_publico(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let reservado = a == 0
        // A faixa das operadoras, que as VPNs de malha usam.
        || (a == 100 && b & 0xc0 == 64)
        || (a, b, c) == (192, 0, 0)
        || (a == 198 && b & 0xfe == 18)
        || a >= 224;
    !(reservado || ip.is_loopback() || ip.is_private() || ip.is_link_local())
}

fn ipv6_publico(ip: Ipv6Addr) -> bool {
    let partes = ip.segments();
    let ipv4 = |alta: u16, baixa: u16| Ipv4Addr::from(u32::from(alta) << 16 | u32::from(baixa));
    match partes {
        // Os que levam a um IPv4: o próprio, com o prefixo de tradução ou pelo 6to4.
        [0, 0, 0, 0, 0, 0 | 0xffff, a, b] | [0x64, 0xff9b, 0, 0, 0, 0, a, b] => {
            ipv4_publico(ipv4(a, b))
        }
        [0x2002, a, b, ..] => ipv4_publico(ipv4(a, b)),
        // Só esta faixa é da internet; as de rede local e a de difusão ficam fora dela.
        [primeira, ..] => primeira & 0xe000 == 0x2000,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_http_e_https_sem_credencial() {
        for certo in [
            "https://orca.dev",
            "http://exemplo.invalid:8080/a?b=c@d#e",
            "HTTPS://Exemplo.invalid/",
            "https://exemplo.invalid./a%20b",
            "https://192.0.2.1/",
            "https://[2001:db8::1]:443/",
            "https://1.exemplo.invalid/",
        ] {
            assert!(conferir(certo).is_ok(), "{certo}");
        }
        let longo = format!("https://a.invalid/{}", "a".repeat(MAIOR_ENDERECO));
        for errado in [
            "",
            "orca.dev",
            "https:orca.dev",
            "https:///caminho",
            "https://?a",
            "https://:80/",
            "file:///etc/hosts",
            "file://exemplo.invalid/etc/hosts",
            "orca://pair?code=1",
            "javascript://exemplo.invalid/",
            "mailto:a@exemplo.invalid",
            " https://exemplo.invalid",
            "https://usuario@exemplo.invalid/",
            "https://usuario:senha@exemplo.invalid/",
            "https://exemplo.invalid\\@outro.invalid/",
            "https://exemplo.invalid/a b",
            "https://exemplo.invalid/\nfile:///etc/hosts",
            "https://exemplo.invalid/\u{0}",
            "https://exemplo%2einvalid/",
            &longo,
        ] {
            assert_eq!(conferir(errado), Err(Recusa::Endereco), "{errado:?}");
        }
    }

    #[test]
    fn nenhum_servidor_deste_mac_nem_da_rede_local() {
        for local in [
            "localhost",
            "LOCALHOST.",
            "a.localhost",
            "meu-mac.local",
            "roteador",
            "nas.home.arpa",
            "wiki.internal",
            "127.0.0.1",
            "127.1",
            "2130706433",
            "0x7f000001",
            "0x7f.1",
            "0177.0.0.1",
            "0.0.0.0",
            "0",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "192.168.257",
            "169.254.1.1",
            "100.64.0.1",
            "224.0.0.251",
            "255.255.255.255",
            "1.2.3.4.5",
            "256.1.1.1",
            "exemplo.0x1",
            "[::1]",
            "[::]",
            "[::ffff:127.0.0.1]",
            "[::127.0.0.1]",
            "[64:ff9b::7f00:1]",
            "[2002:7f00:1::]",
            "[fe80::1]",
            "[fd00::1]",
            "[ff02::fb]",
        ] {
            let endereco = format!("http://{local}:8080/");
            assert_eq!(conferir(&endereco), Err(Recusa::Endereco), "{endereco}");
        }
        for fora in ["172.32.0.1", "100.128.0.1", "192.167.1.1", "11.0.0.1"] {
            assert!(conferir(&format!("http://{fora}/")).is_ok(), "{fora}");
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn o_servidor_conferido_e_o_que_o_macos_le() {
        let aberto = conferir("https://olá.invalid/ação").unwrap();
        assert_eq!(aberto, "https://xn--ol-nia.invalid/a%C3%A7%C3%A3o");
        for disfarcado in [
            "１２７.0.0.1",
            "ⓛocalhost",
            "meu-mac。local",
            "127。0。0。1",
        ] {
            let endereco = format!("http://{disfarcado}/");
            assert_eq!(conferir(&endereco), Err(Recusa::Endereco), "{endereco}");
        }
    }
}
