// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::ffi::CString;
use std::fs;
use std::mem::offset_of;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use super::*;
use crate::de_teste::{Pasta, UID};
use crate::variadicas::de_teste::Lista;

const W_OK: i32 = 2;
const R_OK: i32 = 4;
const O_WRONLY: i32 = 1;
const O_RDWR: i32 = 2;
const O_EXCL: i32 = 0o200;
const O_TRUNC: i32 = 0o1000;
const O_APPEND: i32 = 0o2000;
const O_DIRECTORY: i32 = 0o40_000;
const O_NOFOLLOW: i32 = 0o100_000;
const O_CLOEXEC: i32 = 0o2_000_000;
const O_NONBLOCK: i32 = 0o4000;
const ELOOP: i32 = 40;
const ENOTEMPTY: i32 = 39;
const ENOTDIR: i32 = 20;
const EACCES: i32 = 13;
const ESPIPE: i32 = 29;

fn abrir_com(nome: &CStr, opcoes: i32, modo: u32) -> i32 {
    // SAFETY: o caminho é uma string C, e a lista tem o modo.
    Lista::nova()
        .int(modo as i32)
        .com(|lista| unsafe { abrir(nome.as_ptr(), opcoes, lista) })
}

/// Roda um programa do hospedeiro, para o teste não depender das funções que confere, e devolve o que
/// ele escreveu.
fn no_hospedeiro(programa: &str, argumentos: &[&str], arquivo: &Path) -> String {
    let saida = Command::new(programa)
        .args(argumentos)
        .arg(arquivo)
        .output()
        .unwrap();
    assert!(saida.status.success(), "{programa}: {saida:?}");
    String::from_utf8(saida.stdout)
        .unwrap()
        .trim_end()
        .to_owned()
}

fn falha(resultado: i32) -> i32 {
    assert_eq!(resultado, -1);
    errno::atual()
}

#[test]
fn layout_das_estruturas() {
    assert_eq!(size_of::<Stat>(), 128);
    for (campo, esperado) in [
        (offset_of!(Stat, inode), 8),
        (offset_of!(Stat, modo), 16),
        (offset_of!(Stat, links), 20),
        (offset_of!(Stat, uid), 24),
        (offset_of!(Stat, aparelho_especial), 32),
        (offset_of!(Stat, tamanho), 48),
        (offset_of!(Stat, bloco), 56),
        (offset_of!(Stat, blocos), 64),
        (offset_of!(Stat, acesso), 72),
        (offset_of!(Stat, modificacao), 88),
        (offset_of!(Stat, mudanca), 104),
    ] {
        assert_eq!(campo, esperado);
    }
    assert_eq!(size_of::<StatVfs>(), 112);
    assert_eq!(offset_of!(StatVfs, maior_nome), 80);
    assert_eq!(size_of::<Dirent>(), 280);
    assert_eq!(offset_of!(Dirent, tamanho), 16);
    assert_eq!(offset_of!(Dirent, nome), 19);
    assert_eq!(size_of::<PollFd>(), 8);
}

