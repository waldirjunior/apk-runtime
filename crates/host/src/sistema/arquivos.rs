// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Arquivos, diretórios e descritores. Os caminhos são do Android, traduzidos pela fachada, e os
//! sinalizadores têm os valores do Android.

use std::ffi::{CStr, CString, OsStr, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::{Resultado, conferir, conferir_tamanho, erro, traduzir, ultimo_erro};
use crate::constantes::{self, Categoria};
use crate::exportacoes_da_libc as fachada;
use crate::fachada::do_processo;

/// `AT_FDCWD` do Android.
pub const DIRETORIO_ATUAL: i32 = -100;

/// O caminho do Android de `caminho` visto a partir do diretório aberto em `descritor`, como nas
/// funções `*at`. A fachada recusa depois o que sair das raízes.
fn a_partir_de(descritor: i32, caminho: &CStr) -> Resultado<CString> {
    if descritor == DIRETORIO_ATUAL || caminho.to_bytes().first() == Some(&b'/') {
        return Ok(caminho.to_owned());
    }
    if caminho.is_empty() {
        return Err(erro::ENOENT);
    }
    let mut pasta = [0u8; libc::PATH_MAX as usize];
    // SAFETY: F_GETPATH grava até PATH_MAX bytes no buffer.
    conferir(unsafe { libc::fcntl(descritor, libc::F_GETPATH, pasta.as_mut_ptr()) })?;
    let pasta = CStr::from_bytes_until_nul(&pasta).map_err(|_| erro::EIO)?;
    let pasta = Path::new(OsStr::from_bytes(pasta.to_bytes()));
    if !pasta.is_dir() {
        return Err(constantes::errno_para_android(libc::ENOTDIR));
    }
    let android = do_processo()
        .para_android(pasta)
        .ok_or_else(|| constantes::errno_para_android(libc::EACCES))?;
    CString::new([android.as_bytes(), b"/", caminho.to_bytes()].concat()).map_err(|_| erro::EINVAL)
}

pub fn abrir(diretorio: i32, caminho: &CStr, opcoes: i32, modo: u32) -> Resultado<i32> {
    let opcoes = traduzir(Categoria::Abertura, opcoes)?;
    let caminho = a_partir_de(diretorio, caminho)?;
    // SAFETY: o caminho é uma string C viva durante a chamada.
    conferir(unsafe { fachada::host_libc_open(caminho.as_ptr(), opcoes, modo as i32) })
}

pub fn fechar(descritor: i32) -> Resultado<()> {
    // SAFETY: fecha o descritor que quem chama pediu; inválido volta como erro.
    conferir(unsafe { libc::close(descritor) }).map(drop)
}

/// # Safety
/// `destino` é gravável por `tamanho` bytes.
pub unsafe fn ler(descritor: i32, destino: *mut c_void, tamanho: usize) -> Resultado<usize> {
    // SAFETY: pelo contrato da função.
    conferir_tamanho(unsafe { libc::read(descritor, destino, tamanho) })
}

/// # Safety
/// `destino` é gravável por `tamanho` bytes.
pub unsafe fn ler_em(
    descritor: i32,
    destino: *mut c_void,
    tamanho: usize,
    posicao: i64,
) -> Resultado<usize> {
    // SAFETY: pelo contrato da função.
    conferir_tamanho(unsafe { libc::pread(descritor, destino, tamanho, posicao) })
}

/// # Safety
/// `origem` é legível por `tamanho` bytes.
pub unsafe fn escrever(descritor: i32, origem: *const c_void, tamanho: usize) -> Resultado<usize> {
    // SAFETY: pelo contrato da função.
    conferir_tamanho(unsafe { libc::write(descritor, origem, tamanho) })
}

pub fn duplicar(descritor: i32) -> Resultado<i32> {
    // SAFETY: descritor inválido volta como erro.
    conferir(unsafe { libc::dup(descritor) })
}

/// `origem` é `SEEK_SET`, `SEEK_CUR` ou `SEEK_END`, iguais nos dois sistemas; os outros valores têm
/// sentido diferente em cada um.
pub fn posicionar(descritor: i32, posicao: i64, origem: i32) -> Resultado<i64> {
    if !(0..=2).contains(&origem) {
        return Err(erro::EINVAL);
    }
    // SAFETY: descritor inválido volta como erro.
    let posicao = unsafe { libc::lseek(descritor, posicao, origem) };
    if posicao < 0 {
        Err(ultimo_erro())
    } else {
        Ok(posicao)
    }
}

/// O `fcntl` dos comandos sem estrutura: cópia, `FD_CLOEXEC` e sinalizadores de abertura.
pub fn controlar(descritor: i32, comando_android: i32, argumento: i32) -> Resultado<i32> {
    let comando = traduzir(Categoria::ComandoFcntl, comando_android)?;
    let argumento = match comando {
        libc::F_DUPFD | libc::F_DUPFD_CLOEXEC | libc::F_GETFD | libc::F_SETFD | libc::F_GETFL => {
            argumento
        }
        libc::F_SETFL => traduzir(Categoria::Abertura, argumento)?,
        _ => return Err(erro::EINVAL),
    };
    // SAFETY: os comandos acima só recebem um inteiro.
    let resultado = conferir(unsafe { libc::fcntl(descritor, comando, argumento) })?;
    if comando == libc::F_GETFL {
        return constantes::para_android(Categoria::Abertura, resultado).ok_or(erro::EINVAL);
    }
    Ok(resultado)
}

pub fn eh_terminal(descritor: i32) -> Resultado<()> {
    // SAFETY: descritor inválido volta como erro.
    if unsafe { libc::isatty(descritor) } == 1 {
        Ok(())
    } else {
        Err(ultimo_erro())
    }
}

pub fn sincronizar(descritor: i32) -> Resultado<()> {
    // SAFETY: descritor inválido volta como erro.
    conferir(unsafe { libc::fsync(descritor) }).map(drop)
}

/// `operacao` tem os números de `LOCK_*`, iguais nos dois sistemas.
pub fn travar(descritor: i32, operacao: i32) -> Resultado<()> {
    // SAFETY: descritor inválido volta como erro.
    conferir(unsafe { libc::flock(descritor, operacao) }).map(drop)
}

pub fn cortar_descritor(descritor: i32, tamanho: i64) -> Resultado<()> {
    // SAFETY: descritor inválido volta como erro.
    conferir(unsafe { libc::ftruncate(descritor, tamanho) }).map(drop)
}

pub fn mudar_modo_do_descritor(descritor: i32, modo: u32) -> Resultado<()> {
    // SAFETY: descritor inválido volta como erro.
    conferir(unsafe { libc::fchmod(descritor, modo as libc::mode_t) }).map(drop)
}

/// O que `stat` diz de um arquivo, com o número do aparelho no formato do Android e o dono visto
/// pelo app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estado {
    pub aparelho: u64,
    pub inode: u64,
    pub modo: u32,
    pub links: u32,
    pub uid: u32,
    pub gid: u32,
    pub aparelho_especial: u64,
    pub tamanho: i64,
    pub bloco: i32,
    pub blocos: i64,
    pub acesso: (i64, i64),
    pub modificacao: (i64, i64),
    pub mudanca: (i64, i64),
}

