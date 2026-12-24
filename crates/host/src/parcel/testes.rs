// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::sync::Mutex;

use super::*;

static EVENTOS: Mutex<Vec<(char, u64)>> = Mutex::new(Vec::new());
static SERIAL: Mutex<()> = Mutex::new(());

fn reter(referencia: u64) {
    EVENTOS.lock().unwrap().push(('+', referencia));
}

fn liberar(referencia: u64) {
    EVENTOS.lock().unwrap().push(('-', referencia));
}

fn novo() -> Parcel {
    Parcel::new(OperacoesDeBinder { reter, liberar })
}

fn eventos() -> Vec<(char, u64)> {
    std::mem::take(&mut *EVENTOS.lock().unwrap())
}

#[test]
fn inteiros_e_reais_em_little_endian_alinhados_a_4() {
    let mut p = novo();
    p.escrever_i32(0x0102_0304).unwrap();
    p.escrever_i64(-2).unwrap();
    p.escrever_f32(1.5).unwrap();
    p.escrever_f64(-0.25).unwrap();
    let mut esperado = vec![4, 3, 2, 1];
    esperado.extend_from_slice(&(-2_i64).to_le_bytes());
    esperado.extend_from_slice(&1.5_f32.to_bits().to_le_bytes());
    esperado.extend_from_slice(&(-0.25_f64).to_bits().to_le_bytes());
    assert_eq!(p.dados(), esperado.as_slice());
    p.definir_posicao(0).unwrap();
    assert_eq!(p.ler_i32(), Ok(0x0102_0304));
    assert_eq!(p.ler_i64(), Ok(-2));
    assert_eq!(p.ler_f32(), Ok(1.5));
    assert_eq!(p.ler_f64(), Ok(-0.25));
    assert_eq!(p.ler_i32(), Err(DADOS_INSUFICIENTES));
}

#[test]
fn escrita_no_lugar_zera_o_enchimento() {
    let mut p = novo();
    p.escrever_no_lugar(5).unwrap().copy_from_slice(b"abcde");
    assert_eq!(p.dados(), b"abcde\0\0\0");
    assert_eq!((p.tamanho(), p.posicao()), (8, 8));
    p.definir_posicao(0).unwrap();
    assert_eq!(p.ler_no_lugar(5), Some(&b"abcde"[..]));
    assert_eq!(p.posicao(), 8);
    assert_eq!(p.ler_no_lugar(1), None);
}

#[test]
fn string16_com_comprimento_nul_e_enchimento() {
    let mut p = novo();
    let texto: Vec<u16> = "olá".encode_utf16().collect();
    p.escrever_string16(Some(&texto)).unwrap();
    p.escrever_string16(None).unwrap();
    let mut esperado = 3_i32.to_le_bytes().to_vec();
    esperado.extend_from_slice(&[b'o', 0, b'l', 0, 0xE1, 0, 0, 0]);
    esperado.extend_from_slice(&(-1_i32).to_le_bytes());
    assert_eq!(p.dados(), esperado.as_slice());
    p.definir_posicao(0).unwrap();
    assert_eq!(p.ler_string16(), Some(texto));
    assert_eq!(p.ler_string16(), None);
}

#[test]
fn string8_com_comprimento_nul_e_enchimento() {
    let mut p = novo();
    p.escrever_string8(Some(b"abc")).unwrap();
    p.escrever_string8(Some(b"")).unwrap();
    let mut esperado = 3_i32.to_le_bytes().to_vec();
    esperado.extend_from_slice(b"abc\0");
    esperado.extend_from_slice(&0_i32.to_le_bytes());
    esperado.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(p.dados(), esperado.as_slice());
    p.definir_posicao(0).unwrap();
    assert_eq!(p.ler_string8(), Some(b"abc".to_vec()));
    assert_eq!(p.ler_string8(), Some(Vec::new()));
}

