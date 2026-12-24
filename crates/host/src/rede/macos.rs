// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rede do Mac, pelo monitor de caminho do Network.framework: a mesma resposta que um app do macOS
//! recebe. Ele só avisa quando ela muda, e não abre conexão nem pede permissão ao usuário. Os endereços
//! são os que o kernel dá às interfaces, e ele avisa quando um chega ou sai.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ffi::{CStr, c_char, c_int, c_ulong, c_void};
use std::net::IpAddr;
use std::ptr;
use std::rc::Rc;

use block2::{Block, RcBlock, StackBlock};
use objc2::runtime::Bool;

use super::{Endereco, Rede, Transporte, sem_escopo};
use crate::exportacoes_da_rede::de_internet;

type Objeto = *mut c_void;

/// Os valores de `nw_path_status_t` em que há por onde sair: já, ou assim que uma conexão for tentada,
/// como com uma VPN que liga sob demanda.
const COM_ROTA: c_int = 1;
const COM_ROTA_AO_CONECTAR: c_int = 3;

/// `nw_interface_type_t`.
const WI_FI: c_int = 1;
const CELULAR: c_int = 2;

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_path_monitor_create() -> Objeto;
    fn nw_path_monitor_set_queue(monitor: Objeto, fila: Objeto);
    fn nw_path_monitor_set_update_handler(monitor: Objeto, tratar: &Block<dyn Fn(Objeto)>);
    fn nw_path_monitor_start(monitor: Objeto);
    fn nw_path_get_status(caminho: Objeto) -> c_int;
    fn nw_path_is_expensive(caminho: Objeto) -> bool;
    fn nw_path_enumerate_interfaces(caminho: Objeto, tratar: &Block<dyn Fn(Objeto) -> Bool + '_>);
    fn nw_path_enumerate_gateways(caminho: Objeto, tratar: &Block<dyn Fn(Objeto) -> Bool + '_>);
    fn nw_endpoint_get_address(ponta: Objeto) -> *const libc::sockaddr;
    fn nw_interface_get_name(interface: Objeto) -> *const c_char;
    fn nw_interface_get_type(interface: Objeto) -> c_int;
}

unsafe extern "C" {
    static _dispatch_source_type_read: c_void;
    fn dispatch_queue_create(nome: *const c_char, atributos: Objeto) -> Objeto;
    fn dispatch_source_create(
        tipo: *const c_void,
        descritor: usize,
        mascara: c_ulong,
        fila: Objeto,
    ) -> Objeto;
    fn dispatch_source_set_event_handler(fonte: Objeto, tratar: &Block<dyn Fn()>);
    fn dispatch_resume(objeto: Objeto);
}

/// O caminho até fora deste computador, como o monitor o descreve.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Caminho {
    pub estado: c_int,
    /// O nome e o tipo de cada interface, da preferida à última.
    pub interfaces: Vec<(String, c_int)>,
    pub roteadores: Vec<IpAddr>,
    pub tarifada: bool,
}

impl Caminho {
    /// A rede que o caminho dá ao processo, com os endereços que as interfaces têm. Vale a interface
    /// preferida: com uma VPN ligada, é a do túnel, e as que ele usa vêm depois.
    pub fn rede(&self, enderecos: impl Fn(&str) -> Vec<Endereco>) -> Option<Rede> {
        if !matches!(self.estado, COM_ROTA | COM_ROTA_AO_CONECTAR) {
            return None;
        }
        let (interface, tipo) = self.interfaces.first().cloned().unwrap_or_default();
        Some(Rede {
            enderecos: enderecos(&interface),
            interface,
            // O cabo e, se há rota, o que ainda não tem tipo aqui.
            transporte: match tipo {
                WI_FI => Transporte::WiFi,
                CELULAR => Transporte::Celular,
                _ => Transporte::Cabo,
            },
            tarifada: self.tarifada,
            roteadores: self.roteadores.clone(),
        })
    }
}

