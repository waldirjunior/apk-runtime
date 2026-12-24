// SPDX-License-Identifier: Apache-2.0
// Adapted from the Android Open Source Project (frameworks/native)
// and modified by the APK Runtime project; see NOTICE.

//! O registro de depuração do processo, atrás de `com.android.internal.os.DebugStore` (Degrau B,
//! B.5): os últimos eventos do framework (início e fim de operações do ciclo de vida, eventos
//! pontuais), guardados para o diagnóstico de travamento, com a mesma capacidade, os mesmos
//! identificadores e o mesmo texto do `debugstore` do AOSP (`frameworks/native/libs/debugstore`).

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// Eventos guardados; o mais antigo sai quando chega um novo.
pub const CAPACIDADE: usize = 32;
/// Identificador dos eventos pontuais, que não têm fim.
pub const SEM_FIM: u64 = 0;
const VERSAO_DO_TEXTO: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tipo {
    Inicio,
    Fim,
    Ponto,
}

#[derive(Debug)]
struct Evento {
    id: u64,
    nome: Option<String>,
    instante_ms: i64,
    tipo: Tipo,
    dados: Vec<(String, String)>,
}

pub struct RegistroDeDepuracao {
    proximo_id: AtomicU64,
    eventos: Mutex<VecDeque<Evento>>,
}

impl Default for RegistroDeDepuracao {
    fn default() -> Self {
        Self {
            proximo_id: AtomicU64::new(1),
            eventos: Mutex::new(VecDeque::with_capacity(CAPACIDADE)),
        }
    }
}

impl RegistroDeDepuracao {
    /// O registro do processo.
    pub fn do_processo() -> &'static Self {
        static REGISTRO: OnceLock<RegistroDeDepuracao> = OnceLock::new();
        REGISTRO.get_or_init(Self::default)
    }

    /// Começa uma operação e devolve o identificador que a encerra.
    pub fn iniciar(&self, nome: String, dados: Vec<(String, String)>, instante_ms: i64) -> u64 {
        let id = loop {
            let id = self.proximo_id.fetch_add(1, Ordering::Relaxed);
            if id != SEM_FIM {
                break id;
            }
        };
        self.guardar(Evento {
            id,
            nome: Some(nome),
            instante_ms,
            tipo: Tipo::Inicio,
            dados,
        });
        id
    }

    /// Encerra a operação do identificador; o de evento pontual não tem fim e é ignorado.
    pub fn encerrar(&self, id: u64, dados: Vec<(String, String)>, instante_ms: i64) {
        if id != SEM_FIM {
            self.guardar(Evento {
                id,
                nome: None,
                instante_ms,
                tipo: Tipo::Fim,
                dados,
            });
        }
    }

    /// Guarda um evento pontual.
    pub fn registrar(&self, nome: String, dados: Vec<(String, String)>, instante_ms: i64) {
        self.guardar(Evento {
            id: SEM_FIM,
            nome: Some(nome),
            instante_ms,
            tipo: Tipo::Ponto,
            dados,
        });
    }

    /// Os eventos guardados, do mais novo ao mais antigo, no texto do `debugstore` do AOSP:
    /// `versão,quantidade,agora::evento||evento;;`.
    pub fn texto(&self, agora_ms: i64) -> String {
        let eventos = self.eventos.lock().unwrap_or_else(|e| e.into_inner());
        let mut texto = format!("{VERSAO_DO_TEXTO},{},{agora_ms}::", eventos.len());
        for (i, evento) in eventos.iter().rev().enumerate() {
            if i > 0 {
                texto.push_str("||");
            }
            let tipo = match evento.tipo {
                Tipo::Inicio => 'S',
                Tipo::Fim => 'E',
                Tipo::Ponto => 'P',
            };
            let _ = write!(texto, "ID:{},C:{tipo},T:{}", evento.id, evento.instante_ms);
            if let Some(nome) = &evento.nome {
                let _ = write!(texto, ",N:{nome}");
            }
            if !evento.dados.is_empty() {
                let dados: Vec<String> = evento
                    .dados
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect();
                let _ = write!(texto, ",D:{}", dados.join(";"));
            }
        }
        texto.push_str(";;");
        texto
    }

    fn guardar(&self, evento: Evento) {
        let mut eventos = self.eventos.lock().unwrap_or_else(|e| e.into_inner());
        if eventos.len() == CAPACIDADE {
            eventos.pop_front();
        }
        eventos.push_back(evento);
    }
}

/// Os pares chave e valor de uma lista plana `[chave, valor, chave, valor...]`, como o framework os
/// passa; um último elemento sem par fica de fora, como no AOSP.
pub fn pares(lista: Vec<String>) -> Vec<(String, String)> {
    let mut pares = Vec::with_capacity(lista.len() / 2);
    let mut itens = lista.into_iter();
    while let (Some(chave), Some(valor)) = (itens.next(), itens.next()) {
        pares.push((chave, valor));
    }
    pares
}

#[cfg(test)]
mod testes {
    use super::*;

    fn dados(itens: &[&str]) -> Vec<(String, String)> {
        pares(itens.iter().map(|s| (*s).to_owned()).collect())
    }

    #[test]
    fn inicio_e_fim_com_o_mesmo_identificador() {
        let registro = RegistroDeDepuracao::default();
        let id = registro.iniciar("BindApp".into(), dados(&["pkg", "apkruntime.hello"]), 10);
        registro.encerrar(id, vec![], 12);
        assert_eq!(
            registro.texto(20),
            format!(
                "3,2,20::ID:{id},C:E,T:12||ID:{id},C:S,T:10,N:BindApp,D:pkg=apkruntime.hello;;"
            )
        );
    }

    #[test]
    fn identificadores_unicos_e_nunca_o_de_evento_pontual() {
        let registro = RegistroDeDepuracao::default();
        registro.proximo_id.store(u64::MAX, Ordering::Relaxed);
        let ultimo = registro.iniciar("a".into(), vec![], 0);
        let seguinte = registro.iniciar("b".into(), vec![], 0);
        assert_eq!(ultimo, u64::MAX);
        assert_eq!(seguinte, 1);
    }

    #[test]
    fn evento_pontual_e_fim_sem_operacao() {
        let registro = RegistroDeDepuracao::default();
        registro.registrar("Rcv".into(), dados(&["act", "x", "sobra"]), 5);
        registro.encerrar(SEM_FIM, vec![], 6);
        assert_eq!(registro.texto(7), "3,1,7::ID:0,C:P,T:5,N:Rcv,D:act=x;;");
    }

    #[test]
    fn guarda_so_os_ultimos() {
        let registro = RegistroDeDepuracao::default();
        for i in 0..=CAPACIDADE {
            registro.registrar(format!("e{i}"), vec![], i as i64);
        }
        let texto = registro.texto(0);
        assert!(texto.starts_with(&format!(
            "3,{CAPACIDADE},0::ID:0,C:P,T:{CAPACIDADE},N:e{CAPACIDADE}"
        )));
        assert!(!texto.contains("N:e0,") && !texto.contains("N:e0;"));
        assert!(texto.ends_with("N:e1;;"));
    }
}
