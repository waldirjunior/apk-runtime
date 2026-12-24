// SPDX-License-Identifier: Apache-2.0
// Adapted from aglose/apksim (native/)
// and modified by the APK Runtime project; see NOTICE.

//! Uma biblioteca do app na memória: a imagem montada, as tabelas dela e a ligação com as outras.

use std::ffi::{CString, c_char};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};

use host::imagem::{PAGINA, Reserva};

use crate::canario;
use crate::elf::{Elf, NomeDeSimbolo, Relocacao, Resultado, Simbolo};
use crate::sistema::BibliotecaDeSistema;

/// Quem atende um `DT_NEEDED`.
#[derive(Clone)]
pub enum Dependencia {
    /// Uma biblioteca do app. O dono de todas é a lista do carregador: a referência fraca deixa duas
    /// bibliotecas dependerem uma da outra.
    DoApp(Weak<Modulo>),
    DoSistema(Arc<BibliotecaDeSistema>),
}

pub struct Modulo {
    /// O caminho canônico do Android.
    pub caminho: String,
    /// O caminho como string C, para `dl_iterate_phdr` e `dladdr`.
    pub caminho_c: CString,
    /// O nome pelo qual as outras a pedem: o `DT_SONAME` ou, sem ele, o nome do arquivo.
    pub nome: String,
    pub elf: Elf,
    pub dependencias: OnceLock<Vec<Dependencia>>,
    /// A biblioteca cuja abertura carregou esta: a raiz do grupo local, no nome do Android.
    pub raiz: OnceLock<Weak<Modulo>>,
    /// Aberta com `RTLD_GLOBAL`: os símbolos dela valem para as que carregarem depois.
    pub global: AtomicBool,
    /// Os finalizadores começaram a rodar: não abre de novo, e sai da memória em seguida.
    pub saindo: AtomicBool,
    iniciada: AtomicBool,
    reserva: Reserva,
}

type Inicializador = unsafe extern "C" fn(i32, *const *const c_char, *const *const c_char);
type Finalizador = unsafe extern "C" fn();

/// O `argv` e o `envp` que os inicializadores recebem: vazios, porque o processo do Android não
/// repassa argumentos ao app e o ambiente dele é o da `libc`.
struct Vazio([*const c_char; 1]);
// SAFETY: o ponteiro é nulo e nunca muda.
unsafe impl Sync for Vazio {}
static VAZIO: Vazio = Vazio([std::ptr::null()]);

impl Modulo {
    /// Monta a imagem da biblioteca: reserva, copia os segmentos, prepara o canário. As relocações
    /// vêm depois, quando as dependências estão montadas.
    pub fn montar(caminho: String, arquivo: &[u8]) -> Resultado<Modulo> {
        let elf = Elf::ler(arquivo)?;
        let erro = |e: std::io::Error| format!("sem memória para a imagem: {e}");
        // A página depois da imagem é a do canário.
        let bloco = elf.tamanho as usize;
        let mut reserva = Reserva::nova(bloco + PAGINA).map_err(erro)?;
        let mut livre = 0;
        for s in elf.segmentos() {
            let inicio = s.endereco as usize;
            let pagina = inicio / PAGINA * PAGINA;
            let fim = (inicio + s.na_memoria as usize).next_multiple_of(PAGINA);
            if pagina > livre {
                reserva
                    .trocar_por_vazio(livre, pagina - livre)
                    .map_err(erro)?;
            }
            livre = fim;
            let bytes = &arquivo[s.deslocamento as usize..][..s.no_arquivo as usize];
            if s.executavel() {
                let mut codigo = bytes.to_vec();
                canario::reescrever(&mut codigo, s.endereco, &elf.codigo, bloco as u64);
                // SAFETY: o trecho ainda é o da reserva original, e nada o executa: o endereço da
                // imagem não saiu daqui.
                unsafe { reserva.gravar_codigo(inicio, &codigo) }.map_err(erro)?;
            } else {
                reserva
                    .trocar_por_dados(pagina, fim - pagina)
                    .map_err(erro)?;
                // SAFETY: o trecho acabou de virar dados graváveis.
                unsafe { reserva.gravar_dados(inicio, bytes) }.map_err(erro)?;
                if !s.gravavel() {
                    reserva.proteger_dados(pagina, fim - pagina).map_err(erro)?;
                }
            }
        }
        reserva.trocar_por_dados(bloco, PAGINA).map_err(erro)?;
        // SAFETY: a página acabou de virar dados graváveis.
        unsafe { reserva.gravar_dados(bloco, &canario::bloco()) }.map_err(erro)?;
        reserva.proteger_dados(bloco, PAGINA).map_err(erro)?;

        let arquivo = caminho.rsplit('/').next().unwrap_or(&caminho);
        Ok(Modulo {
            caminho_c: CString::new(caminho.as_str()).map_err(|_| "caminho inválido")?,
            nome: elf.soname.clone().unwrap_or_else(|| arquivo.to_owned()),
            caminho,
            dependencias: OnceLock::new(),
            raiz: OnceLock::new(),
            global: AtomicBool::new(elf.global),
            saindo: AtomicBool::new(false),
            iniciada: AtomicBool::new(false),
            elf,
            reserva,
        })
    }

