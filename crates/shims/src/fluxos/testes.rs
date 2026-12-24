// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::ffi::CString;

use super::*;
use crate::de_teste::Pasta;
use crate::variadicas::de_teste::Lista;

unsafe fn abrir(pasta: &Pasta, modo: &CStr) -> *mut c_void {
    let nome = pasta.caminho("f");
    // SAFETY: duas strings C.
    let fluxo = unsafe { fopen(nome.as_ptr(), modo.as_ptr()) };
    assert!(!fluxo.is_null());
    fluxo.cast()
}

fn imprimir(fluxo: *mut c_void, formato: &CStr, lista: Lista) -> i32 {
    // SAFETY: cada caso passa os argumentos do formato.
    lista.com(|lista| unsafe { vfprintf(fluxo, formato.as_ptr().cast(), lista) })
}

#[test]
fn padroes_pelo_endereco_em_sf() {
    assert_eq!(size_of::<Padroes>(), 3 * 152);
    for qual in 0..3 {
        let endereco = (endereco_do_padrao(0) + qual * 152) as *mut c_void;
        assert_eq!(do_app(endereco), fluxos::padrao(qual));
    }
    // A variável `stderr` guarda o endereço do terceiro.
    let tabela = exportacoes();
    let da_tabela = |nome| tabela.iter().find(|e| e.nome == nome).unwrap().endereco;
    // SAFETY: a variável é um ponteiro.
    let stderr = unsafe { *(da_tabela("stderr") as *const usize) };
    assert_eq!(stderr, da_tabela("__sF") + 2 * 152);
    // SAFETY: os fluxos padrão estão abertos.
    unsafe { assert_eq!(fileno(stderr as *mut c_void), 2) };
}

#[test]
fn escrita_leitura_e_posicao() {
    let pasta = Pasta::nova("fluxo");
    // SAFETY: os fluxos ficam abertos até o fclose, e os blocos são locais.
    unsafe {
        let f = abrir(&pasta, c"w+");
        assert_eq!(
            imprimir(
                f,
                c"%d %s\n",
                Lista::nova().int(7).ponteiro(c"sete".as_ptr())
            ),
            7
        );
        assert_eq!(fputc(0x141, f), 0x41);
        assert_eq!(fwrite_chk(b"bcd".as_ptr().cast(), 1, 3, f, 3), 3);
        assert_eq!(fflush(f), 0);
        assert_eq!(ftell(f), 11);
        assert_eq!(fseek(f, 0, 0), 0);
        let mut linha = [b'#'; 16];
        assert_eq!(fgets(linha.as_mut_ptr(), 16, f), linha.as_mut_ptr());
        assert_eq!(&linha[..8], b"7 sete\n\0");
        assert_eq!(getc(f), 0x41);
        assert_eq!(ungetc(0x5A, f), 0x5A);
        assert_eq!(fread(linha.as_mut_ptr().cast(), 1, 16, f), 4);
        assert_eq!(&linha[..4], b"Zbcd");
        assert_eq!(feof(f), 1);
        assert_eq!(getc(f), -1);
        assert!(fgets(linha.as_mut_ptr(), 16, f).is_null());
        assert_eq!(fseek(f, 0, 9), -1);
        assert_eq!(errno::atual(), EINVAL);
        assert_eq!(fclose(f), 0);

        errno::definir(0);
        assert!(fopen(c"/data/local/tmp/nao-existe".as_ptr(), c"r".as_ptr()).is_null());
        assert_eq!(errno::atual(), errno::ENOENT);
        assert!(fopen(c"/etc/passwd".as_ptr(), c"r".as_ptr()).is_null());
        assert_eq!(errno::atual(), 13);
        let f = abrir(&pasta, c"r");
        assert_eq!(fwrite(b"x".as_ptr().cast(), 1, 1, f), 0);
        assert_eq!(errno::atual(), errno::EBADF);
        fclose(f);
    }
}

#[test]
fn caracteres_largos_em_utf8() {
    let pasta = Pasta::nova("largo");
    // SAFETY: o fluxo fica aberto até o fclose.
    unsafe {
        let f = abrir(&pasta, c"w+");
        for c in "a€𝄞".chars() {
            assert_eq!(fputwc(u32::from(c), f), u32::from(c));
        }
        assert_eq!(fputwc(0x20_0000, f), FIM);
        assert_eq!(errno::atual(), errno::EILSEQ);
        fseek(f, 0, 0);
        assert_eq!(getwc(f), u32::from('a'));
        assert_eq!(getwc(f), u32::from('€'));
        assert_eq!(ungetwc(u32::from('€'), f), u32::from('€'));
        assert_eq!(getwc(f), u32::from('€'));
        assert_eq!(getwc(f), u32::from('𝄞'));
        assert_eq!(getwc(f), FIM);
        assert_eq!(ungetwc(FIM, f), FIM);
        fclose(f);
    }
    std::fs::write(pasta.hospedeiro.join("f"), b"\xE2\x82").unwrap();
    // SAFETY: como acima.
    unsafe {
        let f = abrir(&pasta, c"r");
        errno::definir(0);
        assert_eq!(getwc(f), FIM);
        assert_eq!(errno::atual(), errno::EILSEQ);
        fclose(f);
    }
}