/// O número de aparelho do macOS (8 bits de maior, 24 de menor) no formato de 64 bits do Linux.
fn aparelho(hospedeiro: libc::dev_t) -> u64 {
    let maior = u64::from((hospedeiro as u32) >> 24);
    let menor = u64::from(hospedeiro as u32 & 0xFF_FFFF);
    (maior & 0xFFFF_F000) << 32 | (maior & 0xFFF) << 8 | (menor & 0xFFFF_FF00) << 12 | menor & 0xFF
}

fn estado(ler: impl FnOnce(*mut libc::stat) -> i32) -> Resultado<Estado> {
    let mut estado = std::mem::MaybeUninit::<libc::stat>::zeroed();
    conferir(ler(estado.as_mut_ptr()))?;
    // SAFETY: a chamada preencheu a estrutura.
    let estado = unsafe { estado.assume_init() };
    Ok(Estado {
        aparelho: aparelho(estado.st_dev),
        inode: estado.st_ino,
        modo: u32::from(estado.st_mode),
        links: u32::from(estado.st_nlink),
        uid: estado.st_uid,
        gid: estado.st_gid,
        aparelho_especial: aparelho(estado.st_rdev),
        tamanho: estado.st_size,
        bloco: estado.st_blksize,
        blocos: estado.st_blocks,
        acesso: (estado.st_atime, estado.st_atime_nsec),
        modificacao: (estado.st_mtime, estado.st_mtime_nsec),
        mudanca: (estado.st_ctime, estado.st_ctime_nsec),
    })
}