#[test]
fn abrir_com_os_sinalizadores_do_android() {
    let pasta = Pasta::nova("abrir");
    let arquivo = pasta.caminho("a");
    let descritor = abrir_com(
        &arquivo,
        O_RDWR | CRIAR | O_EXCL | O_CLOEXEC | GRANDE,
        0o640,
    );
    assert!(descritor >= 0);
    let modo = no_hospedeiro("/usr/bin/stat", &["-f", "%Lp"], &pasta.hospedeiro.join("a"));
    assert_eq!(modo, "640");
    // SAFETY: blocos locais com os tamanhos passados.
    unsafe {
        assert_eq!(write(descritor, b"0123456789".as_ptr().cast(), 10), 10);
        assert_eq!(write_chk(descritor, b"ab".as_ptr().cast(), 2, 2), 2);
        let mut lido = [0u8; 4];
        assert_eq!(pread(descritor, lido.as_mut_ptr().cast(), 4, 8), 4);
        assert_eq!(&lido, b"89ab");
        assert_eq!(lseek(descritor, -2, 2), 10);
        assert_eq!(read_chk(descritor, lido.as_mut_ptr().cast(), 4, 4), 2);
        assert_eq!(falha(lseek(descritor, 0, 3) as i32), EINVAL);
    }
    assert_eq!(ftruncate(descritor, 3), 0);
    assert_eq!(fsync(descritor), 0);
    assert_eq!(isatty(descritor), 0);
    assert_eq!(errno::atual(), ENOTTY);
    assert_eq!(close(descritor), 0);
    assert_eq!(falha(close(9999)), errno::EBADF);

    assert_eq!(
        falha(abrir_com(&arquivo, CRIAR | O_EXCL, 0o600)),
        errno::EEXIST
    );
    let descritor = abrir_com(&arquivo, O_WRONLY | O_APPEND | O_NONBLOCK, 0);
    let ler = |comando| {
        // SAFETY: comando sem argumento.
        Lista::nova().com(|lista| unsafe { controlar(descritor, comando, lista) })
    };
    // F_GETFL e F_SETFL devolvem e recebem os números do Android.
    assert_eq!(ler(3) & !GRANDE, O_WRONLY | O_APPEND | O_NONBLOCK);
    let definir = |comando, valor| {
        Lista::nova().int(valor).com(|lista| {
            // SAFETY: o argumento é o do comando.
            unsafe { controlar(descritor, comando, lista) }
        })
    };
    assert_eq!(definir(4, O_APPEND), 0);
    assert_eq!(ler(3), O_WRONLY | O_APPEND);
    assert_eq!(definir(2, 1), 0);
    assert_eq!(ler(1), 1);
    // O menor descritor livre a partir do pedido, que outro teste pode tomar ou soltar no meio.
    let copia = definir(1030, descritor + 1);
    assert!(copia > descritor);
    assert_eq!(falha(definir(6, 0)), EINVAL);
    close(copia);
    let outra = dup(descritor);
    assert!(outra >= 0);
    close(outra);
    close(descritor);
    // SAFETY: caminho constante, sem O_CREAT.
    let descritor = unsafe { open_2(arquivo.as_ptr(), O_WRONLY | O_TRUNC) };
    assert!(descritor >= 0);
    close(descritor);
    assert_eq!(fs::metadata(pasta.hospedeiro.join("a")).unwrap().len(), 0);
}

#[test]
fn caminhos_fora_da_fachada_e_nulos() {
    let _pasta = Pasta::nova("fora");
    assert_eq!(falha(abrir_com(c"/etc/passwd", 0, 0)), EACCES);
    assert_eq!(
        falha(abrir_com(c"/data/local/tmp/../../../etc/passwd", 0, 0)),
        EACCES
    );
    // SAFETY: nulo é o caso testado; o destino é local.
    unsafe {
        let mut estado = Stat::default();
        assert_eq!(falha(stat(std::ptr::null(), &mut estado)), EFAULT);
        assert_eq!(falha(access(c"/etc".as_ptr(), 0)), EACCES);
        // As pastas acima das raízes existem e não se leem nem se escrevem.
        assert_eq!(access(c"/".as_ptr(), 0), 0);
        assert_eq!(falha(access(c"/".as_ptr(), R_OK)), EACCES);
        assert_eq!(falha(access(c"/".as_ptr(), W_OK)), EACCES);
    }
}