/// A interface por que este computador fala consigo.
pub fn interface_local() -> String {
    "lo0".to_owned()
}

/// Chama `mudou` com a rede de agora e a cada mudança dela ou de um endereço do computador, até o fim do
/// processo e uma vez por vez.
pub fn acompanhar(mudou: impl Fn(Option<Rede>) + 'static) {
    let ultimo: Rc<RefCell<Option<Caminho>>> = Rc::default();
    let avisar = Rc::new({
        let ultimo = Rc::clone(&ultimo);
        move || {
            // O kernel pode avisar de um endereço antes de o monitor dizer o primeiro caminho.
            let caminho = ultimo.borrow().clone();
            if let Some(caminho) = caminho {
                mudou(caminho.rede(enderecos));
            }
        }
    });
    let novo_caminho = RcBlock::new({
        let avisar = Rc::clone(&avisar);
        move |caminho: Objeto| {
            // SAFETY: o monitor entrega um caminho válido durante a chamada.
            ultimo.replace(Some(unsafe { ler(caminho) }));
            avisar();
        }
    });
    // SAFETY: o monitor, a fila, o socket e a fonte são criados aqui e vivem até o fim do processo. Os
    // blocos são copiados por quem os recebe e só rodam na fila, que é serial: o que eles dividem nunca é
    // usado por duas threads ao mesmo tempo, e esta não o usa depois de os entregar.
    unsafe {
        let fila = dispatch_queue_create(c"apkruntime.rede".as_ptr(), ptr::null_mut());
        let monitor = nw_path_monitor_create();
        nw_path_monitor_set_queue(monitor, fila);
        nw_path_monitor_set_update_handler(monitor, &novo_caminho);
        let avisos = libc::socket(libc::PF_ROUTE, libc::SOCK_RAW, 0);
        libc::fcntl(avisos, libc::F_SETFL, libc::O_NONBLOCK);
        libc::fcntl(avisos, libc::F_SETFD, libc::FD_CLOEXEC);
        let novo_endereco = RcBlock::new(move || {
            if mudou_endereco(avisos) {
                avisar();
            }
        });
        let fonte = dispatch_source_create(
            &raw const _dispatch_source_type_read,
            avisos as usize,
            0,
            fila,
        );
        dispatch_source_set_event_handler(fonte, &novo_endereco);
        dispatch_resume(fonte);
        nw_path_monitor_start(monitor);
    }
}

/// Lê o que o kernel tem a dizer e devolve se algum endereço chegou ou saiu. Se os avisos não couberam na
/// fila do socket, pode ter sido um deles.
fn mudou_endereco(avisos: c_int) -> bool {
    /// Onde o tipo fica em todas as mensagens, depois do tamanho e da versão.
    const TIPO: usize = 3;
    let mut mudou = false;
    let mut mensagem = [0_u8; 2048];
    loop {
        // SAFETY: a leitura escreve no máximo o tamanho da mensagem.
        let lidos = unsafe { libc::read(avisos, mensagem.as_mut_ptr().cast(), mensagem.len()) };
        if lidos <= 0 {
            return mudou || std::io::Error::last_os_error().raw_os_error() == Some(libc::ENOBUFS);
        }
        mudou |= matches!(
            c_int::from(mensagem[TIPO]),
            libc::RTM_NEWADDR | libc::RTM_DELADDR
        );
    }
}

