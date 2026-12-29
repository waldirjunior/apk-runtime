// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A conferência da assinatura de um APK contra o conteúdo, pelos esquemas 2, 3 e 3.1 do Android
//! (`source.android.com/docs/security/features/apksigning/v2` e `v3`): quem assinou, com que chave,
//! e se cada byte do arquivo é o que foi assinado. O esquema 1, o do JAR, não protege o arquivo
//! inteiro, e o Android 11 em diante não o aceita sozinho em app com alvo na API 30 ou acima: APK só
//! com ele é recusado.

use std::fmt::Write;

use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{DerSignature, VerifyingKey as ChaveEc};
use p256::pkcs8::DecodePublicKey;
use rsa::PublicKey;
use sha2::{Digest, Sha256, Sha512};
use x509_cert::certificate::{CertificateInner, Raw};
use x509_cert::der::{Decode, Encode};

use crate::leitura::{Resultado, bytes, u32_em, u64_em};
use crate::zip::Zip;

const MARCA_DO_BLOCO: &[u8] = b"APK Sig Block 42";
const ESQUEMA_2: u32 = 0x7109_871a;
const ESQUEMA_3: u32 = 0xf053_68c0;
const ESQUEMA_3_1: u32 = 0x1b93_ad61;

/// O nível de API do Runtime, que escolhe o signatário nos esquemas 3 e 3.1.
pub const API: u32 = 36;

/// Atributo assinado do esquema 2: o APK também foi assinado por este outro esquema.
const TAMBEM_ASSINADO_POR: u32 = 0xbeef_f00d;

const TAMANHO_DO_PEDACO: usize = 1024 * 1024;

/// Quantos assinam um APK pelo esquema 2, o limite do Android. Cada um pede outra leitura do arquivo inteiro.
const MAIS_SIGNATARIOS: usize = 10;

/// A impressão digital de quem assinou: o SHA-256 do certificado, em hexadecimal. Com mais de um
/// signatário, as impressões em ordem, separadas por vírgula.
pub type Impressao = String;

/// Quem assinou um APK.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signatarios {
    pub impressao: Impressao,
    /// O nome escrito no certificado. É quem o fez que o escreve, e ninguém o confere.
    pub nome: String,
}

/// Confere a assinatura de `dados` pelo esquema mais novo que ele tem e devolve quem assinou.
pub fn conferir(dados: &[u8], zip: &Zip) -> Resultado<Signatarios> {
    let Some(bloco) = Bloco::ler(dados, zip.diretorio)? else {
        return Err(if tem_esquema_1(zip) {
            "APK assinado só pelo esquema 1, do JAR, que não protege o arquivo inteiro".into()
        } else {
            "APK sem assinatura".into()
        });
    };
    let conteudo = Conteudo {
        antes: &dados[..bloco.inicio],
        diretorio: &dados[zip.diretorio..zip.fim],
        fim: &dados[zip.fim..],
        inicio_do_bloco: bloco.inicio,
    };
    for esquema in [ESQUEMA_3_1, ESQUEMA_3] {
        if let Some(valor) = bloco.valor(esquema) {
            let da_api = signatarios(valor, true)?
                .into_iter()
                .filter(|s| s.apis.contains(&API))
                .collect::<Vec<_>>();
            match da_api.as_slice() {
                [unico] => return unico.conferir(&conteudo),
                // O 3.1 só vale a partir de uma API; abaixo dela, vale o 3.
                [] if esquema == ESQUEMA_3_1 => {}
                [] => return Err(format!("assinatura sem signatário para a API {API}")),
                _ => return Err(format!("assinatura com dois signatários para a API {API}")),
            }
        }
    }
    let Some(valor) = bloco.valor(ESQUEMA_2) else {
        return Err("APK sem assinatura dos esquemas 2 ou 3".into());
    };
    let mut conferidos = Vec::new();
    let signatarios = signatarios(valor, false)?;
    if signatarios.len() > MAIS_SIGNATARIOS {
        return Err(format!(
            "assinatura com mais de {MAIS_SIGNATARIOS} signatários"
        ));
    }
    for signatario in signatarios {
        if signatario.atributo(TAMBEM_ASSINADO_POR)?.is_some() {
            return Err("a assinatura do esquema 3 foi retirada do APK".into());
        }
        let conferido = signatario.conferir(&conteudo)?;
        conferidos.push((conferido.impressao, conferido.nome));
    }
    if conferidos.is_empty() {
        return Err("assinatura sem signatário".into());
    }
    conferidos.sort();
    conferidos.dedup();
    let (impressoes, nomes): (Vec<_>, Vec<_>) = conferidos.into_iter().unzip();
    Ok(Signatarios {
        impressao: impressoes.join(","),
        nome: nomes.join("; "),
    })
}

