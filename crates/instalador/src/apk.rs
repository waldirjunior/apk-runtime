// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que o Instalador precisa saber de um APK, lido do arquivo sem iniciar a VM: o pacote, o rótulo,
//! a versão e quem assinou, com a assinatura conferida contra o conteúdo, e por que ele não abriria.
//!
//! O que impede é o que faz o Android 16 recusar a instalação (`ParsingPackageUtils`,
//! `PackageInstallerSession` e `SharedLibrariesImpl`): parte de um app dividido, Android mais novo,
//! biblioteca obrigatória que o aparelho não tem e código só para outro processador.

use std::collections::BTreeSet;
use std::rc::Rc;

use instalacao::conferir_pacote;

use crate::assinatura::{self, API, Impressao};
use crate::bibliotecas;
use crate::leitura::{Folego, Resultado};
use crate::recursos::{Atributo, Elemento, Tabela, Valor, ler_xml};
use crate::zip::Zip;
use instalacao::de_fora::{MAIOR_NOME, limpo, lista, termo};

/// Ids dos atributos do Android no manifesto.
const LABEL: u32 = 0x0101_0001;
const NAME: u32 = 0x0101_0003;
const VALUE: u32 = 0x0101_0024;
const MIN_SDK_VERSION: u32 = 0x0101_020c;
const VERSION_CODE: u32 = 0x0101_021b;
const VERSION_NAME: u32 = 0x0101_021c;
const TARGET_SDK_VERSION: u32 = 0x0101_0270;
const REQUIRED: u32 = 0x0101_028e;
const VERSION_CODE_MAJOR: u32 = 0x0101_0576;
const IS_SPLIT_REQUIRED: u32 = 0x0101_0591;
const REQUIRED_SPLIT_TYPES: u32 = 0x0101_064e;

/// A versão do Android do Runtime, a que tem a `API` da conferência da assinatura.
const ANDROID: &str = "16";

/// A marca que os apps publicados em partes levavam antes de o Android ter a dele.
const PARTES_OBRIGATORIAS: &str = "com.android.vending.splits.required";

/// As bibliotecas que o Android 16 deixa de lado mesmo quando o manifesto as diz obrigatórias: já estão
/// no framework, são só dos apps do sistema ou, a dos mapas, deixaram de existir
/// (`PackageBackwardCompatibility`).
const SEM_EFEITO: [&str; 5] = [
    "android.hidl.base-V1.0-java",
    "android.hidl.manager-V1.0-java",
    "android.net.ipsec.ike",
    "com.google.android.maps",
    "wear-sdk",
];

/// O que só está no manifesto de um app com código do Google Play Services, e onde.
const DO_GOOGLE: [(&[&str], &[&str]); 3] = [
    (
        &["manifest", "uses-permission"],
        &[
            "com.google.android.c2dm.permission.RECEIVE",
            "com.android.vending.BILLING",
        ],
    ),
    (
        &["manifest", "application", "meta-data"],
        &["com.google.android.gms.version"],
    ),
    (
        &["manifest", "application", "uses-library"],
        &["com.google.android.maps"],
    ),
];

/// A partir de que alvo o Android confere as bibliotecas nativas do aparelho que o app pede.
const API_DAS_NATIVAS: u32 = 31;

/// O maior manifesto e a maior tabela de recursos que se leem, já abertos. Os dos maiores apps ficam na casa
/// de um e de quarenta megabytes.
const MAIOR_MANIFESTO: usize = 8 * 1024 * 1024;
const MAIOR_TABELA: usize = 128 * 1024 * 1024;
/// Quanto texto se lê dos atributos ao todo, em bytes. Cada um passa por aqui poucas vezes, e os do maior
/// manifesto cabem; milhares de elementos que apontam para o mesmo texto enorme, não.
const MAIOR_LEITURA: usize = 8 * MAIOR_MANIFESTO;

