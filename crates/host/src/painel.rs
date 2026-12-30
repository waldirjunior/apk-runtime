// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela do APK Runtime (ADR 0049): desenha a `Tela`, que é só dado, e devolve o que a pessoa fez. O
//! que a tela diz e o que cada botão faz é do `Conteudo`, que o Instalador entrega. Desenhar é da feature
//! `app`; a tela e as ações, não.

use std::path::PathBuf;
#[cfg(feature = "app")]
use std::{
    ffi::{CStr, c_char, c_int},
    io,
    path::Path,
    sync::Arc,
};

#[cfg(feature = "app")]
use crate::{exportacoes_do_hospedeiro::copiar_texto, lancamento};

#[cfg(feature = "app")]
#[cfg_attr(target_os = "macos", path = "painel/macos.rs")]
#[cfg_attr(target_os = "linux", path = "painel/linux.rs")]
#[cfg_attr(target_os = "windows", path = "painel/windows.rs")]
mod do_sistema;

#[cfg(all(test, feature = "app"))]
#[path = "painel/linux.rs"]
mod no_linux;

/// O que a janela mostra e a quem ela devolve o que a pessoa fez. Chamado na thread da janela: não
/// demora.
pub trait Conteudo: Send + Sync + 'static {
    fn tela(&self) -> Tela;
    /// Falso se não era a hora: nada muda.
    fn fazer(&self, acao: Acao) -> bool;
    /// A pessoa quer fechar a janela. Falso se um trabalho que não pode parar no meio está em curso: ela
    /// fecha quando ele sair da tela, a não ser que ele falhe, e aí o aviso é lido antes.
    fn encerrar(&self) -> bool;
    /// O arquivo com as licenças e os avisos de tudo o que o programa leva.
    fn licencas(&self) -> PathBuf;
}

/// Abre a janela, na thread principal do processo, e fica nela até a pessoa a fechar. A `de_teste` não
/// aparece, não toma o foco e obedece ao que o teste escreve na entrada padrão.
#[cfg(feature = "app")]
pub fn abrir(conteudo: Arc<dyn Conteudo>, de_teste: bool) -> io::Result<()> {
    do_sistema::abrir(conteudo, de_teste)
}

/// Há uma tela nova. Chamado de qualquer thread, também antes de a janela existir.
#[cfg(feature = "app")]
pub fn mudou() {
    do_sistema::mudou();
}

/// Abre um app deste computador, como se a pessoa o abrisse, e espera ele começar.
#[cfg(feature = "app")]
pub fn abrir_app(app: &Path) -> Result<(), String> {
    do_sistema::abrir_app(app)
}

/// Se a pasta está num disco em que não se grava: o de um programa aberto direto do arquivo baixado.
#[cfg(feature = "app")]
pub fn so_de_leitura(pasta: &Path) -> io::Result<bool> {
    do_sistema::so_de_leitura(pasta)
}

/// Exporta em C (`include/host/painel.h`) uma função que abre a janela: recebe a pasta do Runtime que vem
/// com o programa, se há uma, as opções e se é de teste, e só volta quando a janela fecha.
#[cfg(feature = "app")]
#[macro_export]
macro_rules! exportar_janela {
    ($abrir:path) => {
        /// # Safety
        ///
        /// `do_programa` é um texto terminado em NUL ou nulo, `erro` tem espaço para `tamanho` bytes, maior
        /// que zero, e quem chama está na thread principal.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn janela_do_programa(
            do_programa: *const ::std::ffi::c_char,
            erro: *mut ::std::ffi::c_char,
            tamanho: usize,
        ) -> ::std::ffi::c_int {
            // SAFETY: pelo contrato da função.
            unsafe { $crate::painel::abrir_de_c($abrir, do_programa, None, erro, tamanho) }
        }

        /// # Safety
        ///
        /// O de `janela_do_programa`; `opcoes` tem `quantas` textos terminados em NUL.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn janela_do_programa_no_teste(
            do_programa: *const ::std::ffi::c_char,
            quantas: ::std::ffi::c_int,
            opcoes: *const *const ::std::ffi::c_char,
            erro: *mut ::std::ffi::c_char,
            tamanho: usize,
        ) -> ::std::ffi::c_int {
            let opcoes = Some((quantas, opcoes));
            // SAFETY: pelo contrato da função.
            unsafe { $crate::painel::abrir_de_c($abrir, do_programa, opcoes, erro, tamanho) }
        }
    };
}