fn tem_esquema_1(zip: &Zip) -> bool {
    zip.nomes().any(|nome| {
        nome.strip_prefix("META-INF/").is_some_and(|n| {
            !n.contains('/')
                && [".RSA", ".DSA", ".EC"]
                    .iter()
                    .any(|fim| n.to_ascii_uppercase().ends_with(fim))
        })
    })
}

/// O bloco de assinatura do APK, que termina onde começa o diretório do ZIP.
struct Bloco<'a> {
    inicio: usize,
    pares: &'a [u8],
}

impl<'a> Bloco<'a> {
    fn ler(dados: &'a [u8], diretorio: usize) -> Resultado<Option<Bloco<'a>>> {
        let marca = diretorio.checked_sub(MARCA_DO_BLOCO.len());
        let Some(marca) = marca.filter(|&m| dados.get(m..diretorio) == Some(MARCA_DO_BLOCO)) else {
            return Ok(None);
        };
        let invalido = || "bloco de assinatura do APK inválido".to_owned();
        let tamanho = u64_em(dados, marca.checked_sub(8).ok_or_else(invalido)?)?;
        // O tamanho não conta os 8 bytes dele no começo do bloco, que o repetem.
        let inicio = usize::try_from(tamanho)
            .ok()
            .and_then(|t| t.checked_add(8))
            .and_then(|t| diretorio.checked_sub(t))
            .filter(|&i| i + 32 <= diretorio && u64_em(dados, i) == Ok(tamanho))
            .ok_or_else(invalido)?;
        Ok(Some(Bloco {
            inicio,
            pares: &dados[inicio + 8..marca - 8],
        }))
    }

    fn valor(&self, id: u32) -> Option<&'a [u8]> {
        let mut pares = self.pares;
        while !pares.is_empty() {
            let tamanho = usize::try_from(u64_em(pares, 0).ok()?).ok()?;
            let par = bytes(pares, 8, tamanho).ok()?;
            if u32_em(par, 0).ok()? == id {
                return par.get(4..);
            }
            pares = &pares[8 + tamanho..];
        }
        None
    }
}

/// Um leitor dos campos do bloco, cada um precedido do tamanho em 32 bits.
struct Campos<'a>(&'a [u8]);

impl<'a> Campos<'a> {
    fn campo(&mut self) -> Resultado<&'a [u8]> {
        let tamanho = self.inteiro()? as usize;
        let campo = bytes(self.0, 0, tamanho)?;
        self.0 = &self.0[tamanho..];
        Ok(campo)
    }

    fn inteiro(&mut self) -> Resultado<u32> {
        let valor = u32_em(self.0, 0)?;
        self.0 = &self.0[4..];
        Ok(valor)
    }

    fn todos(dados: &'a [u8]) -> Resultado<Vec<&'a [u8]>> {
        let mut campos = Campos(dados);
        let mut lista = Vec::new();
        while !campos.0.is_empty() {
            lista.push(campos.campo()?);
        }
        Ok(lista)
    }

    /// Uma lista de pares de identificador e valor, este com o tamanho antes.
    fn pares(dados: &'a [u8]) -> Resultado<Vec<(u32, &'a [u8])>> {
        Campos::todos(dados)?
            .into_iter()
            .map(|par| {
                let mut par = Campos(par);
                Ok((par.inteiro()?, par.campo()?))
            })
            .collect()
    }
}

