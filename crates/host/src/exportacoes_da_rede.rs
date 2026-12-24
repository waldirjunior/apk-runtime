// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rede do processo na libc de fachada ([ADR 0042]): as funções da libc que criam, ligam e conectam
//! um socket ou procuram um nome só chamam a do sistema para o que `rede::Regras` deixa. A recusa volta
//! com o erro que o Android dá no mesmo caso. Socket local (`AF_UNIX`) não é rede e passa direto.
//!
//! [ADR 0042]: ../../../docs/adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md

use std::ffi::{CStr, c_char, c_int, c_void};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::ptr;

use libc::{addrinfo, msghdr, size_t, sockaddr, sockaddr_in, sockaddr_in6, socklen_t, ssize_t};

use crate::rede::{Ligacao, Lugar, Regras, conexoes};
use crate::sistema::do_sistema::definir_errno;

/// Os nomes do arquivo de hosts do Android, que não precisam de rede.
const NOMES_LOCAIS: [&[u8]; 2] = [b"localhost", b"ip6-localhost"];

/// O endereço de internet do `sockaddr`, ou nada: socket local, sem endereço ou incompleto, que a libc
/// trata. Um IPv4 dentro de um IPv6 (`::ffff:a.b.c.d`), a forma que o Java do Android usa, vira IPv4.
///
/// # Safety
/// `endereco` é nulo ou aponta para `tamanho` bytes legíveis.
pub unsafe fn de_internet(endereco: *const sockaddr, tamanho: socklen_t) -> Option<SocketAddr> {
    let cabe = |minimo: usize| usize::try_from(tamanho).is_ok_and(|t| t >= minimo);
    if endereco.is_null() || !cabe(size_of::<sockaddr>()) {
        return None;
    }
    // SAFETY: o endereço tem ao menos o tamanho de um sockaddr.
    let familia = i32::from(unsafe { ptr::read_unaligned(endereco) }.sa_family);
    if familia == libc::AF_INET && cabe(size_of::<sockaddr_in>()) {
        // SAFETY: conferidos a família e o tamanho.
        let lido = unsafe { ptr::read_unaligned(endereco.cast::<sockaddr_in>()) };
        let ip = Ipv4Addr::from(u32::from_be(lido.sin_addr.s_addr));
        return Some((ip, u16::from_be(lido.sin_port)).into());
    }
    if familia == libc::AF_INET6 && cabe(size_of::<sockaddr_in6>()) {
        // SAFETY: conferidos a família e o tamanho.
        let lido = unsafe { ptr::read_unaligned(endereco.cast::<sockaddr_in6>()) };
        let ip = Ipv6Addr::from(lido.sin6_addr.s6_addr).to_canonical();
        return Some((ip, u16::from_be(lido.sin6_port)).into());
    }
    None
}

/// O não especificado (`0.0.0.0`, `::`), como destino, leva a este computador.
fn lugar(ip: IpAddr) -> Lugar {
    if ip.is_loopback() || ip.is_unspecified() {
        Lugar::EsteComputador
    } else {
        Lugar::Fora
    }
}

/// Se o destino é recusado, com o errno já definido.
///
/// # Safety
/// Como `de_internet`.
unsafe fn destino_recusado(endereco: *const sockaddr, tamanho: socklen_t) -> bool {
    // SAFETY: pelo contrato da função.
    let Some(destino) = (unsafe { de_internet(endereco, tamanho) }) else {
        return false;
    };
    let recusa = Regras::agora().alcancar(lugar(destino.ip()));
    recusa.inspect_err(|erro| definir_errno(*erro)).is_err()
}

/// O endereço a que o socket de internet está ligado neste computador.
pub fn endereco_local(descritor: c_int) -> Option<IpAddr> {
    // SAFETY: sockaddr_storage só tem números, e a saída tem o tamanho dito.
    unsafe {
        let mut endereco: libc::sockaddr_storage = std::mem::zeroed();
        let mut tamanho = size_of::<libc::sockaddr_storage>() as socklen_t;
        let saida = (&raw mut endereco).cast::<sockaddr>();
        (libc::getsockname(descritor, saida, &mut tamanho) == 0)
            .then(|| de_internet(saida, tamanho))?
            .map(|e| e.ip())
    }
}

