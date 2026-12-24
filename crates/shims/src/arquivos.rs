// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Arquivos, diretórios e descritores: as estruturas e os sinalizadores do Android sobre as chamadas
//! do hospedeiro. Os caminhos são do Android e passam pela fachada (ADR 0012).

use std::ffi::{CStr, c_char, c_void};

use host::sistema::Resultado;
use host::sistema::arquivos::{self, DIRETORIO_ATUAL, Data, Diretorio, Estado};

use crate::entrada_variadica;
use crate::errno::{
    self, EFAULT, EINVAL, EISDIR, ENOTTY, ERANGE, tamanho_ou_menos_um, zero_ou_menos_um,
};
use crate::exportacao::{Exportacao, tabela};
use crate::registro;
use crate::textos;
use crate::variadicas::VaList;

/// O caminho, ou `EFAULT` se nulo.
///
/// # Safety
/// `caminho` é nulo ou uma string C que vive enquanto o resultado for usado.
unsafe fn caminho<'a>(caminho: *const c_char) -> Resultado<&'a CStr> {
    if caminho.is_null() {
        return Err(EFAULT);
    }
    // SAFETY: pelo contrato da função.
    Ok(unsafe { CStr::from_ptr(caminho) })
}

const CRIAR: i32 = 0o100;
const TEMPORARIO: i32 = 0o20_000_000;
/// `O_LARGEFILE`: todo arquivo é grande em 64 bits.
const GRANDE: i32 = 0o400_000;

/// # Safety
/// Como `openat(2)`, com o modo depois dos sinalizadores se eles o pedem.
unsafe extern "C" fn abrir_em(
    diretorio: i32,
    nome: *const c_char,
    opcoes: i32,
    lista: *mut VaList,
) -> i32 {
    let modo = if opcoes & (CRIAR | TEMPORARIO) != 0 {
        // SAFETY: com O_CREAT, quem chama passa o modo, um mode_t de 32 bits.
        unsafe { (*lista).proximo::<u32>() }
    } else {
        0
    };
    // SAFETY: como openat(2).
    let aberto = unsafe { caminho(nome) }
        .and_then(|nome| arquivos::abrir(diretorio, nome, opcoes & !GRANDE, modo));
    errno::ou(aberto, -1)
}

unsafe extern "C" fn abrir(nome: *const c_char, opcoes: i32, lista: *mut VaList) -> i32 {
    // SAFETY: como open(2).
    unsafe { abrir_em(DIRETORIO_ATUAL, nome, opcoes, lista) }
}

entrada_variadica!(fn open, fixos = 2, abrir);
entrada_variadica!(fn openat, fixos = 3, abrir_em);

/// O `open` sem modo do `FORTIFY`: criar sem dizer o modo encerra o processo.
unsafe extern "C" fn open_2(nome: *const c_char, opcoes: i32) -> i32 {
    if opcoes & (CRIAR | TEMPORARIO) != 0 {
        registro::fatal("FORTIFY: open: called with O_CREAT/O_TMPFILE but no mode");
    }
    // SAFETY: como open(2); sem O_CREAT, a lista não é lida.
    unsafe { abrir(nome, opcoes, std::ptr::null_mut()) }
}

extern "C" fn close(descritor: i32) -> i32 {
    zero_ou_menos_um(arquivos::fechar(descritor))
}

extern "C" fn dup(descritor: i32) -> i32 {
    errno::ou(arquivos::duplicar(descritor), -1)
}

unsafe extern "C" fn read(descritor: i32, destino: *mut c_void, tamanho: usize) -> isize {
    // SAFETY: como read(2).
    tamanho_ou_menos_um(unsafe { arquivos::ler(descritor, destino, tamanho) })
}

unsafe extern "C" fn pread(
    descritor: i32,
    destino: *mut c_void,
    tamanho: usize,
    posicao: i64,
) -> isize {
    // SAFETY: como pread(2).
    tamanho_ou_menos_um(unsafe { arquivos::ler_em(descritor, destino, tamanho, posicao) })
}

unsafe extern "C" fn write(descritor: i32, origem: *const c_void, tamanho: usize) -> isize {
    // SAFETY: como write(2).
    tamanho_ou_menos_um(unsafe { arquivos::escrever(descritor, origem, tamanho) })
}

unsafe extern "C" fn read_chk(
    descritor: i32,
    destino: *mut c_void,
    tamanho: usize,
    bloco: usize,
) -> isize {
    textos::conferir_quantidade("read", "count", tamanho);
    textos::conferir_bloco("read", "write into", tamanho, bloco);
    // SAFETY: como read(2).
    unsafe { read(descritor, destino, tamanho) }
}