struct Signatario<'a> {
    assinado: &'a [u8],
    resumos: Vec<(u32, &'a [u8])>,
    certificado: &'a [u8],
    atributos: Vec<&'a [u8]>,
    apis: std::ops::RangeInclusive<u32>,
    assinaturas: Vec<(u32, &'a [u8])>,
    chave: &'a [u8],
}

/// Os signatários de um bloco do esquema 2 ou, `com_apis`, do 3 ou do 3.1, que dizem as APIs em que
/// cada um vale, dentro e fora da parte assinada.
fn signatarios(valor: &[u8], com_apis: bool) -> Resultado<Vec<Signatario<'_>>> {
    let ler = |dados| -> Resultado<Signatario> {
        let mut campos = Campos(dados);
        let assinado = campos.campo()?;
        let faixa = |campos: &mut Campos| -> Resultado<std::ops::RangeInclusive<u32>> {
            if com_apis {
                Ok(campos.inteiro()?..=campos.inteiro()?)
            } else {
                Ok(0..=u32::MAX)
            }
        };
        let apis = faixa(&mut campos)?;
        let assinaturas = Campos::pares(campos.campo()?)?;
        let chave = campos.campo()?;
        let mut campos = Campos(assinado);
        let resumos = Campos::pares(campos.campo()?)?;
        let certificados = Campos::todos(campos.campo()?)?;
        if faixa(&mut campos)? != apis {
            return Err("assinatura com APIs diferentes dentro e fora da parte assinada".into());
        }
        Ok(Signatario {
            assinado,
            resumos,
            certificado: certificados.first().ok_or("assinatura sem certificado")?,
            atributos: Campos::todos(campos.campo()?)?,
            apis,
            assinaturas,
            chave,
        })
    };
    let mut campos = Campos(valor);
    Campos::todos(campos.campo()?)?
        .into_iter()
        .map(ler)
        .collect()
}

/// Os algoritmos atendidos, que são os que o `apksigner` usa: chave RSA até 3072 bits, RSA maior e
/// curva P-256. O maior resumo vem antes, como o Android escolhe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Algoritmo {
    RsaSha512 = 0x0104,
    RsaSha256 = 0x0103,
    EcdsaSha256 = 0x0201,
}

const ALGORITMOS: [Algoritmo; 3] = [
    Algoritmo::RsaSha512,
    Algoritmo::RsaSha256,
    Algoritmo::EcdsaSha256,
];

impl Signatario<'_> {
    fn atributo(&self, id: u32) -> Resultado<Option<&[u8]>> {
        for atributo in &self.atributos {
            if u32_em(atributo, 0)? == id {
                return Ok(Some(&atributo[4..]));
            }
        }
        Ok(None)
    }

    /// Confere que a chave do certificado assinou os resumos e que os resumos são os do conteúdo.
    fn conferir(&self, conteudo: &Conteudo) -> Resultado<Signatarios> {
        let ids = |lista: &[(u32, &[u8])]| lista.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        if ids(&self.assinaturas) != ids(&self.resumos) {
            return Err("assinatura com algoritmos diferentes dos resumos".into());
        }
        let algoritmo = ALGORITMOS
            .into_iter()
            .find(|a| self.assinaturas.iter().any(|(id, _)| *id == *a as u32))
            .ok_or_else(|| {
                let lista: Vec<_> = self
                    .assinaturas
                    .iter()
                    .take(ALGORITMOS.len())
                    .map(|(id, _)| format!("{id:#06x}"))
                    .collect();
                format!("algoritmo de assinatura não atendido: {}", lista.join(", "))
            })?;
        // As duas listas têm os mesmos algoritmos, na mesma ordem.
        let posicao = self
            .assinaturas
            .iter()
            .position(|(id, _)| *id == algoritmo as u32)
            .unwrap_or_default();
        let certificado = CertificateInner::<Raw>::from_der(self.certificado)
            .map_err(|e| format!("certificado da assinatura inválido: {e}"))?;
        let chave_do_certificado = certificado
            .tbs_certificate()
            .subject_public_key_info()
            .to_der()
            .map_err(|e| format!("chave do certificado inválida: {e}"))?;
        if chave_do_certificado != self.chave {
            return Err("a chave da assinatura não é a do certificado".into());
        }
        if !algoritmo.confere(self.chave, self.assinado, self.assinaturas[posicao].1)? {
            return Err("a assinatura do APK não confere".into());
        }
        if conteudo.resumo(algoritmo) != self.resumos[posicao].1 {
            return Err("o conteúdo do APK não é o que foi assinado".into());
        }
        let mut nome = String::new();
        // O nome vem de quem fez o APK. Um que não dá para escrever não muda quem assinou.
        if write!(nome, "{}", certificado.tbs_certificate().subject()).is_err() {
            nome.clear();
        }
        Ok(Signatarios {
            impressao: hexadecimal(&Sha256::digest(self.certificado)),
            nome,
        })
    }
}

