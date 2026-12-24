// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os trampolins dos métodos nativos do app: o ART chama cada um pela ABI da Apple, e ele chama a
//! função da biblioteca pela do Android.
//!
//! Os argumentos em registradores são os mesmos nas duas. Muda o primeiro, que é a `JNIEnv` do ART e
//! vira a do app, e mudam os da pilha: a Apple dá a cada um o próprio tamanho, no alinhamento
//! natural (`patches/art/0031`), e o Android, uma posição de 8 bytes. O retorno é o do Android, que o
//! ART já espera: ele só usa os bits do tipo do método.
//!
//! O trampolim de um método é um trecho de 32 bytes em memória `MAP_JIT`, que carrega o endereço da
//! [`Descricao`] dele e salta para a entrada comum.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use host::imagem::{PAGINA, Reserva};

use crate::jni;

/// O que o primeiro argumento é.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Primeiro {
    /// A `JNIEnv`, seguida da classe ou do objeto: um método nativo comum.
    Ambiente,
    /// A `JavaVM`: `JNI_OnLoad` e `JNI_OnUnload`.
    Maquina,
    /// Um argumento do método: `@CriticalNative`.
    DoMetodo,
}

/// Um argumento da pilha, das posições da ABI da Apple para as da do Android.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Copia {
    de: usize,
    para: usize,
    tamanho: usize,
}

/// O que a entrada comum precisa do método. A montagem lê os dois primeiros campos.
#[repr(C)]
struct Descricao {
    funcao: usize,
    pilha: usize,
    primeiro: Primeiro,
    copias: Vec<Copia>,
}

/// Os argumentos que vão para a pilha, pela descrição curta do método, e o tamanho da área deles no
/// Android, múltiplo de 16.
fn argumentos_da_pilha(curta: &[u8], primeiro: Primeiro) -> (Vec<Copia>, usize) {
    const REGISTRADORES: usize = 8;
    let mut gerais = match primeiro {
        Primeiro::Ambiente | Primeiro::Maquina => 2,
        Primeiro::DoMetodo => 0,
    };
    let (mut reais, mut de, mut para) = (0, 0usize, 0);
    let mut copias = Vec::new();
    for tipo in curta.iter().skip(1) {
        let (usados, tamanho) = match tipo {
            b'Z' | b'B' => (&mut gerais, 1),
            b'C' | b'S' => (&mut gerais, 2),
            b'I' => (&mut gerais, 4),
            b'F' => (&mut reais, 4),
            b'D' => (&mut reais, 8),
            _ => (&mut gerais, 8),
        };
        if *usados < REGISTRADORES {
            *usados += 1;
            continue;
        }
        de = de.next_multiple_of(tamanho);
        copias.push(Copia { de, para, tamanho });
        de += tamanho;
        para += 8;
    }
    (copias, para.next_multiple_of(16))
}

/// A entrada comum: guarda os registradores de argumento, abre a área da pilha do Android, prepara a
/// chamada em Rust e chama a função da biblioteca. `x17` tem a [`Descricao`].
///
/// O quadro, a partir de `x29`: abaixo, `x0` a `x7`, `d0` a `d7` e a descrição (144 bytes) e a área
/// dos argumentos; acima do par `x29` e `x30`, os argumentos da pilha de quem chamou.
#[unsafe(naked)]
unsafe extern "C" fn entrada() {
    core::arch::naked_asm!(
        "stp x29, x30, [sp, #-16]!",
        "mov x29, sp",
        "sub sp, sp, #144",
        "stp x0, x1, [sp, #0]",
        "stp x2, x3, [sp, #16]",
        "stp x4, x5, [sp, #32]",
        "stp x6, x7, [sp, #48]",
        "stp d0, d1, [sp, #64]",
        "stp d2, d3, [sp, #80]",
        "stp d4, d5, [sp, #96]",
        "stp d6, d7, [sp, #112]",
        "str x17, [sp, #128]",
        "ldr x9, [x17, #8]",
        "sub sp, sp, x9",
        "mov x1, x0",
        "mov x0, x17",
        "mov x2, sp",
        "add x3, x29, #16",
        "bl {preparar}",
        "ldr x16, [x29, #-16]",
        "ldr x16, [x16]",
        "ldr x1, [x29, #-136]",
        "ldp x2, x3, [x29, #-128]",
        "ldp x4, x5, [x29, #-112]",
        "ldp x6, x7, [x29, #-96]",
        "ldp d0, d1, [x29, #-80]",
        "ldp d2, d3, [x29, #-64]",
        "ldp d4, d5, [x29, #-48]",
        "ldp d6, d7, [x29, #-32]",
        "blr x16",
        "mov sp, x29",
        "ldp x29, x30, [sp], #16",
        "ret",
        preparar = sym preparar,
    )
}