unsafe extern "C" fn write_chk(
    descritor: i32,
    origem: *const c_void,
    tamanho: usize,
    bloco: usize,
) -> isize {
    textos::conferir_quantidade("write", "count", tamanho);
    textos::conferir_bloco("write", "read from", tamanho, bloco);
    // SAFETY: como write(2).
    unsafe { write(descritor, origem, tamanho) }
}

extern "C" fn lseek(descritor: i32, posicao: i64, origem: i32) -> i64 {
    errno::ou(arquivos::posicionar(descritor, posicao, origem), -1)
}

extern "C" fn fsync(descritor: i32) -> i32 {
    zero_ou_menos_um(arquivos::sincronizar(descritor))
}

extern "C" fn flock(descritor: i32, operacao: i32) -> i32 {
    zero_ou_menos_um(arquivos::travar(descritor, operacao))
}

extern "C" fn ftruncate(descritor: i32, tamanho: i64) -> i32 {
    zero_ou_menos_um(arquivos::cortar_descritor(descritor, tamanho))
}

unsafe extern "C" fn truncate(nome: *const c_char, tamanho: i64) -> i32 {
    // SAFETY: como truncate(2).
    zero_ou_menos_um(unsafe { caminho(nome) }.and_then(|nome| arquivos::cortar(nome, tamanho)))
}

extern "C" fn fchmod(descritor: i32, modo: u32) -> i32 {
    zero_ou_menos_um(arquivos::mudar_modo_do_descritor(descritor, modo))
}

/// `AT_SYMLINK_NOFOLLOW` e `AT_REMOVEDIR` do Android.
const SEM_SEGUIR: i32 = 0x100;
const PASTA: i32 = 0x200;

unsafe extern "C" fn fchmodat(diretorio: i32, nome: *const c_char, modo: u32, opcoes: i32) -> i32 {
    if opcoes & !SEM_SEGUIR != 0 {
        errno::definir(EINVAL);
        return -1;
    }
    // SAFETY: como fchmodat(2).
    zero_ou_menos_um(
        unsafe { caminho(nome) }
            .and_then(|nome| arquivos::mudar_modo(diretorio, nome, modo, opcoes & SEM_SEGUIR == 0)),
    )
}

extern "C" fn isatty(descritor: i32) -> i32 {
    errno::ou(arquivos::eh_terminal(descritor).map(|()| 1), 0)
}

unsafe extern "C" fn access(nome: *const c_char, modo: i32) -> i32 {
    // SAFETY: como access(2).
    zero_ou_menos_um(
        unsafe { caminho(nome) }.and_then(|nome| arquivos::conferir_acesso(nome, modo)),
    )
}

unsafe extern "C" fn chdir(nome: *const c_char) -> i32 {
    // SAFETY: como chdir(2).
    zero_ou_menos_um(unsafe { caminho(nome) }.and_then(arquivos::mudar_de_diretorio))
}

/// Com o destino nulo, o bionic aloca: o tamanho pedido, ou o necessário se for 0.
unsafe extern "C" fn getcwd(destino: *mut u8, capacidade: usize) -> *mut u8 {
    let atual = arquivos::diretorio_atual();
    if destino.is_null() {
        if capacidade != 0 && capacidade <= atual.len() {
            errno::definir(ERANGE);
            return std::ptr::null_mut();
        }
        return textos::duplicar(&atual);
    }
    if capacidade <= atual.len() {
        errno::definir(if capacidade == 0 { EINVAL } else { ERANGE });
        return std::ptr::null_mut();
    }
    // SAFETY: como getcwd(3): o destino tem `capacidade` bytes.
    unsafe { textos::copiar_cortando(destino, &atual, capacidade) };
    destino
}

unsafe extern "C" fn mkdir(nome: *const c_char, modo: u32) -> i32 {
    // SAFETY: como mkdir(2).
    zero_ou_menos_um(
        unsafe { caminho(nome) }.and_then(|nome| arquivos::criar_diretorio(nome, modo)),
    )
}

unsafe extern "C" fn unlink(nome: *const c_char) -> i32 {
    // SAFETY: como unlink(2).
    unsafe { unlinkat(DIRETORIO_ATUAL, nome, 0) }
}

