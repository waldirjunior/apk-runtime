// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Quando um endereço do app pode ir ao navegador, só com o que o macOS conta do usuário. Os instantes
//! são do relógio que para com o Mac dormindo, em nanossegundos.

use std::time::Duration;

use super::Recusa;

/// Até quanto tempo depois de uma ação do usuário o app pode abrir o navegador.
pub const PRAZO_DA_ACAO: Duration = Duration::from_secs(2);

/// O app está em primeiro plano, e a última ação do usuário foi nele, há menos de `PRAZO_DA_ACAO`, e
/// ainda não abriu nada. Uma ação no app é um clique que caiu numa janela dele, e não o do Dock que o
/// trouxe para a frente, ou uma tecla apertada depois de ele já estar na frente.
#[derive(Debug, Default)]
pub struct Regra {
    na_frente_desde: Option<i64>,
    clique: Option<i64>,
    aberto_em: Option<i64>,
}

impl Regra {
    /// Quem está em primeiro plano mudou, ou foi conferido: é o app ou é outro.
    pub fn na_frente(&mut self, o_app: bool, agora_ns: i64) {
        if o_app {
            self.na_frente_desde.get_or_insert(agora_ns);
        } else {
            self.na_frente_desde = None;
            self.clique = None;
        }
    }

    /// O usuário clicou numa janela do app.
    pub fn clicou_no_app(&mut self, quando_ns: i64) {
        self.clique = Some(quando_ns);
    }

    /// Se um endereço pode abrir agora; se pode, a ação do usuário está gasta. `tecla_ns` é quando o
    /// usuário apertou a última tecla, em qualquer app.
    pub fn abrir(&mut self, tecla_ns: i64, agora_ns: i64) -> Result<(), Recusa> {
        let desde = self.na_frente_desde.ok_or(Recusa::ForaDaFrente)?;
        let tecla = Some(tecla_ns).filter(|t| *t > desde);
        let recente = |acao: &i64| {
            i128::from(agora_ns - acao) < PRAZO_DA_ACAO.as_nanos() as i128
                && self.aberto_em.is_none_or(|aberto| *acao > aberto)
        };
        self.clique
            .max(tecla)
            .filter(recente)
            .ok_or(Recusa::SemAcaoDoUsuario)?;
        self.aberto_em = Some(agora_ns);
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const MS: i64 = 1_000_000;
    const NUNCA: i64 = i64::MIN / 2;

    fn na_frente_desde(ms: i64) -> Regra {
        let mut regra = Regra::default();
        regra.na_frente(true, ms * MS);
        regra
    }

    #[test]
    fn clique_no_app_abre_um_endereco_so_e_no_prazo() {
        let mut regra = na_frente_desde(0);
        assert_eq!(regra.abrir(NUNCA, 10 * MS), Err(Recusa::SemAcaoDoUsuario));
        regra.clicou_no_app(1000 * MS);
        assert_eq!(regra.abrir(NUNCA, 2999 * MS), Ok(()));
        assert_eq!(regra.abrir(NUNCA, 2999 * MS), Err(Recusa::SemAcaoDoUsuario));
        regra.clicou_no_app(4000 * MS);
        assert_eq!(regra.abrir(NUNCA, 6000 * MS), Err(Recusa::SemAcaoDoUsuario));
    }

    #[test]
    fn o_clique_no_dock_e_a_tecla_que_trouxeram_o_app_nao_contam() {
        // O clique no Dock não cai em janela do app: a regra só fica sabendo de quem veio para a frente.
        let mut regra = na_frente_desde(1000);
        assert_eq!(regra.abrir(NUNCA, 1100 * MS), Err(Recusa::SemAcaoDoUsuario));
        // O Comando+Tab.
        assert_eq!(
            regra.abrir(900 * MS, 1100 * MS),
            Err(Recusa::SemAcaoDoUsuario)
        );
        assert_eq!(regra.abrir(1200 * MS, 1300 * MS), Ok(()));
        assert_eq!(
            regra.abrir(1200 * MS, 1400 * MS),
            Err(Recusa::SemAcaoDoUsuario)
        );
        assert_eq!(regra.abrir(1500 * MS, 1600 * MS), Ok(()));
    }

    #[test]
    fn o_clique_que_ativa_o_app_pela_janela_dele_conta() {
        let mut regra = Regra::default();
        regra.clicou_no_app(1000 * MS);
        assert_eq!(regra.abrir(NUNCA, 1001 * MS), Err(Recusa::ForaDaFrente));
        regra.na_frente(true, 1010 * MS);
        assert_eq!(regra.abrir(NUNCA, 1100 * MS), Ok(()));
    }

    #[test]
    fn sair_da_frente_perde_o_que_o_usuario_tinha_feito() {
        let mut regra = na_frente_desde(0);
        regra.clicou_no_app(1000 * MS);
        regra.na_frente(false, 1100 * MS);
        assert_eq!(regra.abrir(1200 * MS, 1300 * MS), Err(Recusa::ForaDaFrente));
        regra.na_frente(true, 1400 * MS);
        assert_eq!(
            regra.abrir(1200 * MS, 1500 * MS),
            Err(Recusa::SemAcaoDoUsuario)
        );
    }

    #[test]
    fn conferir_de_novo_quem_esta_na_frente_nao_recomeca_a_conta() {
        let mut regra = na_frente_desde(0);
        regra.na_frente(true, 1000 * MS);
        assert_eq!(regra.abrir(900 * MS, 1000 * MS), Ok(()));
    }
}