/// O que abre a janela: recebe o Runtime que vem com o programa, as opções e se é de teste.
#[cfg(feature = "app")]
pub type Abrir = fn(Option<&Path>, Vec<String>, bool) -> Result<(), String>;

/// O corpo das funções de `exportar_janela`: zero, ou -1 com o motivo em `erro`. As opções são só as do
/// teste.
///
/// # Safety
///
/// O de cada uma delas.
#[cfg(feature = "app")]
pub unsafe fn abrir_de_c(
    abrir: Abrir,
    do_programa: *const c_char,
    opcoes: Option<(c_int, *const *const c_char)>,
    erro: *mut c_char,
    tamanho: usize,
) -> c_int {
    let de_teste = opcoes.is_some();
    let opcoes = opcoes.map_or_else(Vec::new, |(quantas, opcoes)| {
        let texto = |i| {
            // SAFETY: pelo contrato da função, `opcoes` tem `quantas` textos.
            unsafe { CStr::from_ptr(*opcoes.add(i)) }
        };
        let textos = (0..quantas as usize).map(texto);
        textos.map(|t| t.to_string_lossy().into_owned()).collect()
    });
    let do_programa = (!do_programa.is_null()).then(|| {
        // SAFETY: não nulo e, pelo contrato da função, terminado em NUL.
        lancamento::caminho(unsafe { CStr::from_ptr(do_programa) })
    });
    match abrir(do_programa, opcoes, de_teste) {
        Ok(()) => 0,
        Err(motivo) => {
            // SAFETY: pelo contrato da função.
            unsafe { copiar_texto(&motivo, erro, tamanho) };
            -1
        }
    }
}

/// O que a pessoa fez.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acao {
    /// Escolheu um arquivo ou o arrastou para a janela. `para` é o pacote do app em que ela pediu para
    /// atualizar, se foi de lá.
    Examinar {
        arquivo: PathBuf,
        para: Option<String>,
    },
    /// A janela abriu ou voltou para a frente: um app pode ter sido aberto ou fechado.
    Recarregar,
    Abrir(String),
    PedirVolta(String),
    PedirRemocao(String),
    /// O botão principal da folha com este número.
    Confirmar(u64),
    FecharFolha(u64),
    FecharAviso,
    /// Tentar outra vez o preparo que falhou.
    Preparar,
    /// Dizer de que endereço saem as versões novas do app.
    PedirLigacao(String),
    /// O que a pessoa escreveu no campo da folha com este número.
    Entender {
        folha: u64,
        endereco: String,
    },
    PedirDesligamento(String),
    /// Procurar uma versão nova do app no endereço dele.
    Procurar(String),
    /// Baixar a versão nova do app, para a pessoa a conferir.
    Baixar(String),
    ProcurarRuntime,
    AtualizarRuntime,
    /// Conferir o APK Runtime arquivo por arquivo, e refazê-lo se algum mudou.
    ConsertarRuntime,
    /// Pôr de volta a versão do APK Runtime que a pessoa usava, e que um conserto trocou por outra.
    ReporRuntime,
    /// Parar o trabalho em curso.
    Cancelar,
}