unsafe extern "C" fn unlinkat(diretorio: i32, nome: *const c_char, opcoes: i32) -> i32 {
    if opcoes & !PASTA != 0 {
        errno::definir(EINVAL);
        return -1;
    }
    // SAFETY: como unlinkat(2).
    zero_ou_menos_um(
        unsafe { caminho(nome) }
            .and_then(|nome| arquivos::apagar(diretorio, nome, opcoes & PASTA != 0)),
    )
}

unsafe extern "C" fn remove(nome: *const c_char) -> i32 {
    // SAFETY: como remove(3).
    zero_ou_menos_um(unsafe { caminho(nome) }.and_then(|nome| {
        match arquivos::apagar(DIRETORIO_ATUAL, nome, false) {
            Err(EISDIR) => arquivos::apagar(DIRETORIO_ATUAL, nome, true),
            outro => outro,
        }
    }))
}

macro_rules! de_dois_caminhos {
    ($($nome:ident => $funcao:path;)+) => {$(
        unsafe extern "C" fn $nome(origem: *const c_char, destino: *const c_char) -> i32 {
            // SAFETY: como a chamada de mesmo nome.
            let caminhos = unsafe { caminho(origem).and_then(|o| Ok((o, caminho(destino)?))) };
            zero_ou_menos_um(caminhos.and_then(|(origem, destino)| $funcao(origem, destino)))
        }
    )+};
}

de_dois_caminhos! {
    link => arquivos::criar_link;
    rename => arquivos::renomear;
    symlink => arquivos::criar_link_simbolico;
}

unsafe extern "C" fn readlink(nome: *const c_char, destino: *mut u8, capacidade: usize) -> isize {
    // SAFETY: como readlink(2).
    tamanho_ou_menos_um(unsafe {
        caminho(nome).and_then(|nome| arquivos::ler_link(nome, destino, capacidade))
    })
}

unsafe extern "C" fn realpath(nome: *const c_char, destino: *mut u8) -> *mut u8 {
    const MAIOR: usize = 4096;
    if nome.is_null() {
        errno::definir(EINVAL);
        return std::ptr::null_mut();
    }
    // SAFETY: como realpath(3).
    match unsafe { caminho(nome) }.and_then(arquivos::resolver) {
        Ok(resolvido) if destino.is_null() => textos::duplicar(&resolvido),
        Ok(resolvido) => {
            // SAFETY: como realpath(3): o destino tem PATH_MAX bytes, e o caminho cabe neles.
            unsafe { textos::copiar_cortando(destino, &resolvido, MAIOR) };
            destino
        }
        Err(erro) => {
            errno::definir(erro);
            std::ptr::null_mut()
        }
    }
}

/// `struct timespec`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Instante {
    pub segundos: i64,
    pub nanos: i64,
}

impl From<(i64, i64)> for Instante {
    fn from((segundos, nanos): (i64, i64)) -> Instante {
        Instante { segundos, nanos }
    }
}

/// `struct stat` do Android para arm64.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Stat {
    aparelho: u64,
    inode: u64,
    modo: u32,
    links: u32,
    uid: u32,
    gid: u32,
    aparelho_especial: u64,
    enchimento_1: u64,
    tamanho: i64,
    bloco: i32,
    enchimento_2: i32,
    blocos: i64,
    acesso: Instante,
    modificacao: Instante,
    mudanca: Instante,
    enchimento_3: [u32; 2],
}

impl From<Estado> for Stat {
    fn from(estado: Estado) -> Stat {
        Stat {
            aparelho: estado.aparelho,
            inode: estado.inode,
            modo: estado.modo,
            links: estado.links,
            uid: estado.uid,
            gid: estado.gid,
            aparelho_especial: estado.aparelho_especial,
            tamanho: estado.tamanho,
            bloco: estado.bloco,
            blocos: estado.blocos,
            acesso: estado.acesso.into(),
            modificacao: estado.modificacao.into(),
            mudanca: estado.mudanca.into(),
            ..Stat::default()
        }
    }
}

/// # Safety
/// `destino` é gravável, no layout do Android.
unsafe fn entregar_estado(estado: Resultado<Estado>, destino: *mut Stat) -> i32 {
    zero_ou_menos_um(estado.map(|estado| {
        // SAFETY: pelo contrato da função.
        unsafe { destino.write(estado.into()) }
    }))
}

unsafe extern "C" fn stat(nome: *const c_char, destino: *mut Stat) -> i32 {
    // SAFETY: como stat(2).
    unsafe {
        let estado = caminho(nome).and_then(|nome| arquivos::estado_do_caminho(nome, true));
        entregar_estado(estado, destino)
    }
}

