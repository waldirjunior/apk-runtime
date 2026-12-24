// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rede do processo ([ADR 0042]): o que o lançamento liga, o que o Mac tem agora e o que o app pode
//! fazer. A libc de fachada (`exportacoes_da_rede`) e o serviço `connectivity` perguntam aqui, e por
//! isso dizem sempre a mesma coisa: sem rede para o serviço, nada sai do computador. O que estava
//! aberto numa rede que caiu, ou num endereço que deixou de existir, é encerrado (`conexoes`).
//!
//! [ADR 0042]: ../../../docs/adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md

use std::net::{IpAddr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};

use crate::fachada;

pub mod conexoes;
#[cfg_attr(target_os = "macos", path = "rede/macos.rs")]
#[cfg_attr(target_os = "linux", path = "rede/linux.rs")]
#[cfg_attr(target_os = "windows", path = "rede/windows.rs")]
mod do_sistema;
#[cfg(test)]
mod testes;

/// A rede que o lançamento dá ao processo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modo {
    /// Nenhuma, como um aparelho em modo avião: só este computador é alcançado. É o padrão.
    #[default]
    Nenhuma,
    /// A dos testes: existe para o app, cai e volta quando o teste manda, e só leva a este computador.
    DeTeste,
    /// A do Mac.
    DoMac,
}

impl Modo {
    pub fn de_nome(nome: &str) -> Option<Modo> {
        match nome {
            "nenhuma" => Some(Modo::Nenhuma),
            "teste" => Some(Modo::DeTeste),
            "mac" => Some(Modo::DoMac),
            _ => None,
        }
    }
}

/// Por onde a rede passa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Transporte {
    WiFi = 0,
    Celular = 1,
    /// O cabo e o que o Mac não diz o que é, como uma VPN.
    Cabo = 2,
}

/// Um endereço deste computador e o tamanho do prefixo da rede dele.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Endereco {
    pub ip: IpAddr,
    pub prefixo: u8,
}

/// A rede que o processo tem agora.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rede {
    pub interface: String,
    pub transporte: Transporte,
    /// O Mac a trata como paga, como a de um celular que compartilha a dele.
    pub tarifada: bool,
    /// Os deste computador nela, em ordem.
    pub enderecos: Vec<Endereco>,
    /// Os dos roteadores dela, em ordem.
    pub roteadores: Vec<IpAddr>,
}

impl Rede {
    /// Se é a mesma conexão, e não outra pela mesma interface: ainda tem algum endereço e algum roteador
    /// de antes. O IPv6 troca o endereço temporário e acha o roteador dele depois do IPv4, sem que a rede
    /// seja outra. O endereço de enlace não conta: o Mac o tem em qualquer rede.
    fn continua(&self, antes: &Rede) -> bool {
        fn em_comum(agora: &[IpAddr], antes: &[IpAddr]) -> bool {
            agora.is_empty() || antes.is_empty() || agora.iter().any(|ip| antes.contains(ip))
        }
        let na_rede = |r: &Rede| -> Vec<IpAddr> {
            let ips = r.enderecos.iter().map(|e| e.ip);
            ips.filter(|ip| !de_enlace(*ip)).collect()
        };
        self.interface == antes.interface
            && self.transporte == antes.transporte
            && em_comum(&na_rede(self), &na_rede(antes))
            && em_comum(&self.roteadores, &antes.roteadores)
    }
}

fn de_enlace(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_unicast_link_local(),
    }
}

/// O menor número que o Android dá a uma rede (`ConnectivityService.MIN_NET_ID`).
const PRIMEIRO_NUMERO: u32 = 100;

/// A rede e quantas vezes ela mudou.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Situacao {
    pub versao: u64,
    /// O número da última rede, um por conexão: a mesma que passa a ser tarifada o mantém.
    pub numero: u32,
    pub rede: Option<Rede>,
}

