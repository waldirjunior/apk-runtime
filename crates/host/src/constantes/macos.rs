// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tabela do macOS. A coluna do Android tem os valores de `android.system.OsConstants` do
//! Android 16 (os do Linux arm64), e os de `OsConstantsHolder` e `sun.nio.fs.UnixConstants`
//! conferidos nos cabeçalhos do bionic do NDK; a do hospedeiro vem do crate `libc`, e o que ele
//! não tem, dos cabeçalhos do SDK do macOS.

pub use super::posix::*;
use super::{Campo, Categoria, Constante, Forma, Nivel, OpcaoFixa, Tabela};

macro_rules! c {
    ($nome:ident, $android:expr) => {
        Constante {
            nome: stringify!($nome),
            android: $android,
            hospedeiro: Some(libc::$nome),
        }
    };
    ($nome:ident, $android:expr, $hospedeiro:expr) => {
        Constante {
            nome: stringify!($nome),
            android: $android,
            hospedeiro: Some($hospedeiro),
        }
    };
}

macro_rules! sem {
    ($nome:ident, $android:expr) => {
        Constante {
            nome: stringify!($nome),
            android: $android,
            hospedeiro: None,
        }
    };
}

/// Constantes que a libc do macOS declara como `short`.
macro_rules! curta {
    ($nome:ident, $android:expr) => {
        c!($nome, $android, libc::$nome as i32)
    };
}

// Errno. ENOTSUP vem antes de EOPNOTSUPP para que o 95 do Android vá ao ENOTSUP do macOS, de
// mesmo texto. As últimas linhas só valem na volta: erros do macOS com equivalente de sentido no
// Linux (ENOATTR é o ENODATA das funções de atributo estendido, EQFULL é fila de saída cheia).
const ERRNO: &[Constante] = &[
    c!(EPERM, 1),
    c!(ENOENT, 2),
    c!(ESRCH, 3),
    c!(EINTR, 4),
    c!(EIO, 5),
    c!(ENXIO, 6),
    c!(E2BIG, 7),
    c!(ENOEXEC, 8),
    c!(EBADF, 9),
    c!(ECHILD, 10),
    c!(EAGAIN, 11),
    c!(ENOMEM, 12),
    c!(EACCES, 13),
    c!(EFAULT, 14),
    c!(ENOTBLK, 15),
    c!(EBUSY, 16),
    c!(EEXIST, 17),
    c!(EXDEV, 18),
    c!(ENODEV, 19),
    c!(ENOTDIR, 20),
    c!(EISDIR, 21),
    c!(EINVAL, 22),
    c!(ENFILE, 23),
    c!(EMFILE, 24),
    c!(ENOTTY, 25),
    c!(ETXTBSY, 26),
    c!(EFBIG, 27),
    c!(ENOSPC, 28),
    c!(ESPIPE, 29),
    c!(EROFS, 30),
    c!(EMLINK, 31),
    c!(EPIPE, 32),
    c!(EDOM, 33),
    c!(ERANGE, 34),
    c!(EDEADLK, 35),
    c!(ENAMETOOLONG, 36),
    c!(ENOLCK, 37),
    c!(ENOSYS, 38),
    c!(ENOTEMPTY, 39),
    c!(ELOOP, 40),
    c!(ENOMSG, 42),
    c!(EIDRM, 43),
    c!(ENOSTR, 60),
    c!(ENODATA, 61),
    c!(ETIME, 62),
    c!(ENOSR, 63),
    sem!(ENONET, 64),
    c!(EREMOTE, 66),
    c!(ENOLINK, 67),
    c!(EPROTO, 71),
    c!(EMULTIHOP, 72),
    c!(EBADMSG, 74),
    c!(EOVERFLOW, 75),
    c!(EILSEQ, 84),
    c!(EUSERS, 87),
    c!(ENOTSOCK, 88),
    c!(EDESTADDRREQ, 89),
    c!(EMSGSIZE, 90),
    c!(EPROTOTYPE, 91),
    c!(ENOPROTOOPT, 92),
    c!(EPROTONOSUPPORT, 93),
    c!(ESOCKTNOSUPPORT, 94),
    c!(ENOTSUP, 95),
    c!(EOPNOTSUPP, 95),
    c!(EPFNOSUPPORT, 96),
    c!(EAFNOSUPPORT, 97),
    c!(EADDRINUSE, 98),
    c!(EADDRNOTAVAIL, 99),
    c!(ENETDOWN, 100),
    c!(ENETUNREACH, 101),
    c!(ENETRESET, 102),
    c!(ECONNABORTED, 103),
    c!(ECONNRESET, 104),
    c!(ENOBUFS, 105),
    c!(EISCONN, 106),
    c!(ENOTCONN, 107),
    c!(ESHUTDOWN, 108),
    c!(ETOOMANYREFS, 109),
    c!(ETIMEDOUT, 110),
    c!(ECONNREFUSED, 111),
    c!(EHOSTDOWN, 112),
    c!(EHOSTUNREACH, 113),
    c!(EALREADY, 114),
    c!(EINPROGRESS, 115),
    c!(ESTALE, 116),
    c!(EDQUOT, 122),
    c!(ECANCELED, 125),
    c!(EOWNERDEAD, 130),
    c!(ENOTRECOVERABLE, 131),
    c!(ENOATTR, 61),
    c!(EQFULL, 105),
];