unsafe extern "C" fn lstat(nome: *const c_char, destino: *mut Stat) -> i32 {
    // SAFETY: como lstat(2).
    unsafe {
        let estado = caminho(nome).and_then(|nome| arquivos::estado_do_caminho(nome, false));
        entregar_estado(estado, destino)
    }
}

unsafe extern "C" fn fstat(descritor: i32, destino: *mut Stat) -> i32 {
    // SAFETY: como fstat(2).
    unsafe { entregar_estado(arquivos::estado_do_descritor(descritor), destino) }
}

/// `struct statvfs` do Android para arm64.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct StatVfs {
    bloco: u64,
    fragmento: u64,
    blocos: u64,
    livres: u64,
    disponiveis: u64,
    arquivos: u64,
    arquivos_livres: u64,
    arquivos_disponiveis: u64,
    id: u64,
    opcoes: u64,
    maior_nome: u64,
    reservado: [u32; 6],
}

unsafe extern "C" fn statvfs(nome: *const c_char, destino: *mut StatVfs) -> i32 {
    const SO_LEITURA: u64 = 1;
    const SEM_SETUID: u64 = 2;
    // SAFETY: como statvfs(3).
    let volume = unsafe { caminho(nome) }.and_then(arquivos::volume);
    zero_ou_menos_um(volume.map(|volume| {
        let estado = StatVfs {
            bloco: volume.bloco,
            fragmento: volume.bloco,
            blocos: volume.blocos,
            livres: volume.livres,
            disponiveis: volume.disponiveis,
            arquivos: volume.arquivos,
            arquivos_livres: volume.arquivos_livres,
            arquivos_disponiveis: volume.arquivos_livres,
            id: volume.id,
            opcoes: (u64::from(volume.so_leitura) * SO_LEITURA)
                | (u64::from(volume.sem_setuid) * SEM_SETUID),
            maior_nome: volume.maior_nome,
            reservado: [0; 6],
        };
        // SAFETY: como statvfs(3): o destino é gravável, no layout do Android.
        unsafe { destino.write(estado) }
    }))
}

/// O limite do bionic para o caminho, depois de conferir que ele existe. Os números de `_PC_*` e os
/// valores são os do Linux, não os do hospedeiro.
unsafe extern "C" fn pathconf(nome: *const c_char, qual: i32) -> i64 {
    // SAFETY: como pathconf(3).
    let volume = match unsafe { caminho(nome) }.and_then(arquivos::volume) {
        Ok(volume) => volume,
        Err(erro) => {
            errno::definir(erro);
            return -1;
        }
    };
    let bloco = volume.bloco as i64;
    match qual {
        // _PC_FILESIZEBITS, _PC_LINK_MAX, _PC_MAX_CANON, _PC_MAX_INPUT, _PC_NAME_MAX, _PC_PATH_MAX,
        // _PC_PIPE_BUF, _PC_2_SYMLINKS, _PC_ALLOC_SIZE_MIN, _PC_REC_MIN_XFER_SIZE,
        // _PC_REC_XFER_ALIGN, _PC_CHOWN_RESTRICTED, _PC_NO_TRUNC e _PC_VDISABLE.
        0 => 64,
        1 => 127,
        2 | 3 => 255,
        4 => volume.maior_nome as i64,
        5 | 6 => 4096,
        7 | 14 | 15 => 1,
        8 | 11 | 12 => bloco,
        16 => 0,
        // _PC_REC_INCR_XFER_SIZE, _PC_REC_MAX_XFER_SIZE, _PC_SYMLINK_MAX, _PC_ASYNC_IO, _PC_PRIO_IO e
        // _PC_SYNC_IO: sem limite informado.
        9 | 10 | 13 | 17..=19 => -1,
        _ => {
            errno::definir(EINVAL);
            -1
        }
    }
}

/// O `tv_nsec` que pede a hora atual, e o que mantém a data.
const AGORA: i64 = (1 << 30) - 1;
const MANTER: i64 = (1 << 30) - 2;

