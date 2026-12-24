// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A confiança do macOS, pela interface pública do Security.framework: os certificados com ajuste em
//! cada domínio e o que cada ajuste diz. Só lê, e não pede nada ao usuário.

use std::ffi::{CStr, c_char, c_long, c_uchar, c_void};
use std::ptr;

use super::{Ajuste, Certificado, Dominio, Resumos};

type Referencia = *const c_void;

/// Os domínios, com o número do `SecTrustSettingsDomain`, na ordem em que valem.
const DOMINIOS: [(Dominio, u32); 3] = [
    (Dominio::Usuario, 0),
    (Dominio::Administrador, 1),
    (Dominio::Sistema, 2),
];
/// `errSecNoTrustSettings`: o domínio não tem ajuste nenhum.
const SEM_AJUSTES: i32 = -25263;
/// Os valores de `SecTrustSettingsResult`.
const CONFIAR_NA_RAIZ: i32 = 1;
const CONFIAR_COMO_RAIZ: i32 = 2;
const RECUSAR: i32 = 3;
/// `kCFNumberSInt32Type`.
const INTEIRO_DE_32_BITS: c_long = 3;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecPolicyAppleSSL: Referencia;
    static kSecPolicyAppleX509Basic: Referencia;
    static kSecPolicyOid: Referencia;
    fn SecTrustSettingsCopyCertificates(dominio: u32, certificados: *mut Referencia) -> i32;
    fn SecTrustSettingsCopyTrustSettings(
        certificado: Referencia,
        dominio: u32,
        ajustes: *mut Referencia,
    ) -> i32;
    fn SecCertificateCopyData(certificado: Referencia) -> Referencia;
    fn SecPolicyCopyProperties(politica: Referencia) -> Referencia;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFArrayGetCount(lista: Referencia) -> c_long;
    fn CFArrayGetValueAtIndex(lista: Referencia, i: c_long) -> Referencia;
    fn CFDictionaryGetValue(dicionario: Referencia, chave: Referencia) -> Referencia;
    fn CFStringCreateWithCString(
        alocador: Referencia,
        texto: *const c_char,
        codificacao: u32,
    ) -> Referencia;
    fn CFNumberGetValue(numero: Referencia, tipo: c_long, valor: *mut c_void) -> c_uchar;
    fn CFDataGetBytePtr(dados: Referencia) -> *const u8;
    fn CFDataGetLength(dados: Referencia) -> c_long;
    fn CFEqual(a: Referencia, b: Referencia) -> c_uchar;
    fn CFRelease(objeto: Referencia);
}

unsafe extern "C" {
    fn CC_MD5(dados: *const c_void, tamanho: u32, resumo: *mut u8) -> *mut u8;
    fn CC_SHA256(dados: *const c_void, tamanho: u32, resumo: *mut u8) -> *mut u8;
}

/// `kCFStringEncodingUTF8`.
const UTF8: u32 = 0x0800_0100;

/// As chaves do dicionário de um ajuste, macros de texto em `SecTrustSettings.h`.
const POLITICA: &CStr = c"kSecTrustSettingsPolicy";
const RESULTADO: &CStr = c"kSecTrustSettingsResult";
const CONDICOES: [&CStr; 4] = [
    c"kSecTrustSettingsApplication",
    c"kSecTrustSettingsPolicyString",
    c"kSecTrustSettingsKeyUsage",
    c"kSecTrustSettingsAllowedError",
];

/// Um objeto do CoreFoundation que é nosso, solto no fim.
struct Dono(Referencia);

impl Drop for Dono {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: a referência é nossa e é solta uma vez.
            unsafe { CFRelease(self.0) }
        }
    }
}

fn texto(valor: &CStr) -> Dono {
    // SAFETY: o texto termina em NUL.
    Dono(unsafe { CFStringCreateWithCString(ptr::null(), valor.as_ptr(), UTF8) })
}

/// # Safety
/// `lista` é um CFArray válido enquanto o resultado é usado.
unsafe fn itens(lista: Referencia) -> impl Iterator<Item = Referencia> {
    // SAFETY: pelo contrato da função.
    let quantos = unsafe { CFArrayGetCount(lista) };
    // SAFETY: idem, com o índice dentro da lista.
    (0..quantos).map(move |i| unsafe { CFArrayGetValueAtIndex(lista, i) })
}