// O_SYNC do Linux é __O_SYNC | O_DSYNC e vem antes de O_DSYNC. O_DIRECT não existe no macOS:
// abrir com ele falha com EINVAL, como num sistema de arquivos sem E/S direta.
const MODO_DE_ACESSO: &[Constante] = &[c!(O_RDONLY, 0), c!(O_WRONLY, 1), c!(O_RDWR, 2)];

const ABERTURA: &[Constante] = &[
    c!(O_CREAT, 0o100),
    c!(O_EXCL, 0o200),
    c!(O_NOCTTY, 0o400),
    c!(O_TRUNC, 0o1000),
    c!(O_APPEND, 0o2000),
    c!(O_NONBLOCK, 0o4000),
    c!(O_SYNC, 0o4010000),
    c!(O_DSYNC, 0o10000),
    c!(O_DIRECTORY, 0o40000),
    c!(O_NOFOLLOW, 0o100000),
    sem!(O_DIRECT, 0o200000),
    c!(O_CLOEXEC, 0o2000000),
];

const OPCAO_AT: &[Constante] = &[c!(AT_SYMLINK_NOFOLLOW, 0x100), c!(AT_REMOVEDIR, 0x200)];

// No arm64 os comandos *64 de trava são os mesmos de 64 bits.
const COMANDO_FCNTL: &[Constante] = &[
    c!(F_DUPFD, 0),
    c!(F_GETFD, 1),
    c!(F_SETFD, 2),
    c!(F_GETFL, 3),
    c!(F_SETFL, 4),
    c!(F_GETLK, 5),
    c!(F_SETLK, 6),
    c!(F_SETLKW, 7),
    c!(F_SETOWN, 8),
    c!(F_GETOWN, 9),
    c!(F_DUPFD_CLOEXEC, 1030),
    c!(F_GETLK64, 5, libc::F_GETLK),
    c!(F_SETLK64, 6, libc::F_SETLK),
    c!(F_SETLKW64, 7, libc::F_SETLKW),
];

const FAMILIA: &[Constante] = &[
    c!(AF_UNSPEC, 0),
    c!(AF_UNIX, 1),
    c!(AF_INET, 2),
    c!(AF_INET6, 10),
    sem!(AF_NETLINK, 16),
    sem!(AF_PACKET, 17),
    c!(AF_VSOCK, 40),
];

