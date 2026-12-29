// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O contrato do pedido HTTP contra um servidor deste computador.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use super::*;

/// Um servidor de uma conexão: lê o pedido, passa a conexão a `responder` e devolve o pedido no fim.
struct Servidor {
    endereco: String,
    porta: u16,
    thread: JoinHandle<String>,
}

fn servidor(responder: impl FnOnce(&mut TcpStream) + Send + 'static) -> Servidor {
    let escuta = TcpListener::bind("127.0.0.1:0").unwrap();
    let porta = escuta.local_addr().unwrap().port();
    let thread = thread::spawn(move || {
        let (mut conexao, _) = escuta.accept().unwrap();
        let mut pedido = Vec::new();
        while !pedido.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            conexao.read_exact(&mut byte).unwrap();
            pedido.push(byte[0]);
        }
        responder(&mut conexao);
        String::from_utf8(pedido).unwrap()
    });
    Servidor {
        endereco: format!("http://127.0.0.1:{porta}/a/b?c=d"),
        porta,
        thread,
    }
}

fn que_responde(resposta: &'static str) -> Servidor {
    servidor(move |conexao| conexao.write_all(resposta.as_bytes()).unwrap())
}

/// A resposta e o corpo inteiro.
fn pedir_tudo(endereco: &str) -> Result<(Resposta, Vec<u8>), String> {
    let mut corpo = Vec::new();
    let pedido = Pedido {
        endereco,
        cabecalhos: &[("Accept", "text/plain")],
        prazo: Duration::from_secs(60),
        cancelado: &|| false,
    };
    let resposta = pedir(&pedido, &mut |_, pedaco| {
        corpo.extend_from_slice(pedaco);
        Ok(())
    })?;
    Ok((resposta, corpo))
}

#[test]
fn o_pedido_so_leva_o_que_todo_pedido_leva() {
    let servidor = que_responde(
        "HTTP/1.1 200 OK\r\nContent-Length: 3\r\nX-Um: dois\r\nSet-Cookie: a=b\r\n\r\noi\n",
    );
    let (resposta, corpo) = pedir_tudo(&servidor.endereco).unwrap();
    assert_eq!((resposta.estado, corpo.as_slice()), (200, &b"oi\n"[..]));
    assert_eq!(resposta.cabecalho("x-um"), Some("dois"));
    let pedido = servidor.thread.join().unwrap();
    let mut linhas: Vec<&str> = pedido.trim_end().split("\r\n").collect();
    assert_eq!(linhas.remove(0), "GET /a/b?c=d HTTP/1.1");
    linhas.sort_unstable();
    assert_eq!(
        linhas,
        [
            "Accept-Encoding: identity",
            "Accept-Language: *",
            "Accept: text/plain",
            "Connection: keep-alive",
            &format!("Host: 127.0.0.1:{}", servidor.porta),
            "User-Agent: APK-Runtime",
        ]
    );
}

#[test]
fn o_redirecionamento_volta_como_resposta_e_nao_e_seguido() {
    let outro = TcpListener::bind("127.0.0.1:0").unwrap();
    outro.set_nonblocking(true).unwrap();
    let destino = format!("http://{}/x", outro.local_addr().unwrap());
    let resposta =
        format!("HTTP/1.1 302 Found\r\nLocation: {destino}\r\nContent-Length: 2\r\n\r\noi");
    let servidor = servidor(move |conexao| conexao.write_all(resposta.as_bytes()).unwrap());
    let (resposta, _) = pedir_tudo(&servidor.endereco).unwrap();
    assert_eq!(resposta.estado, 302);
    assert_eq!(resposta.cabecalho("Location"), Some(destino.as_str()));
    assert!(outro.accept().is_err(), "o outro endereço foi procurado");
}

#[test]
fn a_conexao_que_cai_antes_do_fim_e_erro() {
    let servidor = que_responde("HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\nsó o começo");
    let erro = pedir_tudo(&servidor.endereco).unwrap_err();
    assert!(erro.ends_with("(-1005)"), "{erro}");
    // Ninguém escuta mais naquela porta.
    servidor.thread.join().unwrap();
    let erro = pedir_tudo(&servidor.endereco).unwrap_err();
    assert!(erro.ends_with("(-1004)"), "{erro}");
    assert!(pedir_tudo("").is_err());
}

#[test]
fn cancelar_vale_tambem_com_o_servidor_calado() {
    let (soltar, solto) = std::sync::mpsc::channel::<()>();
    let servidor = servidor(move |conexao| {
        conexao
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\num")
            .unwrap();
        // Calado, com a conexão aberta, até o teste acabar.
        let _ = solto.recv();
    });
    let inicio = Instant::now();
    let pedido = Pedido {
        endereco: &servidor.endereco,
        cabecalhos: &[],
        prazo: Duration::from_secs(60),
        cancelado: &|| inicio.elapsed() > Duration::from_millis(300),
    };
    let erro = pedir(&pedido, &mut |_, _| Ok(())).unwrap_err();
    assert_eq!(erro, "cancelado");
    assert!(inicio.elapsed() < PARADA / 2);
    drop(soltar);
    servidor.thread.join().unwrap();
}

#[test]
fn o_prazo_vale_para_o_pedido_inteiro() {
    let (soltar, solto) = std::sync::mpsc::channel::<()>();
    let servidor = servidor(move |conexao| {
        let _ = conexao.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\num");
        let _ = solto.recv();
    });
    let inicio = Instant::now();
    let pedido = Pedido {
        endereco: &servidor.endereco,
        cabecalhos: &[],
        prazo: Duration::from_secs(1),
        cancelado: &|| false,
    };
    let erro = pedir(&pedido, &mut |_, _| Ok(())).unwrap_err();
    assert!(erro.ends_with("(-1001)"), "{erro}");
    assert!(inicio.elapsed() < PARADA / 2);
    drop(soltar);
    servidor.thread.join().unwrap();
}

#[test]
fn quem_recebe_encerra_uma_resposta_sem_fim() {
    let servidor = servidor(|conexao| {
        conexao
            .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n")
            .unwrap();
        let pedaco = [b"10000\r\n".as_slice(), &[b'x'; 0x10000], b"\r\n"].concat();
        // Só para quando o outro lado fecha.
        while conexao.write_all(&pedaco).is_ok() {}
    });
    let pedido = Pedido {
        endereco: &servidor.endereco,
        cabecalhos: &[],
        prazo: Duration::from_secs(60),
        cancelado: &|| false,
    };
    let mut recebidos = 0;
    let erro = pedir(&pedido, &mut |resposta, pedaco| {
        assert_eq!(resposta.estado, 200);
        recebidos += pedaco.len();
        if recebidos > 1 << 20 {
            return Err("grande demais".into());
        }
        Ok(())
    });
    assert_eq!(erro, Err("grande demais".into()));
    servidor.thread.join().unwrap();
}