const O_APP_INTEIRO: &str =
    "procure com quem publica o app um APK único, às vezes chamado de universal";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Apk {
    pub pacote: String,
    pub rotulo: String,
    pub nome_da_versao: String,
    pub codigo_da_versao: i64,
    pub assinatura: Impressao,
    /// O nome que o certificado diz ter quem assinou. Ninguém o confere. Este, o rótulo e o nome da versão
    /// são de quem fez o APK, já limpos (`de_fora`).
    pub nome_no_certificado: String,
    /// Por que o app não abriria neste Runtime, com o que a pessoa pode fazer. Vazio se nada impede.
    pub impedimentos: Vec<String>,
    /// O que não impede, mas a pessoa precisa saber antes de instalar.
    pub avisos: Vec<String>,
}

impl Apk {
    /// Lê o APK; erro se ele não é um APK inteiro, se a assinatura falta ou não confere, ou se o nome do
    /// pacote não vale.
    pub fn ler(dados: &[u8]) -> Resultado<Apk> {
        let zip = Zip::ler(dados)?;
        let Some(manifesto) = zip.conteudo("AndroidManifest.xml", MAIOR_MANIFESTO)? else {
            return Err(if zip.nomes().any(|n| n.ends_with(".apk")) {
                format!(
                    "é um arquivo com vários APKs dentro (.apks, .xapk ou .apkm), que o APK Runtime não \
                     instala: {O_APP_INTEIRO}"
                )
            } else {
                "sem AndroidManifest.xml".into()
            });
        };
        let elementos = ler_xml(&manifesto).map_err(|e| format!("AndroidManifest.xml: {e}"))?;
        let atributos = |caminho: &[&str]| {
            elementos
                .iter()
                .find(|e| e.esta_em(caminho))
                .map(|e| e.atributos.as_slice())
                .ok_or_else(|| format!("manifesto sem {}", caminho.join("/")))
        };
        let raiz = atributos(&["manifest"])?;
        let parte = raiz.iter().find(|a| a.id == 0 && &*a.nome == "split");
        if let Some(Valor::Texto(parte)) = parte.and_then(|a| a.valor.as_ref())
            && !parte.is_empty()
        {
            return Err(format!(
                "é só uma parte de um app ({}), e não o app: {O_APP_INTEIRO}",
                termo(parte)
            ));
        }
        let aplicacao = atributos(&["manifest", "application"])?;
        let pacote = match raiz.iter().find(|a| a.id == 0 && &*a.nome == "package") {
            Some(Atributo {
                valor: Some(Valor::Texto(p)),
                ..
            }) => p.to_string(),
            _ => return Err("manifesto sem o nome do pacote".into()),
        };
        conferir_pacote(&pacote)?;
        let assinado = assinatura::conferir(dados, &zip)?;
        let tabela = zip.conteudo("resources.arsc", MAIOR_TABELA)?;
        let leitor = Leitor {
            tabela: tabela.as_deref().map(Tabela::ler).transpose()?,
            folego: Folego::novo(MAIOR_LEITURA),
        };
        let versao = |id| leitor.inteiro(raiz, id).map(|n| i64::from(n.unwrap_or(0)));
        Ok(Apk {
            rotulo: leitor
                .texto(aplicacao, LABEL)?
                .map(|rotulo| limpo(&rotulo, MAIOR_NOME))
                .filter(|rotulo| !rotulo.is_empty())
                .unwrap_or_else(|| pacote.clone()),
            nome_da_versao: limpo(
                &leitor.texto(raiz, VERSION_NAME)?.unwrap_or_default(),
                MAIOR_NOME,
            ),
            codigo_da_versao: versao(VERSION_CODE_MAJOR)? << 32 | versao(VERSION_CODE)?,
            pacote,
            assinatura: assinado.impressao,
            nome_no_certificado: limpo(&assinado.nome, MAIOR_NOME),
            impedimentos: leitor.impedimentos(raiz, &elementos, &zip)?,
            avisos: leitor.avisos(&elementos)?,
        })
    }
}

/// Os atributos do manifesto, com o valor dos que apontam para um recurso do app.
struct Leitor<'a> {
    tabela: Option<Tabela<'a>>,
    folego: Folego,
}