pub fn estado_do_caminho(caminho: &CStr, segue_link: bool) -> Resultado<Estado> {
    // SAFETY: o caminho é uma string C, e a saída é a da função `estado`.
    estado(|saida| unsafe {
        if segue_link {
            fachada::host_libc_stat(caminho.as_ptr(), saida)
        } else {
            fachada::host_libc_lstat(caminho.as_ptr(), saida)
        }
    })
}

pub fn estado_do_descritor(descritor: i32) -> Resultado<Estado> {
    // SAFETY: a saída é a da função `estado`; descritor inválido volta como erro.
    estado(|saida| unsafe { fachada::host_libc_fstat(descritor, saida) })
}

/// O que `statvfs` diz do sistema de arquivos, em blocos de `bloco` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    pub bloco: u64,
    pub blocos: u64,
    pub livres: u64,
    pub disponiveis: u64,
    pub arquivos: u64,
    pub arquivos_livres: u64,
    pub id: u64,
    pub so_leitura: bool,
    pub sem_setuid: bool,
    pub maior_nome: u64,
}

pub fn volume(caminho: &CStr) -> Resultado<Volume> {
    let mut volume = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    // SAFETY: o caminho é uma string C, e a saída é a estrutura local.
    conferir(unsafe { fachada::host_libc_statfs(caminho.as_ptr(), volume.as_mut_ptr()) })?;
    // SAFETY: a chamada preencheu a estrutura.
    let volume = unsafe { volume.assume_init() };
    // SAFETY: fsid_t são dois inteiros de 32 bits.
    let id: [u32; 2] = unsafe { std::mem::transmute(volume.f_fsid) };
    Ok(Volume {
        bloco: u64::from(volume.f_bsize),
        blocos: volume.f_blocks,
        livres: volume.f_bfree,
        disponiveis: volume.f_bavail,
        arquivos: volume.f_files,
        arquivos_livres: volume.f_ffree,
        id: u64::from(id[1]) << 32 | u64::from(id[0]),
        so_leitura: volume.f_flags & libc::MNT_RDONLY as u32 != 0,
        sem_setuid: volume.f_flags & libc::MNT_NOSUID as u32 != 0,
        maior_nome: 255,
    })
}

/// `modo` tem os números de `R_OK` e afins, iguais nos dois sistemas.
pub fn conferir_acesso(caminho: &CStr, modo: i32) -> Resultado<()> {
    // SAFETY: o caminho é uma string C.
    conferir(unsafe { fachada::host_libc_access(caminho.as_ptr(), modo) }).map(drop)
}

pub fn mudar_de_diretorio(caminho: &CStr) -> Resultado<()> {
    // SAFETY: o caminho é uma string C.
    conferir(unsafe { fachada::host_libc_chdir(caminho.as_ptr()) }).map(drop)
}

