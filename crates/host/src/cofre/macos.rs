// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O item do Keychain com a chave mestra, pela Security.

use std::ffi::{CString, c_char, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSArray, NSData, NSMutableData, NSMutableDictionary, NSNumber, NSString};

use super::{Chave, Chaveiro, TAMANHO, zerar};

const CONTA: &str = "chave-mestra";
/// O serviço do item com a chave que assina as versões do Runtime.
const DAS_VERSOES: &str = "apkruntime.versoes";
const NAO_EXISTE: i32 = -25300; // errSecItemNotFound
const DESTRANCADO: u32 = 1; // kSecUnlockStateStatus

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecClass: &'static NSString;
    static kSecClassGenericPassword: &'static NSString;
    static kSecAttrService: &'static NSString;
    static kSecAttrAccount: &'static NSString;
    static kSecAttrLabel: &'static NSString;
    static kSecValueData: &'static NSString;
    static kSecReturnData: &'static NSString;
    static kSecReturnRef: &'static NSString;
    static kSecMatchSearchList: &'static NSString;
    static kSecUseKeychain: &'static NSString;

    fn SecItemCopyMatching(pedido: *const c_void, resultado: *mut *mut c_void) -> i32;
    fn SecItemAdd(item: *const c_void, resultado: *mut *mut c_void) -> i32;
    fn SecCopyErrorMessageString(estado: i32, reservado: *mut c_void) -> *mut NSString;
    fn SecKeychainOpen(caminho: *const c_char, chaveiro: *mut *mut AnyObject) -> i32;
    fn SecKeychainCopyDefault(chaveiro: *mut *mut AnyObject) -> i32;
    fn SecKeychainGetStatus(chaveiro: *const AnyObject, estado: *mut u32) -> i32;
    fn SecKeychainItemDelete(item: *const AnyObject) -> i32;
    fn SecKeychainSetUserInteractionAllowed(permitida: u8) -> i32;
}

fn erro(acao: &str, estado: i32) -> String {
    // SAFETY: devolve nulo ou um texto novo, que passa a ser desta função.
    let texto = unsafe { Retained::from_raw(SecCopyErrorMessageString(estado, ptr::null_mut())) };
    let texto = texto.map(|t| t.to_string()).unwrap_or_default();
    format!("{acao}: {texto} ({estado})")
}

/// O chaveiro que as chamadas usam, sempre um só: o item não é procurado em outros. `pergunta` diz se o
/// macOS pode pedir a senha ou a permissão a quem está no Mac.
fn abrir(chaveiro: &Chaveiro, pergunta: bool) -> Result<Retained<AnyObject>, String> {
    // SAFETY: só muda, neste processo, se a Security pode abrir diálogo.
    unsafe { SecKeychainSetUserInteractionAllowed(pergunta.into()) };
    let mut aberto = ptr::null_mut();
    let estado = match chaveiro {
        // SAFETY: `aberto` recebe um objeto que passa a ser desta função.
        Chaveiro::DoUsuario => unsafe { SecKeychainCopyDefault(&mut aberto) },
        Chaveiro::Arquivo(arquivo) => {
            let caminho = caminho(arquivo)?;
            // SAFETY: como acima, e o caminho termina em NUL.
            unsafe { SecKeychainOpen(caminho.as_ptr(), &mut aberto) }
        }
    };
    // SAFETY: nulo ou o objeto novo de uma das duas chamadas.
    unsafe { Retained::from_raw(aberto) }
        .filter(|_| estado == 0)
        .ok_or_else(|| erro("o chaveiro não abriu", estado))
}

fn caminho(arquivo: &Path) -> Result<CString, String> {
    CString::new(arquivo.as_os_str().as_bytes())
        .map_err(|_| "NUL no caminho do chaveiro".to_owned())
}

type Item = NSMutableDictionary<NSString, AnyObject>;

fn item(servico: &str) -> Retained<Item> {
    let item = Item::new();
    // SAFETY: as chaves são constantes da Security, textos que vivem o processo inteiro.
    unsafe {
        item.insert(kSecClass, kSecClassGenericPassword);
        item.insert(kSecAttrService, &NSString::from_str(servico));
        item.insert(kSecAttrAccount, &NSString::from_str(CONTA));
    }
    item
}

/// O item do chaveiro, na forma que `resposta` diz: os dados ou a referência dele.
fn procurar<T: objc2::Message>(
    servico: &str,
    chaveiro: &AnyObject,
    resposta: &'static NSString,
) -> (i32, Option<Retained<T>>) {
    let pedido = item(servico);
    // SAFETY: como em `item`.
    unsafe {
        pedido.insert(resposta, &NSNumber::new_bool(true));
        pedido.insert(kSecMatchSearchList, &NSArray::from_slice(&[chaveiro]));
    }
    let mut achado: *mut c_void = ptr::null_mut();
    // SAFETY: o pedido é um dicionário, que é o mesmo objeto para a CoreFoundation; `achado` recebe
    // nulo ou um objeto novo do tipo que a resposta pede, que passa a ser desta função.
    unsafe {
        let estado = SecItemCopyMatching(Retained::as_ptr(&pedido).cast(), &mut achado);
        (estado, Retained::from_raw(achado.cast::<T>()))
    }
}