const TIPO_BASE_DE_SOCKET: &[Constante] = &[
    c!(SOCK_STREAM, 1),
    c!(SOCK_DGRAM, 2),
    c!(SOCK_RAW, 3),
    c!(SOCK_SEQPACKET, 5),
];

// O macOS não aceita sinalizadores de criação no tipo: o socket falha com EINVAL, como num
// kernel Linux anterior a eles.
const SINALIZADOR_DE_SOCKET: &[Constante] =
    &[sem!(SOCK_NONBLOCK, 0o4000), sem!(SOCK_CLOEXEC, 0o2000000)];

const MENSAGEM: &[Constante] = &[
    c!(MSG_OOB, 0x1),
    c!(MSG_PEEK, 0x2),
    c!(MSG_DONTROUTE, 0x4),
    c!(MSG_CTRUNC, 0x8),
    c!(MSG_TRUNC, 0x20),
    c!(MSG_EOR, 0x80),
    c!(MSG_WAITALL, 0x100),
];

// No macOS POLLWRNORM é o próprio POLLOUT; na volta, o bit vira os dois, como o Linux informa.
const EVENTO_DE_POLL: &[Constante] = &[
    curta!(POLLIN, 0x1),
    curta!(POLLPRI, 0x2),
    curta!(POLLOUT, 0x4),
    curta!(POLLERR, 0x8),
    curta!(POLLHUP, 0x10),
    curta!(POLLNVAL, 0x20),
    curta!(POLLRDNORM, 0x40),
    curta!(POLLRDBAND, 0x80),
    curta!(POLLWRNORM, 0x100),
    curta!(POLLWRBAND, 0x200),
];

// Os sinais de tempo real não existem no macOS.
const SINAL: &[Constante] = &[
    c!(SIGHUP, 1),
    c!(SIGINT, 2),
    c!(SIGQUIT, 3),
    c!(SIGILL, 4),
    c!(SIGTRAP, 5),
    c!(SIGABRT, 6),
    c!(SIGBUS, 7),
    c!(SIGFPE, 8),
    c!(SIGKILL, 9),
    c!(SIGUSR1, 10),
    c!(SIGSEGV, 11),
    c!(SIGUSR2, 12),
    c!(SIGPIPE, 13),
    c!(SIGALRM, 14),
    c!(SIGTERM, 15),
    sem!(SIGSTKFLT, 16),
    c!(SIGCHLD, 17),
    c!(SIGCONT, 18),
    c!(SIGSTOP, 19),
    c!(SIGTSTP, 20),
    c!(SIGTTIN, 21),
    c!(SIGTTOU, 22),
    c!(SIGURG, 23),
    c!(SIGXCPU, 24),
    c!(SIGXFSZ, 25),
    c!(SIGVTALRM, 26),
    c!(SIGPROF, 27),
    c!(SIGWINCH, 28),
    c!(SIGIO, 29),
    sem!(SIGPWR, 30),
    c!(SIGSYS, 31),
    sem!(SIGRTMAX, 64),
];

// EAI_ADDRFAMILY e EAI_PROTOCOL faltam no crate libc; os valores são os de <netdb.h> do macOS.
const ERRO_DE_ENDERECO: &[Constante] = &[
    c!(EAI_ADDRFAMILY, 1, 1),
    c!(EAI_AGAIN, 2),
    c!(EAI_BADFLAGS, 3),
    c!(EAI_FAIL, 4),
    c!(EAI_FAMILY, 5),
    c!(EAI_MEMORY, 6),
    c!(EAI_NODATA, 7),
    c!(EAI_NONAME, 8),
    c!(EAI_SERVICE, 9),
    c!(EAI_SOCKTYPE, 10),
    c!(EAI_SYSTEM, 11),
    c!(EAI_PROTOCOL, 13, 13),
    c!(EAI_OVERFLOW, 14),
];