/// Copia os argumentos da pilha e devolve o primeiro argumento que o app recebe.
///
/// # Safety
/// `descricao` é a do método; `destino` tem o tamanho de pilha dela, e `origem` são os argumentos da
/// pilha de quem chamou o método pela ABI da Apple.
unsafe extern "C" fn preparar(
    descricao: *const Descricao,
    primeiro: *mut c_void,
    destino: *mut u8,
    origem: *const u8,
) -> *mut c_void {
    // SAFETY: pelo contrato, a descrição vive para sempre, e as posições das cópias estão dentro das
    // duas áreas.
    unsafe {
        let descricao = &*descricao;
        for c in &descricao.copias {
            let vaga = destino.add(c.para);
            vaga.cast::<u64>().write(0);
            std::ptr::copy_nonoverlapping(origem.add(c.de), vaga, c.tamanho);
        }
        match descricao.primeiro {
            Primeiro::Ambiente => jni::ambiente_do_app(primeiro.cast()).cast(),
            Primeiro::Maquina => jni::maquina_do_app(primeiro.cast()).cast(),
            Primeiro::DoMetodo => primeiro,
        }
    }
}

/// O tamanho do trecho de um trampolim.
const TRECHO: usize = 32;

/// Sem `inline`, pelo mesmo motivo de `libdl::biblioteca`: ela cita uma função `naked`.
#[inline(never)]
fn trecho(descricao: &'static Descricao) -> [u8; TRECHO] {
    let mut bytes = [0; TRECHO];
    let instrucoes: [u32; 4] = [
        0x5800_0091, // ldr x17, a descrição, 16 bytes adiante
        0x5800_00b0, // ldr x16, a entrada, 20 bytes adiante
        0xd61f_0200, // br x16
        0xd420_0020, // brk #1
    ];
    for (vaga, instrucao) in bytes.chunks_exact_mut(4).zip(instrucoes) {
        vaga.copy_from_slice(&instrucao.to_le_bytes());
    }
    bytes[16..24].copy_from_slice(&(&raw const *descricao as usize).to_le_bytes());
    bytes[24..32].copy_from_slice(&(entrada as *const () as usize).to_le_bytes());
    bytes
}

type Chave = (usize, Vec<u8>, Primeiro);

/// Os trampolins do processo. Ficam até o fim dele: o ART guarda os endereços, e um por método é
/// pouco. O mesmo método pedido de novo recebe o mesmo.
#[derive(Default)]
struct Trampolins {
    feitos: HashMap<Chave, usize>,
    pagina: Option<Reserva>,
    usado: usize,
    cheias: Vec<Reserva>,
}

impl Trampolins {
    fn obter(&mut self, chave: Chave) -> std::io::Result<usize> {
        if let Some(endereco) = self.feitos.get(&chave) {
            return Ok(*endereco);
        }
        let (funcao, curta, primeiro) = &chave;
        let (copias, pilha) = argumentos_da_pilha(curta, *primeiro);
        if self.pagina.is_none() || self.usado + TRECHO > PAGINA {
            self.cheias
                .extend(self.pagina.replace(Reserva::nova(PAGINA)?));
            self.usado = 0;
        }
        let pagina = self.pagina.as_mut().expect("página recém-criada");
        let descricao = Box::leak(Box::new(Descricao {
            funcao: *funcao,
            pilha,
            primeiro: *primeiro,
            copias,
        }));
        // SAFETY: a página é de código, e o trecho ainda não foi entregue a ninguém; os que outras
        // threads executam nela não mudam.
        unsafe { pagina.gravar_codigo(self.usado, &trecho(descricao)) }?;
        let endereco = pagina.base() + self.usado;
        self.usado += TRECHO;
        self.feitos.insert(chave, endereco);
        Ok(endereco)
    }
}

/// O endereço que o ART chama para o método nativo implementado em `funcao`, de uma biblioteca do
/// app. `curta` é a descrição curta do método: o tipo de retorno e os dos argumentos.
pub fn para(funcao: usize, curta: &[u8], primeiro: Primeiro) -> std::io::Result<usize> {
    static TRAMPOLINS: OnceLock<Mutex<Trampolins>> = OnceLock::new();
    if primeiro == Primeiro::DoMetodo && argumentos_da_pilha(curta, primeiro).0.is_empty() {
        // Sem ambiente e com tudo em registradores, as duas ABIs são a mesma.
        return Ok(funcao);
    }
    TRAMPOLINS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .obter((funcao, curta.to_vec(), primeiro))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn argumentos_que_cabem_em_registradores_nao_vao_para_a_pilha() {
        assert_eq!(
            argumentos_da_pilha(b"VIJLZBC", Primeiro::Ambiente),
            (Vec::new(), 0)
        );
        assert_eq!(
            argumentos_da_pilha(b"VDDDDFFFFIIIIII", Primeiro::Ambiente),
            (Vec::new(), 0)
        );
        assert_eq!(
            argumentos_da_pilha(b"VIIIIIIII", Primeiro::DoMetodo),
            (Vec::new(), 0)
        );
    }

    #[test]
    fn a_pilha_da_apple_e_compacta_e_a_do_android_tem_8_bytes_por_argumento() {
        let (copias, pilha) = argumentos_da_pilha(b"VIIIIIIZBSIJCLDDDDDDDDFD", Primeiro::Ambiente);
        let c = |de, para, tamanho| Copia { de, para, tamanho };
        assert_eq!(
            copias,
            [
                c(0, 0, 1),
                c(1, 8, 1),
                c(2, 16, 2),
                c(4, 24, 4),
                c(8, 32, 8),
                c(16, 40, 2),
                c(24, 48, 8),
                c(32, 56, 4),
                c(40, 64, 8),
            ]
        );
        assert_eq!(pilha, 80);
    }
}