unsafe extern "C" fn utimensat(
    diretorio: i32,
    nome: *const c_char,
    datas: *const [Instante; 2],
    opcoes: i32,
) -> i32 {
    // SAFETY: como utimensat(2): nulo ou duas datas.
    let datas = unsafe { datas.as_ref() }.map_or(Ok([Data::Agora; 2]), |datas| {
        let data = |instante: Instante| match instante.nanos {
            AGORA => Ok(Data::Agora),
            MANTER => Ok(Data::Mantida),
            nanos @ 0..1_000_000_000 => Ok(Data::Em {
                segundos: instante.segundos,
                nanos,
            }),
            _ => Err(EINVAL),
        };
        Ok([data(datas[0])?, data(datas[1])?])
    });
    if opcoes & !SEM_SEGUIR != 0 {
        errno::definir(EINVAL);
        return -1;
    }
    zero_ou_menos_um(datas.and_then(|datas| {
        // SAFETY: como utimensat(2).
        let nome = unsafe { caminho(nome) }?;
        arquivos::datar(diretorio, nome, datas, opcoes & SEM_SEGUIR == 0)
    }))
}

/// Os comandos sem estrutura; as travas de trecho (`F_SETLK` e afins), que nenhuma biblioteca do app
/// usa, falham com `EINVAL`.
///
/// # Safety
/// Como `fcntl(2)`.
unsafe extern "C" fn controlar(descritor: i32, comando: i32, lista: *mut VaList) -> i32 {
    // SAFETY: a entrada guarda os registradores: ler um argumento que não foi passado dá lixo, que os
    // comandos sem argumento ignoram.
    let argumento = unsafe { (*lista).proximo::<i32>() };
    let resultado = arquivos::controlar(descritor, comando, argumento & !GRANDE);
    if resultado == Err(EINVAL) {
        registro::recusar(format!("fcntl: comando {comando} recusado"));
    }
    errno::ou(resultado, -1)
}

entrada_variadica!(fn fcntl, fixos = 2, controlar);

/// `RNDGETENTCNT`: a entropia, em bits, do gerador do sistema.
const ENTROPIA: i32 = 0x8004_5200_u32 as i32;

/// Só o pedido que as bibliotecas do app fazem; os outros falham com `ENOTTY`, como num descritor
/// que não os conhece.
///
/// # Safety
/// Como `ioctl(2)`.
unsafe extern "C" fn pedir(descritor: i32, pedido: i32, lista: *mut VaList) -> i32 {
    if let Err(erro) = arquivos::estado_do_descritor(descritor) {
        errno::definir(erro);
        return -1;
    }
    if pedido == ENTROPIA {
        // SAFETY: o argumento deste pedido é um ponteiro para int.
        unsafe { *(*lista).proximo::<*mut i32>() = 256 };
        return 0;
    }
    registro::recusar(format!("ioctl: pedido {pedido:#x} recusado"));
    errno::definir(ENOTTY);
    -1
}

entrada_variadica!(fn ioctl, fixos = 2, pedir);

unsafe extern "C" fn sendfile(
    saida: i32,
    entrada: i32,
    posicao: *mut i64,
    tamanho: usize,
) -> isize {
    /// O máximo que o Linux copia por chamada.
    const MAIOR: usize = 0x7FFF_F000;
    // SAFETY: como sendfile(2): a posição é nula ou gravável.
    unsafe {
        let inicio = posicao.as_ref().copied();
        let copiados = arquivos::copiar(saida, entrada, inicio, tamanho.min(MAIOR));
        if let (Ok(copiados), Some(inicio)) = (copiados, inicio) {
            *posicao = inicio + copiados as i64;
        }
        tamanho_ou_menos_um(copiados)
    }
}

/// `struct pollfd`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct PollFd {
    descritor: i32,
    pedidos: i16,
    prontos: i16,
}

unsafe extern "C" fn poll(itens: *mut PollFd, quantos: u32, limite_ms: i32) -> i32 {
    if itens.is_null() && quantos > 0 {
        errno::definir(EFAULT);
        return -1;
    }
    let itens = if quantos == 0 {
        &mut []
    } else {
        // SAFETY: como poll(2).
        unsafe { std::slice::from_raw_parts_mut(itens, quantos as usize) }
    };
    let mut pedidos: Vec<(i32, i16, i16)> =
        itens.iter().map(|i| (i.descritor, i.pedidos, 0)).collect();
    let prontos = arquivos::esperar_eventos(&mut pedidos, limite_ms);
    if prontos.is_ok() {
        for (item, pedido) in itens.iter_mut().zip(pedidos) {
            item.prontos = pedido.2;
        }
    }
    errno::ou(prontos, -1)
}

/// `struct dirent` do Android para arm64.
#[repr(C)]
struct Dirent {
    inode: u64,
    posicao: i64,
    tamanho: u16,
    tipo: u8,
    nome: [u8; 256],
}