const OPCAO_DE_GETADDRINFO: &[Constante] = &[
    c!(AI_PASSIVE, 0x1),
    c!(AI_CANONNAME, 0x2),
    c!(AI_NUMERICHOST, 0x4),
    c!(AI_NUMERICSERV, 0x8),
    c!(AI_ALL, 0x100),
    c!(AI_ADDRCONFIG, 0x400),
    c!(AI_V4MAPPED, 0x800),
];

const OPCAO_DE_GETNAMEINFO: &[Constante] = &[
    c!(NI_NOFQDN, 0x1),
    c!(NI_NUMERICHOST, 0x2),
    c!(NI_NAMEREQD, 0x4),
    c!(NI_NUMERICSERV, 0x8),
    c!(NI_DGRAM, 0x10),
];

// _SC_2_C_VERSION e _SC_AVPHYS_PAGES não existem no macOS: sysconf falha com EINVAL, como com um
// nome que o sistema não conhece.
const NOME_DE_SYSCONF: &[Constante] = &[
    c!(_SC_ARG_MAX, 0),
    c!(_SC_BC_BASE_MAX, 1),
    c!(_SC_BC_DIM_MAX, 2),
    c!(_SC_BC_SCALE_MAX, 3),
    c!(_SC_BC_STRING_MAX, 4),
    c!(_SC_CHILD_MAX, 5),
    c!(_SC_CLK_TCK, 6),
    c!(_SC_COLL_WEIGHTS_MAX, 7),
    c!(_SC_EXPR_NEST_MAX, 8),
    c!(_SC_LINE_MAX, 9),
    c!(_SC_NGROUPS_MAX, 10),
    c!(_SC_OPEN_MAX, 11),
    c!(_SC_PASS_MAX, 12),
    c!(_SC_2_C_BIND, 13),
    c!(_SC_2_C_DEV, 14),
    sem!(_SC_2_C_VERSION, 15),
    c!(_SC_2_CHAR_TERM, 16),
    c!(_SC_2_FORT_DEV, 17),
    c!(_SC_2_FORT_RUN, 18),
    c!(_SC_2_LOCALEDEF, 19),
    c!(_SC_2_SW_DEV, 20),
    c!(_SC_2_UPE, 21),
    c!(_SC_2_VERSION, 22),
    c!(_SC_JOB_CONTROL, 23),
    c!(_SC_SAVED_IDS, 24),
    c!(_SC_VERSION, 25),
    c!(_SC_RE_DUP_MAX, 26),
    c!(_SC_STREAM_MAX, 27),
    c!(_SC_TZNAME_MAX, 28),
    c!(_SC_XOPEN_CRYPT, 29),
    c!(_SC_XOPEN_ENH_I18N, 30),
    c!(_SC_XOPEN_SHM, 31),
    c!(_SC_XOPEN_VERSION, 32),
    c!(_SC_XOPEN_XCU_VERSION, 33),
    c!(_SC_XOPEN_REALTIME, 34),
    c!(_SC_XOPEN_REALTIME_THREADS, 35),
    c!(_SC_XOPEN_LEGACY, 36),
    c!(_SC_ATEXIT_MAX, 37),
    c!(_SC_IOV_MAX, 38),
    c!(_SC_PAGESIZE, 39),
    c!(_SC_PAGE_SIZE, 40),
    c!(_SC_XOPEN_UNIX, 41),
    c!(_SC_XBS5_ILP32_OFF32, 42),
    c!(_SC_XBS5_ILP32_OFFBIG, 43),
    c!(_SC_XBS5_LP64_OFF64, 44),
    c!(_SC_XBS5_LPBIG_OFFBIG, 45),
    c!(_SC_AIO_LISTIO_MAX, 46),
    c!(_SC_AIO_MAX, 47),
    c!(_SC_AIO_PRIO_DELTA_MAX, 48),
    c!(_SC_DELAYTIMER_MAX, 49),
    c!(_SC_MQ_OPEN_MAX, 50),
    c!(_SC_MQ_PRIO_MAX, 51),
    c!(_SC_RTSIG_MAX, 52),
    c!(_SC_SEM_NSEMS_MAX, 53),
    c!(_SC_SEM_VALUE_MAX, 54),
    c!(_SC_SIGQUEUE_MAX, 55),
    c!(_SC_TIMER_MAX, 56),
    c!(_SC_ASYNCHRONOUS_IO, 57),
    c!(_SC_FSYNC, 58),
    c!(_SC_MAPPED_FILES, 59),
    c!(_SC_MEMLOCK, 60),
    c!(_SC_MEMLOCK_RANGE, 61),
    c!(_SC_MEMORY_PROTECTION, 62),
    c!(_SC_MESSAGE_PASSING, 63),
    c!(_SC_PRIORITIZED_IO, 64),
    c!(_SC_PRIORITY_SCHEDULING, 65),
    c!(_SC_REALTIME_SIGNALS, 66),
    c!(_SC_SEMAPHORES, 67),
    c!(_SC_SHARED_MEMORY_OBJECTS, 68),
    c!(_SC_SYNCHRONIZED_IO, 69),
    c!(_SC_TIMERS, 70),
    c!(_SC_GETGR_R_SIZE_MAX, 71),
    c!(_SC_GETPW_R_SIZE_MAX, 72),
    c!(_SC_LOGIN_NAME_MAX, 73),
    c!(_SC_THREAD_DESTRUCTOR_ITERATIONS, 74),
    c!(_SC_THREAD_KEYS_MAX, 75),
    c!(_SC_THREAD_STACK_MIN, 76),
    c!(_SC_THREAD_THREADS_MAX, 77),
    c!(_SC_TTY_NAME_MAX, 78),
    c!(_SC_THREADS, 79),
    c!(_SC_THREAD_ATTR_STACKADDR, 80),
    c!(_SC_THREAD_ATTR_STACKSIZE, 81),
    c!(_SC_THREAD_PRIORITY_SCHEDULING, 82),
    c!(_SC_THREAD_PRIO_INHERIT, 83),
    c!(_SC_THREAD_PRIO_PROTECT, 84),
    c!(_SC_THREAD_SAFE_FUNCTIONS, 85),
    c!(_SC_NPROCESSORS_CONF, 96),
    c!(_SC_NPROCESSORS_ONLN, 97),
    c!(_SC_PHYS_PAGES, 98),
    sem!(_SC_AVPHYS_PAGES, 99),
];

