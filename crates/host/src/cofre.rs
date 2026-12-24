// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A chave mestra do cofre de chaves de um app (Degrau 5, D5.5; ADR 0030): 32 bytes aleatórios num
//! item do Keychain, cujo serviço é o identificador do Lançador. É lida antes de o processo trocar o
//! ambiente, porque o macOS acha o chaveiro do usuário pelo HOME, e antes de ele se fechar no sandbox,
//! que não alcança o Keychain. Fica aqui até o serviço do cofre a tirar.

use std::path::PathBuf;
use std::sync::Mutex;

pub const TAMANHO: usize = 32;
pub type Chave = [u8; TAMANHO];

/// O Keychain em que o item fica.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chaveiro {
    /// O padrão do usuário.
    DoUsuario,
    /// Um arquivo de chaveiro, para os testes.
    Arquivo(PathBuf),
}

static ABERTA: Mutex<Option<Result<Chave, String>>> = Mutex::new(None);

/// Guarda a chave lida, ou o motivo de não haver.
pub fn guardar(chave: Result<Chave, String>) {
    *ABERTA.lock().unwrap_or_else(|e| e.into_inner()) = Some(chave);
}

/// A chave guardada, que sai uma vez só. O motivo de não haver fica.
pub fn tirar() -> Result<Chave, String> {
    let mut aberta = ABERTA.lock().unwrap_or_else(|e| e.into_inner());
    let resposta = match &*aberta {
        Some(resposta) => resposta.clone(),
        None => return Err("o app não foi aberto pelo Lançador dele".to_owned()),
    };
    if let Some(Ok(guardada)) = &mut *aberta {
        apagar(guardada);
        *aberta = Some(Err("a chave mestra já saiu".to_owned()));
    }
    resposta
}

/// Zera a chave, de um jeito que o compilador não tira por ela não ser lida depois.
pub fn apagar(chave: &mut Chave) {
    for byte in chave {
        // SAFETY: a referência é válida e exclusiva.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

/// A chave mestra do app, do item que já está no Keychain. O macOS só o entrega à identidade que o
/// criou. Nada aqui, nem em `criar`, pergunta ao usuário: o que pediria um diálogo volta como erro.
#[cfg(target_os = "macos")]
pub fn ler(servico: &str, chaveiro: &Chaveiro) -> Result<Chave, String> {
    macos::abrir(chaveiro).and_then(|c| macos::ler(servico, &c))
}

/// Uma chave mestra nova, no lugar de qualquer item que já estivesse lá. Só para um app sem chaves
/// guardadas: as que a anterior fez não abrem com esta.
#[cfg(target_os = "macos")]
pub fn criar(servico: &str, chaveiro: &Chaveiro) -> Result<Chave, String> {
    macos::abrir(chaveiro).and_then(|c| macos::criar(servico, &c))
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{CString, c_char, c_void};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSData, NSMutableDictionary, NSNumber, NSString};

    use super::{Chave, Chaveiro, TAMANHO};

    const CONTA: &str = "chave-mestra";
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
        let texto =
            unsafe { Retained::from_raw(SecCopyErrorMessageString(estado, ptr::null_mut())) };
        let texto = texto.map(|t| t.to_string()).unwrap_or_default();
        format!("{acao}: {texto} ({estado})")
    }

    /// O chaveiro que as chamadas usam, sempre um só: o item não é procurado em outros.
    pub fn abrir(chaveiro: &Chaveiro) -> Result<Retained<AnyObject>, String> {
        // SAFETY: só muda, neste processo, se a Security pode abrir diálogo.
        unsafe { SecKeychainSetUserInteractionAllowed(0) };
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

    pub fn ler(servico: &str, chaveiro: &AnyObject) -> Result<Chave, String> {
        // SAFETY: constante da Security.
        let (estado, dados) = procurar::<NSData>(servico, chaveiro, unsafe { kSecReturnData });
        if let (0, Some(dados)) = (estado, dados) {
            // SAFETY: os bytes só são lidos enquanto o objeto, que ninguém muda, vive.
            return Chave::try_from(unsafe { dados.as_bytes_unchecked() })
                .map_err(|_| "a chave mestra no Keychain não tem 32 bytes".to_owned());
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

    pub fn criar(servico: &str, chaveiro: &AnyObject) -> Result<Chave, String> {
        loop {
            // SAFETY: constante da Security.
            let (estado, achado) =
                procurar::<AnyObject>(servico, chaveiro, unsafe { kSecReturnRef });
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
        let mut chave = [0; TAMANHO];
        // SAFETY: `chave` tem TAMANHO bytes, menos que os 256 que a função aceita.
        if unsafe { libc::getentropy(chave.as_mut_ptr().cast(), TAMANHO) } != 0 {
            return Err(format!(
                "bytes aleatórios: {}",
                std::io::Error::last_os_error()
            ));
        }
        let novo = item(servico);
        // SAFETY: como em `item`; o dicionário é o mesmo objeto para a CoreFoundation, e o item criado
        // não é pedido de volta.
        let estado = unsafe {
            novo.insert(
                kSecAttrLabel,
                &NSString::from_str("APK Runtime: chaves do app"),
            );
            novo.insert(kSecValueData, &NSData::with_bytes(&chave));
            novo.insert(kSecUseKeychain, chaveiro);
            SecItemAdd(Retained::as_ptr(&novo).cast(), ptr::null_mut())
        };
        if estado == 0 {
            return Ok(chave);
        }
        super::apagar(&mut chave);
        Err(erro("a chave mestra não entrou no Keychain", estado))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_chave_sai_uma_vez_e_a_falta_dela_tem_sempre_o_mesmo_motivo() {
        assert!(tirar().unwrap_err().contains("Lançador"));
        guardar(Ok([7; TAMANHO]));
        assert_eq!(tirar(), Ok([7; TAMANHO]));
        assert_eq!(tirar(), Err("a chave mestra já saiu".to_owned()));
        guardar(Err("motivo".to_owned()));
        assert_eq!(tirar(), Err("motivo".to_owned()));
        assert_eq!(tirar(), Err("motivo".to_owned()));
    }

    #[test]
    fn a_chave_apagada_fica_zerada() {
        let mut chave = [7; TAMANHO];
        apagar(&mut chave);
        assert_eq!(chave, [0; TAMANHO]);
    }
}