/// O resultado de ler ou escrever. Num socket que a rede levou embora, o fim que o kernel diz é o
/// `ECONNABORTED` do Android.
fn com_o_motivo(descritor: c_int, quantos: ssize_t) -> ssize_t {
    let erro = || std::io::Error::last_os_error().raw_os_error();
    let acabou =
        quantos == 0 || quantos < 0 && matches!(erro(), Some(libc::EPIPE | libc::ENOTCONN));
    if !acabou {
        return quantos;
    }
    let do_kernel = erro();
    if conexoes::encerrada(descritor) {
        definir_errno(libc::ECONNABORTED);
        return -1;
    }
    do_kernel.inspect(|e| definir_errno(*e));
    quantos
}

/// Como `socket(2)`.
#[unsafe(no_mangle)]
pub extern "C" fn host_libc_socket(familia: c_int, tipo: c_int, protocolo: c_int) -> c_int {
    if matches!(familia, libc::AF_INET | libc::AF_INET6)
        && let Err(erro) = Regras::agora().criar()
    {
        definir_errno(erro);
        return -1;
    }
    // SAFETY: socket não recebe ponteiro.
    unsafe { libc::socket(familia, tipo, protocolo) }
}

/// # Safety
/// Como `bind(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_bind(
    descritor: c_int,
    endereco: *const sockaddr,
    tamanho: socklen_t,
) -> c_int {
    // SAFETY: como bind(2).
    let ligacao = unsafe { de_internet(endereco, tamanho) }.map_or(Ligacao::Ligar, |e| {
        Regras::agora().ligar(lugar(e.ip()), e.ip().is_unspecified(), e.port())
    });
    match ligacao {
        // SAFETY: como bind(2).
        Ligacao::Ligar => unsafe { libc::bind(descritor, endereco, tamanho) },
        Ligacao::NoPrimeiroEnvio => 0,
        Ligacao::Recusar(erro) => {
            definir_errno(erro);
            -1
        }
    }
}

/// Como `listen(2)`, no endereço a que o socket está ligado.
#[unsafe(no_mangle)]
pub extern "C" fn host_libc_listen(descritor: c_int, fila: c_int) -> c_int {
    if let Some(local) = endereco_local(descritor)
        && let Err(erro) = Regras::agora().escutar(lugar(local), local.is_unspecified())
    {
        definir_errno(erro);
        return -1;
    }
    // SAFETY: listen não recebe ponteiro.
    unsafe { libc::listen(descritor, fila) }
}

/// # Safety
/// Como `connect(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_connect(
    descritor: c_int,
    endereco: *const sockaddr,
    tamanho: socklen_t,
) -> c_int {
    // SAFETY: como connect(2).
    if unsafe { destino_recusado(endereco, tamanho) } {
        return -1;
    }
    // SAFETY: como connect(2).
    unsafe { libc::connect(descritor, endereco, tamanho) }
}

/// # Safety
/// Como `sendto(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_sendto(
    descritor: c_int,
    dados: *const c_void,
    quantos: size_t,
    flags: c_int,
    endereco: *const sockaddr,
    tamanho: socklen_t,
) -> ssize_t {
    // SAFETY: como sendto(2).
    if unsafe { destino_recusado(endereco, tamanho) } {
        return -1;
    }
    // SAFETY: como sendto(2).
    let enviados = unsafe { libc::sendto(descritor, dados, quantos, flags, endereco, tamanho) };
    com_o_motivo(descritor, enviados)
}

/// # Safety
/// Como `sendmsg(2)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_sendmsg(
    descritor: c_int,
    mensagem: *const msghdr,
    flags: c_int,
) -> ssize_t {
    // SAFETY: como sendmsg(2): a mensagem é nula ou válida, e o destino dela tem o tamanho dito.
    let recusado = unsafe {
        mensagem
            .as_ref()
            .is_some_and(|m| destino_recusado(m.msg_name.cast(), m.msg_namelen))
    };
    if recusado {
        return -1;
    }
    // SAFETY: como sendmsg(2).
    com_o_motivo(descritor, unsafe {
        libc::sendmsg(descritor, mensagem, flags)
    })
}