impl Situacao {
    /// A situação depois de o sistema dizer a rede que há, ou nada, se é a mesma.
    fn seguinte(&self, rede: Option<Rede>) -> Option<Situacao> {
        if self.versao != 0 && self.rede == rede {
            return None;
        }
        let outra = match (&self.rede, &rede) {
            (Some(antes), Some(agora)) => !agora.continua(antes),
            (None, agora) => agora.is_some(),
            (_, None) => false,
        };
        Some(Situacao {
            versao: self.versao + 1,
            numero: match outra {
                true => self.numero.max(PRIMEIRO_NUMERO - 1) + 1,
                false => self.numero,
            },
            rede,
        })
    }
}

/// O que se sabe da rede, com aviso a quem espera uma mudança. A versão zero é a de antes da primeira
/// resposta do sistema.
struct Vigia {
    situacao: Mutex<Situacao>,
    mudou: Condvar,
}

impl Vigia {
    const fn novo() -> Vigia {
        Vigia {
            situacao: Mutex::new(Situacao {
                versao: 0,
                numero: 0,
                rede: None,
            }),
            mudou: Condvar::new(),
        }
    }

    fn trava(&self) -> MutexGuard<'_, Situacao> {
        self.situacao.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Devolve a situação de antes e a de agora, iguais se a rede é a mesma.
    fn definir(&self, rede: Option<Rede>) -> (Situacao, Situacao) {
        let mut situacao = self.trava();
        let antes = situacao.clone();
        if let Some(seguinte) = situacao.seguinte(rede) {
            *situacao = seguinte;
            self.mudou.notify_all();
        }
        (antes, situacao.clone())
    }

    /// Espera até a situação ser outra que a da `versao`; a zero é a de quem não viu nenhuma.
    fn esperar(&self, versao: u64) -> MutexGuard<'_, Situacao> {
        self.mudou
            .wait_while(self.trava(), |s| s.versao == versao || s.versao == 0)
            .unwrap_or_else(|e| e.into_inner())
    }

    fn ha_rede(&self) -> bool {
        self.esperar(0).rede.is_some()
    }
}

static VIGIA: Vigia = Vigia::novo();

/// O vigia da rede do processo, que começa a acompanhar o Mac na primeira pergunta.
fn vigia() -> &'static Vigia {
    static INICIO: OnceLock<()> = OnceLock::new();
    INICIO.get_or_init(|| match fachada::do_processo().rede() {
        Modo::Nenhuma => {
            VIGIA.definir(None);
        }
        Modo::DeTeste => {
            VIGIA.definir(Some(Rede {
                interface: do_sistema::interface_local(),
                transporte: Transporte::WiFi,
                tarifada: false,
                enderecos: do_sistema::enderecos(&do_sistema::interface_local()),
                roteadores: Vec::new(),
            }));
        }
        Modo::DoMac => do_sistema::acompanhar(|rede| {
            let (antes, agora) = VIGIA.definir(rede);
            let vivos = do_sistema::todos_os_enderecos();
            conexoes::encerrar(|ip| !ip.is_loopback() && perdido(ip, &antes, &agora, &vivos));
        }),
    });
    &VIGIA
}

/// Se as conexões ligadas a este endereço acabaram: não há rede, nenhuma interface o tem mais ou a rede
/// dele deu lugar a outra pela mesma interface. A de outra interface continua, como no Android.
fn perdido(ip: IpAddr, antes: &Situacao, agora: &Situacao, vivos: &[IpAddr]) -> bool {
    let ip = sem_escopo(ip);
    let Some(rede) = &agora.rede else {
        return !ip.is_unspecified();
    };
    let trocada = antes.rede.as_ref().is_some_and(|a| {
        antes.numero != agora.numero
            && a.interface == rede.interface
            && a.enderecos.iter().any(|e| e.ip == ip)
    });
    !ip.is_unspecified() && (trocada || !vivos.contains(&ip))
}

/// O endereço de enlace IPv6 sem o número da interface, que o kernel às vezes escreve dentro dele.
pub(crate) fn sem_escopo(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) if v6.is_unicast_link_local() => {
            let mut partes = v6.segments();
            partes[1] = 0;
            Ipv6Addr::from(partes).into()
        }
        _ => ip,
    }
}

/// A rede de agora. O macOS responde à primeira pergunta em poucos milissegundos.
pub fn situacao() -> Situacao {
    esperar_mudanca(0)
}

