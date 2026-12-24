// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A fronteira de composição do Runtime (ADR 0013) e o modelo de camadas do Degrau 1 (ADR 0015):
//! as camadas de `SurfaceControl` e as transações que as alteram, atendidas aqui, sem `libgui` e
//! sem SurfaceFlinger. Uma camada é a de uma janela do app, criada pela sessão de janelas no
//! `relayout`, com nome, tamanho e as flags que o framework aplica; o buffer dela não passa por
//! transação, vai do `BLASTBufferQueue` do Runtime direto à superfície da janela do hospedeiro. Uma
//! transação guarda as operações pedidas, `juntar` as move de outra transação e `aplicar` as
//! confere todas e as aplica todas, ou nenhuma, com a recusa pelo nome do que o Runtime não atende.

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Quantas transações estão vivas no processo, para conferir que o finalizador as libera.
static VIVAS: AtomicUsize = AtomicUsize::new(0);

pub fn transacoes_vivas() -> usize {
    VIVAS.load(Ordering::Relaxed)
}

/// Flags de camada do `SurfaceControl` (`SurfaceControl.java`), com os valores do Android.
pub const FLAG_OPACA: u32 = 0x02;
pub const FLAG_RECUPERAVEL_DE_ACUMULO: u32 = 0x2000;
/// As flags que o Runtime atende: a camada opaca ou translúcida, que o alfa do próprio buffer já
/// diz a quem compõe, e o acúmulo de buffers que o SurfaceFlinger compensa e que não existe sem a
/// fila dele.
const FLAGS_ATENDIDAS: u32 = FLAG_OPACA | FLAG_RECUPERAVEL_DE_ACUMULO;

/// Flags de criação (`ISurfaceComposerClient`): camada de buffer por `BLASTBufferQueue` e opaca.
pub const CRIACAO_OPACA: u32 = 0x0000_0400;
pub const CRIACAO_BLAST: u32 = 0x0004_0000;
/// Só para a camada presa a outra: a que não tem buffer e junta as presas a ela, e a que nasce fora
/// da tela.
pub const CRIACAO_CONTEINER: u32 = 0x0008_0000;
pub const CRIACAO_ESCONDIDA: u32 = 0x0000_0004;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EstadoDaCamada {
    pub flags: u32,
    pub dica_de_transformacao: i32,
}

#[derive(Debug)]
pub struct Camada {
    nome: String,
    largura: u32,
    altura: u32,
    presa: bool,
    estado: Mutex<EstadoDaCamada>,
}

/// O compositor recusou um pedido.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recusa(pub String);

impl fmt::Display for Recusa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Camada {
    /// A camada de buffer de uma janela ou, com pai, uma camada presa a outra (a da lupa de texto, a do
    /// SurfaceView). O Runtime compõe só as das janelas: a presa existe e recebe quadros, mas não vai
    /// para a tela, e pôr no lugar ou mostrar uma é recusado com o nome. A camada de efeito é recusada.
    pub fn nova(
        nome: &str,
        largura: u32,
        altura: u32,
        flags_de_criacao: u32,
        com_pai: bool,
    ) -> Result<Arc<Camada>, Recusa> {
        let (tipos, comuns) = if com_pai {
            (
                CRIACAO_BLAST | CRIACAO_CONTEINER,
                CRIACAO_OPACA | CRIACAO_ESCONDIDA,
            )
        } else {
            (CRIACAO_BLAST, CRIACAO_OPACA)
        };
        if flags_de_criacao & !(tipos | comuns) != 0 || flags_de_criacao & tipos == 0 {
            return Err(Recusa(format!(
                "camada \"{nome}\" com as flags de criação {flags_de_criacao:#x}: o Runtime cria \
                 só camada de buffer por BLASTBufferQueue e, presa a outra, contêiner"
            )));
        }
        let flags = if flags_de_criacao & CRIACAO_OPACA != 0 {
            FLAG_OPACA
        } else {
            0
        };
        Ok(Arc::new(Camada {
            nome: nome.to_owned(),
            largura,
            altura,
            presa: com_pai,
            estado: Mutex::new(EstadoDaCamada {
                flags,
                dica_de_transformacao: 0,
            }),
        }))
    }