impl Algoritmo {
    fn confere(self, chave: &[u8], mensagem: &[u8], assinatura: &[u8]) -> Resultado<bool> {
        let invalida = |e: String| format!("chave da assinatura inválida: {e}");
        let rsa = || PublicKey::from_public_key_der(chave).map_err(|e| invalida(e.to_string()));
        Ok(match self {
            Algoritmo::RsaSha512 => rsa()?
                .pkcs1v15_verify::<Sha512>(mensagem, assinatura)
                .is_ok(),
            Algoritmo::RsaSha256 => rsa()?
                .pkcs1v15_verify::<Sha256>(mensagem, assinatura)
                .is_ok(),
            Algoritmo::EcdsaSha256 => {
                let chave =
                    ChaveEc::from_public_key_der(chave).map_err(|e| invalida(e.to_string()))?;
                DerSignature::try_from(assinatura).is_ok_and(|a| chave.verify(mensagem, &a).is_ok())
            }
        })
    }
}

/// O que a assinatura cobre: o arquivo inteiro, menos o próprio bloco de assinatura.
struct Conteudo<'a> {
    antes: &'a [u8],
    diretorio: &'a [u8],
    fim: &'a [u8],
    inicio_do_bloco: usize,
}

impl Conteudo<'_> {
    fn resumo(&self, algoritmo: Algoritmo) -> Vec<u8> {
        match algoritmo {
            Algoritmo::RsaSha512 => self.resumir::<Sha512>(),
            Algoritmo::RsaSha256 | Algoritmo::EcdsaSha256 => self.resumir::<Sha256>(),
        }
    }

    /// O resumo dos resumos dos pedaços de 1 MiB de cada parte. No registro de fim do ZIP, a posição
    /// do diretório conta como a do bloco de assinatura.
    fn resumir<D: Digest>(&self) -> Vec<u8> {
        let mut fim = self.fim.to_vec();
        fim[16..20].copy_from_slice(&(self.inicio_do_bloco as u32).to_le_bytes());
        let pedacos: Vec<&[u8]> = [self.antes, self.diretorio, &fim]
            .into_iter()
            .flat_map(|parte| parte.chunks(TAMANHO_DO_PEDACO))
            .collect();
        let mut tudo = D::new();
        tudo.update([0x5a]);
        tudo.update((pedacos.len() as u32).to_le_bytes());
        for pedaco in pedacos {
            let mut um = D::new();
            um.update([0xa5]);
            um.update((pedaco.len() as u32).to_le_bytes());
            um.update(pedaco);
            tudo.update(um.finalize());
        }
        tudo.finalize().to_vec()
    }
}