/// As demais funções de ler e escrever num descritor, que só passam por aqui por causa do motivo do fim.
macro_rules! com_motivo {
    ($($nome:ident = $funcao:ident($($argumento:ident: $tipo:ty),*);)*) => {$(
        /// # Safety
        /// Como a função da libc de mesmo nome.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $nome(descritor: c_int, $($argumento: $tipo),*) -> ssize_t {
            // SAFETY: pelo contrato da função.
            com_o_motivo(descritor, unsafe { libc::$funcao(descritor, $($argumento),*) })
        }
    )*};
}

com_motivo! {
    host_libc_read = read(dados: *mut c_void, quantos: size_t);
    host_libc_readv = readv(partes: *const libc::iovec, quantas: c_int);
    host_libc_recv = recv(dados: *mut c_void, quantos: size_t, flags: c_int);
    host_libc_recvfrom = recvfrom(dados: *mut c_void, quantos: size_t, flags: c_int, endereco: *mut sockaddr, tamanho: *mut socklen_t);
    host_libc_recvmsg = recvmsg(mensagem: *mut msghdr, flags: c_int);
    host_libc_write = write(dados: *const c_void, quantos: size_t);
    host_libc_writev = writev(partes: *const libc::iovec, quantas: c_int);
    host_libc_send = send(dados: *const c_void, quantos: size_t, flags: c_int);
}

/// # Safety
/// Como `getaddrinfo(3)`. Um endereço em números e os nomes deste computador são sempre resolvidos.
/// Os outros nomes só com rede; sem ela, e quando não existem, voltam com `EAI_NODATA`, como no
/// Android, e sem a permissão INTERNET, também com o `EPERM` que o Java mostra como a falta dela.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_getaddrinfo(
    nome: *const c_char,
    servico: *const c_char,
    dicas: *const addrinfo,
    resultado: *mut *mut addrinfo,
) -> c_int {
    let local = nome.is_null() || {
        // SAFETY: não nulo, é uma string C.
        let nome = unsafe { CStr::from_ptr(nome) }.to_bytes();
        NOMES_LOCAIS.iter().any(|n| n.eq_ignore_ascii_case(nome))
    };
    if local {
        // SAFETY: como getaddrinfo(3).
        return unsafe { libc::getaddrinfo(nome, servico, dicas, resultado) };
    }
    // SAFETY: addrinfo só tem números e ponteiros, e zero vale para todos.
    let mut em_numeros: addrinfo = unsafe { dicas.as_ref().map_or(std::mem::zeroed(), |d| *d) };
    em_numeros.ai_flags |= libc::AI_NUMERICHOST;
    // SAFETY: como getaddrinfo(3); com AI_NUMERICHOST, não há consulta.
    let achado = unsafe { libc::getaddrinfo(nome, servico, &em_numeros, resultado) };
    // SAFETY: como getaddrinfo(3).
    let so_numeros =
        unsafe { dicas.as_ref() }.is_some_and(|d| d.ai_flags & libc::AI_NUMERICHOST != 0);
    if achado != libc::EAI_NONAME || so_numeros {
        return achado;
    }
    let regras = Regras::agora();
    let consulta = regras
        .criar()
        .and_then(|()| regras.alcancar(Lugar::Fora).map_err(|_| 0));
    if let Err(erro) = consulta {
        definir_errno(erro);
        return libc::EAI_NODATA;
    }
    // SAFETY: como getaddrinfo(3).
    match unsafe { libc::getaddrinfo(nome, servico, dicas, resultado) } {
        libc::EAI_NONAME => {
            definir_errno(0);
            libc::EAI_NODATA
        }
        outro => outro,
    }
}