const TABELAS: &[Tabela] = &[
    Tabela {
        categoria: Categoria::Errno,
        forma: Forma::Valor {
            erro: libc::EINVAL,
            reserva: Some(5),
            zero: false,
        },
        constantes: ERRNO,
    },
    Tabela {
        categoria: Categoria::Abertura,
        forma: Forma::Mascara {
            campo: Some(Campo {
                android: 0o3,
                hospedeiro: libc::O_ACCMODE,
                valores: MODO_DE_ACESSO,
            }),
            erro: Some(libc::EINVAL),
        },
        constantes: ABERTURA,
    },
    Tabela {
        categoria: Categoria::OpcaoAt,
        forma: Forma::Mascara {
            campo: None,
            erro: Some(libc::EINVAL),
        },
        constantes: OPCAO_AT,
    },
    Tabela {
        categoria: Categoria::ComandoFcntl,
        forma: Forma::Valor {
            erro: libc::EINVAL,
            reserva: None,
            zero: false,
        },
        constantes: COMANDO_FCNTL,
    },
    Tabela {
        categoria: Categoria::Familia,
        forma: Forma::Valor {
            erro: libc::EAFNOSUPPORT,
            reserva: None,
            zero: false,
        },
        constantes: FAMILIA,
    },
    Tabela {
        categoria: Categoria::TipoDeSocket,
        forma: Forma::Mascara {
            campo: Some(Campo {
                android: 0xf,
                hospedeiro: 0xf,
                valores: TIPO_BASE_DE_SOCKET,
            }),
            erro: Some(libc::EINVAL),
        },
        constantes: SINALIZADOR_DE_SOCKET,
    },
    Tabela {
        categoria: Categoria::Mensagem,
        forma: Forma::Mascara {
            campo: None,
            erro: Some(libc::EOPNOTSUPP),
        },
        constantes: MENSAGEM,
    },
    Tabela {
        categoria: Categoria::EventoDePoll,
        forma: Forma::Mascara {
            campo: None,
            erro: None,
        },
        constantes: EVENTO_DE_POLL,
    },
    Tabela {
        categoria: Categoria::Sinal,
        forma: Forma::Valor {
            erro: libc::EINVAL,
            reserva: None,
            zero: true,
        },
        constantes: SINAL,
    },
    Tabela {
        categoria: Categoria::ErroDeEndereco,
        forma: Forma::Valor {
            erro: libc::EAI_FAIL,
            reserva: Some(4),
            zero: false,
        },
        constantes: ERRO_DE_ENDERECO,
    },
    Tabela {
        categoria: Categoria::OpcaoDeGetaddrinfo,
        forma: Forma::Mascara {
            campo: None,
            erro: Some(libc::EAI_BADFLAGS),
        },
        constantes: OPCAO_DE_GETADDRINFO,
    },
    Tabela {
        categoria: Categoria::OpcaoDeGetnameinfo,
        forma: Forma::Mascara {
            campo: None,
            erro: Some(libc::EAI_BADFLAGS),
        },
        constantes: OPCAO_DE_GETNAMEINFO,
    },
    Tabela {
        categoria: Categoria::NomeDeSysconf,
        forma: Forma::Valor {
            erro: libc::EINVAL,
            reserva: None,
            zero: false,
        },
        constantes: NOME_DE_SYSCONF,
    },
];