/// O diretório de trabalho do Android.
pub fn diretorio_atual() -> Vec<u8> {
    do_processo().diretorio_atual().into_bytes()
}

pub fn criar_diretorio(caminho: &CStr, modo: u32) -> Resultado<()> {
    // SAFETY: o caminho é uma string C.
    conferir(unsafe { fachada::host_libc_mkdir(caminho.as_ptr(), modo as libc::mode_t) }).map(drop)
}

/// Apaga um arquivo, ou uma pasta vazia com `pasta`.
pub fn apagar(diretorio: i32, caminho: &CStr, pasta: bool) -> Resultado<()> {
    let caminho = a_partir_de(diretorio, caminho)?;
    // SAFETY: o caminho é uma string C.
    let resultado = conferir(unsafe {
        if pasta {
            fachada::host_libc_rmdir(caminho.as_ptr())
        } else {
            fachada::host_libc_unlink(caminho.as_ptr())
        }
    });
    match resultado {
        // Apagar uma pasta como arquivo é EISDIR no Linux e EPERM no macOS.
        Err(erro::EPERM)
            if !pasta && estado_do_caminho(&caminho, false).is_ok_and(|e| eh_pasta(e.modo)) =>
        {
            Err(constantes::errno_para_android(libc::EISDIR))
        }
        outro => outro.map(drop),
    }
}

fn eh_pasta(modo: u32) -> bool {
    modo & u32::from(libc::S_IFMT) == u32::from(libc::S_IFDIR)
}

pub fn renomear(origem: &CStr, destino: &CStr) -> Resultado<()> {
    // SAFETY: os dois caminhos são strings C.
    conferir(unsafe { fachada::host_libc_rename(origem.as_ptr(), destino.as_ptr()) }).map(drop)
}

pub fn criar_link(origem: &CStr, destino: &CStr) -> Resultado<()> {
    // SAFETY: os dois caminhos são strings C.
    conferir(unsafe { fachada::host_libc_link(origem.as_ptr(), destino.as_ptr()) }).map(drop)
}

pub fn criar_link_simbolico(alvo: &CStr, link: &CStr) -> Resultado<()> {
    // SAFETY: os dois caminhos são strings C.
    conferir(unsafe { fachada::host_libc_symlink(alvo.as_ptr(), link.as_ptr()) }).map(drop)
}

/// # Safety
/// `saida` é gravável por `tamanho` bytes.
pub unsafe fn ler_link(caminho: &CStr, saida: *mut u8, tamanho: usize) -> Resultado<usize> {
    // SAFETY: o caminho é uma string C, e a saída vale pelo contrato da função.
    conferir_tamanho(unsafe {
        fachada::host_libc_readlink(caminho.as_ptr(), saida.cast(), tamanho)
    })
}

/// O caminho do Android sem links nem `..`; o arquivo precisa existir.
pub fn resolver(caminho: &CStr) -> Resultado<Vec<u8>> {
    // SAFETY: o caminho é uma string C; com a saída nula, o texto vem num bloco de malloc.
    let resolvido = unsafe { fachada::host_libc_realpath(caminho.as_ptr(), std::ptr::null_mut()) };
    if resolvido.is_null() {
        return Err(ultimo_erro());
    }
    // SAFETY: string C num bloco de malloc, copiada e liberada aqui.
    unsafe {
        let texto = CStr::from_ptr(resolvido).to_bytes().to_owned();
        libc::free(resolvido.cast());
        Ok(texto)
    }
}

pub fn cortar(caminho: &CStr, tamanho: i64) -> Resultado<()> {
    // SAFETY: o caminho é uma string C.
    conferir(unsafe { fachada::host_libc_truncate(caminho.as_ptr(), tamanho) }).map(drop)
}