    pub fn nome(&self) -> &str {
        &self.nome
    }

    pub fn largura(&self) -> u32 {
        self.largura
    }

    pub fn altura(&self) -> u32 {
        self.altura
    }

    pub fn estado(&self) -> EstadoDaCamada {
        *self.estado.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A dica de rotação do buffer que o `ViewRootImpl` grava a cada `relayout`.
    pub fn definir_dica_de_transformacao(&self, dica: i32) {
        self.estado
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .dica_de_transformacao = dica;
    }
}

/// O que uma operação pede à camada.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pedido {
    /// `setFlags`: as flags de `mascara` passam a valer `flags`.
    Flags { flags: u32, mascara: u32 },
    /// `setExtendedRangeBrightness`: a razão HDR/SDR do buffer atual e a desejada.
    BrilhoEstendido { atual: f32, desejado: f32 },
    /// `reparent`: outra camada em que ficar presa, ou nenhuma, que é como o framework a remove.
    Pai { algum: bool },
    /// `setWindowCrop`: a parte da camada que vai para a tela.
    Recorte,
}

#[derive(Clone, Debug)]
pub struct Operacao {
    pub camada: Arc<Camada>,
    pub pedido: Pedido,
}

impl Operacao {
    fn conferir(&self) -> Result<(), Recusa> {
        match self.pedido {
            Pedido::Flags { mascara, .. } => {
                if mascara & !FLAGS_ATENDIDAS != 0 {
                    return Err(Recusa(format!(
                        "setFlags com a máscara {mascara:#x} na camada \"{}\": o Runtime atende \
                         só as flags {FLAGS_ATENDIDAS:#x}",
                        self.camada.nome
                    )));
                }
                Ok(())
            }
            Pedido::BrilhoEstendido { atual, desejado } => {
                if atual == 1.0 && desejado == 1.0 {
                    Ok(())
                } else {
                    Err(Recusa(format!(
                        "setExtendedRangeBrightness {atual}/{desejado} na camada \"{}\": a \
                         janela do Runtime é SDR (razão 1)",
                        self.camada.nome
                    )))
                }
            }
            Pedido::Pai { algum } => {
                if self.camada.presa && !algum {
                    Ok(())
                } else {
                    Err(Recusa(format!(
                        "reparent da camada \"{}\": o Runtime só solta uma camada presa a outra",
                        self.camada.nome
                    )))
                }
            }
            Pedido::Recorte => Err(Recusa(format!(
                "setWindowCrop na camada \"{}\": o Runtime não recorta camada",
                self.camada.nome
            ))),
        }
    }

    fn aplicar(&self) {
        let mut estado = self.camada.estado.lock().unwrap_or_else(|e| e.into_inner());
        match self.pedido {
            Pedido::Flags { flags, mascara } => {
                estado.flags = (estado.flags & !mascara) | (flags & mascara);
            }
            Pedido::BrilhoEstendido { .. } | Pedido::Pai { .. } | Pedido::Recorte => {}
        }
    }
}

/// O que chamar quando a transação for aplicada, com o instante em que foi aplicada (o
/// `addTransactionCompletedListener` do framework).
pub type AoConcluir = Box<dyn FnOnce(i64) + Send>;

pub struct Transacao {
    operacoes: Vec<Operacao>,
    ao_concluir: Vec<AoConcluir>,
}

impl fmt::Debug for Transacao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Transacao")
            .field("operacoes", &self.operacoes)
            .field("ao_concluir", &self.ao_concluir.len())
            .finish()
    }
}

