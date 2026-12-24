// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tradução das constantes do sistema entre os valores do Android e os do hospedeiro (ADR 0008).
//!
//! O Java do Runtime usa os valores do Android: os do Linux arm64 e do bionic, os mesmos de
//! `android.system.OsConstants`. O código nativo converte na fronteira com o hospedeiro: a
//! constante que o Java passa vira a do hospedeiro, e o errno e as constantes que o hospedeiro
//! devolve viram as do Android. A tabela é uma só, uma lista por categoria, no módulo do
//! sistema (`constantes/macos.rs`).

#[cfg_attr(target_os = "macos", path = "constantes/macos.rs")]
#[cfg_attr(target_os = "linux", path = "constantes/linux.rs")]
#[cfg_attr(target_os = "windows", path = "constantes/windows.rs")]
mod do_sistema;
#[cfg(unix)]
mod posix;

/// Grupo de constantes que se traduzem juntas, por cruzarem a fronteira no mesmo argumento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Categoria {
    /// `E*`: o errno.
    Errno = 1,
    /// `O_*`: sinalizadores de `open` e de `fcntl(F_GETFL/F_SETFL)`, com o modo de acesso.
    Abertura = 2,
    /// `AT_*`: sinalizadores das funções `*at`.
    OpcaoAt = 3,
    /// `F_*`: comandos de `fcntl`.
    ComandoFcntl = 4,
    /// `AF_*`: famílias de endereço.
    Familia = 5,
    /// `SOCK_*`: tipo do socket, com os sinalizadores de criação.
    TipoDeSocket = 6,
    /// `MSG_*`: sinalizadores de envio e recepção.
    Mensagem = 7,
    /// `POLL*`: eventos de `poll`.
    EventoDePoll = 8,
    /// `SIG*`: números de sinal.
    Sinal = 9,
    /// `EAI_*`: erros de `getaddrinfo` e `getnameinfo`.
    ErroDeEndereco = 10,
    /// `AI_*`: sinalizadores de `getaddrinfo`.
    OpcaoDeGetaddrinfo = 11,
    /// `NI_*`: sinalizadores de `getnameinfo`.
    OpcaoDeGetnameinfo = 12,
    /// `_SC_*`: nomes de `sysconf`.
    NomeDeSysconf = 13,
}

impl Categoria {
    pub const TODAS: [Categoria; 13] = [
        Categoria::Errno,
        Categoria::Abertura,
        Categoria::OpcaoAt,
        Categoria::ComandoFcntl,
        Categoria::Familia,
        Categoria::TipoDeSocket,
        Categoria::Mensagem,
        Categoria::EventoDePoll,
        Categoria::Sinal,
        Categoria::ErroDeEndereco,
        Categoria::OpcaoDeGetaddrinfo,
        Categoria::OpcaoDeGetnameinfo,
        Categoria::NomeDeSysconf,
    ];

    pub fn de_numero(numero: u32) -> Option<Categoria> {
        Categoria::TODAS.into_iter().find(|c| *c as u32 == numero)
    }
}

/// Uma constante com o valor do Android e o do hospedeiro; `None` quando o hospedeiro não a tem.
#[derive(Debug)]
pub struct Constante {
    pub nome: &'static str,
    pub android: i32,
    pub hospedeiro: Option<i32>,
}

#[derive(Debug)]
pub enum Forma {
    /// Um valor de uma lista. Valor do Android sem equivalente faz a ida falhar com `erro`; valor
    /// do hospedeiro sem equivalente volta como `reserva`, ou não volta. Com `zero`, o 0 passa
    /// direto (o sinal nulo de `kill`).
    Valor {
        erro: i32,
        reserva: Option<i32>,
        zero: bool,
    },
    /// Bits combinados, mais um `campo` que guarda um valor (o modo de acesso de `open`, o tipo
    /// do socket). Bit do Android sem equivalente faz a ida falhar com `erro`, ou é descartado
    /// quando não há `erro`; bit do hospedeiro sem equivalente é descartado na volta. Na ida, as
    /// constantes de vários bits vêm antes das que são parte delas.
    Mascara {
        campo: Option<Campo>,
        erro: Option<i32>,
    },
}