#[test]
fn leitura_formatada_devolve_o_que_nao_usou() {
    let pasta = Pasta::nova("scanf");
    std::fs::write(pasta.hospedeiro.join("f"), b"12 34 1.5e+x").unwrap();
    // SAFETY: o fluxo fica aberto até o fclose, e os destinos são locais.
    unsafe {
        let f = abrir(&pasta, c"r");
        let mut valor = 0i64;
        let lista = Lista::nova().ponteiro(&raw mut valor);
        let formato = c"%*d %ld".as_ptr().cast();
        assert_eq!(lista.com(|lista| vfscanf(f, formato, lista)), 1);
        assert_eq!(valor, 34);
        let mut real = 0f64;
        let lista = Lista::nova().ponteiro(&raw mut real);
        let formato = c"%lf".as_ptr().cast();
        assert_eq!(lista.com(|lista| vfscanf(f, formato, lista)), 1);
        assert_eq!(real, 1.5);
        assert_eq!(getc(f), i32::from(b'e'));
        fclose(f);
    }
}

#[test]
fn texto_formatado_em_bloco() {
    let mut destino = [b'#'; 6];
    let lista = || Lista::nova().int(12345);
    let formato = c"%d!".as_ptr().cast();
    // SAFETY: o destino tem o tamanho passado, e a lista, os argumentos do formato.
    unsafe {
        let base = destino.as_mut_ptr();
        assert_eq!(lista().com(|l| vsnprintf(base, 4, formato, l)), 6);
        assert_eq!(&destino, b"123\0##");
        assert_eq!(
            lista().com(|l| vsnprintf(std::ptr::null_mut(), 0, formato, l)),
            6
        );
        assert_eq!(lista().com(|l| vsnprintf_chk(base, 6, 0, 6, formato, l)), 6);
        assert_eq!(&destino, b"12345\0");
        let mut alocado = std::ptr::null_mut();
        assert_eq!(lista().com(|l| vasprintf(&mut alocado, formato, l)), 6);
        assert_eq!(CStr::from_ptr(alocado.cast()), c"12345!");
        host::sistema::memoria::liberar(alocado.cast());

        // O texto largo que não cabe é erro.
        let mut largo = [9u32; 7];
        let formato: Vec<u32> = "%d!\0".chars().map(u32::from).collect();
        let base = largo.as_mut_ptr();
        assert_eq!(lista().com(|l| vswprintf(base, 7, formato.as_ptr(), l)), 6);
        assert_eq!(largo[5..], [u32::from('!'), 0]);
        assert_eq!(lista().com(|l| vswprintf(base, 6, formato.as_ptr(), l)), -1);
        assert_eq!(errno::atual(), EOVERFLOW);
    }
}

#[test]
fn entrada_variadica_do_snprintf() {
    // Como o código do Android chama: os argumentos variáveis nos registradores.
    // SAFETY: a entrada aceita os argumentos na posição em que a ABI do Android os põe.
    let snprintf_do_app: unsafe extern "C" fn(*mut u8, usize, *const u8, i32, i32, f64) -> i32 =
        unsafe { std::mem::transmute(snprintf as unsafe extern "C" fn()) };
    let mut destino = [0u8; 32];
    // SAFETY: os argumentos são os do formato.
    let tamanho = unsafe {
        snprintf_do_app(
            destino.as_mut_ptr(),
            32,
            c"%d-%x-%.2f".as_ptr().cast(),
            -3,
            255,
            0.5,
        )
    };
    assert_eq!(&destino[..tamanho as usize], b"-3-ff-0.50");
}

#[test]
fn comando_recusado() {
    let _pasta = Pasta::nova("comando");
    errno::definir(0);
    let comando = CString::new("ls -l").unwrap();
    // SAFETY: duas strings C.
    assert!(unsafe { popen(comando.as_ptr(), c"r".as_ptr()) }.is_null());
    assert_eq!(errno::atual(), 13);
}

#[test]
fn sem_buffer() {
    let pasta = Pasta::nova("buffer");
    // SAFETY: o fluxo fica aberto até o fclose.
    unsafe {
        let f = abrir(&pasta, c"w");
        setbuf(f, std::ptr::null_mut());
        fputc(i32::from(b'x'), f);
        assert_eq!(std::fs::read(pasta.hospedeiro.join("f")).unwrap(), b"x");
        fclose(f);
    }
}
