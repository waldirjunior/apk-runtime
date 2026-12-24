// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O sandbox de um app (ADR 0029): um perfil do próprio Runtime, que o processo do app aplica a si
//! mesmo antes de carregar a VM. Vale até o fim do processo, e os processos filhos o herdam.

use std::path::{Path, PathBuf};

/// O que o processo do app alcança. Os caminhos são os reais, sem link no meio: é por eles que o
/// macOS compara.
pub struct Alcance<'a> {
    pub runtime: &'a Path,
    pub instalacao: &'a Path,
    pub temporaria: &'a Path,
    pub lancador: &'a Path,
    pub pacote: &'a str,
    /// Pastas a mais, só para leitura, que as opções dos testes mostram ao app.
    pub leitura: &'a [PathBuf],
    /// Se outro programa do Mac, com a permissão do usuário, lê e aciona a janela.
    pub acessibilidade: bool,
}

#[cfg(target_os = "macos")]
const PERFIL: &str = include_str!("sandbox/perfil.sb");

/// Quem lê a janela é atendido pelo processo do app, que pergunta a este serviço se o leitor tem a
/// permissão do usuário e, sem resposta, recusa. Só para os testes: por ele o app também pode pedir a
/// gravação de tela e o monitoramento de entrada (docs/pesquisa/sandbox-no-macos.md).
#[cfg(target_os = "macos")]
const ACESSIBILIDADE: &str = "(allow mach-lookup (global-name \"com.apple.tccd.system\"))\n";

/// Fecha o processo no perfil. Não há volta.
#[cfg(target_os = "macos")]
pub fn aplicar(alcance: &Alcance) -> Result<(), String> {
    use std::ffi::{CStr, CString, c_char, c_int};
    use std::os::unix::ffi::OsStrExt;
    use std::ptr;

    unsafe extern "C" {
        /// Da libsystem_sandbox, sem cabeçalho público: o perfil, os sinalizadores (nenhum), os
        /// parâmetros em pares de nome e valor terminados em nulo, e onde pôr o erro.
        fn sandbox_init_with_parameters(
            perfil: *const c_char,
            sinalizadores: u64,
            parametros: *const *const c_char,
            erro: *mut *mut c_char,
        ) -> c_int;
        fn sandbox_free_error(erro: *mut c_char);
    }

    let mut perfil = PERFIL.to_owned();
    if alcance.acessibilidade {
        perfil += ACESSIBILIDADE;
    }
    let mut valores: Vec<(String, Vec<u8>)> = [
        ("RUNTIME", alcance.runtime),
        ("INSTALACAO", alcance.instalacao),
        ("TEMPORARIA", alcance.temporaria),
        ("LANCADOR", alcance.lancador),
    ]
    .into_iter()
    .map(|(nome, caminho)| (nome.to_owned(), caminho.as_os_str().as_bytes().to_vec()))
    .collect();
    let identificador = instalacao::identificador_do_lancador(alcance.pacote);
    valores.push(("IDENTIFICADOR".to_owned(), identificador.into_bytes()));
    for (i, pasta) in alcance.leitura.iter().enumerate() {
        perfil += &format!(
            "(allow file-read* (subpath (param \"LEITURA{i}\")))\n\
             (allow file-read-metadata (path-ancestors (param \"LEITURA{i}\")))\n"
        );
        valores.push((format!("LEITURA{i}"), pasta.as_os_str().as_bytes().to_vec()));
    }

    let texto = |bytes: Vec<u8>| CString::new(bytes).map_err(|_| "NUL num caminho".to_owned());
    let perfil = texto(perfil.into_bytes())?;
    let mut textos = Vec::with_capacity(2 * valores.len());
    for (nome, valor) in valores {
        textos.push(texto(nome.into_bytes())?);
        textos.push(texto(valor)?);
    }
    let mut parametros: Vec<*const c_char> = textos.iter().map(|t| t.as_ptr()).collect();
    parametros.push(ptr::null());
    let mut erro = ptr::null_mut();
    // SAFETY: os textos terminam em NUL e vivem até o fim da chamada, a lista termina em nulo, e
    // `erro` é um lugar válido para o ponteiro que a função devolve.
    let resultado =
        unsafe { sandbox_init_with_parameters(perfil.as_ptr(), 0, parametros.as_ptr(), &mut erro) };
    if resultado == 0 {
        return Ok(());
    }
    if erro.is_null() {
        return Err("o macOS recusou o sandbox do app, sem dizer por quê".to_owned());
    }
    // SAFETY: na falha, `erro` é um texto terminado em NUL, liberado uma vez depois de copiado.
    let motivo = unsafe {
        let motivo = CStr::from_ptr(erro).to_string_lossy().into_owned();
        sandbox_free_error(erro);
        motivo
    };
    Err(format!("o macOS recusou o sandbox do app: {motivo}"))
}