/// Os certificados com ajuste de confiança no Mac, cada um uma vez, com os ajustes de cada domínio.
pub fn ler() -> Result<Vec<Certificado>, String> {
    let mut certificados: Vec<Certificado> = Vec::new();
    let mut achados = std::collections::HashMap::new();
    for (dominio, numero) in DOMINIOS {
        let mut lista = Dono(ptr::null());
        // SAFETY: `lista` é um lugar válido para a referência, que passa a ser nossa.
        match unsafe { SecTrustSettingsCopyCertificates(numero, &mut lista.0) } {
            0 => {}
            // O sistema sempre tem os dele: sem eles, o macOS não respondeu, como dentro do sandbox.
            SEM_AJUSTES if dominio != Dominio::Sistema => continue,
            erro => {
                return Err(format!(
                    "o macOS não disse em que autoridades certificadoras confia: erro {erro}"
                ));
            }
        }
        // SAFETY: a lista é um CFArray de certificados, viva até o fim da volta.
        for certificado in unsafe { itens(lista.0) } {
            let der = conteudo(certificado);
            let i = *achados.entry(der.clone()).or_insert_with(|| {
                certificados.push(Certificado {
                    der,
                    ajustes: Vec::new(),
                });
                certificados.len() - 1
            });
            // Os do sistema são as raízes da Apple, sem ajuste a ler: perguntar por cada uma dobraria o
            // tempo de abrir o app.
            let linhas = match dominio {
                Dominio::Sistema => Vec::new(),
                _ => ajustes_de(certificado, numero)?,
            };
            certificados[i].ajustes.push((dominio, linhas));
        }
    }
    Ok(certificados)
}

fn conteudo(certificado: Referencia) -> Vec<u8> {
    // SAFETY: o certificado é válido, e os dados são copiados antes de ser soltos.
    unsafe {
        let dados = Dono(SecCertificateCopyData(certificado));
        let tamanho = CFDataGetLength(dados.0) as usize;
        std::slice::from_raw_parts(CFDataGetBytePtr(dados.0), tamanho).to_vec()
    }
}

fn ajustes_de(certificado: Referencia, dominio: u32) -> Result<Vec<Ajuste>, String> {
    let mut lista = Dono(ptr::null());
    // SAFETY: o certificado é válido e `lista` é um lugar para a referência, que passa a ser nossa.
    match unsafe { SecTrustSettingsCopyTrustSettings(certificado, dominio, &mut lista.0) } {
        // SAFETY: a lista é um CFArray de dicionários, viva durante a leitura.
        0 => Ok(unsafe { itens(lista.0) }.map(ajuste).collect()),
        erro => Err(format!(
            "o macOS não disse como confia numa autoridade certificadora: erro {erro}"
        )),
    }
}

/// O que uma linha do ajuste diz sobre TLS.
fn ajuste(linha: Referencia) -> Ajuste {
    // SAFETY: a linha é um CFDictionary válido durante a chamada, e a chave também.
    let valor = |chave: &CStr| unsafe { CFDictionaryGetValue(linha, texto(chave).0) };
    let politica = valor(POLITICA);
    if !politica.is_null() && !vale_para_tls(politica) {
        return Ajuste::NaoDiz;
    }
    let numero = valor(RESULTADO);
    let mut resultado = CONFIAR_NA_RAIZ;
    if !numero.is_null() {
        // SAFETY: o valor é um CFNumber, lido para um inteiro do tipo pedido.
        unsafe { CFNumberGetValue(numero, INTEIRO_DE_32_BITS, (&raw mut resultado).cast()) };
    }
    let em_parte = CONDICOES.iter().any(|c| !valor(c).is_null());
    match resultado {
        RECUSAR => Ajuste::Recusar,
        CONFIAR_NA_RAIZ | CONFIAR_COMO_RAIZ if em_parte => Ajuste::ConfiarEmParte,
        CONFIAR_NA_RAIZ | CONFIAR_COMO_RAIZ => Ajuste::Confiar,
        _ => Ajuste::NaoDiz,
    }
}

/// A de TLS e a básica, que é de qualquer uso.
fn vale_para_tls(politica: Referencia) -> bool {
    // SAFETY: a política é um SecPolicy válido; o dicionário é nosso e vive durante as comparações, e as
    // constantes são do framework.
    unsafe {
        let propriedades = Dono(SecPolicyCopyProperties(politica));
        let oid = CFDictionaryGetValue(propriedades.0, kSecPolicyOid);
        !oid.is_null()
            && (CFEqual(oid, kSecPolicyAppleSSL) != 0
                || CFEqual(oid, kSecPolicyAppleX509Basic) != 0)
    }
}

pub struct DoSistema;

impl Resumos for DoSistema {
    fn md5(dados: &[u8]) -> [u8; 16] {
        let mut resumo = [0; 16];
        // SAFETY: os dados têm o tamanho dito, e o resumo, os 16 bytes do MD5.
        unsafe {
            CC_MD5(
                dados.as_ptr().cast(),
                dados.len() as u32,
                resumo.as_mut_ptr(),
            )
        };
        resumo
    }

    fn sha256(dados: &[u8]) -> [u8; 32] {
        let mut resumo = [0; 32];
        // SAFETY: os dados têm o tamanho dito, e o resumo, os 32 bytes do SHA-256.
        unsafe {
            CC_SHA256(
                dados.as_ptr().cast(),
                dados.len() as u32,
                resumo.as_mut_ptr(),
            )
        };
        resumo
    }
}