impl Drop for Transacao {
    fn drop(&mut self) {
        VIVAS.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Default for Transacao {
    fn default() -> Self {
        Self::nova()
    }
}

impl Transacao {
    pub fn nova() -> Self {
        VIVAS.fetch_add(1, Ordering::Relaxed);
        Self {
            operacoes: Vec::new(),
            ao_concluir: Vec::new(),
        }
    }

    pub fn operacoes(&self) -> &[Operacao] {
        &self.operacoes
    }

    pub fn pedir(&mut self, operacao: Operacao) {
        self.operacoes.push(operacao);
    }

    /// Chama `f` quando a transação for aplicada. A transação descartada ou recusada não chama.
    pub fn ao_concluir(&mut self, f: AoConcluir) {
        self.ao_concluir.push(f);
    }

    /// Move para esta transação as operações e os retornos de `outra`, que fica vazia, como o
    /// `merge` do `SurfaceControl.Transaction`.
    pub fn juntar(&mut self, outra: &mut Transacao) {
        self.operacoes.append(&mut outra.operacoes);
        self.ao_concluir.append(&mut outra.ao_concluir);
    }

    /// Esvazia a transação sem aplicar, como o `clear` do `SurfaceControl.Transaction`.
    pub fn limpar(&mut self) {
        self.operacoes.clear();
        self.ao_concluir.clear();
    }

    /// Confere e aplica as operações, todas ou nenhuma, e chama os retornos de conclusão com o
    /// instante da aplicação; a transação fica vazia, aceita ou recusada. Sem SurfaceFlinger, o
    /// que a transação muda vale na hora: aplicada é concluída.
    pub fn aplicar(&mut self) -> Result<(), Recusa> {
        let operacoes = std::mem::take(&mut self.operacoes);
        let ao_concluir = std::mem::take(&mut self.ao_concluir);
        for operacao in &operacoes {
            operacao.conferir()?;
        }
        for operacao in &operacoes {
            operacao.aplicar();
        }
        let instante = crate::quadros::agora_ns();
        for f in ao_concluir {
            f(instante);
        }
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::exportacoes_da_composicao::{host_transacao_criar, host_transacao_destruir};
    use std::sync::Mutex;

    /// Os testes desta pasta contam as transações vivas do processo: um de cada vez.
    static EM_SERIE: Mutex<()> = Mutex::new(());

    fn camada() -> Arc<Camada> {
        Camada::nova("janela", 720, 1280, CRIACAO_BLAST | CRIACAO_OPACA, false).unwrap()
    }

    fn flags(camada: &Arc<Camada>, flags: u32, mascara: u32) -> Operacao {
        Operacao {
            camada: Arc::clone(camada),
            pedido: Pedido::Flags { flags, mascara },
        }
    }

    #[test]
    fn criar_e_liberar_pela_interface_em_c_sem_vazamento() {
        let _vez = EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let antes = transacoes_vivas();
        let criadas: Vec<_> = (0..3).map(|_| host_transacao_criar()).collect();
        assert_eq!(transacoes_vivas(), antes + 3);
        for t in criadas {
            // SAFETY: cada uma veio de host_transacao_criar e é destruída uma vez.
            unsafe { host_transacao_destruir(t) };
        }
        assert_eq!(transacoes_vivas(), antes);
    }

    #[test]
    fn camada_de_janela_nasce_com_a_opacidade_da_criacao() {
        let opaca = camada();
        assert_eq!(
            (opaca.nome(), opaca.largura(), opaca.altura()),
            ("janela", 720, 1280)
        );
        assert_eq!(opaca.estado().flags, FLAG_OPACA);
        let comum = Camada::nova("outra", 1, 1, CRIACAO_BLAST, false).unwrap();
        assert_eq!(comum.estado().flags, 0);
        comum.definir_dica_de_transformacao(4);
        assert_eq!(comum.estado().dica_de_transformacao, 4);
    }

    #[test]
    fn camada_de_efeito_ou_sem_blast_e_recusada_com_o_nome() {
        for com_pai in [false, true] {
            assert!(Camada::nova("efeito", 1, 1, 0x0002_0000, com_pai).is_err());
            assert!(Camada::nova("sem buffer", 1, 1, 0, com_pai).is_err());
        }
        assert!(Camada::nova("contêiner", 0, 0, CRIACAO_CONTEINER, false).is_err());
        assert!(
            Camada::nova("janela", 1, 1, CRIACAO_BLAST | CRIACAO_ESCONDIDA, false)
                .unwrap_err()
                .0
                .contains("\"janela\"")
        );
    }

    #[test]
    fn camada_presa_existe_e_se_solta_mas_nao_vai_para_a_tela() {
        let _vez = EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let lupa = Camada::nova("lupa", 0, 0, CRIACAO_CONTEINER | CRIACAO_ESCONDIDA, true).unwrap();
        let mut transacao = Transacao::nova();
        // `show`: tira a flag HIDDEN.
        transacao.pedir(flags(&lupa, 0, 0x01));
        assert!(transacao.aplicar().unwrap_err().0.contains("\"lupa\""));
        let soltar = |camada: &Arc<Camada>, algum| Operacao {
            camada: Arc::clone(camada),
            pedido: Pedido::Pai { algum },
        };
        transacao.pedir(soltar(&lupa, false));
        assert_eq!(transacao.aplicar(), Ok(()));
        transacao.pedir(soltar(&lupa, true));
        assert!(transacao.aplicar().is_err());
        transacao.pedir(soltar(&camada(), false));
        assert!(transacao.aplicar().unwrap_err().0.contains("\"janela\""));
    }

    #[test]
    fn transacao_vazia_e_aplicada() {
        let _vez = EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let mut transacao = Transacao::nova();
        assert_eq!(transacao.aplicar(), Ok(()));
        assert!(transacao.operacoes().is_empty());
    }

    #[test]
    fn juntar_move_e_esvazia_a_origem_e_limpar_esvazia() {
        let _vez = EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let c = camada();
        let mut destino = Transacao::nova();
        destino.pedir(flags(&c, FLAG_OPACA, FLAG_OPACA));
        let mut origem = Transacao::nova();
        origem.pedir(flags(
            &c,
            FLAG_RECUPERAVEL_DE_ACUMULO,
            FLAG_RECUPERAVEL_DE_ACUMULO,
        ));
        destino.juntar(&mut origem);
        assert!(origem.operacoes().is_empty());
        assert_eq!(destino.operacoes().len(), 2);
        destino.limpar();
        assert!(destino.operacoes().is_empty());
        assert_eq!(c.estado().flags, FLAG_OPACA, "limpar não aplica");
    }

    #[test]
    fn flags_atendidas_sao_aplicadas_pela_mascara() {
        let _vez = EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let c = camada();
        let mut transacao = Transacao::nova();
        transacao.pedir(flags(
            &c,
            FLAG_RECUPERAVEL_DE_ACUMULO,
            FLAG_RECUPERAVEL_DE_ACUMULO,
        ));
        transacao.pedir(flags(&c, FLAG_OPACA, FLAG_OPACA));
        assert_eq!(transacao.aplicar(), Ok(()));
        assert_eq!(c.estado().flags, FLAG_OPACA | FLAG_RECUPERAVEL_DE_ACUMULO);
        assert!(transacao.operacoes().is_empty());
    }

    #[test]
    fn brilho_estendido_so_na_razao_sdr() {
        let _vez = EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let c = camada();
        let brilho = |atual, desejado| Operacao {
            camada: Arc::clone(&c),
            pedido: Pedido::BrilhoEstendido { atual, desejado },
        };
        let mut transacao = Transacao::nova();
        transacao.pedir(brilho(1.0, 1.0));
        assert_eq!(transacao.aplicar(), Ok(()));
        transacao.pedir(brilho(1.0, 2.0));
        assert_eq!(
            transacao.aplicar().unwrap_err().to_string(),
            "setExtendedRangeBrightness 1/2 na camada \"janela\": a janela do Runtime é SDR (razão 1)"
        );
    }

    #[test]
    fn retornos_de_conclusao_so_na_aplicacao_aceita() {
        let _vez = EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let chamados = Arc::new(Mutex::new(Vec::new()));
        let anotar = |nome: &'static str| -> AoConcluir {
            let chamados = Arc::clone(&chamados);
            Box::new(move |instante| chamados.lock().unwrap().push((nome, instante)))
        };
        let antes = crate::quadros::agora_ns();
        let mut origem = Transacao::nova();
        origem.ao_concluir(anotar("juntado"));
        let mut transacao = Transacao::nova();
        transacao.ao_concluir(anotar("próprio"));
        transacao.juntar(&mut origem);
        origem.aplicar().unwrap();
        assert!(
            chamados.lock().unwrap().is_empty(),
            "juntar move os retornos"
        );
        transacao.aplicar().unwrap();
        let vistos = chamados.lock().unwrap().clone();
        assert_eq!(
            vistos.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            ["próprio", "juntado"]
        );
        assert!(vistos.iter().all(|(_, instante)| *instante >= antes));
        transacao.aplicar().unwrap();
        assert_eq!(chamados.lock().unwrap().len(), 2, "uma vez só");

        let c = Camada::nova("janela", 1, 1, CRIACAO_BLAST, false).unwrap();
        let mut recusada = Transacao::nova();
        recusada.ao_concluir(anotar("recusada"));
        recusada.pedir(flags(&c, 0x80, 0x80));
        assert!(recusada.aplicar().is_err());
        let mut limpa = Transacao::nova();
        limpa.ao_concluir(anotar("limpa"));
        limpa.limpar();
        limpa.aplicar().unwrap();
        assert_eq!(
            chamados.lock().unwrap().len(),
            2,
            "recusada e limpa não chamam"
        );
    }

    #[test]
    fn o_recorte_so_e_recusado_quando_a_transacao_e_aplicada() {
        let _vez = EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let limites = Camada::nova("limites", 0, 0, CRIACAO_CONTEINER, true).unwrap();
        let recorte = || Operacao {
            camada: Arc::clone(&limites),
            pedido: Pedido::Recorte,
        };
        let mut transacao = Transacao::nova();
        transacao.pedir(recorte());
        assert!(transacao.aplicar().unwrap_err().0.contains("\"limites\""));
        transacao.pedir(recorte());
        transacao.limpar();
        transacao.aplicar().unwrap();
    }

    #[test]
    fn pedido_nao_atendido_recusa_a_transacao_inteira_com_o_nome() {
        let _vez = EM_SERIE.lock().unwrap_or_else(|e| e.into_inner());
        let c = Camada::nova("janela", 1, 1, CRIACAO_BLAST, false).unwrap();
        let mut transacao = Transacao::nova();
        transacao.pedir(flags(
            &c,
            FLAG_RECUPERAVEL_DE_ACUMULO,
            FLAG_RECUPERAVEL_DE_ACUMULO,
        ));
        transacao.pedir(flags(&c, 0x80, 0x80));
        assert_eq!(
            transacao.aplicar().unwrap_err().to_string(),
            "setFlags com a máscara 0x80 na camada \"janela\": o Runtime atende só as flags 0x2002"
        );
        assert_eq!(c.estado().flags, 0, "nada aplicado");
        assert!(
            transacao.operacoes().is_empty(),
            "aplicar esvazia, aceita ou recusada"
        );
        transacao.pedir(flags(&c, FLAG_OPACA, FLAG_OPACA));
        transacao.aplicar().unwrap();
        assert_eq!(c.estado().flags, FLAG_OPACA);
        transacao.pedir(flags(&c, 0, FLAG_OPACA));
        transacao.aplicar().unwrap();
        assert_eq!(c.estado().flags, 0, "translúcida");
    }
}