pub fn hexadecimal(dados: &[u8]) -> String {
    dados.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
pub mod testes {
    use p256::ecdsa::SigningKey;
    use p256::ecdsa::signature::Signer;

    use super::*;

    /// Um signatário de teste: a chave privada vem do número, sem segredo nenhum.
    pub struct Chave(pub u8);

    fn der(marca: u8, partes: &[&[u8]]) -> Vec<u8> {
        let corpo = partes.concat();
        let mut saida = vec![marca];
        match corpo.len() {
            tamanho @ ..0x80 => saida.push(tamanho as u8),
            tamanho @ ..0x100 => saida.extend([0x81, tamanho as u8]),
            tamanho => {
                saida.push(0x82);
                saida.extend((tamanho as u16).to_be_bytes());
            }
        }
        saida.extend(corpo);
        saida
    }

    impl Chave {
        fn privada(&self) -> SigningKey {
            SigningKey::from_slice(&[self.0; 32]).unwrap()
        }

        /// A chave pública no formato SPKI: id-ecPublicKey, prime256v1 e o ponto.
        fn publica(&self) -> Vec<u8> {
            let ponto = self.privada().verifying_key().to_sec1_point(false);
            let curva = [
                der(0x06, &[b"\x2a\x86\x48\xce\x3d\x02\x01"]),
                der(0x06, &[b"\x2a\x86\x48\xce\x3d\x03\x01\x07"]),
            ];
            der(
                0x30,
                &[
                    &der(0x30, &[&curva.concat()]),
                    &der(0x03, &[&[0], ponto.as_bytes()]),
                ],
            )
        }

        /// O menor certificado X.509 com a chave; a assinatura do próprio certificado não importa.
        fn certificado(&self) -> Vec<u8> {
            let ecdsa = der(0x30, &[&der(0x06, &[b"\x2a\x86\x48\xce\x3d\x04\x03\x02"])]);
            let emissor = der(0x30, &[]);
            // O atributo CN, 2.5.4.3.
            let nome = format!("Chave {}", self.0);
            let nome = [der(0x06, &[b"\x55\x04\x03"]), der(0x0c, &[nome.as_bytes()])].concat();
            let nome = der(0x30, &[&der(0x31, &[&der(0x30, &[&nome])])]);
            let data = der(0x17, &[b"260101000000Z"]);
            let corpo = der(
                0x30,
                &[
                    &der(0x02, &[&[self.0]]),
                    &ecdsa,
                    &emissor,
                    &der(0x30, &[&data, &data]),
                    &nome,
                    &self.publica(),
                ],
            );
            der(0x30, &[&corpo, &ecdsa, &der(0x03, &[&[0, 1]])])
        }

        pub fn impressao(&self) -> Impressao {
            hexadecimal(&Sha256::digest(self.certificado()))
        }
    }

    fn campo(partes: &[&[u8]]) -> Vec<u8> {
        let corpo = partes.concat();
        [&(corpo.len() as u32).to_le_bytes()[..], &corpo].concat()
    }

    fn par(id: u32, valor: &[u8]) -> Vec<u8> {
        campo(&[&id.to_le_bytes(), valor])
    }

    /// Como assinar: o esquema, as APIs em que a assinatura vale (3 e 3.1) e os atributos assinados.
    pub struct Forma<'a> {
        pub esquema: u32,
        pub apis: [u32; 2],
        pub atributos: &'a [u8],
        pub algoritmo: u32,
    }

    pub const V2: Forma = Forma {
        esquema: ESQUEMA_2,
        apis: [0, 0],
        atributos: b"",
        algoritmo: 0x0201,
    };
    pub const V3: Forma = Forma {
        esquema: ESQUEMA_3,
        apis: [24, u32::MAX],
        ..V2
    };

    /// O ZIP com o bloco de assinatura: um par por assinatura, na ordem, cada um com os signatários.
    pub fn assinar(zip_sem_bloco: &[u8], assinaturas: &[(Forma, &[&Chave])]) -> Vec<u8> {
        let zip = Zip::ler(zip_sem_bloco).unwrap();
        let conteudo = Conteudo {
            antes: &zip_sem_bloco[..zip.diretorio],
            diretorio: &zip_sem_bloco[zip.diretorio..zip.fim],
            fim: &zip_sem_bloco[zip.fim..],
            inicio_do_bloco: zip.diretorio,
        };
        let resumo = conteudo.resumo(Algoritmo::EcdsaSha256);
        let mut pares = Vec::new();
        for (forma, chaves) in assinaturas {
            let apis = if forma.esquema == ESQUEMA_2 {
                Vec::new()
            } else {
                forma.apis.map(u32::to_le_bytes).concat()
            };
            let signatarios: Vec<Vec<u8>> = chaves
                .iter()
                .map(|chave| {
                    let assinado = [
                        campo(&[&par(forma.algoritmo, &campo(&[&resumo]))]),
                        campo(&[&campo(&[&chave.certificado()])]),
                        apis.clone(),
                        campo(&[forma.atributos]),
                    ]
                    .concat();
                    let assinatura: DerSignature = chave.privada().sign(&assinado);
                    campo(&[
                        &campo(&[&assinado]),
                        &apis,
                        &campo(&[&par(forma.algoritmo, &campo(&[assinatura.as_bytes()]))]),
                        &campo(&[&chave.publica()]),
                    ])
                })
                .collect();
            let valor = campo(&[&signatarios.concat()]);
            pares.extend((valor.len() as u64 + 4).to_le_bytes());
            pares.extend(forma.esquema.to_le_bytes());
            pares.extend(valor);
        }
        com_bloco(zip_sem_bloco, &pares)
    }

    /// O ZIP com os pares dados no bloco de assinatura, e o registro de fim apontando para depois.
    fn com_bloco(dados: &[u8], pares: &[u8]) -> Vec<u8> {
        let zip = Zip::ler(dados).unwrap();
        let tamanho = (pares.len() as u64 + 24).to_le_bytes();
        let bloco = [&tamanho[..], pares, &tamanho, MARCA_DO_BLOCO].concat();
        let mut fim = dados[zip.fim..].to_vec();
        fim[16..20].copy_from_slice(&((zip.diretorio + bloco.len()) as u32).to_le_bytes());
        [
            &dados[..zip.diretorio],
            &bloco,
            &dados[zip.diretorio..zip.fim],
            &fim,
        ]
        .concat()
    }

    fn sem_assinatura() -> Vec<u8> {
        // Mais de um pedaço de 1 MiB antes do bloco.
        crate::zip::testes::zip(&[("a", &vec![7; TAMANHO_DO_PEDACO + 5]), ("b+", b"b")])
    }

    fn resultado(dados: &[u8]) -> Resultado<Impressao> {
        Ok(conferir(dados, &Zip::ler(dados)?)?.impressao)
    }

    const A: Chave = Chave(1);
    const B: Chave = Chave(2);

    #[test]
    fn cada_esquema_da_a_impressao_do_certificado() {
        let zip = sem_assinatura();
        for forma in [V2, V3] {
            let dados = assinar(&zip, &[(forma, &[&A])]);
            assert_eq!(resultado(&dados), Ok(A.impressao()));
        }
        let dados = assinar(&zip, &[(V2, &[&A, &B])]);
        let dois = conferir(&dados, &Zip::ler(&dados).unwrap()).unwrap();
        assert_eq!(dois.impressao.split(',').count(), 2);
        assert!(
            dois.nome.contains("CN=Chave 1") && dois.nome.contains("CN=Chave 2"),
            "{}",
            dois.nome
        );
        assert_ne!(A.impressao(), B.impressao());
        assert_eq!(A.impressao().len(), 64);
    }

    #[test]
    fn vale_o_esquema_mais_novo_que_serve_a_api_do_runtime() {
        let zip = sem_assinatura();
        let v31 = |apis| Forma {
            esquema: ESQUEMA_3_1,
            apis,
            ..V3
        };
        let dados = assinar(&zip, &[(V2, &[&A]), (V3, &[&A]), (v31([33, 99]), &[&B])]);
        assert_eq!(resultado(&dados), Ok(B.impressao()), "o 3.1");
        let dados = assinar(&zip, &[(V3, &[&A]), (v31([37, 99]), &[&B])]);
        assert_eq!(resultado(&dados), Ok(A.impressao()), "o 3.1 é de outra API");
        let futuro = Forma {
            apis: [37, 99],
            ..V3
        };
        let erro = resultado(&assinar(&zip, &[(futuro, &[&A])])).unwrap_err();
        assert!(erro.contains("sem signatário para a API 36"), "{erro}");
        let erro = resultado(&assinar(&zip, &[(V3, &[&A, &B])])).unwrap_err();
        assert!(erro.contains("dois signatários"), "{erro}");
    }

    #[test]
    fn varios_signatarios_do_esquema_2_em_qualquer_ordem() {
        let zip = sem_assinatura();
        let ab = resultado(&assinar(&zip, &[(V2, &[&A, &B])])).unwrap();
        assert_eq!(
            resultado(&assinar(&zip, &[(V2, &[&B, &A])])),
            Ok(ab.clone())
        );
        assert!(ab.contains(&A.impressao()) && ab.contains(&B.impressao()));
    }

    /// Cada signatário manda conferir uma assinatura: sem o limite, um APK pequeno pede milhares delas.
    #[test]
    fn os_signatarios_tem_limite() {
        let zip = sem_assinatura();
        let chaves: Vec<Chave> = (1..=11).map(Chave).collect();
        let chaves: Vec<&Chave> = chaves.iter().collect();
        assert!(resultado(&assinar(&zip, &[(V2, &chaves[..10])])).is_ok());
        let erro = resultado(&assinar(&zip, &[(V2, &chaves)])).unwrap_err();
        assert!(erro.contains("mais de 10 signatários"), "{erro}");
    }

    #[test]
    fn qualquer_byte_mudado_fora_do_bloco_e_recusado() {
        let zip = sem_assinatura();
        let dados = assinar(&zip, &[(V2, &[&A])]);
        let lido = Zip::ler(&dados).unwrap();
        // O nome de uma entrada, dado do segundo pedaço, o diretório do ZIP e o comentário no fim.
        for posicao in [30, TAMANHO_DO_PEDACO + 20, lido.diretorio + 12] {
            let mut mudado = dados.clone();
            mudado[posicao] ^= 1;
            let erro = resultado(&mudado).unwrap_err();
            assert_eq!(
                erro, "o conteúdo do APK não é o que foi assinado",
                "{posicao}"
            );
        }
        let mut comentario = dados.clone();
        let fim = comentario.len() - 2;
        comentario[fim] = 1;
        comentario.push(b'x');
        assert!(resultado(&comentario).unwrap_err().contains("foi assinado"));
    }

    #[test]
    fn assinatura_que_nao_e_da_chave_ou_do_certificado() {
        let zip = sem_assinatura();
        let dados = assinar(&zip, &[(V2, &[&A])]);
        let trocar = |de: &[u8], para: &[u8], ultima: bool| {
            let mut posicoes = dados
                .windows(de.len())
                .enumerate()
                .filter(|(_, j)| *j == de);
            let (posicao, _) = if ultima {
                posicoes.next_back().unwrap()
            } else {
                posicoes.next().unwrap()
            };
            let mut trocado = dados.clone();
            trocado[posicao..posicao + para.len()].copy_from_slice(para);
            resultado(&trocado).unwrap_err()
        };
        let erro = trocar(&A.publica(), &B.publica(), true);
        assert_eq!(erro, "a chave da assinatura não é a do certificado");
        // O resumo dentro da parte assinada: a assinatura deixa de conferir antes do conteúdo.
        let conteudo = Sha256::digest(b"outro");
        let lido = Zip::ler(&zip).unwrap();
        let resumo = Conteudo {
            antes: &zip[..lido.diretorio],
            diretorio: &zip[lido.diretorio..lido.fim],
            fim: &zip[lido.fim..],
            inicio_do_bloco: lido.diretorio,
        }
        .resumo(Algoritmo::EcdsaSha256);
        assert_eq!(
            trocar(&resumo, &conteudo, false),
            "a assinatura do APK não confere"
        );
    }

    #[test]
    fn sem_assinatura_so_com_a_do_jar_e_com_a_do_esquema_3_retirada() {
        assert_eq!(
            resultado(&sem_assinatura()),
            Err("APK sem assinatura".into())
        );
        for nome in ["META-INF/CERT.RSA", "META-INF/x.ec"] {
            let jar = crate::zip::testes::zip(&[("a", b"a"), (nome, b"x")]);
            assert!(resultado(&jar).unwrap_err().contains("esquema 1"), "{nome}");
        }
        for nome in ["META-INF/MANIFEST.MF", "META-INF/a/X.RSA"] {
            let jar = crate::zip::testes::zip(&[("a", b"a"), (nome, b"x")]);
            assert_eq!(resultado(&jar), Err("APK sem assinatura".into()), "{nome}");
        }
        let retirado = Forma {
            atributos: &campo(&[&TAMBEM_ASSINADO_POR.to_le_bytes(), &3u32.to_le_bytes()]),
            ..V2
        };
        let erro = resultado(&assinar(&sem_assinatura(), &[(retirado, &[&A])])).unwrap_err();
        assert!(erro.contains("esquema 3 foi retirada"), "{erro}");
        let so_preenchimento = [
            &12u64.to_le_bytes()[..],
            &0x4272_6577u32.to_le_bytes(),
            &[0; 8],
        ];
        let dados = com_bloco(&sem_assinatura(), &so_preenchimento.concat());
        let erro = resultado(&dados).unwrap_err();
        assert!(
            erro.contains("sem assinatura dos esquemas 2 ou 3"),
            "{erro}"
        );
    }

    #[test]
    fn algoritmo_nao_atendido_e_bloco_corrompido_dao_erro() {
        let zip = sem_assinatura();
        let outro = Forma {
            algoritmo: 0x0301,
            ..V2
        };
        let erro = resultado(&assinar(&zip, &[(outro, &[&A])])).unwrap_err();
        assert_eq!(erro, "algoritmo de assinatura não atendido: 0x0301");
        let pequeno = crate::zip::testes::zip(&[("a", b"a")]);
        let dados = assinar(&pequeno, &[(V3, &[&A])]);
        let bloco = Zip::ler(&pequeno).unwrap().diretorio..Zip::ler(&dados).unwrap().diretorio;
        for posicao in bloco {
            let mut mudado = dados.clone();
            mudado[posicao] ^= 0x10;
            assert!(resultado(&mudado).is_err(), "byte {posicao}");
        }
    }
}