impl Leitor<'_> {
    fn valor(&self, atributos: &[Atributo], id: u32) -> Resultado<Option<Valor>> {
        let atributo = atributos.iter().find(|a| a.id == id);
        match (atributo.and_then(|a| a.valor.clone()), &self.tabela) {
            (Some(Valor::Referencia(recurso)), Some(tabela)) => tabela.valor(recurso),
            (Some(Valor::Referencia(_)), None) => Ok(None),
            (valor, _) => Ok(valor),
        }
    }

    fn texto(&self, atributos: &[Atributo], id: u32) -> Resultado<Option<Rc<str>>> {
        let Some(Valor::Texto(texto)) = self.valor(atributos, id)? else {
            return Ok(None);
        };
        self.folego.gastar(texto.len())?;
        Ok(Some(texto))
    }

    fn inteiro(&self, atributos: &[Atributo], id: u32) -> Resultado<Option<u32>> {
        Ok(match self.valor(atributos, id)? {
            Some(Valor::Inteiro(n)) => Some(n),
            _ => None,
        })
    }

    fn logico(&self, atributos: &[Atributo], id: u32, padrao: bool) -> Resultado<bool> {
        Ok(self.inteiro(atributos, id)?.map_or(padrao, |n| n != 0))
    }

    fn impedimentos(
        &self,
        raiz: &[Atributo],
        elementos: &[Elemento],
        zip: &Zip,
    ) -> Resultado<Vec<String>> {
        let mut impedimentos = Vec::new();
        if self.falta_parte(raiz, elementos)? {
            impedimentos.push(format!(
                "é só a parte principal de um app publicado em pedaços, e falta o resto dele: \
                 {O_APP_INTEIRO}"
            ));
        }
        impedimentos.extend(self.android_mais_novo(elementos)?);
        impedimentos.extend(bibliotecas::impedimento(zip));
        let ausentes = self.bibliotecas_ausentes(elementos)?;
        if !ausentes.is_empty() {
            impedimentos.push(format!(
                "precisa de uma biblioteca do aparelho que o APK Runtime não tem: {}",
                lista(ausentes.iter().map(|nome| &**nome))
            ));
        }
        Ok(impedimentos)
    }

    /// O app que cita o Google Play Services pode depender dele ou só o aproveitar, e o manifesto não diz
    /// qual dos dois: o Orca Mobile o cita e funciona sem ele.
    fn avisos(&self, elementos: &[Elemento]) -> Resultado<Vec<String>> {
        for (caminho, nomes) in DO_GOOGLE {
            for elemento in filhos(elementos, caminho) {
                if let Some(nome) = self.texto(elemento, NAME)?
                    && nomes.contains(&&*nome)
                {
                    return Ok(vec![
                        "usa serviços do Google, que o APK Runtime não tem: notificações, login com o \
                         Google, mapas e compras podem não funcionar"
                            .into(),
                    ]);
                }
            }
        }
        Ok(Vec::new())
    }

    /// Se o APK diz que só instala com outras partes.
    fn falta_parte(&self, raiz: &[Atributo], elementos: &[Elemento]) -> Resultado<bool> {
        if self.logico(raiz, IS_SPLIT_REQUIRED, false)?
            || self
                .texto(raiz, REQUIRED_SPLIT_TYPES)?
                .is_some_and(|tipos| !tipos.is_empty())
        {
            return Ok(true);
        }
        for dado in filhos(elementos, &["manifest", "application", "meta-data"]) {
            if self.texto(dado, NAME)?.as_deref() == Some(PARTES_OBRIGATORIAS)
                && self.logico(dado, VALUE, false)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn android_mais_novo(&self, elementos: &[Elemento]) -> Resultado<Option<String>> {
        for sdk in filhos(elementos, &["manifest", "uses-sdk"]) {
            let pedido = match self.valor(sdk, MIN_SDK_VERSION)? {
                Some(Valor::Inteiro(api)) if api > API => Some(format!("a API {api}")),
                _ => None,
            };
            // Uma versão com nome, e não número, é uma prévia, e só roda na prévia de mesmo nome.
            let previa = [MIN_SDK_VERSION, TARGET_SDK_VERSION]
                .into_iter()
                .find_map(|id| self.texto(sdk, id).transpose())
                .transpose()?
                .filter(|nome| !nome.is_empty())
                .map(|nome| format!("a prévia {nome}"));
            if let Some(pedido) = pedido.or(previa) {
                return Ok(Some(format!(
                    "pede um Android mais novo ({pedido}), e o APK Runtime é o Android {ANDROID} (a API \
                     {API}): procure uma versão mais antiga do app"
                )));
            }
        }
        Ok(None)
    }

    /// As bibliotecas do aparelho que o app diz serem obrigatórias. O Runtime não tem nenhuma.
    fn bibliotecas_ausentes(&self, elementos: &[Elemento]) -> Resultado<Vec<Rc<str>>> {
        let mut alvo = 1;
        for sdk in filhos(elementos, &["manifest", "uses-sdk"]) {
            let minima = self.inteiro(sdk, MIN_SDK_VERSION)?;
            alvo = self
                .inteiro(sdk, TARGET_SDK_VERSION)?
                .or(minima)
                .unwrap_or(1);
        }
        let mut ausentes = BTreeSet::new();
        for (elemento, conferida) in [
            ("uses-library", true),
            ("uses-static-library", true),
            ("uses-native-library", alvo >= API_DAS_NATIVAS),
        ] {
            for biblioteca in filhos(elementos, &["manifest", "application", elemento]) {
                let Some(nome) = self.texto(biblioteca, NAME)? else {
                    continue;
                };
                if conferida
                    && self.logico(biblioteca, REQUIRED, true)?
                    && !SEM_EFEITO.contains(&&*nome)
                {
                    ausentes.insert(nome);
                }
            }
        }
        Ok(ausentes.into_iter().collect())
    }
}

/// Os atributos de cada elemento com o caminho dado.
fn filhos<'a>(
    elementos: &'a [Elemento],
    caminho: &'a [&str],
) -> impl Iterator<Item = &'a [Atributo]> {
    elementos
        .iter()
        .filter(move |e| e.esta_em(caminho))
        .map(|e| e.atributos.as_slice())
}