/// # Safety
/// Como `getnameinfo(3)`. Sem rede, o nome de um endereço de fora não é consultado: volta em números,
/// ou `EAI_NONAME` para quem exige o nome.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_libc_getnameinfo(
    endereco: *const sockaddr,
    tamanho: socklen_t,
    nome: *mut c_char,
    tamanho_do_nome: socklen_t,
    servico: *mut c_char,
    tamanho_do_servico: socklen_t,
    flags: c_int,
) -> c_int {
    // SAFETY: como getnameinfo(3).
    let sem_consulta = unsafe { destino_recusado(endereco, tamanho) };
    if sem_consulta && flags & libc::NI_NAMEREQD != 0 && flags & libc::NI_NUMERICHOST == 0 {
        definir_errno(0);
        return libc::EAI_NONAME;
    }
    let flags = if sem_consulta {
        flags | libc::NI_NUMERICHOST
    } else {
        flags
    };
    // SAFETY: como getnameinfo(3).
    unsafe {
        libc::getnameinfo(
            endereco,
            tamanho,
            nome,
            tamanho_do_nome,
            servico,
            tamanho_do_servico,
            flags,
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::rede::DO_TESTE;
    use std::ffi::CString;
    use std::io::Error;
    use std::net::{TcpListener, TcpStream, UdpSocket};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

    const SEM_REDE: Regras = Regras {
        internet: true,
        fora: false,
        aqui: true,
        app: true,
    };
    const COM_REDE: Regras = Regras {
        fora: true,
        ..SEM_REDE
    };
    const PROGRAMA_DA_VM: Regras = Regras {
        app: false,
        ..SEM_REDE
    };

    fn erro() -> Option<i32> {
        Error::last_os_error().raw_os_error()
    }

    /// O endereço de enlace do `lo0`: é de fora para as regras, existe em todo Mac, com ou sem rede, e o
    /// que se manda a ele não sai do computador.
    fn de_fora_neste_computador(porta: u16) -> sockaddr_in6 {
        let mut endereco = v6("fe80::1");
        endereco.sin6_port = porta.to_be();
        // SAFETY: o nome termina em NUL.
        endereco.sin6_scope_id = unsafe { libc::if_nametoindex(c"lo0".as_ptr()) };
        endereco
    }

    fn ligar(tipo: c_int, ip: [u8; 4], porta: u16) -> (OwnedFd, c_int) {
        let aberto = socket(tipo);
        let endereco = v4(ip, porta);
        // SAFETY: descritor e endereço vivos.
        let r = unsafe {
            host_libc_bind(
                aberto.as_raw_fd(),
                (&raw const endereco).cast(),
                size_of::<sockaddr_in>() as socklen_t,
            )
        };
        (aberto, r)
    }

    fn resolver(nome: &str) -> Result<Vec<i32>, i32> {
        let nome = CString::new(nome).unwrap();
        let mut achados = ptr::null_mut();
        // SAFETY: string C viva e saída gravável; a lista é liberada abaixo.
        let erro =
            unsafe { host_libc_getaddrinfo(nome.as_ptr(), ptr::null(), ptr::null(), &mut achados) };
        if erro != 0 {
            return Err(erro);
        }
        let mut familias = Vec::new();
        let mut atual = achados;
        // SAFETY: percorre a lista que o getaddrinfo devolveu e a libera uma vez.
        unsafe {
            while let Some(item) = atual.as_ref() {
                familias.push(item.ai_family);
                atual = item.ai_next;
            }
            libc::freeaddrinfo(achados);
        }
        Ok(familias)
    }

    fn v4(ip: [u8; 4], porta: u16) -> sockaddr_in {
        // SAFETY: sockaddr_in só tem números.
        let mut endereco: sockaddr_in = unsafe { std::mem::zeroed() };
        endereco.sin_len = size_of::<sockaddr_in>() as u8;
        endereco.sin_family = libc::AF_INET as u8;
        endereco.sin_port = porta.to_be();
        endereco.sin_addr.s_addr = u32::from_ne_bytes(ip);
        endereco
    }

    fn v6(ip: &str) -> sockaddr_in6 {
        // SAFETY: sockaddr_in6 só tem números.
        let mut endereco: sockaddr_in6 = unsafe { std::mem::zeroed() };
        endereco.sin6_len = size_of::<sockaddr_in6>() as u8;
        endereco.sin6_family = libc::AF_INET6 as u8;
        endereco.sin6_addr.s6_addr = ip.parse::<Ipv6Addr>().unwrap().octets();
        endereco
    }

    fn conectar<E>(descritor: &OwnedFd, endereco: &E) -> c_int {
        // SAFETY: descritor e endereço vivos, e o tamanho é o do endereço.
        unsafe {
            host_libc_connect(
                descritor.as_raw_fd(),
                ptr::from_ref(endereco).cast(),
                size_of::<E>() as socklen_t,
            )
        }
    }

    fn socket(tipo: c_int) -> OwnedFd {
        de_familia(libc::AF_INET, tipo)
    }

    fn de_familia(familia: c_int, tipo: c_int) -> OwnedFd {
        // SAFETY: cria um socket e passa a posse do descritor.
        unsafe {
            let descritor = libc::socket(familia, tipo, 0);
            assert!(descritor >= 0);
            OwnedFd::from_raw_fd(descritor)
        }
    }

    fn e_de_fora_v6(ip: &str) -> bool {
        let endereco = v6(ip);
        // SAFETY: o endereço vive durante a chamada.
        let lido = unsafe {
            de_internet(
                (&raw const endereco).cast(),
                size_of::<sockaddr_in6>() as u32,
            )
        };
        lugar(lido.unwrap().ip()) == Lugar::Fora
    }

    #[test]
    fn sem_rede_so_nome_local_e_endereco_em_numeros_sao_resolvidos() {
        DO_TESTE.set(Some(SEM_REDE));
        assert_eq!(
            resolver("nome-que-nao-se-consulta.invalid"),
            Err(libc::EAI_NODATA)
        );
        assert_eq!(resolver("example.com"), Err(libc::EAI_NODATA));
        assert!(resolver("localhost").is_ok() && resolver("LocalHost").is_ok());
        assert!(resolver("192.0.2.1").unwrap().contains(&libc::AF_INET));
        assert!(resolver("2001:db8::1").unwrap().contains(&libc::AF_INET6));
    }

    #[test]
    fn sem_a_permissao_internet() {
        DO_TESTE.set(Some(Regras {
            internet: false,
            ..COM_REDE
        }));
        for familia in [libc::AF_INET, libc::AF_INET6] {
            assert_eq!(host_libc_socket(familia, libc::SOCK_STREAM, 0), -1);
            assert_eq!(erro(), Some(libc::EPERM));
        }
        assert_eq!(resolver("example.com"), Err(libc::EAI_NODATA));
        assert_eq!(erro(), Some(libc::EPERM));
        assert!(resolver("localhost").is_ok());
        let local = host_libc_socket(libc::AF_UNIX, libc::SOCK_STREAM, 0);
        assert!(local >= 0, "{:?}", erro());
        // SAFETY: o descritor acabou de ser criado.
        drop(unsafe { OwnedFd::from_raw_fd(local) });
    }

    #[test]
    fn com_rede_o_destino_e_do_kernel() {
        let fechada = {
            let ouvinte = TcpListener::bind("[::1]:0").unwrap();
            ouvinte.local_addr().unwrap().port()
        };
        let endereco = de_fora_neste_computador(fechada);
        for (regras, esperado) in [
            (COM_REDE, libc::ECONNREFUSED),
            (SEM_REDE, libc::ENETUNREACH),
        ] {
            DO_TESTE.set(Some(regras));
            let r = conectar(&de_familia(libc::AF_INET6, libc::SOCK_STREAM), &endereco);
            assert_eq!((r, erro()), (-1, Some(esperado)), "{regras:?}");
        }
    }

    /// Uma conexão pelo endereço de enlace, que os outros testes não usam: o par e o que ela diz ter
    /// deste lado.
    fn conexao_de_enlace() -> (OwnedFd, TcpStream) {
        DO_TESTE.set(Some(COM_REDE));
        let ouvinte = TcpListener::bind("[::]:0").unwrap();
        let endereco = de_fora_neste_computador(ouvinte.local_addr().unwrap().port());
        let cliente = de_familia(libc::AF_INET6, libc::SOCK_STREAM);
        assert_eq!(conectar(&cliente, &endereco), 0, "{:?}", erro());
        (cliente, ouvinte.accept().unwrap().0)
    }

    fn receber(descritor: c_int) -> (ssize_t, Option<i32>) {
        let mut lido = [0_u8; 8];
        // SAFETY: a saída tem o tamanho dito.
        let r = unsafe {
            host_libc_recvfrom(
                descritor,
                lido.as_mut_ptr().cast(),
                lido.len(),
                0,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        (r, erro().filter(|_| r < 0))
    }

    fn escrever(descritor: c_int) -> (ssize_t, Option<i32>) {
        // SAFETY: a entrada tem um byte.
        let r = unsafe { host_libc_write(descritor, b"x".as_ptr().cast(), 1) };
        (r, erro().filter(|_| r < 0))
    }

    fn do_enlace(ip: IpAddr) -> bool {
        crate::rede::sem_escopo(ip) == IpAddr::from(v6("fe80::1").sin6_addr.s6_addr)
    }

    /// Quem espera numa conexão que a rede levou acorda com o erro do Android, e quem escreve depois
    /// recebe o mesmo. O descritor reusado por outro arquivo não herda nada.
    #[test]
    fn a_conexao_que_a_rede_leva_embora() {
        const PERDIDA: (ssize_t, Option<i32>) = (-1, Some(libc::ECONNABORTED));
        let (cliente, servidor) = conexao_de_enlace();
        let descritor = cliente.as_raw_fd();
        let quem_le = std::thread::spawn(move || receber(descritor));
        // Dá tempo de a leitura esperar; se ela ainda não começou, o resultado é o mesmo.
        std::thread::sleep(std::time::Duration::from_millis(50));
        conexoes::encerrar(do_enlace);
        assert_eq!(quem_le.join().unwrap(), PERDIDA);
        assert_eq!(receber(descritor), PERDIDA);
        assert_eq!(escrever(descritor), PERDIDA);
        drop(servidor);
        assert_eq!(receber(descritor), PERDIDA);

        let vazio = std::fs::File::open("/dev/null").unwrap();
        // SAFETY: os dois descritores estão abertos, e o do socket passa a ser o do arquivo.
        let trocado = unsafe { libc::dup2(vazio.as_raw_fd(), descritor) };
        assert_eq!(trocado, descritor);
        assert_eq!(receber_do_arquivo(descritor), 0);
        // Outra conexão que o outro lado fecha termina como sempre.
        let (cliente, servidor) = conexao_de_enlace();
        drop(servidor);
        assert_eq!(receber(cliente.as_raw_fd()), (0, None));
        // E a rede ainda leva a escrita dela, que continuava aberta.
        conexoes::encerrar(do_enlace);
        assert_eq!(escrever(cliente.as_raw_fd()), PERDIDA);
    }

    /// Com as duas pontas neste processo, o fim de uma acorda quem lê da outra, que já tem de achar o
    /// motivo.
    #[test]
    fn as_duas_pontas_de_uma_conexao_do_processo_recebem_o_motivo() {
        let (cliente, servidor) = conexao_de_enlace();
        let quem_le = [cliente.as_raw_fd(), servidor.as_raw_fd()]
            .map(|descritor| std::thread::spawn(move || receber(descritor)));
        conexoes::encerrar(|ip| {
            // Tempo para quem acordou com a outra ponta voltar da leitura.
            std::thread::sleep(std::time::Duration::from_millis(50));
            do_enlace(ip)
        });
        for leitura in quem_le {
            assert_eq!(leitura.join().unwrap(), (-1, Some(libc::ECONNABORTED)));
        }
    }

    fn receber_do_arquivo(descritor: c_int) -> ssize_t {
        let mut lido = 0_u8;
        // SAFETY: a saída tem um byte.
        unsafe { host_libc_read(descritor, (&raw mut lido).cast(), 1) }
    }

    #[test]
    fn o_app_nao_escuta_e_o_programa_da_vm_so_neste_computador() {
        for (regras, ip, porta, liga, escuta) in [
            (SEM_REDE, [0, 0, 0, 0], 0, 0, -1),
            (SEM_REDE, [0, 0, 0, 0], 49_321, -1, -1),
            (SEM_REDE, [127, 0, 0, 1], 0, -1, -1),
            (PROGRAMA_DA_VM, [0, 0, 0, 0], 0, 0, -1),
            (PROGRAMA_DA_VM, [127, 0, 0, 1], 0, 0, 0),
        ] {
            DO_TESTE.set(Some(regras));
            let (aberto, ligado) = ligar(libc::SOCK_STREAM, ip, porta);
            let caso = format!("{ip:?}:{porta}, {regras:?}");
            assert_eq!(ligado, liga, "bind em {caso}");
            assert_eq!(host_libc_listen(aberto.as_raw_fd(), 1), escuta, "{caso}");
            if escuta < 0 {
                assert_eq!(erro(), Some(libc::EACCES), "{caso}");
            }
        }
    }

    /// O cliente de UDP do Java liga a qualquer porta antes de enviar: a resposta chega na que o kernel
    /// deu no envio.
    #[test]
    fn o_cliente_de_udp_recebe_a_resposta() {
        DO_TESTE.set(Some(SEM_REDE));
        let servidor = UdpSocket::bind("127.0.0.1:0").unwrap();
        let (cliente, ligado) = ligar(libc::SOCK_DGRAM, [0, 0, 0, 0], 0);
        assert_eq!(ligado, 0);
        let destino = v4([127, 0, 0, 1], servidor.local_addr().unwrap().port());
        // SAFETY: um byte, descritor e endereço vivos.
        let enviado = unsafe {
            host_libc_sendto(
                cliente.as_raw_fd(),
                b"x".as_ptr().cast(),
                1,
                0,
                (&raw const destino).cast(),
                size_of::<sockaddr_in>() as socklen_t,
            )
        };
        assert_eq!(enviado, 1, "{:?}", erro());
        let mut recebido = [0; 1];
        let (_, de) = servidor.recv_from(&mut recebido).unwrap();
        servidor.send_to(b"y", de).unwrap();
        let cliente = UdpSocket::from(cliente);
        cliente.recv(&mut recebido).unwrap();
        assert_eq!(&recebido, b"y");
    }

    #[test]
    fn conectar_e_enviar_para_fora_sem_rede() {
        DO_TESTE.set(Some(SEM_REDE));
        let fora = v4([192, 0, 2, 1], 9);
        let (endereco, tamanho) = (
            (&raw const fora).cast::<sockaddr>(),
            size_of::<sockaddr_in>() as socklen_t,
        );
        for tipo in [libc::SOCK_STREAM, libc::SOCK_DGRAM] {
            // SAFETY: descritor e endereço vivos.
            let r = unsafe { host_libc_connect(socket(tipo).as_raw_fd(), endereco, tamanho) };
            let erro = Error::last_os_error().raw_os_error();
            assert_eq!((r, erro), (-1, Some(libc::ENETUNREACH)));
        }
        let udp = socket(libc::SOCK_DGRAM);
        // SAFETY: um byte, descritor e endereço vivos.
        let enviado = unsafe {
            host_libc_sendto(
                udp.as_raw_fd(),
                b"x".as_ptr().cast(),
                1,
                0,
                endereco,
                tamanho,
            )
        };
        let erro = Error::last_os_error().raw_os_error();
        assert_eq!((enviado, erro), (-1, Some(libc::ENETUNREACH)));
        // SAFETY: msghdr só tem números e ponteiros; o destino vive durante a chamada.
        let enviado = unsafe {
            let mut mensagem: msghdr = std::mem::zeroed();
            mensagem.msg_name = endereco.cast_mut().cast();
            mensagem.msg_namelen = tamanho;
            host_libc_sendmsg(udp.as_raw_fd(), &mensagem, 0)
        };
        let erro = Error::last_os_error().raw_os_error();
        assert_eq!((enviado, erro), (-1, Some(libc::ENETUNREACH)));
    }

    #[test]
    fn este_computador_continua_acessivel() {
        DO_TESTE.set(Some(SEM_REDE));
        let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
        let SocketAddr::V4(local) = ouvinte.local_addr().unwrap() else {
            panic!("endereço IPv4")
        };
        let endereco = v4([127, 0, 0, 1], local.port());
        let cliente = socket(libc::SOCK_STREAM);
        // SAFETY: descritor e endereço vivos.
        let r = unsafe {
            host_libc_connect(
                cliente.as_raw_fd(),
                (&raw const endereco).cast(),
                size_of::<sockaddr_in>() as socklen_t,
            )
        };
        assert_eq!(r, 0, "{}", Error::last_os_error());
        assert!(!e_de_fora_v6("::1") && !e_de_fora_v6("::") && !e_de_fora_v6("::ffff:127.0.0.1"));
        assert!(e_de_fora_v6("2001:db8::1") && e_de_fora_v6("::ffff:192.0.2.1"));
        // SAFETY: endereço nulo é o de um socket já conectado.
        assert_eq!(unsafe { de_internet(ptr::null(), 0) }, None);
    }
}
