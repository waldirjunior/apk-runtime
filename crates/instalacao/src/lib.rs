// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O formato de uma Instalação: a pasta de um app no Runtime, que o Instalador cria e a fachada de
//! sistema mostra ao app. O registro dela, `instalacao.json`, diz o pacote e o uid do app, que a
//! fachada usa, e o que o Instalador mostra e confere.
#![forbid(unsafe_code)]

pub mod de_fora;
pub mod json;
pub mod runtime;
pub mod uso;

use json::Valor;

/// O registro da Instalação.
pub const REGISTRO: &str = "instalacao.json";
/// O APK em uso (`/data/app/<pacote>/base.apk`).
pub const APK: &str = "base.apk";
/// O APK que estava em uso antes da última troca, para voltar a ele.
pub const APK_ANTERIOR: &str = "anterior.apk";
/// Os dados do app (`/data/user/0/<pacote>`).
pub const PASTA_DE_DADOS: &str = "dados";
/// Os dados de aparelho do app (`/data/user_de/0/<pacote>`).
pub const PASTA_DE_DADOS_DE_APARELHO: &str = "dados-de-aparelho";
/// O cofre de chaves do app (`/data/misc/keystore`), sem nenhum segredo (ADR 0030).
pub const PASTA_DO_COFRE: &str = "cofre";
/// As chaves do cofre, na pasta dele. O arquivo nasce com a primeira chave do app.
pub const CHAVES_DO_COFRE: &str = "chaves.json";
/// As bibliotecas nativas extraídas do APK (`/data/app/<pacote>/lib/arm64`).
pub const PASTA_DE_BIBLIOTECAS: &str = "lib/arm64";
/// O arquivo vazio que o processo do app mantém travado enquanto roda.
pub const TRAVA: &str = "em-uso";
/// O arquivo vazio que o processo do app trava, sem soltar o de cima, quando começa a fechar.
pub const TRAVA_DO_FECHAMENTO: &str = "fechando";

/// A faixa de uid de aplicativo do Android (`Process.FIRST_APPLICATION_UID` a
/// `LAST_APPLICATION_UID`).
pub const UIDS_DE_APLICATIVO: std::ops::RangeInclusive<u32> = 10000..=19999;

/// O campo `formato` do registro que o Instalador escreve.
const FORMATO: &str = "apk-runtime 1";

/// O maior nome de pacote que o Android aceita.
const TAMANHO_DO_PACOTE: usize = 223;

/// O nome do pacote pela regra do Android (`FrameworkParsingPackageUtils.validateName`): partes que
/// começam com letra ASCII e seguem com letras, dígitos e `_`, separadas por ponto, ao menos duas.
pub fn conferir_pacote(nome: &str) -> Result<(), String> {
    let parte_valida = |parte: &str| {
        parte.starts_with(|c: char| c.is_ascii_alphabetic())
            && parte.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    if nome.len() > TAMANHO_DO_PACOTE {
        return Err(format!(
            "nome de pacote com mais de {TAMANHO_DO_PACOTE} letras"
        ));
    }
    if !nome.contains('.') || !nome.split('.').all(parte_valida) {
        return Err(format!("nome de pacote inválido: {nome:?}"));
    }
    Ok(())
}

/// O identificador do Lançador de um app, um por pacote (ADR 0027). O macOS não aceita `_` nele, e o
/// Android não aceita `-` no nome do pacote: a troca de um pelo outro não junta dois pacotes.
pub fn identificador_do_lancador(pacote: &str) -> String {
    format!("apkruntime.app.{}", pacote.replace('_', "-"))
}

/// O app da Instalação, como a fachada o vê.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub pacote: String,
    pub uid: u32,
}

fn campo<'a>(campos: &'a [(String, Valor)], nome: &str) -> Option<&'a Valor> {
    campos.iter().find(|(k, _)| k == nome).map(|(_, v)| v)
}

fn texto(campos: &[(String, Valor)], nome: &str) -> Option<String> {
    match campo(campos, nome) {
        Some(Valor::Texto(t)) => Some(t.clone()),
        _ => None,
    }
}

impl App {
    /// O pacote e o uid do registro; os demais campos são do Instalador.
    pub fn ler(registro: &str) -> Result<App, String> {
        App::dos_campos(&json::objeto(registro)?)
    }

    fn dos_campos(campos: &[(String, Valor)]) -> Result<App, String> {
        let pacote = texto(campos, "pacote").ok_or("sem pacote")?;
        conferir_pacote(&pacote)?;
        let uid = match campo(campos, "uid") {
            Some(Valor::Inteiro(n)) => u32::try_from(*n)
                .ok()
                .filter(|u| UIDS_DE_APLICATIVO.contains(u)),
            _ => None,
        }
        .ok_or("uid ausente ou fora da faixa de aplicativo (10000 a 19999)")?;
        Ok(App { pacote, uid })
    }
}

/// O registro inteiro, que só o Instalador escreve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registro {
    pub app: App,
    pub rotulo: String,
    pub nome_da_versao: String,
    pub codigo_da_versao: i64,
    /// A impressão digital de quem assinou o APK: SHA-256 do certificado, em hexadecimal.
    pub assinatura: String,
    /// Quando o app foi instalado, em segundos desde 1970.
    pub instalado_em: i64,
    /// Onde está o Lançador do app, se ele tem um.
    pub lancador: Option<String>,
}