#[test]
fn string16_sem_terminador_e_recusada() {
    let mut p = novo();
    p.escrever_i32(1).unwrap();
    p.escrever_no_lugar(4)
        .unwrap()
        .copy_from_slice(&[b'x', 0, b'y', 0]);
    p.definir_posicao(0).unwrap();
    assert_eq!(p.ler_string16(), None);
}

#[test]
fn binder_ocupa_um_flat_binder_object_e_volta_pela_tabela() {
    let _serial = SERIAL.lock().unwrap();
    eventos();
    let mut p = novo();
    p.escrever_i32(7).unwrap();
    p.escrever_binder(Some(0xABCD)).unwrap();
    p.escrever_binder(None).unwrap();
    assert_eq!(p.tamanho(), 4 + 24 + 24);
    assert_eq!(&p.dados()[4..8], &TIPO_BINDER.to_le_bytes());
    assert_eq!(&p.dados()[12..20], &0xABCD_u64.to_le_bytes());
    assert_eq!(p.quantidade_de_objetos(), 1);
    assert!(p.tem_binders());
    assert!(!p.tem_descritores());
    p.definir_posicao(4).unwrap();
    assert_eq!(p.ler_objeto(), Ok(Lido::Binder(0xABCD)));
    assert_eq!(p.ler_objeto(), Ok(Lido::BinderNulo));
    p.definir_posicao(4).unwrap();
    assert_eq!(
        p.ler_i32(),
        Err(DADOS_INSUFICIENTES),
        "objeto não se lê como dado"
    );
    assert_eq!(p.serializar(), Err(TIPO_INVALIDO));
    drop(p);
    assert_eq!(eventos(), vec![('-', 0xABCD)]);
}

#[test]
fn objeto_forjado_nos_dados_e_recusado() {
    let mut p = novo();
    p.escrever_i32(TIPO_BINDER as i32).unwrap();
    p.escrever_i32(0).unwrap();
    p.escrever_i64(0x1234).unwrap();
    p.escrever_i64(0).unwrap();
    p.definir_posicao(0).unwrap();
    assert_eq!(p.ler_objeto(), Err(TIPO_INVALIDO));
}

#[test]
fn descritor_e_duplicado_e_fechado_com_o_parcel() {
    let mut p = novo();
    p.escrever_descritor(0).unwrap();
    p.definir_posicao(0).unwrap();
    let Ok(Lido::Descritor(copia)) = p.ler_objeto() else {
        panic!("esperado um descritor")
    };
    assert_ne!(copia, 0);
    assert!(
        descritores::duplicar(copia)
            .map(descritores::fechar)
            .is_ok()
    );
    assert!(p.tem_descritores());
    drop(p);
    assert!(
        descritores::duplicar(copia).is_err(),
        "o descritor do Parcel foi fechado"
    );
}

#[test]
fn descritor_proibido_falha_com_fds_not_allowed() {
    let mut p = novo();
    assert!(p.empilhar_permissao_de_descritores(false));
    assert_eq!(p.escrever_descritor(0), Err(DESCRITORES_PROIBIDOS));
    p.restaurar_permissao_de_descritores(true);
    assert!(p.escrever_descritor(0).is_ok());
}

#[test]
fn anexar_copia_dados_e_retem_os_objetos_do_trecho() {
    let _serial = SERIAL.lock().unwrap();
    eventos();
    let mut origem = novo();
    origem.escrever_i32(1).unwrap();
    origem.escrever_binder(Some(9)).unwrap();
    origem.escrever_i32(2).unwrap();
    let mut destino = novo();
    destino.escrever_i32(0).unwrap();
    destino.anexar_de(&origem, 0, origem.tamanho()).unwrap();
    assert_eq!(&destino.dados()[4..], origem.dados());
    destino.definir_posicao(8).unwrap();
    assert_eq!(destino.ler_objeto(), Ok(Lido::Binder(9)));
    assert_eq!(eventos(), vec![('+', 9)]);
    assert_eq!(destino.anexar_de(&origem, 4, 100), Err(VALOR_INVALIDO));
    drop(destino);
    drop(origem);
    assert_eq!(eventos(), vec![('-', 9), ('-', 9)]);
}