    pub fn base(&self) -> usize {
        self.reserva.base()
    }

    /// Os endereços que a imagem ocupa.
    pub fn faixa(&self) -> std::ops::Range<usize> {
        self.base()..self.base() + self.elf.tamanho as usize
    }

    pub fn contem(&self, endereco: usize) -> bool {
        self.faixa().contains(&endereco)
    }

    /// Os bytes do segmento das tabelas de símbolos, como estão na memória.
    pub fn tabelas(&self) -> &[u8] {
        let s = self.elf.segmento_das_tabelas();
        // SAFETY: o segmento foi montado inteiro na imagem, que vive enquanto `self`, e não é
        // gravável (conferido na leitura do ELF).
        unsafe {
            std::slice::from_raw_parts(
                (self.base() + s.endereco as usize) as *const u8,
                s.no_arquivo as usize,
            )
        }
    }

    pub fn relocacoes(&self) -> Resultado<Vec<Relocacao>> {
        self.elf.relocacoes(self.tabelas())
    }

    /// O símbolo que contém o endereço: o nome (string C dentro da imagem) e o começo dele.
    pub fn simbolo_no_endereco(&self, endereco: usize) -> Option<(*const c_char, usize)> {
        let tabelas = self.tabelas();
        let simbolo = self
            .elf
            .simbolo_no_endereco(tabelas, endereco.checked_sub(self.base())? as u64)?;
        let nome = self.elf.posicao_do_nome(tabelas, &simbolo)?;
        Some((
            tabelas[nome..].as_ptr().cast(),
            self.base() + simbolo.valor as usize,
        ))
    }

    /// O endereço do símbolo que a biblioteca exporta com este nome.
    pub fn procurar(&self, nome: &NomeDeSimbolo) -> Option<(usize, Simbolo)> {
        self.elf
            .procurar(self.tabelas(), nome)
            .map(|s| (self.base().wrapping_add(s.valor as usize), s))
    }

    /// Escreve as palavras relocadas, cada uma num endereço da imagem, e fecha o RELRO.
    pub fn relocar(&mut self, palavras: &[(u64, u64)]) -> Resultado<()> {
        for (onde, valor) in palavras {
            let cabe = self.elf.segmentos().any(|s| {
                s.gravavel()
                    && *onde >= s.endereco
                    && onde
                        .checked_add(8)
                        .is_some_and(|f| f <= s.endereco + s.na_memoria)
            });
            if !cabe {
                return Err(format!("relocação em {onde:#x}, fora do segmento de dados"));
            }
            // SAFETY: o endereço está num segmento gravável, montado e ainda não protegido.
            unsafe {
                self.reserva
                    .gravar_dados(*onde as usize, &valor.to_le_bytes())
            }
            .map_err(|e| e.to_string())?;
        }
        if let Some(relro) = self.elf.relro.clone() {
            self.reserva
                .proteger_dados(relro.start as usize, (relro.end - relro.start) as usize)
                .map_err(|e| format!("não protegeu o RELRO: {e}"))?;
        }
        Ok(())
    }

    /// Roda os inicializadores, uma vez só: `DT_INIT` e depois `DT_INIT_ARRAY`, na ordem.
    ///
    /// # Safety
    /// A biblioteca está relocada, e as dependências dela já rodaram os delas.
    pub unsafe fn iniciar(&self) {
        if self.iniciada.swap(true, Ordering::AcqRel) {
            return;
        }
        let vazio = VAZIO.0.as_ptr();
        let inicio = self.elf.inicio.map(|e| self.base() + e as usize);
        for funcao in inicio
            .into_iter()
            .chain(self.funcoes(&self.elf.vetor_de_inicio))
        {
            // SAFETY: é um inicializador da biblioteca, código executável da imagem, com a
            // assinatura que o carregador do Android usa.
            unsafe {
                std::mem::transmute::<usize, Inicializador>(funcao)(0, vazio, vazio);
            }
        }
    }

    /// Roda os finalizadores, se os inicializadores rodaram: `DT_FINI_ARRAY` de trás para a frente e
    /// depois `DT_FINI`.
    ///
    /// # Safety
    /// Nenhuma outra biblioteca nem thread vai usar esta depois.
    pub unsafe fn finalizar(&self) {
        if !self.iniciada.swap(false, Ordering::AcqRel) {
            return;
        }
        let vetor: Vec<usize> = self.funcoes(&self.elf.vetor_de_fim).collect();
        let fim = self.elf.fim.map(|e| self.base() + e as usize);
        for funcao in vetor.into_iter().rev().chain(fim) {
            // SAFETY: é um finalizador da biblioteca, código executável da imagem.
            unsafe { std::mem::transmute::<usize, Finalizador>(funcao)() };
        }
    }

    /// Os ponteiros já relocados de um vetor de funções. Zero e -1 não contam, como no Android.
    fn funcoes(&self, vetor: &std::ops::Range<u64>) -> impl Iterator<Item = usize> + '_ {
        vetor.clone().step_by(8).filter_map(|e| {
            // SAFETY: o vetor está dentro de um segmento (conferido na leitura do ELF).
            let funcao = unsafe { *((self.base() + e as usize) as *const usize) };
            (funcao != 0 && funcao != usize::MAX).then_some(funcao)
        })
    }
}