/// Muda o modo do arquivo; sem `segue_link`, o do próprio link.
pub fn mudar_modo(diretorio: i32, caminho: &CStr, modo: u32, segue_link: bool) -> Resultado<()> {
    let caminho = a_partir_de(diretorio, caminho)?;
    if segue_link {
        // SAFETY: o caminho é uma string C.
        let resultado = unsafe { fachada::host_libc_chmod(caminho.as_ptr(), modo as libc::mode_t) };
        return conferir(resultado).map(drop);
    }
    // O bionic recusa mudar o modo de um link simbólico; o do que não é link muda.
    let estado = estado_do_caminho(&caminho, false)?;
    if estado.modo & u32::from(libc::S_IFMT) == u32::from(libc::S_IFLNK) {
        return Err(erro::ENOTSUP);
    }
    mudar_modo(DIRETORIO_ATUAL, &caminho, modo, true)
}

/// Uma data que `utimensat` grava.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Data {
    Agora,
    Mantida,
    Em { segundos: i64, nanos: i64 },
}

/// Grava as datas de acesso e de modificação.
pub fn datar(diretorio: i32, caminho: &CStr, datas: [Data; 2], segue_link: bool) -> Resultado<()> {
    let caminho = a_partir_de(diretorio, caminho)?;
    let datas = datas.map(|data| match data {
        Data::Agora => libc::timespec {
            tv_sec: 0,
            tv_nsec: libc::UTIME_NOW,
        },
        Data::Mantida => libc::timespec {
            tv_sec: 0,
            tv_nsec: libc::UTIME_OMIT,
        },
        Data::Em { segundos, nanos } => libc::timespec {
            tv_sec: segundos,
            tv_nsec: nanos,
        },
    });
    let opcoes = if segue_link {
        0
    } else {
        libc::AT_SYMLINK_NOFOLLOW
    };
    let modo = if segue_link {
        crate::fachada::Modo::ATRIBUTOS
    } else {
        crate::fachada::Modo::ATRIBUTOS_SEM_SEGUIR
    };
    let texto = caminho.to_str().map_err(|_| erro::ENOENT)?;
    let hospedeiro = do_processo()
        .para_hospedeiro(texto, modo)
        .map_err(|recusa| constantes::errno_para_android(recusa.errno()))?;
    let hospedeiro = CString::new(hospedeiro.as_os_str().as_bytes()).map_err(|_| erro::EINVAL)?;
    // SAFETY: o caminho é uma string C, e as duas datas são locais.
    conferir(unsafe {
        libc::utimensat(libc::AT_FDCWD, hospedeiro.as_ptr(), datas.as_ptr(), opcoes)
    })
    .map(drop)
}

/// Copia até `tamanho` bytes de um descritor para outro. Com `posicao`, lê a partir dela sem mover a
/// do descritor. Devolve quantos copiou; menos que o pedido é o fim da origem ou um erro depois de
/// ter copiado algo.
pub fn copiar(saida: i32, entrada: i32, posicao: Option<i64>, tamanho: usize) -> Resultado<usize> {
    let mut bloco = vec![0u8; tamanho.min(64 * 1024)];
    let mut copiados = 0;
    while copiados < tamanho {
        let pedido = bloco.len().min(tamanho - copiados);
        let destino = bloco.as_mut_ptr().cast();
        // SAFETY: o bloco tem pelo menos `pedido` bytes.
        let lidos = unsafe {
            match posicao {
                Some(posicao) => ler_em(entrada, destino, pedido, posicao + copiados as i64),
                None => ler(entrada, destino, pedido),
            }
        };
        let escritos = lidos.and_then(|lidos| {
            let mut feitos = 0;
            while feitos < lidos {
                // SAFETY: os bytes de `feitos` a `lidos` foram lidos acima.
                feitos +=
                    unsafe { escrever(saida, bloco[feitos..].as_ptr().cast(), lidos - feitos) }?;
            }
            Ok(lidos)
        });
        match escritos {
            Ok(0) => break,
            Ok(n) => copiados += n,
            Err(erro) if copiados == 0 => return Err(erro),
            Err(_) => break,
        }
    }
    Ok(copiados)
}