#[derive(Debug)]
pub struct Campo {
    pub android: i32,
    pub hospedeiro: i32,
    pub valores: &'static [Constante],
}

#[derive(Debug)]
pub struct Tabela {
    pub categoria: Categoria,
    pub forma: Forma,
    pub constantes: &'static [Constante],
}

/// Opção de socket que o hospedeiro não tem, mas cujo comportamento é o do Android com a opção
/// em `valor` (nível, opção e valor do Android).
#[derive(Debug)]
pub struct OpcaoFixa {
    pub nivel: i32,
    pub opcao: i32,
    pub valor: i32,
}

/// Nível de opção de socket (`SOL_*`, `IPPROTO_*`) com as opções dele.
#[derive(Debug)]
pub struct Nivel {
    pub nivel: Constante,
    pub opcoes: &'static [Constante],
}

pub fn tabela(categoria: Categoria) -> &'static Tabela {
    do_sistema::tabelas()
        .iter()
        .find(|t| t.categoria == categoria)
        .expect("toda categoria tem tabela")
}

fn pelo_android(constantes: &'static [Constante], valor: i32) -> Option<&'static Constante> {
    constantes.iter().find(|c| c.android == valor)
}

fn pelo_hospedeiro(constantes: &'static [Constante], valor: i32) -> Option<&'static Constante> {
    constantes.iter().find(|c| c.hospedeiro == Some(valor))
}

/// Converte um valor do Android no do hospedeiro. O erro é o valor do hospedeiro que a função
/// deve devolver no lugar (errno, ou `EAI_*` nas categorias de `getaddrinfo`).
pub fn para_hospedeiro(categoria: Categoria, android: i32) -> Result<i32, i32> {
    let tabela = tabela(categoria);
    match &tabela.forma {
        Forma::Valor { erro, zero, .. } => {
            if *zero && android == 0 {
                return Ok(0);
            }
            pelo_android(tabela.constantes, android)
                .and_then(|c| c.hospedeiro)
                .ok_or(*erro)
        }
        Forma::Mascara { campo, erro } => {
            let mut resto = android;
            let mut saida = 0;
            if let Some(campo) = campo {
                match pelo_android(campo.valores, android & campo.android)
                    .and_then(|c| c.hospedeiro)
                {
                    Some(valor) => saida |= valor,
                    None => {
                        if let Some(erro) = erro {
                            return Err(*erro);
                        }
                    }
                }
                resto &= !campo.android;
            }
            for constante in tabela.constantes {
                if resto & constante.android != constante.android {
                    continue;
                }
                match constante.hospedeiro {
                    Some(valor) => saida |= valor,
                    None => {
                        if let Some(erro) = erro {
                            return Err(*erro);
                        }
                    }
                }
                resto &= !constante.android;
            }
            match erro {
                Some(erro) if resto != 0 => Err(*erro),
                _ => Ok(saida),
            }
        }
    }
}

/// Converte um valor do hospedeiro no do Android; `None` quando não há equivalente nem reserva.
pub fn para_android(categoria: Categoria, hospedeiro: i32) -> Option<i32> {
    let tabela = tabela(categoria);
    match &tabela.forma {
        Forma::Valor { reserva, zero, .. } => {
            if *zero && hospedeiro == 0 {
                return Some(0);
            }
            pelo_hospedeiro(tabela.constantes, hospedeiro)
                .map(|c| c.android)
                .or(*reserva)
        }
        Forma::Mascara { campo, .. } => {
            let mut saida = 0;
            let mut resto = hospedeiro;
            if let Some(campo) = campo {
                if let Some(constante) =
                    pelo_hospedeiro(campo.valores, hospedeiro & campo.hospedeiro)
                {
                    saida |= constante.android;
                }
                resto &= !campo.hospedeiro;
            }
            for constante in tabela.constantes {
                if let Some(valor) = constante.hospedeiro
                    && valor != 0
                    && resto & valor == valor
                {
                    saida |= constante.android;
                }
            }
            Some(saida)
        }
    }
}

/// O errno do Android para um errno do hospedeiro; sem equivalente, `EIO`.
pub fn errno_para_android(hospedeiro: i32) -> i32 {
    para_android(Categoria::Errno, hospedeiro).expect("o errno tem reserva")
}

fn nivel_pelo_android(nivel: i32) -> Option<&'static Nivel> {
    do_sistema::niveis()
        .iter()
        .find(|n| n.nivel.android == nivel)
}

/// Converte nível e opção de `getsockopt`/`setsockopt`; o erro é o errno do hospedeiro.
pub fn opcao_de_socket_para_hospedeiro(nivel: i32, opcao: i32) -> Result<(i32, i32), i32> {
    let erro = do_sistema::opcao_sem_equivalente();
    let nivel = nivel_pelo_android(nivel).ok_or(erro)?;
    let nivel_do_hospedeiro = nivel.nivel.hospedeiro.ok_or(erro)?;
    let opcao = pelo_android(nivel.opcoes, opcao)
        .and_then(|c| c.hospedeiro)
        .ok_or(erro)?;
    Ok((nivel_do_hospedeiro, opcao))
}

/// O valor em que o comportamento do hospedeiro fixa uma opção que ele não tem: `setsockopt` com
/// esse valor não muda nada, e `getsockopt` o devolve.
pub fn valor_fixo_de_opcao(nivel: i32, opcao: i32) -> Option<i32> {
    do_sistema::opcoes_fixas()
        .iter()
        .find(|o| o.nivel == nivel && o.opcao == opcao)
        .map(|o| o.valor)
}

/// Converte o valor que `getsockopt` devolve quando ele é uma constante: o errno de `SO_ERROR` e
/// o tipo de `SO_TYPE`. Os demais valores passam direto.
pub fn valor_de_opcao_para_android(nivel: i32, opcao: i32, valor: i32) -> i32 {
    let nome_da_opcao = nivel_pelo_android(nivel)
        .filter(|n| n.nivel.nome == "SOL_SOCKET")
        .and_then(|n| pelo_android(n.opcoes, opcao))
        .map(|c| c.nome);
    match nome_da_opcao {
        Some("SO_ERROR") if valor != 0 => errno_para_android(valor),
        Some("SO_TYPE") => para_android(Categoria::TipoDeSocket, valor).unwrap_or(valor),
        _ => valor,
    }
}

/// O valor do Android de uma constante pelo nome, em qualquer categoria.
pub fn android_pelo_nome(nome: &str) -> Option<i32> {
    let das_tabelas = do_sistema::tabelas().iter().flat_map(|t| {
        let campo = match &t.forma {
            Forma::Mascara {
                campo: Some(campo), ..
            } => campo.valores,
            _ => &[],
        };
        t.constantes.iter().chain(campo)
    });
    let dos_niveis = do_sistema::niveis()
        .iter()
        .flat_map(|n| std::iter::once(&n.nivel).chain(n.opcoes));
    das_tabelas
        .chain(dos_niveis)
        .find(|c| c.nome == nome)
        .map(|c| c.android)
}

/// O texto de `strerror` para um errno do Android, no formato do bionic quando o hospedeiro não
/// tem o erro.
pub fn texto_de_erro(android: i32) -> String {
    let Ok(hospedeiro) = para_hospedeiro(Categoria::Errno, android) else {
        return format!("Unknown error {android}");
    };
    do_sistema::texto_de_erro(hospedeiro)
}

/// O texto de `strsignal` para um sinal do Android, no formato do bionic quando o hospedeiro
/// não tem o sinal.
pub fn texto_de_sinal(android: i32) -> String {
    match para_hospedeiro(Categoria::Sinal, android) {
        Ok(hospedeiro) if hospedeiro != 0 => do_sistema::texto_de_sinal(hospedeiro),
        _ => format!("Unknown signal {android}"),
    }
}

/// O texto de `gai_strerror` para um erro `EAI_*` do Android.
pub fn texto_de_erro_de_endereco(android: i32) -> String {
    match para_hospedeiro(Categoria::ErroDeEndereco, android) {
        Ok(hospedeiro) => do_sistema::texto_de_erro_de_endereco(hospedeiro),
        Err(_) => "Unknown error".to_owned(),
    }
}

#[cfg(test)]
mod testes;