// SO_LINGER do Linux conta segundos, como o SO_LINGER_SEC do macOS (o SO_LINGER do macOS conta
// tiques do relógio).
const OPCOES_DE_SOCKET: &[Constante] = &[
    c!(SO_DEBUG, 1),
    c!(SO_REUSEADDR, 2),
    c!(SO_TYPE, 3),
    c!(SO_ERROR, 4),
    c!(SO_DONTROUTE, 5),
    c!(SO_BROADCAST, 6),
    c!(SO_SNDBUF, 7),
    c!(SO_RCVBUF, 8),
    c!(SO_KEEPALIVE, 9),
    c!(SO_OOBINLINE, 10),
    c!(SO_LINGER, 13, libc::SO_LINGER_SEC),
    c!(SO_REUSEPORT, 15),
    sem!(SO_PASSCRED, 16),
    sem!(SO_PEERCRED, 17),
    c!(SO_RCVLOWAT, 18),
    c!(SO_SNDLOWAT, 19),
    c!(SO_RCVTIMEO, 20),
    c!(SO_SNDTIMEO, 21),
    sem!(SO_BINDTODEVICE, 25),
    sem!(SO_PROTOCOL, 38),
    // O libcore_io_Linux.cpp responde SO_DOMAIN pela família do endereço do próprio socket.
    sem!(SO_DOMAIN, 39),
];

const OPCOES_DE_IP: &[Constante] = &[
    c!(IP_TOS, 1),
    c!(IP_TTL, 2),
    c!(IP_RECVTOS, 13),
    c!(IP_MULTICAST_IF, 32),
    c!(IP_MULTICAST_TTL, 33),
    c!(IP_MULTICAST_LOOP, 34),
    c!(MCAST_JOIN_GROUP, 42),
    c!(MCAST_BLOCK_SOURCE, 43),
    c!(MCAST_UNBLOCK_SOURCE, 44),
    c!(MCAST_LEAVE_GROUP, 45),
    c!(MCAST_JOIN_SOURCE_GROUP, 46),
    c!(MCAST_LEAVE_SOURCE_GROUP, 47),
    sem!(IP_MULTICAST_ALL, 49),
];