/// Espera eventos em descritores: cada item é o descritor e os eventos pedidos (`POLL*` do Android),
/// e recebe os que aconteceram. `limite_ms` negativo espera sem prazo.
pub fn esperar_eventos(itens: &mut [(i32, i16, i16)], limite_ms: i32) -> Resultado<i32> {
    let mut pedidos: Vec<libc::pollfd> = itens
        .iter()
        .map(|(descritor, eventos, _)| {
            Ok(libc::pollfd {
                fd: *descritor,
                events: traduzir(Categoria::EventoDePoll, i32::from(*eventos))? as i16,
                revents: 0,
            })
        })
        .collect::<Resultado<_>>()?;
    // SAFETY: o vetor tem o tamanho passado.
    let prontos = conferir(unsafe {
        libc::poll(
            pedidos.as_mut_ptr(),
            pedidos.len() as libc::nfds_t,
            limite_ms,
        )
    })?;
    for (item, pedido) in itens.iter_mut().zip(&pedidos) {
        let vistos = constantes::para_android(Categoria::EventoDePoll, i32::from(pedido.revents));
        // O macOS só sabe de POLLOUT, que volta também como POLLWRNORM: o Linux só informa os
        // pedidos, além dos de erro, que informa sempre.
        const SEMPRE: i32 = 0x8 | 0x10 | 0x20;
        item.2 = (vistos.unwrap_or(0) & (i32::from(item.1) | SEMPRE)) as i16;
    }
    Ok(prontos)
}

/// Um diretório aberto para leitura.
pub struct Diretorio(*mut libc::DIR);

/// Uma entrada de diretório. O tipo tem os números de `DT_*`, iguais nos dois sistemas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub inode: u64,
    pub tipo: u8,
    pub nome: Vec<u8>,
}

impl Diretorio {
    pub fn abrir(caminho: &CStr) -> Resultado<Diretorio> {
        // SAFETY: o caminho é uma string C.
        Self::novo(unsafe { fachada::host_libc_opendir(caminho.as_ptr()) })
    }

    /// Passa a ser dono do descritor.
    pub fn do_descritor(descritor: i32) -> Resultado<Diretorio> {
        // SAFETY: descritor inválido, ou que não é de diretório, volta como erro.
        Self::novo(unsafe { libc::fdopendir(descritor) })
    }

    fn novo(diretorio: *mut libc::DIR) -> Resultado<Diretorio> {
        if diretorio.is_null() {
            Err(ultimo_erro())
        } else {
            Ok(Diretorio(diretorio))
        }
    }

    /// A próxima entrada, ou `None` no fim.
    pub fn proxima(&mut self) -> Resultado<Option<Entrada>> {
        // SAFETY: __error é o errno da thread, zerado para distinguir o fim do erro; o diretório
        // está aberto, e a entrada vale até a próxima leitura dele, que exige `&mut self`.
        unsafe {
            *libc::__error() = 0;
            let entrada = libc::readdir(self.0);
            if entrada.is_null() {
                return match *libc::__error() {
                    0 => Ok(None),
                    codigo => Err(constantes::errno_para_android(codigo)),
                };
            }
            Ok(Some(Entrada {
                inode: (*entrada).d_ino,
                tipo: (*entrada).d_type,
                nome: CStr::from_ptr((*entrada).d_name.as_ptr())
                    .to_bytes()
                    .to_owned(),
            }))
        }
    }

    pub fn fechar(self) -> Resultado<()> {
        let diretorio = self.0;
        std::mem::forget(self);
        // SAFETY: aberto e não usado mais.
        conferir(unsafe { libc::closedir(diretorio) }).map(drop)
    }
}

impl Drop for Diretorio {
    fn drop(&mut self) {
        // SAFETY: aberto e não usado mais.
        unsafe { libc::closedir(self.0) };
    }
}