impl Registro {
    /// Lê um registro escrito pelo Instalador; qualquer outro é erro.
    pub fn ler(registro: &str) -> Result<Registro, String> {
        let campos = json::objeto(registro)?;
        if texto(&campos, "formato").as_deref() != Some(FORMATO) {
            return Err("não é uma Instalação criada pelo Instalador".into());
        }
        let inteiro = |nome: &str| match campo(&campos, nome) {
            Some(Valor::Inteiro(n)) => Ok(*n),
            _ => Err(format!("sem {nome}")),
        };
        Ok(Registro {
            app: App::dos_campos(&campos)?,
            rotulo: texto(&campos, "rotulo").ok_or("sem rotulo")?,
            nome_da_versao: texto(&campos, "versao").ok_or("sem versao")?,
            codigo_da_versao: inteiro("codigo_da_versao")?,
            assinatura: texto(&campos, "assinatura").ok_or("sem assinatura")?,
            instalado_em: inteiro("instalado_em")?,
            lancador: texto(&campos, "lancador"),
        })
    }

    pub fn escrever(&self) -> String {
        let lancador = self
            .lancador
            .as_ref()
            .map(|l| format!(",\n  \"lancador\": {}", json::texto(l)))
            .unwrap_or_default();
        format!(
            "{{\n  \"formato\": {},\n  \"pacote\": {},\n  \"uid\": {},\n  \"rotulo\": {},\n  \
             \"versao\": {},\n  \"codigo_da_versao\": {},\n  \"assinatura\": {},\n  \
             \"instalado_em\": {}{lancador}\n}}\n",
            json::texto(FORMATO),
            json::texto(&self.app.pacote),
            self.app.uid,
            json::texto(&self.rotulo),
            json::texto(&self.nome_da_versao),
            self.codigo_da_versao,
            json::texto(&self.assinatura),
            self.instalado_em
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn registro() -> Registro {
        Registro {
            app: App {
                pacote: "br.com.exemplo_1".to_owned(),
                uid: 10001,
            },
            rotulo: "Um \"app\" com\nação \\ 😀".to_owned(),
            nome_da_versao: "1.0".to_owned(),
            codigo_da_versao: 1 << 40,
            assinatura: "ab".repeat(32),
            instalado_em: 1_700_000_000,
            lancador: None,
        }
    }

    #[test]
    fn o_registro_escrito_e_lido_de_volta() {
        let com_lancador = Registro {
            lancador: Some("/Applications/Um \"app\".app".to_owned()),
            ..registro()
        };
        assert_eq!(Registro::ler(&com_lancador.escrever()), Ok(com_lancador));
        let texto = registro().escrever();
        assert_eq!(Registro::ler(&texto), Ok(registro()));
        assert_eq!(App::ler(&texto), Ok(registro().app));
    }

    #[test]
    fn registro_que_nao_e_do_instalador_e_recusado() {
        let outro = r#"{"pacote": "br.com.exemplo", "uid": 10000}"#;
        assert!(
            App::ler(outro).is_ok(),
            "a fachada só pede o pacote e o uid"
        );
        assert_eq!(
            Registro::ler(outro),
            Err("não é uma Instalação criada pelo Instalador".to_owned())
        );
        assert!(Registro::ler("[]").is_err());
        assert!(Registro::ler("").is_err());
    }

    #[test]
    fn nome_de_pacote_pela_regra_do_android() {
        for valido in ["a.b", "br.com.Exemplo_1.x9", "apkruntime.hello"] {
            assert_eq!(conferir_pacote(valido), Ok(()), "{valido}");
        }
        for invalido in [
            "", ".", "..", "a", "a.", ".a", "a..b", "a.1b", "a._b", "a.b-c", "a.b/c", "../a.b",
            "a.b\0", "a.ç", "a. b", "/a.b", "a.b/..",
        ] {
            assert!(conferir_pacote(invalido).is_err(), "{invalido:?}");
        }
        let longo = format!("a.{}", "b".repeat(222));
        assert!(conferir_pacote(&longo).is_err());
        assert!(conferir_pacote(&longo[..223]).is_ok());
    }

    #[test]
    fn identificador_unico_por_pacote() {
        let identificador = identificador_do_lancador;
        assert_eq!(identificador("dev.orca.app"), "apkruntime.app.dev.orca.app");
        assert_eq!(identificador("a.b_c"), "apkruntime.app.a.b-c");
        assert_ne!(identificador("a.b_c"), identificador("a.bc"));
    }

    #[test]
    fn o_app_do_registro_ou_o_motivo_da_recusa() {
        assert_eq!(
            App::ler(r#"{"pacote": "a.b_c", "uid": 19999, "assinatura": "\u00e9\"x\\"}"#),
            Ok(App {
                pacote: "a.b_c".into(),
                uid: 19999
            })
        );
        for (texto, erro) in [
            (r#"{"uid": 10000}"#, "sem pacote"),
            (
                r#"{"pacote": "../x", "uid": 10000}"#,
                "nome de pacote inválido",
            ),
            (r#"{"pacote": "a.b", "uid": 2000}"#, "fora da faixa"),
            (r#"{"pacote": "a.b", "uid": 10000"#, "esperado"),
            (r#"{"pacote": "a.b", "uid": 10000} x"#, "texto depois"),
        ] {
            let recusa = App::ler(texto).unwrap_err();
            assert!(recusa.contains(erro), "{texto}: {recusa}");
        }
    }

    #[test]
    fn uid_fora_da_faixa_de_aplicativo_e_recusado() {
        for uid in ["0", "9999", "20000", "-1", "\"10000\""] {
            let texto = format!(r#"{{"pacote": "a.b", "uid": {uid}}}"#);
            assert!(App::ler(&texto).is_err(), "{uid}");
        }
    }
}