// IPV6_RECVHOPOPTS, IPV6_RECVRTHDR e IPV6_RECVDSTOPTS faltam no crate libc; os valores são os da
// RFC 3542 em <netinet6/in6.h> do macOS.
const OPCOES_DE_IPV6: &[Constante] = &[
    c!(IPV6_CHECKSUM, 7),
    c!(IPV6_UNICAST_HOPS, 16),
    c!(IPV6_MULTICAST_IF, 17),
    c!(IPV6_MULTICAST_HOPS, 18),
    c!(IPV6_MULTICAST_LOOP, 19),
    c!(IPV6_V6ONLY, 26),
    c!(MCAST_JOIN_GROUP, 42),
    c!(MCAST_BLOCK_SOURCE, 43),
    c!(MCAST_UNBLOCK_SOURCE, 44),
    c!(MCAST_LEAVE_GROUP, 45),
    c!(MCAST_JOIN_SOURCE_GROUP, 46),
    c!(MCAST_LEAVE_SOURCE_GROUP, 47),
    c!(IPV6_RECVPKTINFO, 49),
    c!(IPV6_PKTINFO, 50),
    c!(IPV6_RECVHOPLIMIT, 51),
    c!(IPV6_RECVHOPOPTS, 53, 39),
    c!(IPV6_RECVRTHDR, 56, 38),
    c!(IPV6_RECVDSTOPTS, 58, 40),
    c!(IPV6_RECVTCLASS, 66),
    c!(IPV6_TCLASS, 67),
];

const OPCOES_DE_TCP: &[Constante] = &[c!(TCP_NODELAY, 1), sem!(TCP_USER_TIMEOUT, 18)];

const OPCOES_DE_UDP: &[Constante] = &[
    sem!(UDP_ENCAP, 100),
    sem!(UDP_SEGMENT, 103),
    sem!(UDP_GRO, 104),
];

const NIVEIS: &[Nivel] = &[
    Nivel {
        nivel: c!(SOL_SOCKET, 1),
        opcoes: OPCOES_DE_SOCKET,
    },
    Nivel {
        nivel: c!(IPPROTO_IP, 0),
        opcoes: OPCOES_DE_IP,
    },
    Nivel {
        nivel: c!(IPPROTO_IPV6, 41),
        opcoes: OPCOES_DE_IPV6,
    },
    Nivel {
        nivel: c!(IPPROTO_TCP, 6),
        opcoes: OPCOES_DE_TCP,
    },
    Nivel {
        nivel: c!(IPPROTO_UDP, 17),
        opcoes: OPCOES_DE_UDP,
    },
    Nivel {
        nivel: sem!(SOL_PACKET, 263),
        opcoes: &[],
    },
];

const OPCAO_SEM_EQUIVALENTE: i32 = libc::ENOPROTOOPT;

// Sem IP_MULTICAST_ALL, o macOS só entrega multicast dos grupos em que o socket entrou: é o
// comportamento do Linux com a opção desligada, que o libcore pede em todo socket de datagrama.
const OPCOES_FIXAS: &[OpcaoFixa] = &[OpcaoFixa {
    nivel: 0,
    opcao: 49,
    valor: 0,
}];

pub fn tabelas() -> &'static [Tabela] {
    TABELAS
}

pub fn niveis() -> &'static [Nivel] {
    NIVEIS
}

pub fn opcoes_fixas() -> &'static [OpcaoFixa] {
    OPCOES_FIXAS
}

pub fn opcao_sem_equivalente() -> i32 {
    OPCAO_SEM_EQUIVALENTE
}