/// # Safety
/// `caminho` é um `nw_path_t` válido.
unsafe fn ler(caminho: Objeto) -> Caminho {
    let interfaces = RefCell::new(Vec::new());
    let anotar_interface = StackBlock::new(|interface: Objeto| {
        // SAFETY: a interface vale durante a chamada, e o nome dela é um texto terminado em NUL.
        let (nome, tipo) = unsafe {
            (
                CStr::from_ptr(nw_interface_get_name(interface)),
                nw_interface_get_type(interface),
            )
        };
        interfaces
            .borrow_mut()
            .push((nome.to_string_lossy().into_owned(), tipo));
        Bool::YES
    });
    let roteadores = RefCell::new(BTreeSet::new());
    let anotar_roteador = StackBlock::new(|ponta: Objeto| {
        // SAFETY: a ponta e o endereço dela, se é um, valem durante a chamada.
        let ip = unsafe { ip_de(nw_endpoint_get_address(ponta)) };
        roteadores.borrow_mut().extend(ip.map(sem_escopo));
        Bool::YES
    });
    // SAFETY: pelo contrato da função; as enumerações chamam o bloco antes de voltar e não o guardam.
    let (estado, tarifada) = unsafe {
        nw_path_enumerate_interfaces(caminho, &anotar_interface);
        nw_path_enumerate_gateways(caminho, &anotar_roteador);
        (nw_path_get_status(caminho), nw_path_is_expensive(caminho))
    };
    Caminho {
        estado,
        interfaces: interfaces.take(),
        roteadores: roteadores.take().into_iter().collect(),
        tarifada,
    }
}

/// Os endereços da interface, em ordem.
pub fn enderecos(interface: &str) -> Vec<Endereco> {
    let todos = das_interfaces().into_iter();
    let dela: BTreeSet<_> = todos.filter(|(n, _)| n == interface).map(|i| i.1).collect();
    dela.into_iter().collect()
}

/// Os endereços de todas as interfaces deste computador.
pub fn todos_os_enderecos() -> Vec<IpAddr> {
    das_interfaces().into_iter().map(|(_, e)| e.ip).collect()
}

fn das_interfaces() -> Vec<(String, Endereco)> {
    let mut lista = ptr::null_mut();
    let mut achados = Vec::new();
    // SAFETY: a lista que o getifaddrs devolve é percorrida e liberada uma vez, e cada item dela tem um
    // nome terminado em NUL e endereços nulos ou inteiros.
    unsafe {
        if libc::getifaddrs(&mut lista) != 0 {
            return achados;
        }
        let mut atual = lista;
        while let Some(item) = atual.as_ref() {
            if let Some(ip) = ip_de(item.ifa_addr) {
                achados.push((
                    CStr::from_ptr(item.ifa_name).to_string_lossy().into_owned(),
                    Endereco {
                        ip: sem_escopo(ip),
                        prefixo: prefixo(ip, item.ifa_netmask),
                    },
                ));
            }
            atual = item.ifa_next;
        }
        libc::freeifaddrs(lista);
    }
    achados
}

/// Quantos bits a máscara tem.
///
/// # Safety
/// `mascara` é nula ou aponta para um `sockaddr` inteiro. A família dele pode vir zerada: vale a do
/// endereço.
unsafe fn prefixo(ip: IpAddr, mascara: *const libc::sockaddr) -> u8 {
    if mascara.is_null() {
        return if ip.is_ipv4() { 32 } else { 128 };
    }
    // SAFETY: pelo contrato da função; o tamanho do sockaddr diz até onde ler, e a máscara do macOS omite
    // os zeros do fim.
    let bytes =
        unsafe { std::slice::from_raw_parts(mascara.cast::<u8>(), usize::from((*mascara).sa_len)) };
    let (inicio, tamanho) = if ip.is_ipv4() {
        (std::mem::offset_of!(libc::sockaddr_in, sin_addr), 4)
    } else {
        (std::mem::offset_of!(libc::sockaddr_in6, sin6_addr), 16)
    };
    let bits = bytes.iter().skip(inicio).take(tamanho);
    bits.map(|b| b.count_ones() as u8).sum()
}

/// O endereço do `sockaddr`, se é de internet.
///
/// # Safety
/// `endereco` é nulo ou aponta para tantos bytes legíveis quanto ele mesmo diz ter.
unsafe fn ip_de(endereco: *const libc::sockaddr) -> Option<IpAddr> {
    // SAFETY: pelo contrato da função.
    unsafe {
        let tamanho = endereco.as_ref()?.sa_len;
        de_internet(endereco, tamanho.into()).map(|e| e.ip())
    }
}