/// O `DIR` do Android, opaco para o app: o diretório do hospedeiro e a última entrada lida.
struct Dir {
    diretorio: Diretorio,
    lidas: i64,
    entrada: Dirent,
}

fn novo_dir(diretorio: Resultado<Diretorio>) -> *mut Dir {
    errno::ou(
        diretorio.map(|diretorio| {
            Box::into_raw(Box::new(Dir {
                diretorio,
                lidas: 0,
                entrada: Dirent {
                    inode: 0,
                    posicao: 0,
                    tamanho: 0,
                    tipo: 0,
                    nome: [0; 256],
                },
            }))
        }),
        std::ptr::null_mut(),
    )
}

unsafe extern "C" fn opendir(nome: *const c_char) -> *mut Dir {
    // SAFETY: como opendir(3).
    novo_dir(unsafe { caminho(nome) }.and_then(Diretorio::abrir))
}

extern "C" fn fdopendir(descritor: i32) -> *mut Dir {
    novo_dir(Diretorio::do_descritor(descritor))
}

unsafe extern "C" fn readdir(dir: *mut Dir) -> *mut Dirent {
    // SAFETY: como readdir(3): o DIR veio de opendir ou fdopendir, e duas threads não o leem ao
    // mesmo tempo.
    let Some(dir) = (unsafe { dir.as_mut() }) else {
        registro::fatal("FORTIFY: readdir: null DIR*");
    };
    let proxima = loop {
        match dir.diretorio.proxima() {
            // Cortado, o nome seria de um arquivo que não existe.
            Ok(Some(entrada)) if entrada.nome.len() >= dir.entrada.nome.len() => {
                registro::recusar("readdir: nome com mais de 255 bytes fora da lista");
            }
            proxima => break proxima,
        }
    };
    match proxima {
        Ok(Some(entrada)) => {
            dir.lidas += 1;
            let tamanho = entrada.nome.len();
            dir.entrada.inode = entrada.inode;
            dir.entrada.posicao = dir.lidas;
            dir.entrada.tipo = entrada.tipo;
            dir.entrada.nome[..tamanho].copy_from_slice(&entrada.nome[..tamanho]);
            dir.entrada.nome[tamanho] = 0;
            dir.entrada.tamanho =
                (std::mem::offset_of!(Dirent, nome) + tamanho + 1).next_multiple_of(8) as u16;
            &mut dir.entrada
        }
        Ok(None) => std::ptr::null_mut(),
        Err(erro) => {
            errno::definir(erro);
            std::ptr::null_mut()
        }
    }
}

unsafe extern "C" fn closedir(dir: *mut Dir) -> i32 {
    if dir.is_null() {
        errno::definir(EINVAL);
        return -1;
    }
    // SAFETY: como closedir(3): o DIR veio de `novo_dir` e deixa de ser usado.
    let dir = unsafe { Box::from_raw(dir) };
    zero_ou_menos_um(dir.diretorio.fechar())
}

// Ver `fluxos::exportacoes` sobre o `inline`.
#[inline(never)]
pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "__open_2" => open_2,
        "__read_chk" => read_chk,
        "__write_chk" => write_chk,
        "access" => access,
        "chdir" => chdir,
        "close" => close,
        "closedir" => closedir,
        "dup" => dup,
        "fchmod" => fchmod,
        "fchmodat" => fchmodat,
        "fcntl" => fcntl,
        "fdopendir" => fdopendir,
        "flock" => flock,
        "fstat" => fstat,
        "fsync" => fsync,
        "ftruncate" => ftruncate,
        "getcwd" => getcwd,
        "ioctl" => ioctl,
        "isatty" => isatty,
        "link" => link,
        "lseek" => lseek,
        "lseek64" => lseek,
        "lstat" => lstat,
        "mkdir" => mkdir,
        "open" => open,
        "openat" => openat,
        "opendir" => opendir,
        "pathconf" => pathconf,
        "poll" => poll,
        "pread" => pread,
        "read" => read,
        "readdir" => readdir,
        "readlink" => readlink,
        "realpath" => realpath,
        "remove" => remove,
        "rename" => rename,
        "sendfile" => sendfile,
        "stat" => stat,
        "statvfs" => statvfs,
        "symlink" => symlink,
        "truncate" => truncate,
        "unlink" => unlink,
        "unlinkat" => unlinkat,
        "utimensat" => utimensat,
        "write" => write,
    }
}

#[cfg(test)]
mod testes;