#[cfg(test)]
pub mod testes {
    use super::*;
    use crate::assinatura::testes::{Chave, V2, assinar};
    use crate::recursos::testes::{Dado, No, tabela, xml};
    use crate::zip::testes::zip;

    fn manifesto(pacote: &str, versao: u32, nome_da_versao: &str) -> Vec<u8> {
        xml(&No(
            "manifest",
            &[
                (0, "package", Dado::Texto(pacote)),
                (VERSION_CODE, "versionCode", Dado::Inteiro(versao)),
                (VERSION_CODE_MAJOR, "versionCodeMajor", Dado::Inteiro(1)),
                (VERSION_NAME, "versionName", Dado::Texto(nome_da_versao)),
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
        apk_completo(pacote, (versao, "1.7"), chave, rotulo, &[])
    }

    /// Um APK de teste que diz ser a versão com este nome.
    pub fn apk_da_versao(pacote: &str, versao: (u32, &str), chave: &Chave) -> Vec<u8> {
        apk_completo(pacote, versao, chave, "Olá", &[])
    }

    /// Um APK de teste com mais entradas.
    pub fn apk_com(pacote: &str, versao: u32, mais: &[(&str, &[u8])]) -> Vec<u8> {
        apk_completo(pacote, (versao, "1.7"), &Chave(1), "Olá", mais)
    }

    fn apk_completo(
        pacote: &str,
        (versao, nome_da_versao): (u32, &str),
        chave: &Chave,
        rotulo: &str,
        mais: &[(&str, &[u8])],
    ) -> Vec<u8> {
        let recursos = tabela(&[("", &[Some(Dado::Texto(rotulo))])]);
        let manifesto = manifesto(pacote, versao, nome_da_versao);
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

    /// Um APK da versão 9 de um app dividido, que diz que precisa das outras partes.
    pub fn apk_dividido(pacote: &str) -> Vec<u8> {
        let manifesto = xml(&No(
            "manifest",
            &[
                (0, "package", Dado::Texto(pacote)),
                (VERSION_CODE, "versionCode", Dado::Inteiro(9)),
                (IS_SPLIT_REQUIRED, "isSplitRequired", SIM),
            ],
            &[No("application", &[], &[])],
        ));
        assinado(&[("AndroidManifest.xml", &manifesto)], &Chave(1))
    }

    const SIM: Dado = Dado::Inteiro(u32::MAX);
    const NAO: Dado = Dado::Inteiro(0);

    /// Um APK com isto a mais no manifesto. Os recursos 0 e 1 da tabela são sim e não.
    fn lido(raiz: &[(u32, &str, Dado)], filhos: &[No], mais: &[(&str, &[u8])]) -> Apk {
        let atributos = [&[(0, "package", Dado::Texto("a.b"))], raiz].concat();
        let manifesto = xml(&No("manifest", &atributos, filhos));
        let recursos = tabela(&[("", &[Some(SIM), Some(NAO)])]);
        let mut entradas: Vec<(&str, &[u8])> = vec![
            ("AndroidManifest.xml", &manifesto),
            ("resources.arsc", &recursos),
        ];
        entradas.extend(mais);
        Apk::ler(&assinado(&entradas, &Chave(1))).unwrap()
    }

    fn impedimentos(
        raiz: &[(u32, &str, Dado)],
        filhos: &[No],
        mais: &[(&str, &[u8])],
    ) -> Vec<String> {
        lido(raiz, filhos, mais).impedimentos
    }

    const APLICACAO: No = No("application", &[], &[]);

    #[track_caller]
    fn um_so(impedimentos: Vec<String>, trechos: &[&str]) {
        assert_eq!(impedimentos.len(), 1, "{impedimentos:?}");
        for trecho in trechos {
            assert!(impedimentos[0].contains(trecho), "{impedimentos:?}");
        }
    }

    #[test]
    fn parte_de_app_dividido() {
        let marca = |valor| {
            let atributos = [
                (NAME, "name", Dado::Texto(PARTES_OBRIGATORIAS)),
                (VALUE, "value", valor),
            ];
            let dado = [No("meta-data", &atributos, &[])];
            impedimentos(&[], &[No("application", &[], &dado)], &[])
        };
        let tipos = |tipos| {
            let atributo = (REQUIRED_SPLIT_TYPES, "requiredSplitTypes", tipos);
            impedimentos(&[atributo], &[APLICACAO], &[])
        };
        let atributo = |valor| impedimentos(&[(IS_SPLIT_REQUIRED, "a", valor)], &[APLICACAO], &[]);
        for recusado in [
            atributo(SIM),
            tipos(Dado::Texto("base__abi,base__density")),
            marca(SIM),
            marca(Dado::Referencia(0x7f01_0000)),
        ] {
            um_so(recusado, &["app publicado em pedaços", "APK único"]);
        }
        for aceito in [
            atributo(NAO),
            tipos(Dado::Texto("")),
            marca(NAO),
            marca(Dado::Referencia(0x7f01_0001)),
        ] {
            assert_eq!(aceito, Vec::<String>::new());
        }

        // Um pedaço pode não ter nem a aplicação.
        let pedaco = |nome, filhos: &[No]| {
            let atributos = [
                (0, "package", Dado::Texto("a.b")),
                (0, "split", Dado::Texto(nome)),
            ];
            let manifesto = xml(&No("manifest", &atributos, filhos));
            Apk::ler(&assinado(&[("AndroidManifest.xml", &manifesto)], &Chave(1)))
        };
        for filhos in [&[][..], &[APLICACAO]] {
            let erro = pedaco("config.arm64_v8a", filhos).unwrap_err();
            assert!(
                erro.contains("só uma parte de um app (config.arm64_v8a)")
                    && erro.contains("APK único"),
                "{erro}"
            );
        }
        assert!(pedaco("", &[APLICACAO]).is_ok());
    }

    #[test]
    fn arquivo_com_varios_apks_dentro() {
        for nomes in [
            ["toc.pb", "splits/base-master.apk"],
            ["manifest.json", "a.b.apk"],
        ] {
            let erro = Apk::ler(&zip(&nomes.map(|n| (n, &b"x"[..])))).unwrap_err();
            assert!(
                erro.contains("vários APKs dentro") && erro.contains("APK único"),
                "{erro}"
            );
        }
        // Um APK comum pode levar outro nos arquivos dele.
        let mais = [("assets/outro.apk", &b"x"[..])];
        assert_eq!(impedimentos(&[], &[APLICACAO], &mais), Vec::<String>::new());
    }

    #[test]
    fn android_mais_novo() {
        let com = |minima, alvo| {
            let versoes = [
                (MIN_SDK_VERSION, "minSdkVersion", minima),
                (TARGET_SDK_VERSION, "targetSdkVersion", alvo),
            ];
            impedimentos(&[], &[No("uses-sdk", &versoes, &[]), APLICACAO], &[])
        };
        let depois = Dado::Inteiro(API + 1);
        for (recusado, pedido) in [
            (com(depois, depois), "a API 37"),
            (com(Dado::InteiroEscrito(API + 1, "37"), depois), "a API 37"),
            (com(Dado::Texto("Cinnamon"), depois), "a prévia Cinnamon"),
            (
                com(Dado::Inteiro(24), Dado::Texto("Cinnamon")),
                "a prévia Cinnamon",
            ),
        ] {
            um_so(recusado, &[pedido, "é o Android 16", "versão mais antiga"]);
        }
        // O alvo mais novo não impede: é a versão para a qual o app foi testado, e não a que ele pede.
        for aceito in [
            com(Dado::Inteiro(API), depois),
            com(Dado::InteiroEscrito(24, "24"), Dado::Inteiro(36)),
        ] {
            assert_eq!(aceito, Vec::<String>::new());
        }
    }

    #[test]
    fn a_versao_do_android_e_a_do_runtime() {
        let raiz = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
        let propriedades =
            std::fs::read_to_string(format!("{raiz}compilacao/sistema/build.prop")).unwrap();
        for esperada in [
            format!("ro.build.version.sdk={API}"),
            format!("ro.build.version.release={ANDROID}"),
        ] {
            assert!(propriedades.lines().any(|l| l == esperada), "{esperada}");
        }
    }

    #[test]
    fn biblioteca_obrigatoria_que_o_runtime_nao_tem() {
        let com = |alvo: u32, bibliotecas: &[(&str, &str, Option<Dado>)]| {
            let atributos: Vec<Vec<_>> = bibliotecas
                .iter()
                .map(|(_, nome, obrigatoria)| {
                    let nome = (NAME, "name", Dado::Texto(nome));
                    let obrigatoria = obrigatoria.map(|o| (REQUIRED, "required", o));
                    [nome].into_iter().chain(obrigatoria).collect()
                })
                .collect();
            let elementos: Vec<No> = bibliotecas
                .iter()
                .zip(&atributos)
                .map(|((elemento, ..), atributos)| No(elemento, atributos, &[]))
                .collect();
            let versoes = [(TARGET_SDK_VERSION, "targetSdkVersion", Dado::Inteiro(alvo))];
            let filhos = [
                No("uses-sdk", &versoes, &[]),
                No("application", &[], &elementos),
            ];
            impedimentos(&[], &filhos, &[])
        };
        let (java, nativa, estatica) =
            ("uses-library", "uses-native-library", "uses-static-library");
        let sim_no_recurso = Dado::Referencia(0x7f01_0000);
        um_so(com(36, &[(java, "a.x", None)]), &["não tem: a.x"]);
        um_so(com(36, &[(java, "a.x", Some(sim_no_recurso))]), &["a.x"]);
        um_so(com(36, &[(estatica, "a.y", None)]), &["não tem: a.y"]);
        um_so(com(31, &[(nativa, "liba.so", None)]), &["não tem: liba.so"]);
        // Basta uma das vezes dizer que é obrigatória, e cada nome sai uma vez.
        let repetida = [
            (java, "a.x", Some(NAO)),
            (java, "a.x", Some(SIM)),
            (java, "a.x", None),
            (estatica, "a.y", None),
        ];
        um_so(com(36, &repetida), &["não tem: a.x, a.y"]);

        let opcionais = [
            (java, "androidx.window.extensions", Some(NAO)),
            (java, "a.x", Some(Dado::Referencia(0x7f01_0001))),
            (nativa, "libOpenCL.so", Some(NAO)),
        ];
        assert_eq!(com(36, &opcionais), Vec::<String>::new());
        // O que o Android 16 também deixa passar.
        assert_eq!(com(30, &[(nativa, "liba.so", None)]), Vec::<String>::new());
        let sem_efeito = SEM_EFEITO.map(|nome| (java, nome, None));
        assert_eq!(com(36, &sem_efeito), Vec::<String>::new());
    }

    #[test]
    fn app_com_servicos_do_google_avisa_e_nao_impede() {
        let nome = |nome| [(NAME, "name", Dado::Texto(nome))];
        let permissao = nome("com.google.android.c2dm.permission.RECEIVE");
        let dado = nome("com.google.android.gms.version");
        let mapas = nome("com.google.android.maps");
        let dado = [No("meta-data", &dado, &[])];
        let mapas = [No("uses-library", &mapas, &[])];
        for filhos in [
            &[No("uses-permission", &permissao, &[]), APLICACAO][..],
            &[No("application", &[], &dado)],
            &[No("application", &[], &mapas)],
        ] {
            let apk = lido(&[], filhos, &[]);
            um_so(apk.avisos, &["serviços do Google", "podem não funcionar"]);
            assert_eq!(apk.impedimentos, Vec::<String>::new());
        }
        let internet = nome("android.permission.INTERNET");
        let filhos = [No("uses-permission", &internet, &[]), APLICACAO];
        assert_eq!(lido(&[], &filhos, &[]).avisos, Vec::<String>::new());
    }

    #[test]
    fn todos_os_impedimentos_saem_juntos() {
        let versoes = [(MIN_SDK_VERSION, "minSdkVersion", Dado::Inteiro(API + 1))];
        let todos = impedimentos(
            &[(IS_SPLIT_REQUIRED, "isSplitRequired", SIM)],
            &[No("uses-sdk", &versoes, &[]), APLICACAO],
            &[("lib/x86_64/liba.so", b"x")],
        );
        assert_eq!(todos.len(), 3, "{todos:?}");
        assert!(todos[2].contains("são para x86_64"), "{todos:?}");
        assert!(todos[2].contains("arm64-v8a ou o universal"), "{todos:?}");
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
                nome_no_certificado: "CN=Chave 1".into(),
                impedimentos: Vec::new(),
                avisos: Vec::new(),
            })
        );
    }

    #[test]
    fn o_texto_do_apk_sai_limpo_e_curto() {
        let com = |rotulo| Apk::ler(&apk_com_rotulo("a.b", 1, &Chave(1), rotulo)).unwrap();
        let rotulo = format!("Orca\n\u{202e}{}", " instalado.\n".repeat(1000));
        let lido = com(&rotulo).rotulo;
        assert!(lido.starts_with("Orca instalado. instalado."), "{lido}");
        assert_eq!(lido.chars().count(), MAIOR_NOME);
        assert_eq!(com("\u{200b}\n").rotulo, "a.b");
        let versao = "1\n".repeat(1000);
        let lido = Apk::ler(&apk_da_versao("a.b", (1, &versao), &Chave(1))).unwrap();
        assert!(lido.nome_da_versao.chars().count() <= MAIOR_NOME);
    }

    #[test]
    fn milhares_de_elementos_com_o_mesmo_texto_enorme_nao_prendem_o_exame() {
        let com = |letras: usize, elementos: usize| {
            let recursos = tabela(&[("", &[Some(Dado::Texto(&"a".repeat(letras)))])]);
            let nome = [(NAME, "name", Dado::Referencia(0x7f01_0000))];
            let pedidos = (0..elementos).map(|_| No("uses-library", &nome, &[]));
            let pedidos: Vec<No> = pedidos.collect();
            let manifesto = xml(&No(
                "manifest",
                &[(0, "package", Dado::Texto("a.b"))],
                &[No("application", &[], &pedidos)],
            ));
            Apk::ler(&assinado(
                &[
                    ("AndroidManifest.xml+", &manifesto),
                    ("resources.arsc+", &recursos),
                ],
                &Chave(1),
            ))
        };
        assert_eq!(com(30_000, 100).unwrap().impedimentos.len(), 1);
        assert!(com(30_000, 5000).unwrap_err().contains("mais trabalho"));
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
                zip(&[("AndroidManifest.xml", &manifesto("a.b", 1, "1"))]),
                "APK sem assinatura",
            ),
        ] {
            let erro = Apk::ler(&dados).unwrap_err();
            assert!(erro.contains(motivo), "{erro}");
        }
    }
}