#[test]
fn token_de_interface_no_formato_do_android() {
    let mut p = novo();
    let interface: Vec<u16> = "android.os.IServiceManager".encode_utf16().collect();
    p.escrever_token_de_interface(0x10, 1000, &interface)
        .unwrap();
    assert_eq!(&p.dados()[0..4], &(0x10_i32 | i32::MIN).to_le_bytes());
    assert_eq!(&p.dados()[4..8], &1000_i32.to_le_bytes());
    assert_eq!(&p.dados()[8..12], b"TSYS");
    assert_eq!(p.ler_fonte_de_trabalho_chamadora(), 1000);
    assert!(p.substituir_fonte_de_trabalho_chamadora(2000));
    p.definir_posicao(0).unwrap();
    assert_eq!(p.impor_interface(&interface), Some((0x10 | i32::MIN, 2000)));
    p.definir_posicao(0).unwrap();
    let outra: Vec<u16> = "outra".encode_utf16().collect();
    assert_eq!(p.impor_interface(&outra), None);
}

#[test]
fn sem_token_a_fonte_de_trabalho_e_indefinida() {
    let mut p = novo();
    assert_eq!(
        p.ler_fonte_de_trabalho_chamadora(),
        FONTE_DE_TRABALHO_INDEFINIDA
    );
    assert!(!p.substituir_fonte_de_trabalho_chamadora(1));
}

#[test]
fn tamanho_menor_solta_os_objetos_de_fora() {
    let _serial = SERIAL.lock().unwrap();
    eventos();
    let mut p = novo();
    p.escrever_i32(1).unwrap();
    p.escrever_binder(Some(5)).unwrap();
    p.definir_posicao(28).unwrap();
    p.definir_tamanho(4).unwrap();
    assert_eq!(
        (p.tamanho(), p.posicao(), p.quantidade_de_objetos()),
        (4, 4, 0)
    );
    assert_eq!(eventos(), vec![('-', 5)]);
}

#[test]
fn serializar_e_desserializar() {
    let mut p = novo();
    p.escrever_i32(42).unwrap();
    p.escrever_string8(Some(b"x")).unwrap();
    let bytes = p.serializar().unwrap().to_vec();
    let mut q = novo();
    q.escrever_i64(9).unwrap();
    q.desserializar(&bytes).unwrap();
    assert_eq!((q.tamanho(), q.posicao()), (bytes.len(), 0));
    assert_eq!(q.ler_i32(), Ok(42));
    assert_eq!(q.comparar(&p), 0);
    assert_eq!(q.comparar_trecho(0, &p, 0, 4), Ok(true));
    q.definir_posicao(q.tamanho()).unwrap();
    q.escrever_i32(1).unwrap();
    assert_ne!(q.comparar(&p), 0);
}

#[test]
fn blob_vai_no_proprio_parcel() {
    let mut p = novo();
    p.escrever_blob(3).unwrap().copy_from_slice(b"xyz");
    assert_eq!(&p.dados()[0..4], &0_i32.to_le_bytes());
    p.definir_posicao(0).unwrap();
    assert_eq!(p.ler_blob(3), Ok(&b"xyz"[..]));
}

#[test]
fn capacidade_cresce_como_no_libbinder() {
    let mut p = novo();
    p.escrever_i32(1).unwrap();
    assert_eq!(p.capacidade(), 128);
    p.definir_capacidade(1000).unwrap();
    assert_eq!(p.capacidade(), 1000);
    p.definir_capacidade(10).unwrap();
    assert_eq!(p.capacidade(), 1000);
    p.liberar_dados();
    assert_eq!((p.capacidade(), p.tamanho()), (0, 0));
}

#[test]
fn valores_acima_de_int32_max_sao_recusados() {
    let mut p = novo();
    assert_eq!(p.definir_posicao(1 << 31), Err(VALOR_INVALIDO));
    assert_eq!(p.definir_tamanho(1 << 31), Err(VALOR_INVALIDO));
    assert!(p.escrever_no_lugar(1 << 31).is_err());
}
