// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os nomes dos apps do Mac: o que o Finder mostra, no idioma do usuário, e os que o app diz ter.

use std::path::Path;

use objc2::rc::Retained;
use objc2_foundation::{NSDictionary, NSFileManager, NSString, NSStringCompareOptions, NSURL};

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    /// Lê o `Info.plist` do disco a cada vez. O `NSBundle` fica com o da primeira leitura até o fim do
    /// processo, e a janela do Instalador dura mais que um app no disco.
    fn CFBundleCopyInfoDictionaryInDirectory(pacote: *const NSURL) -> *mut NSDictionary;
}

pub fn nomes(app: &Path) -> Result<Vec<String>, String> {
    let caminho = app
        .to_str()
        .ok_or_else(|| format!("{}: caminho que não é UTF-8", app.display()))?;
    let caminho = NSString::from_str(caminho);
    let exibido = NSFileManager::defaultManager().displayNameAtPath(&caminho);
    let mut nomes = vec![exibido.to_string()];
    let pacote = NSURL::fileURLWithPath(&caminho);
    // SAFETY: o NSURL e o NSDictionary são os mesmos objetos para a CoreFoundation, e a função devolve nulo
    // ou um dicionário que passa a ser de quem a chamou.
    let lista = unsafe { Retained::from_raw(CFBundleCopyInfoDictionaryInDirectory(&*pacote)) };
    for chave in ["CFBundleDisplayName", "CFBundleName"] {
        let nome = lista.as_ref().and_then(|lista| {
            let nome = lista.objectForKey(&NSString::from_str(chave))?;
            nome.downcast::<NSString>().ok()
        });
        nomes.extend(nome.map(|n| n.to_string()));
    }
    Ok(nomes)
}

pub fn dobrar(nome: &str) -> Result<String, String> {
    let sem_distinguir = NSStringCompareOptions::CaseInsensitiveSearch
        | NSStringCompareOptions::DiacriticInsensitiveSearch
        | NSStringCompareOptions::WidthInsensitiveSearch;
    let dobrado = NSString::from_str(nome).stringByFoldingWithOptions_locale(sem_distinguir, None);
    Ok(dobrado.to_string())
}
