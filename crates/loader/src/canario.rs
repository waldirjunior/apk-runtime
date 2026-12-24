// SPDX-License-Identifier: Apache-2.0
// Adapted from aglose/apksim (native/)
// and modified by the APK Runtime project; see NOTICE.

//! O canário de pilha das bibliotecas do Android.
//!
//! O clang do NDK protege a pilha com um valor que o bionic guarda no armazenamento da thread, lido
//! por `mrs xN, tpidr_el0` seguido de `ldr xM, [xN, #40]`. No macOS o `tpidr_el0` é do kernel (traz
//! o número da CPU), e a leitura cairia num endereço inválido. No carregamento, cada `mrs` desses
//! vira um `adrp xN` de uma página que o carregador põe no fim da imagem, só para leitura, com o
//! canário no deslocamento 40: uma instrução por uma, sem mexer em mais nada.
//!
//! O canário passa a ser do processo, e não da thread, o que não muda a proteção: no bionic todas as
//! threads também recebem o mesmo valor. As 31 bibliotecas do Orca Mobile leem o registrador só para
//! isso (medido em 2026-12-22); o armazenamento por thread do ELF, que também partiria dele, é
//! recusado na leitura do arquivo.
//!
//! A ideia de trocar o `mrs` por `adrp` vem de `aglose/apksim` (`native/elfloader.c`,
//! `patch_thread_pointer`), Apache-2.0; ver `third_party/apksim`.

use std::ops::Range;
use std::sync::OnceLock;

/// O deslocamento do canário a partir do ponteiro de thread do bionic (`TLS_SLOT_STACK_GUARD`).
const POSICAO: usize = 40;

/// `mrs xN, tpidr_el0`, com o registrador nos 5 bits de baixo.
const MRS_TPIDR_EL0: u32 = 0xd53b_d040;

/// O canário do processo. O byte de baixo é zero, como no bionic: uma cópia de texto que estoure o
/// quadro para nele.
fn valor() -> u64 {
    static VALOR: OnceLock<u64> = OnceLock::new();
    *VALOR.get_or_init(|| {
        let mut bytes = [0; 8];
        host::imagem::aleatorio(&mut bytes);
        u64::from_le_bytes(bytes) & !0xff
    })
}

/// O começo da página que ocupa o lugar do armazenamento da thread.
pub fn bloco() -> [u8; POSICAO + 8] {
    let mut bloco = [0; POSICAO + 8];
    bloco[POSICAO..].copy_from_slice(&valor().to_le_bytes());
    bloco
}

/// `adrp xN, destino`, para uma instrução em `em`. Os dois são endereços da mesma imagem, menor que
/// os 4 GB de alcance da instrução.
fn adrp(registrador: u32, em: u64, destino: u64) -> u32 {
    let paginas = (destino >> 12).wrapping_sub(em >> 12) as u32;
    0x9000_0000 | (paginas & 3) << 29 | (paginas >> 2 & 0x7_ffff) << 5 | registrador
}

/// Troca as leituras de `tpidr_el0` das faixas de instruções. `segmento` são os bytes do segmento
/// executável, que começa no endereço `inicio` da imagem; `bloco` é o endereço da página do canário.
/// Devolve quantas instruções trocou.
pub fn reescrever(segmento: &mut [u8], inicio: u64, codigo: &[Range<u64>], bloco: u64) -> usize {
    let mut trocadas = 0;
    let fim = inicio + segmento.len() as u64;
    for faixa in codigo.iter().filter(|f| f.start >= inicio && f.end <= fim) {
        let bytes = &mut segmento[(faixa.start - inicio) as usize..(faixa.end - inicio) as usize];
        for (i, palavra) in bytes.chunks_exact_mut(4).enumerate() {
            let instrucao = u32::from_le_bytes([palavra[0], palavra[1], palavra[2], palavra[3]]);
            if instrucao & !31 == MRS_TPIDR_EL0 {
                let nova = adrp(instrucao & 31, faixa.start + i as u64 * 4, bloco);
                palavra.copy_from_slice(&nova.to_le_bytes());
                trocadas += 1;
            }
        }
    }
    trocadas
}

#[cfg(test)]
mod testes {
    use super::*;

    fn bytes(instrucoes: &[u32]) -> Vec<u8> {
        instrucoes.iter().flat_map(|i| i.to_le_bytes()).collect()
    }

    fn trocar(segmento: &mut [u8], inicio: u64, codigo: Range<u64>, bloco: u64) -> usize {
        reescrever(segmento, inicio, std::slice::from_ref(&codigo), bloco)
    }

    /// O registrador e o destino de um `adrp` em `em`.
    fn destino(instrucao: u32, em: u64) -> (u32, u64) {
        assert_eq!(instrucao & 0x9f00_0000, 0x9000_0000);
        let imediato = instrucao >> 29 & 3 | (instrucao >> 5 & 0x7_ffff) << 2;
        let paginas = i64::from((imediato << 11) as i32 >> 11);
        (
            instrucao & 31,
            (em & !0xfff).wrapping_add_signed(paginas << 12),
        )
    }

    #[test]
    fn cada_leitura_vira_o_endereco_do_bloco_no_mesmo_registrador() {
        for (registrador, em, bloco) in [
            (0, 0x4000, 0x8000),
            (8, 0x4ffc, 0x0100_0000),
            (24, 0x0123_4560, 0xc000),
            (30, 0x4000, 0xffff_c000),
        ] {
            let mut segmento = bytes(&[0xd503_201f, MRS_TPIDR_EL0 | registrador, 0xd65f_03c0]);
            let trocadas = trocar(&mut segmento, em - 4, em - 4..em + 8, bloco);
            assert_eq!(trocadas, 1);
            let nova = u32::from_le_bytes(segmento[4..8].try_into().unwrap());
            assert_eq!(destino(nova, em), (registrador, bloco));
            assert_eq!(&segmento[..4], bytes(&[0xd503_201f]));
            assert_eq!(&segmento[8..], bytes(&[0xd65f_03c0]));
        }
    }

    #[test]
    fn constante_fora_das_secoes_de_instrucao_nao_muda() {
        let original = bytes(&[MRS_TPIDR_EL0, MRS_TPIDR_EL0 | 1, MRS_TPIDR_EL0 | 2]);
        let mut segmento = original.clone();
        assert_eq!(trocar(&mut segmento, 0x4000, 0x4004..0x4008, 0x8000), 1);
        assert_eq!(segmento[..4], original[..4]);
        assert_ne!(segmento[4..8], original[4..8]);
        assert_eq!(segmento[8..], original[8..]);
    }

    #[test]
    fn leitura_de_outro_registrador_do_sistema_nao_muda() {
        // tpidrro_el0, cntvct_el0, fpcr e a escrita em tpidr_el0.
        let original = bytes(&[0xd53b_d060, 0xd53b_e040, 0xd53b_4400, 0xd51b_d040]);
        let mut segmento = original.clone();
        assert_eq!(trocar(&mut segmento, 0, 0..16, 0x4000), 0);
        assert_eq!(segmento, original);
    }

    #[test]
    fn o_bloco_traz_o_canario_do_processo_na_posicao_do_bionic() {
        let bloco = super::bloco();
        let canario = u64::from_le_bytes(bloco[40..48].try_into().unwrap());
        assert_ne!(canario, 0);
        assert_eq!(canario & 0xff, 0);
        assert_eq!(bloco, super::bloco());
        assert!(bloco[..40].iter().all(|b| *b == 0));
    }
}