#[test]
fn relativo_a_um_diretorio_aberto() {
    let pasta = Pasta::nova("relativo");
    fs::create_dir(pasta.hospedeiro.join("d")).unwrap();
    fs::write(pasta.hospedeiro.join("d/f"), b"x").unwrap();
    no_hospedeiro("/bin/ln", &["-s", "d"], &pasta.hospedeiro.join("link"));
    let em = |diretorio: i32, nome: &CStr, opcoes: i32| {
        // SAFETY: caminho constante; a lista só é lida com O_CREAT.
        Lista::nova().com(|lista| unsafe { abrir_em(diretorio, nome.as_ptr(), opcoes, lista) })
    };
    let raiz = em(
        DIRETORIO_ATUAL,
        &CString::new(pasta.android.as_str()).unwrap(),
        O_DIRECTORY,
    );
    assert!(raiz >= 0);
    // Os sinalizadores que a libc++ usa para apagar uma árvore.
    let d = em(raiz, c"d", O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
    assert!(d >= 0);
    let recusa = em(raiz, c"link", O_DIRECTORY | O_NOFOLLOW);
    assert!([ELOOP, ENOTDIR].contains(&falha(recusa)));
    assert_eq!(falha(em(raiz, c"../../../../etc", O_DIRECTORY)), EACCES);
    // SAFETY: caminhos constantes.
    unsafe {
        assert_eq!(falha(unlinkat(raiz, c"d".as_ptr(), PASTA)), ENOTEMPTY);
        assert_eq!(falha(unlinkat(raiz, c"d".as_ptr(), 0)), EISDIR);
        assert_eq!(unlinkat(d, c"f".as_ptr(), 0), 0);
        assert_eq!(unlinkat(raiz, c"d".as_ptr(), PASTA), 0);
        assert_eq!(falha(unlinkat(raiz, c"d".as_ptr(), 1)), EINVAL);
        assert_eq!(remove(pasta.caminho("link").as_ptr()), 0);
    }
    close(d);
    close(raiz);
}

#[test]
fn estado_no_layout_do_android() {
    let pasta = Pasta::nova("estado");
    let arquivo = pasta.hospedeiro.join("a");
    fs::write(&arquivo, vec![7u8; 5000]).unwrap();
    no_hospedeiro("/bin/ln", &["-s", "a"], &pasta.hospedeiro.join("l"));
    let esperado = no_hospedeiro("/usr/bin/stat", &["-f", "%i %p %b"], &arquivo);
    let modificado = fs::metadata(&arquivo).unwrap().modified().unwrap();
    let mut pelo_caminho = Stat::default();
    let mut pelo_descritor = Stat::default();
    let mut do_link = Stat::default();
    // SAFETY: caminhos constantes e destinos locais.
    unsafe {
        assert_eq!(stat(pasta.caminho("l").as_ptr(), &mut pelo_caminho), 0);
        let descritor = abrir_com(&pasta.caminho("a"), 0, 0);
        assert_eq!(fstat(descritor, &mut pelo_descritor), 0);
        close(descritor);
        assert_eq!(lstat(pasta.caminho("l").as_ptr(), &mut do_link), 0);
    }
    for estado in [pelo_caminho, pelo_descritor] {
        assert_eq!(
            format!("{} {:o} {}", estado.inode, estado.modo, estado.blocos),
            esperado
        );
        assert_eq!(estado.tamanho, 5000);
        assert_eq!(estado.modo & 0o170_000, 0o100_000);
        assert_eq!(estado.links, 1);
        assert_eq!((estado.uid, estado.gid), (UID, UID));
        let desde_1970 = modificado.duration_since(SystemTime::UNIX_EPOCH).unwrap();
        assert_eq!(
            estado.modificacao,
            (
                desde_1970.as_secs() as i64,
                i64::from(desde_1970.subsec_nanos())
            )
                .into()
        );
    }
    assert_eq!(do_link.modo & 0o170_000, 0o120_000);
}

#[test]
fn diretorio_lido_no_layout_do_android() {
    let pasta = Pasta::nova("listar");
    for nome in ["um", "outro nome", "ação"] {
        fs::write(pasta.hospedeiro.join(nome), b"").unwrap();
    }
    fs::create_dir(pasta.hospedeiro.join("sub")).unwrap();
    let mut achados = Vec::new();
    // SAFETY: o caminho é uma string C, e cada entrada vale até a leitura seguinte.
    unsafe {
        let dir = opendir(CString::new(pasta.android.as_str()).unwrap().as_ptr());
        assert!(!dir.is_null());
        while let Some(entrada) = readdir(dir).as_ref() {
            assert_eq!(entrada.tamanho % 8, 0);
            let nome = CStr::from_bytes_until_nul(&entrada.nome).unwrap();
            assert!(usize::from(entrada.tamanho) > 19 + nome.count_bytes());
            achados.push((nome.to_str().unwrap().to_owned(), entrada.tipo));
        }
        assert_eq!(closedir(dir), 0);
        assert!(opendir(pasta.caminho("nao existe").as_ptr()).is_null());
        assert_eq!(errno::atual(), errno::ENOENT);
        assert_eq!(falha(closedir(std::ptr::null_mut())), EINVAL);
    }
    achados.sort();
    let esperado = [
        (".", 4),
        ("..", 4),
        ("ação", 8),
        ("outro nome", 8),
        ("sub", 4),
        ("um", 8),
    ];
    assert_eq!(
        achados,
        esperado.map(|(nome, tipo)| (nome.to_owned(), tipo))
    );
    // O APFS aceita 255 caracteres; o app não teria como abrir o nome cortado em 255 bytes.
    let longo = pasta.hospedeiro.join("ç".repeat(200));
    fs::write(&longo, b"").unwrap();
    // SAFETY: o caminho é uma string C, e o DIR é usado até o fechamento.
    unsafe {
        let dir = opendir(CString::new(pasta.android.as_str()).unwrap().as_ptr());
        let mut vistas = 0;
        while !readdir(dir).is_null() {
            vistas += 1;
        }
        assert_eq!(vistas, achados.len());
        assert_eq!(closedir(dir), 0);
    }
    assert!(fdopendir(9999).is_null());
    assert_eq!(errno::atual(), errno::EBADF);
}

#[test]
fn links_nomes_e_caminhos() {
    let pasta = Pasta::nova("nomes");
    fs::write(pasta.hospedeiro.join("a"), b"x").unwrap();
    let c = |nome: &str| pasta.caminho(nome);
    // SAFETY: caminhos constantes e destinos locais com os tamanhos passados.
    unsafe {
        assert_eq!(link(c("a").as_ptr(), c("b").as_ptr()), 0);
        assert_eq!(symlink(c"a".as_ptr(), c("l").as_ptr()), 0);
        let mut alvo = [b'#'; 8];
        assert_eq!(readlink(c("l").as_ptr(), alvo.as_mut_ptr(), 8), 1);
        assert_eq!(&alvo[..2], b"a#");
        assert_eq!(rename(c("b").as_ptr(), c("c").as_ptr()), 0);
        assert!(pasta.hospedeiro.join("c").exists());
        let resolvido = realpath(c("l").as_ptr(), std::ptr::null_mut());
        assert_eq!(
            CStr::from_ptr(resolvido.cast()).to_str().unwrap(),
            format!("{}/a", pasta.android)
        );
        host::sistema::memoria::liberar(resolvido.cast());
        assert!(realpath(c("z").as_ptr(), std::ptr::null_mut()).is_null());
        assert_eq!(errno::atual(), errno::ENOENT);
        assert_eq!(mkdir(c("d").as_ptr(), 0o700), 0);
        assert_eq!(access(c("d").as_ptr(), 7), 0);
        assert_eq!(remove(c("d").as_ptr()), 0);
        assert_eq!(unlink(c("c").as_ptr()), 0);
        assert_eq!(falha(unlink(c("c").as_ptr())), errno::ENOENT);
        assert_eq!(truncate(c("a").as_ptr(), 100), 0);
        assert_eq!(fs::metadata(pasta.hospedeiro.join("a")).unwrap().len(), 100);
        assert_eq!(fchmodat(DIRETORIO_ATUAL, c("a").as_ptr(), 0o600, 0), 0);
        assert_eq!(
            falha(fchmodat(
                DIRETORIO_ATUAL,
                c("l").as_ptr(),
                0o600,
                SEM_SEGUIR
            )),
            errno::ENOTSUP
        );
    }
}

#[test]
fn diretorio_de_trabalho() {
    // SAFETY: destinos locais com os tamanhos passados.
    unsafe {
        let _pasta = Pasta::nova("trabalho");
        let atual = getcwd(std::ptr::null_mut(), 0);
        assert_eq!(CStr::from_ptr(atual.cast()), c"/");
        host::sistema::memoria::liberar(atual.cast());
        let mut curto = [0u8; 1];
        assert!(getcwd(curto.as_mut_ptr(), 1).is_null());
        assert_eq!(errno::atual(), ERANGE);
        assert!(getcwd(curto.as_mut_ptr(), 0).is_null());
        assert_eq!(errno::atual(), EINVAL);
        assert_eq!(
            falha(chdir(c"/data/local/tmp/nao-existe".as_ptr())),
            errno::ENOENT
        );
    }
}

#[test]
fn datas_com_os_marcadores_do_android() {
    let pasta = Pasta::nova("datas");
    let arquivo = pasta.hospedeiro.join("a");
    fs::write(&arquivo, b"x").unwrap();
    let nome = pasta.caminho("a");
    let datas_do_arquivo = || {
        let estado = fs::metadata(&arquivo).unwrap();
        [estado.accessed().unwrap(), estado.modified().unwrap()]
            .map(|data| data.duration_since(SystemTime::UNIX_EPOCH).unwrap())
    };
    let em = |segundos, nanos| Instante { segundos, nanos };
    // Depois de qualquer modificação do teste: a leitura do arquivo por outro processo, como o
    // antivírus, só troca a data de acesso quando ela é anterior à de modificação.
    const ACESSO: u64 = 4_000_000_000;
    // SAFETY: caminho constante e datas locais.
    unsafe {
        let datas = [em(ACESSO as i64, 5), em(2000, 7)];
        assert_eq!(utimensat(DIRETORIO_ATUAL, nome.as_ptr(), &datas, 0), 0);
        fs::read(&arquivo).unwrap();
        assert_eq!(
            datas_do_arquivo(),
            [Duration::new(ACESSO, 5), Duration::new(2000, 7)]
        );
        let datas = [em(0, MANTER), em(0, AGORA)];
        assert_eq!(utimensat(DIRETORIO_ATUAL, nome.as_ptr(), &datas, 0), 0);
        fs::read(&arquivo).unwrap();
        let [acesso, modificacao] = datas_do_arquivo();
        assert_eq!(acesso, Duration::new(ACESSO, 5));
        assert!(modificacao.as_secs() > 1_000_000_000);
        let datas = [em(0, 1_000_000_000), em(0, 0)];
        assert_eq!(
            falha(utimensat(DIRETORIO_ATUAL, nome.as_ptr(), &datas, 0)),
            EINVAL
        );
    }
}

#[test]
fn volume_e_limites_do_caminho() {
    let pasta = Pasta::nova("volume");
    let nome = CString::new(pasta.android.as_str()).unwrap();
    // SAFETY: caminho constante e destino local.
    unsafe {
        let mut volume = StatVfs::default();
        assert_eq!(statvfs(nome.as_ptr(), &mut volume), 0);
        assert!(volume.blocos >= volume.livres && volume.livres >= volume.disponiveis);
        assert!(volume.bloco.is_power_of_two());
        assert_eq!(volume.maior_nome, 255);
        assert_eq!(pathconf(nome.as_ptr(), 5), 4096);
        assert_eq!(pathconf(nome.as_ptr(), 4), 255);
        assert_eq!(falha(pathconf(nome.as_ptr(), 99) as i32), EINVAL);
        assert_eq!(
            falha(pathconf(c"/data/local/tmp/z".as_ptr(), 5) as i32),
            errno::ENOENT
        );
    }
}

#[test]
fn copia_entre_descritores() {
    let pasta = Pasta::nova("copia");
    let conteudo: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
    fs::write(pasta.hospedeiro.join("a"), &conteudo).unwrap();
    let entrada = abrir_com(&pasta.caminho("a"), 0, 0);
    let saida = abrir_com(&pasta.caminho("b"), O_WRONLY | CRIAR, 0o600);
    let mut posicao = 10i64;
    // SAFETY: a posição é local ou nula.
    unsafe {
        assert_eq!(sendfile(saida, entrada, &mut posicao, 100_000), 100_000);
        assert_eq!(posicao, 100_010);
        assert_eq!(lseek(entrada, 0, 1), 0);
        assert_eq!(
            sendfile(saida, entrada, std::ptr::null_mut(), 1 << 40),
            200_000
        );
        assert_eq!(sendfile(saida, entrada, std::ptr::null_mut(), 10), 0);
        assert_eq!(
            falha(sendfile(9999, entrada, &mut posicao, 1) as i32),
            errno::EBADF
        );
    }
    close(entrada);
    close(saida);
    let copiado = fs::read(pasta.hospedeiro.join("b")).unwrap();
    assert!(copiado == [&conteudo[10..100_010], &conteudo[..]].concat());
}

#[test]
fn travas_eventos_e_pedidos() {
    const LOCK_EX_NB: i32 = 2 | 4;
    let pasta = Pasta::nova("eventos");
    let a = abrir_com(&pasta.caminho("a"), O_RDWR | CRIAR, 0o600);
    let b = abrir_com(&pasta.caminho("a"), O_RDWR, 0);
    assert_eq!(flock(a, LOCK_EX_NB), 0);
    assert_eq!(falha(flock(b, LOCK_EX_NB)), errno::EAGAIN);
    assert_eq!(flock(a, 8), 0);

    // POLLOUT (0x4) e POLLWRNORM (0x100) são o mesmo bit no macOS; só volta o que foi pedido.
    let mut itens = [
        PollFd {
            descritor: a,
            pedidos: 0x1 | 0x4,
            prontos: 0,
        },
        PollFd {
            descritor: b,
            pedidos: 0x100,
            prontos: 0,
        },
        PollFd {
            descritor: -1,
            pedidos: 0x1,
            prontos: 9,
        },
        PollFd {
            descritor: 9999,
            pedidos: 0x1,
            prontos: 0,
        },
    ];
    // SAFETY: vetor local com o tamanho passado.
    unsafe {
        assert_eq!(poll(itens.as_mut_ptr(), 4, 0), 3);
        assert_eq!(itens.map(|i| i.prontos), [0x5, 0x100, 0, 0x20]);
        assert_eq!(poll(std::ptr::null_mut(), 0, 1), 0);
        assert_eq!(falha(poll(std::ptr::null_mut(), 1, 1)), EFAULT);
    }

    let mut entropia = 0i32;
    let pedido = |descritor, qual, destino: *mut i32| {
        Lista::nova().ponteiro(destino).com(|lista| {
            // SAFETY: o pedido recebe um ponteiro para int.
            unsafe { pedir(descritor, qual, lista) }
        })
    };
    assert_eq!(pedido(a, ENTROPIA, &mut entropia), 0);
    assert_eq!(entropia, 256);
    assert_eq!(falha(pedido(a, 0x5413, &mut entropia)), ENOTTY);
    assert_eq!(falha(pedido(9999, ENTROPIA, &mut entropia)), errno::EBADF);
    close(a);
    close(b);
}

#[test]
fn erro_do_hospedeiro_vira_o_do_android() {
    let pasta = Pasta::nova("fifo");
    no_hospedeiro("/usr/bin/mkfifo", &[], &pasta.hospedeiro.join("f"));
    let leitura = abrir_com(&pasta.caminho("f"), O_NONBLOCK, 0);
    assert!(leitura >= 0);
    assert_eq!(falha(lseek(leitura, 0, 0) as i32), ESPIPE);
    // SAFETY: bloco local.
    let lidos = unsafe { read(leitura, [0u8; 1].as_mut_ptr().cast(), 1) };
    close(leitura);
    assert_eq!(lidos, 0);
}