/// O que um botão pede: algo do painel, ou que a janela mostre a escolha de arquivo e mande o escolhido
/// em `Acao::Examinar`, com o mesmo `para`, ou o texto do campo da folha, em `Acao::Entender`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Comando {
    Fazer(Acao),
    EscolherArquivo {
        para: Option<String>,
    },
    /// O número é o da folha.
    EnviarCampo(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Botao {
    pub texto: String,
    pub comando: Comando,
    pub ligado: bool,
    /// Por que está desligado.
    pub motivo: Option<String>,
    /// Apaga algo que não volta.
    pub destrutivo: bool,
}

/// Tudo o que a janela mostra.
#[derive(Clone, Debug, PartialEq)]
pub struct Tela {
    pub escolher: Botao,
    pub apps: Vec<LinhaDeApp>,
    /// O que aparece no lugar da lista, quando não há nenhum app ou o APK Runtime ainda se prepara.
    pub centro: Option<Centro>,
    /// Que há uma versão mais nova do próprio APK Runtime.
    pub novidade: Option<Novidade>,
    /// Procurar uma versão mais nova do próprio APK Runtime, no menu do programa.
    pub procurar: Botao,
    /// Pôr de volta a versão do APK Runtime que a pessoa usava, no mesmo menu, enquanto dá.
    pub repor: Option<Botao>,
    /// Conferir e consertar o próprio APK Runtime, no mesmo menu.
    pub consertar: Botao,
    /// O que está sendo feito, enquanto dura.
    pub trabalho: Option<Andamento>,
    pub aviso: Option<Aviso>,
    /// O que está por cima da lista, à espera de uma resposta.
    pub folha: Option<Folha>,
    /// Se um arquivo arrastado para a janela seria aceito agora.
    pub aceita_arquivo: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Novidade {
    pub texto: String,
    pub botao: Botao,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Andamento {
    /// Não muda a cada passo, porque o leitor de tela o lê de novo quando muda.
    pub texto: String,
    /// Quanto já veio e de quanto, em palavras.
    pub quanto: Option<String>,
    /// Quanto já foi, de 0 a 1.
    pub fracao: Option<f64>,
    /// Com uma folha aberta, quem cancela é o botão dela.
    pub cancelar: Option<Botao>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinhaDeApp {
    pub pacote: String,
    pub nome: String,
    /// A versão e, se está aberto, que está.
    pub descricao: String,
    /// O que baixa a versão mais nova achada na Origem de versões do app, e diz qual é.
    pub novidade: Option<Botao>,
    pub icone: Option<Vec<u8>>,
    pub botoes: Vec<Botao>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Centro {
    pub simbolo: Simbolo,
    pub titulo: String,
    pub texto: String,
    /// Quanto já foi, de 0 a 1.
    pub fracao: Option<f64>,
    pub botao: Option<Botao>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Simbolo {
    App,
    Preparo,
    Falha,
}

/// Como terminou o último trabalho, ou o que a pessoa precisa saber.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aviso {
    pub texto: String,
    pub tipo: TipoDeAviso,
    pub fechar: Botao,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoDeAviso {
    /// O que a pessoa pediu está feito.
    Feito,
    Falha,
    /// Algo a saber, que ninguém pediu.
    Recado,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tom {
    Comum,
    Atencao,
    /// Por que não dá para seguir.
    Impede,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folha {
    pub titulo: String,
    pub icone: Option<Vec<u8>>,
    pub linhas: Vec<(Tom, String)>,
    /// Onde a pessoa escreve a resposta, se a folha pede uma.
    pub campo: Option<Campo>,
    /// O que só interessa a quem quer conferir: o nome e o valor.
    pub detalhes: Vec<(String, String)>,
    /// O que sai sem mudar nada e, se dá para seguir, o principal.
    pub botoes: Vec<Botao>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Campo {
    pub nome: String,
    /// O que aparece nele enquanto está vazio.
    pub exemplo: String,
}

#[cfg(all(test, feature = "app"))]
mod testes {
    use super::*;

    struct Vazio;

    impl Conteudo for Vazio {
        fn tela(&self) -> Tela {
            unreachable!("a janela que não existe não pede a tela")
        }

        fn fazer(&self, _acao: Acao) -> bool {
            false
        }

        fn encerrar(&self) -> bool {
            true
        }

        fn licencas(&self) -> PathBuf {
            unreachable!("a janela que não existe não mostra licenças")
        }
    }

    #[test]
    fn sem_a_janela_a_falta_dela_tem_nome() {
        let abrir = no_linux::abrir(Arc::new(Vazio), true).unwrap_err();
        assert!(abrir.to_string().starts_with("painel::abrir: não existe"));
        let app = no_linux::abrir_app(Path::new("/app")).unwrap_err();
        assert!(app.starts_with("painel::abrir_app: não existe"));
        let disco = no_linux::so_de_leitura(Path::new("/app")).unwrap_err();
        assert!(disco.to_string().starts_with("painel::so_de_leitura: não"));
    }

    #[test]
    #[should_panic(expected = "painel::mudou: não existe")]
    fn sem_a_janela_ninguem_a_avisa() {
        no_linux::mudou();
    }
}