/// Espera, sem gastar CPU, a rede ser outra que a da `versao`.
pub fn esperar_mudanca(versao: u64) -> Situacao {
    vigia().esperar(versao).clone()
}

/// A rede que o teste põe no lugar da que há; só na dos testes, e falso nas outras. Ela passa por este
/// computador, e por isso leva embora também as conexões com ele.
pub fn sintetizar(rede: Option<Rede>) -> bool {
    let de_teste = fachada::do_processo().rede() == Modo::DeTeste;
    if de_teste {
        let (antes, agora) = vigia().definir(rede);
        let enderecos = agora.rede.iter().flat_map(|r| &r.enderecos);
        let vivos: Vec<IpAddr> = enderecos.map(|e| e.ip).collect();
        conexoes::encerrar(|ip| perdido(ip, &antes, &agora, &vivos));
    }
    de_teste
}

static SEM_INTERNET: AtomicBool = AtomicBool::new(false);

/// Tira a rede do processo de um app sem a permissão INTERNET, como o zygote do Android faz. Vale até
/// o fim do processo.
pub fn negar_internet() {
    SEM_INTERNET.store(true, Ordering::Release);
}

/// O que o processo pode fazer com a rede agora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Regras {
    /// O app declara a permissão INTERNET no manifesto.
    pub internet: bool,
    /// Há rede, e ela leva para fora deste computador.
    pub fora: bool,
    /// Este computador é alcançado: sempre, menos quando a rede dos testes, que passa por ele, caiu.
    pub aqui: bool,
    /// O processo é de um app instalado, e não de um programa da VM.
    pub app: bool,
}

/// Para onde a operação vai.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lugar {
    EsteComputador,
    Fora,
}

/// O que fazer com um `bind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ligacao {
    /// A libc liga o socket ao endereço.
    Ligar,
    /// Qualquer endereço e qualquer porta, o que um cliente pede: o kernel escolhe os dois no primeiro
    /// envio ou na conexão, e até lá nada chega ao socket.
    NoPrimeiroEnvio,
    Recusar(i32),
}

#[cfg(test)]
thread_local! {
    /// As regras que um teste da libc de fachada põe na thread dele: não há processo de um app.
    pub static DO_TESTE: std::cell::Cell<Option<Regras>> = const { std::cell::Cell::new(None) };
}

impl Regras {
    pub fn agora() -> Regras {
        #[cfg(test)]
        if let Some(regras) = DO_TESTE.get() {
            return regras;
        }
        let fachada = fachada::do_processo();
        Regras {
            internet: !SEM_INTERNET.load(Ordering::Acquire),
            fora: fachada.rede() == Modo::DoMac && vigia().ha_rede(),
            aqui: fachada.rede() != Modo::DeTeste || vigia().ha_rede(),
            app: fachada.de_um_app(),
        }
    }

    /// Sem a permissão, o Android não cria o socket (`EPERM`), nem para este computador.
    pub fn criar(self) -> Result<(), i32> {
        if self.internet {
            Ok(())
        } else {
            Err(libc::EPERM)
        }
    }

    pub fn alcancar(self, lugar: Lugar) -> Result<(), i32> {
        let alcanca = match lugar {
            Lugar::EsteComputador => self.aqui,
            Lugar::Fora => self.fora,
        };
        if alcanca {
            Ok(())
        } else {
            Err(libc::ENETUNREACH)
        }
    }

    /// O app só abre conexões de saída (ADR 0029): não escolhe porta, nem neste computador. Um
    /// programa da VM, que não é de um app, liga a este computador, e a mais nenhum lugar.
    pub fn ligar(self, lugar: Lugar, qualquer: bool, porta: u16) -> Ligacao {
        match lugar {
            _ if qualquer && porta == 0 => Ligacao::NoPrimeiroEnvio,
            Lugar::EsteComputador if !qualquer && !self.app => Ligacao::Ligar,
            _ => Ligacao::Recusar(libc::EACCES),
        }
    }

    /// Escutar, no endereço a que o socket está ligado.
    pub fn escutar(self, lugar: Lugar, qualquer: bool) -> Result<(), i32> {
        match lugar {
            Lugar::EsteComputador if !qualquer && !self.app => Ok(()),
            _ => Err(libc::EACCES),
        }
    }
}