fn ler_item(servico: &str, chaveiro: &AnyObject) -> Result<Chave, String> {
    // SAFETY: constante da Security.
    let (estado, dados) = procurar::<NSData>(servico, chaveiro, unsafe { kSecReturnData });
    if let (0, Some(dados)) = (estado, dados) {
        // SAFETY: os bytes só são lidos enquanto o objeto, que ninguém muda, vive.
        return Chave::de(unsafe { dados.as_bytes_unchecked() })
            .ok_or_else(|| "a chave mestra no Keychain não tem 32 bytes".to_owned());
    }
    if estado == NAO_EXISTE {
        return Err(
            "a chave mestra que fez as chaves guardadas do app não está mais no Keychain"
                .to_owned(),
        );
    }
    let mut situacao = 0;
    // SAFETY: o chaveiro é válido, e `situacao` recebe o estado dele.
    let consultado = unsafe { SecKeychainGetStatus(chaveiro, &mut situacao) };
    Err(if consultado == 0 && situacao & DESTRANCADO == 0 {
        erro("o chaveiro está trancado", estado)
    } else {
        erro(
            "o Keychain não entrega a chave mestra a este Lançador, que não é o que a criou; uma \
             versão do APK Runtime com outro programa de Lançador o refaz assim",
            estado,
        )
    })
}

fn trocar_item(servico: &str, chaveiro: &AnyObject) -> Result<Chave, String> {
    loop {
        // SAFETY: constante da Security.
        let (estado, achado) = procurar::<AnyObject>(servico, chaveiro, unsafe { kSecReturnRef });
        let apagado = match (estado, achado) {
            (NAO_EXISTE, _) => break,
            // SAFETY: a referência é de um item do chaveiro.
            (0, Some(achado)) => unsafe { SecKeychainItemDelete(&*achado) },
            (estado, _) => estado,
        };
        if apagado != 0 {
            return Err(erro(
                "a chave mestra de antes não saiu do Keychain",
                apagado,
            ));
        }
    }
    criar_item(servico, "APK Runtime: chaves do app", chaveiro)
}

fn criar_item(servico: &str, rotulo: &str, chaveiro: &AnyObject) -> Result<Chave, String> {
    let chave = Chave::com(|lugar| {
        // SAFETY: `lugar` tem TAMANHO bytes, menos que os 256 que a função aceita.
        match unsafe { libc::getentropy(lugar.as_mut_ptr().cast(), TAMANHO) } {
            0 => Ok(()),
            _ => Err(format!(
                "bytes aleatórios: {}",
                std::io::Error::last_os_error()
            )),
        }
    })?;
    let novo = item(servico);
    // Um que se muda, para esta cópia ser zerada depois.
    let copia = NSMutableData::with_bytes(&*chave);
    // SAFETY: como em `item`; o dicionário é o mesmo objeto para a CoreFoundation, e o item criado
    // não é pedido de volta.
    let estado = unsafe {
        novo.insert(kSecAttrLabel, &NSString::from_str(rotulo));
        novo.insert(kSecValueData, &copia);
        novo.insert(kSecUseKeychain, chaveiro);
        SecItemAdd(Retained::as_ptr(&novo).cast(), ptr::null_mut())
    };
    // SAFETY: a chamada já voltou, e ninguém mais lê nem muda o objeto.
    zerar(unsafe { copia.as_mut_bytes_unchecked() });
    match estado {
        0 => Ok(chave),
        _ => Err(erro("a chave não entrou no Keychain", estado)),
    }
}

/// A chave mestra do app, do item que já está no Keychain. O macOS só o entrega à identidade que o
/// criou. Nada aqui, nem em `criar`, pergunta ao usuário: o que pediria um diálogo volta como erro.
pub fn ler(servico: &str, chaveiro: &Chaveiro) -> Result<Chave, String> {
    abrir(chaveiro, false).and_then(|c| ler_item(servico, &c))
}

/// Uma chave mestra nova, no lugar de qualquer item que já estivesse lá. Só para um app sem chaves
/// guardadas: as que a anterior fez não abrem com esta.
pub fn criar(servico: &str, chaveiro: &Chaveiro) -> Result<Chave, String> {
    abrir(chaveiro, false).and_then(|c| trocar_item(servico, &c))
}

/// A chave que assina as versões do APK Runtime. O macOS só a entrega sem perguntar ao programa que a criou, e
/// recompilado ele já é outro. Quem publica está no Mac, e `pergunta` deixa o macOS perguntar a ele.
pub fn ler_a_das_versoes(chaveiro: &Chaveiro, pergunta: bool) -> Result<Chave, String> {
    let aberto = abrir(chaveiro, pergunta)?;
    // SAFETY: constante da Security.
    let (estado, dados) = procurar::<NSData>(DAS_VERSOES, &aberto, unsafe { kSecReturnData });
    match (estado, dados) {
        (0, Some(dados)) => {
            // SAFETY: os bytes só são lidos enquanto o objeto, que ninguém muda, vive.
            Chave::de(unsafe { dados.as_bytes_unchecked() })
                .ok_or_else(|| "a chave das versões no chaveiro não tem 32 bytes".to_owned())
        }
        (NAO_EXISTE, _) => Err("o chaveiro não tem a chave das versões".to_owned()),
        (estado, _) => Err(erro("o chaveiro não entrega a chave das versões", estado)),
    }
}

/// Uma chave nova para assinar as versões. A que já existe fica: perdê-la deixaria os Runtimes instalados sem
/// atualização.
pub fn criar_a_das_versoes(chaveiro: &Chaveiro, pergunta: bool) -> Result<Chave, String> {
    let aberto = abrir(chaveiro, pergunta)?;
    // SAFETY: constante da Security.
    match procurar::<AnyObject>(DAS_VERSOES, &aberto, unsafe { kSecReturnRef }) {
        (NAO_EXISTE, _) => criar_item(DAS_VERSOES, "APK Runtime: assinatura das versões", &aberto),
        (0, _) => Err("o chaveiro já tem a chave das versões".to_owned()),
        (estado, _) => Err(erro("o chaveiro não foi consultado", estado)),
    }
}
