// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que o Instalador precisa saber de um APK, lido do arquivo sem iniciar a VM: o pacote, o rótulo,
//! a versão e quem assinou, com a assinatura conferida contra o conteúdo.

use instalacao::conferir_pacote;

use crate::assinatura::{self, Impressao};
use crate::leitura::Resultado;
use crate::recursos::{Atributo, Valor, ler_xml, texto_do_recurso};
use crate::zip::Zip;

/// Ids dos atributos do Android no manifesto.
const LABEL: u32 = 0x0101_0001;
const VERSION_CODE: u32 = 0x0101_021b;
const VERSION_NAME: u32 = 0x0101_021c;
const VERSION_CODE_MAJOR: u32 = 0x0101_0576;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Apk {
    pub pacote: String,
    pub rotulo: String,
    pub nome_da_versao: String,
    pub codigo_da_versao: i64,
    pub assinatura: Impressao,
}

impl Apk {
    /// Lê o APK; erro se ele não é um APK, se a assinatura falta ou não confere, ou se o nome do
    /// pacote não vale.
    pub fn ler(dados: &[u8]) -> Resultado<Apk> {
        let zip = Zip::ler(dados)?;
        let manifesto = zip
            .conteudo("AndroidManifest.xml")?
            .ok_or("sem AndroidManifest.xml")?;
        let elementos = ler_xml(&manifesto).map_err(|e| format!("AndroidManifest.xml: {e}"))?;
        let atributos = |caminho: &[&str]| {
            elementos
                .iter()
                .find(|e| e.caminho == caminho)
                .map(|e| e.atributos.as_slice())
                .ok_or_else(|| format!("manifesto sem {}", caminho.join("/")))
        };
        let raiz = atributos(&["manifest"])?;
        let aplicacao = atributos(&["manifest", "application"])?;
        let pacote = match raiz.iter().find(|a| a.id == 0 && a.nome == "package") {
            Some(Atributo {
                valor: Some(Valor::Texto(p)),
                ..
            }) => p.clone(),
            _ => return Err("manifesto sem o nome do pacote".into()),
        };
        conferir_pacote(&pacote)?;
        let assinatura = assinatura::conferir(dados, &zip)?;
        let tabela = zip.conteudo("resources.arsc")?;
        let texto = |atributos: &[Atributo], id: u32| -> Resultado<Option<String>> {
            match atributos
                .iter()
                .find(|a| a.id == id)
                .and_then(|a| a.valor.as_ref())
            {
                Some(Valor::Texto(t)) => Ok(Some(t.clone())),
                Some(Valor::Referencia(r)) => match &tabela {
                    Some(tabela) => texto_do_recurso(tabela, *r),
                    None => Ok(None),
                },
                _ => Ok(None),
            }
        };
        let inteiro = |id: u32| match raiz.iter().find(|a| a.id == id).map(|a| &a.valor) {
            Some(Some(Valor::Inteiro(n))) => i64::from(*n),
            _ => 0,
        };
        Ok(Apk {
            rotulo: texto(aplicacao, LABEL)?.unwrap_or_else(|| pacote.clone()),
            nome_da_versao: texto(raiz, VERSION_NAME)?.unwrap_or_default(),
            codigo_da_versao: inteiro(VERSION_CODE_MAJOR) << 32 | inteiro(VERSION_CODE),
            pacote,
            assinatura,
        })
    }
}

#[cfg(test)]
pub mod testes {
    use super::*;
    use crate::assinatura::testes::{Chave, V2, assinar};
    use crate::recursos::testes::{Dado, No, tabela, xml};
    use crate::zip::testes::zip;

    fn manifesto(pacote: &str, versao: u32) -> Vec<u8> {
        xml(&No(
            "manifest",
            &[
                (0, "package", Dado::Texto(pacote)),
                (VERSION_CODE, "versionCode", Dado::Inteiro(versao)),
                (VERSION_CODE_MAJOR, "versionCodeMajor", Dado::Inteiro(1)),
                (VERSION_NAME, "versionName", Dado::Texto("1.7")),
            ],
            &[No(
                "application",
                &[(LABEL, "label", Dado::Referencia(0x7f01_0000))],
                &[],
            )],
        ))
    }

    fn assinado(entradas: &[(&str, &[u8])], chave: &Chave) -> Vec<u8> {
        assinar(&zip(entradas), &[(V2, &[chave])])
    }

    /// Um APK de teste com o pacote, o código da versão e a chave dados.
    pub fn apk_de(pacote: &str, versao: u32, chave: &Chave) -> Vec<u8> {
        apk_com_rotulo(pacote, versao, chave, "Olá")
    }

    pub fn apk_com_rotulo(pacote: &str, versao: u32, chave: &Chave, rotulo: &str) -> Vec<u8> {
        apk_completo(pacote, versao, chave, rotulo, &[])
    }

    /// Um APK de teste com mais entradas.
    pub fn apk_com(pacote: &str, versao: u32, mais: &[(&str, &[u8])]) -> Vec<u8> {
        apk_completo(pacote, versao, &Chave(1), "Olá", mais)
    }

    fn apk_completo(
        pacote: &str,
        versao: u32,
        chave: &Chave,
        rotulo: &str,
        mais: &[(&str, &[u8])],
    ) -> Vec<u8> {
        let recursos = tabela(&[("", &[Some(Dado::Texto(rotulo))])]);
        let manifesto = manifesto(pacote, versao);
        let mut entradas: Vec<(&str, &[u8])> = vec![
            ("AndroidManifest.xml+", &manifesto),
            ("resources.arsc", &recursos),
        ];
        entradas.extend(mais);
        assinado(&entradas, chave)
    }

    pub fn apk(pacote: &str) -> Vec<u8> {
        apk_de(pacote, 7, &Chave(1))
    }

    #[test]
    fn pacote_rotulo_e_versao() {
        assert_eq!(
            Apk::ler(&apk("br.com.exemplo")),
            Ok(Apk {
                pacote: "br.com.exemplo".into(),
                rotulo: "Olá".into(),
                nome_da_versao: "1.7".into(),
                codigo_da_versao: (1 << 32) + 7,
                assinatura: Chave(1).impressao(),
            })
        );
    }

    #[test]
    fn sem_rotulo_vale_o_pacote_e_apk_invalido_da_o_motivo() {
        let sem_rotulo = xml(&No(
            "manifest",
            &[(0, "package", Dado::Texto("a.b"))],
            &[No("application", &[], &[])],
        ));
        let lido = Apk::ler(&assinado(
            &[("AndroidManifest.xml", &sem_rotulo)],
            &Chave(1),
        ));
        assert_eq!(lido.unwrap().rotulo, "a.b");
        for (dados, motivo) in [
            (b"nada".to_vec(), "não é um arquivo ZIP"),
            (zip(&[("a", b"")]), "sem AndroidManifest.xml"),
            (
                zip(&[("AndroidManifest.xml", b"<manifest/>")]),
                "AndroidManifest.xml: ",
            ),
            (apk("../../fora.daqui"), "nome de pacote inválido"),
            (apk("semponto"), "nome de pacote inválido"),
            (
                zip(&[("AndroidManifest.xml", &manifesto("a.b", 1))]),
                "APK sem assinatura",
            ),
        ] {
            let erro = Apk::ler(&dados).unwrap_err();
            assert!(erro.contains(motivo), "{erro}");
        }
    }
}
