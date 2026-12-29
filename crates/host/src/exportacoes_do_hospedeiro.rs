// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C de `include/host/hospedeiro.h`: o hospedeiro da janela do processo, para o
//! executável do processo do app (glue/processo) e para a cola de JNI (glue/jni).

use std::ffi::{CStr, c_char};
use std::time::Duration;

use crate::constantes;
use crate::hospedeiro::eventos::{AcaoDoBotao, Evento};
use crate::hospedeiro::fechamento::{self, AoSair};
use crate::hospedeiro::janelas::{JanelaDoApp, Retangulo};
use crate::hospedeiro::{
    self, CamadaFilha, EntradaSintetica, Hospedeiro, Imagem, Modificadoras, Modo, Superficie, Tela,
};
use crate::navegador::Recusa;

pub(crate) fn errno(erro: &std::io::Error) -> i32 {
    let hospedeiro = match erro.kind() {
        std::io::ErrorKind::TimedOut => libc::ETIMEDOUT,
        std::io::ErrorKind::ResourceBusy => libc::EBUSY,
        std::io::ErrorKind::InvalidInput => libc::EINVAL,
        std::io::ErrorKind::OutOfMemory => libc::ENOMEM,
        std::io::ErrorKind::Unsupported => libc::ENOTSUP,
        _ => erro.raw_os_error().unwrap_or(libc::EIO),
    };
    constantes::errno_para_android(hospedeiro)
}

/// Copia o texto para o buffer de quem chama, cortado no tamanho dele e terminado em NUL; devolve
/// o tamanho do texto inteiro.
///
/// # Safety
/// `destino` aponta para `tamanho` bytes graváveis, e `tamanho` é maior que zero.
pub(crate) unsafe fn copiar_texto(texto: &str, destino: *mut c_char, tamanho: usize) -> usize {
    let bytes = &texto.as_bytes()[..texto.len().min(tamanho - 1)];
    // SAFETY: cabem `bytes.len() + 1 <= tamanho` bytes em `destino`, pelo contrato da função.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(), destino, bytes.len());
        *destino.add(bytes.len()) = 0;
    }
    texto.len()
}

pub(crate) fn do_processo() -> &'static Hospedeiro {
    hospedeiro::do_processo().expect("hospedeiro de janela não iniciado no processo")
}

/// Inicia o hospedeiro no modo dado (`HOST_MODO_*`), na thread principal. Devolve 0, ou -1 com a
/// mensagem do motivo em `erro`.
///
/// # Safety
/// Chamada uma vez, antes da segunda thread do processo. `erro` aponta para `tamanho` bytes graváveis, e
/// `tamanho` é maior que zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_hospedeiro_iniciar(
    modo: i32,
    erro: *mut c_char,
    tamanho: usize,
) -> i32 {
    let resultado = Modo::de_numero(modo)
        .ok_or_else(|| std::io::Error::other(format!("modo de hospedeiro desconhecido: {modo}")))
        // SAFETY: pelo contrato da função.
        .and_then(|modo| unsafe { hospedeiro::iniciar(modo) });
    match resultado {
        Ok(()) => 0,
        Err(e) => {
            // SAFETY: pelo contrato da função.
            unsafe { copiar_texto(&e.to_string(), erro, tamanho) };
            -1
        }
    }
}

/// O laço da thread principal; não volta. O processo termina por `exit`.
#[unsafe(no_mangle)]
pub extern "C" fn host_hospedeiro_executar() -> ! {
    do_processo().executar()
}

#[repr(C)]
#[derive(Default)]
pub struct HostTela {
    largura_px: u32,
    altura_px: u32,
    densidade_dpi: u32,
    periodo_ns: i64,
    escura: bool,
}

impl From<Tela> for HostTela {
    fn from(tela: Tela) -> HostTela {
        HostTela {
            largura_px: tela.largura_px,
            altura_px: tela.altura_px,
            densidade_dpi: tela.densidade_dpi,
            periodo_ns: tela.periodo_ns,
            escura: tela.escura,
        }
    }
}

/// Preenche a tela da janela e devolve verdadeiro, ou devolve falso se o processo não tem
/// hospedeiro de janela.
///
/// # Safety
/// `saida` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_hospedeiro_tela(saida: *mut HostTela) -> bool {
    match hospedeiro::do_processo() {
        None => false,
        Some(h) => {
            // SAFETY: pelo contrato da função.
            unsafe { *saida = h.tela().into() };
            true
        }
    }
}

/// Abre a janela com o título e o ícone (PNG, ou nulo).
///
/// # Safety
/// `titulo` é um texto UTF-8 terminado em NUL; `icone` aponta para `tamanho` bytes legíveis ou é
/// nulo.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_hospedeiro_abrir_janela(
    titulo: *const c_char,
    icone: *const u8,
    tamanho: usize,
) {
    // SAFETY: pelo contrato da função.
    let titulo = unsafe { CStr::from_ptr(titulo) }.to_string_lossy();
    let icone = (!icone.is_null()).then(|| {
        // SAFETY: pelo contrato da função.
        unsafe { std::slice::from_raw_parts(icone, tamanho) }
    });
    do_processo().abrir_janela(&titulo, icone);
}

/// O título, o ícone e a visibilidade da janela, lidos dela; devolve o tamanho do texto inteiro.
///
/// # Safety
/// `destino` aponta para `tamanho` bytes graváveis, e `tamanho` é maior que zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_hospedeiro_descrever_janela(
    destino: *mut c_char,
    tamanho: usize,
) -> usize {
    // SAFETY: pelo contrato da função.
    unsafe { copiar_texto(&do_processo().descrever_janela(), destino, tamanho) }
}

#[unsafe(no_mangle)]
pub extern "C" fn host_hospedeiro_quadros_entregues() -> u64 {
    do_processo().quadros_entregues()
}

/// Copia o último quadro entregue à janela (RGBA, linhas contíguas) para `destino`, se couber.
/// Devolve 1 com o tamanho em `largura` e `altura`, 0 se nenhum quadro foi entregue, ou -1 se o
/// quadro não cabe (com o tamanho preenchido).
///
/// # Safety
/// `destino` aponta para `tamanho` bytes graváveis; `largura` e `altura` são graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_hospedeiro_copiar_ultimo_quadro(
    destino: *mut u8,
    tamanho: usize,
    largura: *mut u32,
    altura: *mut u32,
) -> i32 {
    let Some(imagem) = do_processo().copiar_ultimo_quadro() else {
        return 0;
    };
    // SAFETY: pelo contrato da função.
    unsafe { copiar_imagem(&imagem, destino, tamanho, largura, altura) }
}

/// Copia o que a janela mostra agora, com o fundo onde não há quadro, como
/// `host_hospedeiro_copiar_ultimo_quadro`.
///
/// # Safety
/// `destino` aponta para `tamanho` bytes graváveis; `largura` e `altura` são graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_hospedeiro_fotografar(
    destino: *mut u8,
    tamanho: usize,
    largura: *mut u32,
    altura: *mut u32,
) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe {
        copiar_imagem(
            &do_processo().fotografar(),
            destino,
            tamanho,
            largura,
            altura,
        )
    }
}

/// Copia a imagem para `destino`, se couber: 1, ou -1 se não cabe, com o tamanho preenchido nos
/// dois casos.
///
/// # Safety
/// `destino` aponta para `tamanho` bytes graváveis; `largura` e `altura` são graváveis.
unsafe fn copiar_imagem(
    imagem: &Imagem,
    destino: *mut u8,
    tamanho: usize,
    largura: *mut u32,
    altura: *mut u32,
) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe {
        *largura = imagem.largura;
        *altura = imagem.altura;
    }
    let pixels = &imagem.pixels;
    if pixels.len() > tamanho {
        return -1;
    }
    // SAFETY: cabem `pixels.len()` bytes em `destino`.
    unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), destino, pixels.len()) };
    1
}

const EVENTO_TOQUE: i32 = 0;
const EVENTO_FOCO: i32 = 1;
const EVENTO_TAMANHO: i32 = 2;
const EVENTO_TECLA: i32 = 3;
const EVENTO_TEXTO: i32 = 4;
const EVENTO_FECHAR: i32 = 5;
const EVENTO_ROLAGEM: i32 = 6;

#[repr(C)]
pub struct HostEvento {
    tipo: i32,
    /// O canal de entrada da janela do app a que o evento vai, ou 0.
    canal: u64,
    acao: i32,
    x: f32,
    y: f32,
    origem_x: f32,
    origem_y: f32,
    direita_px: i32,
    baixo_px: i32,
    instante_ns: i64,
    desceu_em_ns: i64,
    tela: HostTela,
    codigo: i32,
    modificadoras: i32,
    repeticao: i32,
    cancelada: bool,
    do_comando: bool,
    texto: *mut u16,
    tamanho_do_texto: usize,
}

impl HostEvento {
    fn novo(tipo: i32) -> HostEvento {
        HostEvento {
            tipo,
            canal: 0,
            acao: 0,
            x: 0.0,
            y: 0.0,
            origem_x: 0.0,
            origem_y: 0.0,
            direita_px: 0,
            baixo_px: 0,
            instante_ns: 0,
            desceu_em_ns: 0,
            tela: HostTela::default(),
            codigo: 0,
            modificadoras: 0,
            repeticao: 0,
            cancelada: false,
            do_comando: false,
            texto: std::ptr::null_mut(),
            tamanho_do_texto: 0,
        }
    }
}

impl From<Evento> for HostEvento {
    fn from(evento: Evento) -> HostEvento {
        match evento {
            Evento::Toque(toque) => HostEvento {
                acao: toque.acao as i32,
                x: toque.x,
                y: toque.y,
                origem_x: toque.origem_x,
                origem_y: toque.origem_y,
                instante_ns: toque.instante_ns,
                desceu_em_ns: toque.desceu_em_ns,
                ..HostEvento::novo(EVENTO_TOQUE)
            },
            Evento::Rolagem(rolagem) => HostEvento {
                x: rolagem.x,
                y: rolagem.y,
                origem_x: rolagem.origem_x,
                origem_y: rolagem.origem_y,
                direita_px: rolagem.direita_px,
                baixo_px: rolagem.baixo_px,
                modificadoras: rolagem.modificadoras,
                instante_ns: rolagem.instante_ns,
                ..HostEvento::novo(EVENTO_ROLAGEM)
            },
            Evento::Foco(foco) => HostEvento {
                acao: i32::from(foco),
                ..HostEvento::novo(EVENTO_FOCO)
            },
            Evento::Tamanho(tela) => HostEvento {
                tela: tela.into(),
                ..HostEvento::novo(EVENTO_TAMANHO)
            },
            Evento::Tecla(tecla) => HostEvento {
                acao: i32::from(!tecla.desce),
                codigo: tecla.codigo,
                modificadoras: tecla.modificadoras,
                repeticao: tecla.repeticao,
                cancelada: tecla.cancelada,
                do_comando: tecla.do_comando,
                instante_ns: tecla.instante_ns,
                desceu_em_ns: tecla.desceu_em_ns,
                ..HostEvento::novo(EVENTO_TECLA)
            },
            Evento::Texto(texto) => {
                let utf16: Box<[u16]> = texto.encode_utf16().collect();
                HostEvento {
                    tamanho_do_texto: utf16.len(),
                    texto: Box::into_raw(utf16).cast(),
                    ..HostEvento::novo(EVENTO_TEXTO)
                }
            }
            Evento::Fechar => HostEvento::novo(EVENTO_FECHAR),
        }
    }
}

/// O descritor pronto para leitura enquanto há evento da janela na fila.
#[unsafe(no_mangle)]
pub extern "C" fn host_eventos_descritor() -> i32 {
    do_processo().descritor_dos_eventos()
}

/// Tira o evento mais antigo da fila; falso sem nenhum.
///
/// # Safety
/// `saida` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_eventos_tirar(saida: *mut HostEvento) -> bool {
    match do_processo().tirar_evento() {
        None => false,
        Some(entrega) => {
            let evento = HostEvento {
                canal: entrega.canal.unwrap_or(0),
                ..entrega.evento.into()
            };
            // SAFETY: pelo contrato da função.
            unsafe { *saida = evento };
            true
        }
    }
}

/// Libera o texto de um evento de texto.
///
/// # Safety
/// `evento` veio de `host_eventos_tirar`, e o texto dele não é usado depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_evento_liberar(evento: *mut HostEvento) {
    // SAFETY: pelo contrato da função.
    let evento = unsafe { &mut *evento };
    if !evento.texto.is_null() {
        let texto = std::ptr::slice_from_raw_parts_mut(evento.texto, evento.tamanho_do_texto);
        // SAFETY: o ponteiro e o tamanho são os do Box que `HostEvento::from` entregou.
        drop(unsafe { Box::from_raw(texto) });
        evento.texto = std::ptr::null_mut();
    }
}

fn modificadoras_do_numero(bits: u32) -> Modificadoras {
    Modificadoras {
        shift: bits & 1 != 0,
        ctrl: bits & 2 != 0,
        alt: bits & 4 != 0,
        comando: bits & 8 != 0,
        caps_lock: false,
    }
}

/// Uma tecla feita pelo processo, para os testes: o código virtual do macOS, o texto que ela dá com
/// e sem as modificadoras, e as modificadoras (`HOST_MODIFICADORA_*`).
///
/// # Safety
/// `texto` e `sem_modificadoras` são textos UTF-8 terminados em NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_sintetizar_tecla(
    apertada: bool,
    codigo_do_macos: u16,
    texto: *const c_char,
    sem_modificadoras: *const c_char,
    modificadoras: u32,
) {
    // SAFETY: pelo contrato da função.
    let (texto, sem_modificadoras) =
        unsafe { (CStr::from_ptr(texto), CStr::from_ptr(sem_modificadoras)) };
    do_processo().sintetizar(EntradaSintetica::Tecla {
        apertada,
        codigo_do_macos,
        texto: texto.to_string_lossy().into_owned(),
        sem_modificadoras: sem_modificadoras.to_string_lossy().into_owned(),
        modificadoras: modificadoras_do_numero(modificadoras),
    });
}

/// As teclas modificadoras (`HOST_MODIFICADORA_*`) que ficam apertadas depois de uma delas mudar,
/// para os testes.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_modificadoras(modificadoras: u32) {
    do_processo().sintetizar(EntradaSintetica::Modificadoras(modificadoras_do_numero(
        modificadoras,
    )));
}

/// Um texto que outro app copiou, na área de transferência dos testes.
///
/// # Safety
/// `texto` é um texto UTF-8 terminado em NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_sintetizar_copiado(texto: *const c_char) {
    // SAFETY: pelo contrato da função.
    let texto = unsafe { CStr::from_ptr(texto) }.to_string_lossy();
    do_processo().sintetizar(EntradaSintetica::Copiado(texto.into_owned()));
}

/// Um número que muda a cada conteúdo novo da área de transferência.
#[unsafe(no_mangle)]
pub extern "C" fn host_area_de_transferencia_geracao() -> i64 {
    do_processo().area_de_transferencia().geracao()
}

/// Se a área de transferência tem texto, sem lê-lo.
#[unsafe(no_mangle)]
pub extern "C" fn host_area_de_transferencia_tem_texto() -> bool {
    do_processo().area_de_transferencia().tem_texto()
}

/// O texto da área de transferência em UTF-8, para `host_texto_liberar`, com o
/// tamanho dele, ou nulo. O sistema pode perguntar ao usuário se o app pode ler.
///
/// # Safety
/// `tamanho` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_area_de_transferencia_ler(tamanho: *mut usize) -> *mut u8 {
    let Some(texto) = do_processo().area_de_transferencia().ler() else {
        return std::ptr::null_mut();
    };
    let bytes = texto.into_bytes().into_boxed_slice();
    // SAFETY: pelo contrato da função.
    unsafe { *tamanho = bytes.len() };
    Box::into_raw(bytes).cast()
}

/// Troca o conteúdo da área de transferência pelo texto, ou o apaga com `texto` nulo, e devolve a
/// geração do novo.
///
/// # Safety
/// `texto` é nulo ou aponta para `tamanho` bytes em UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_area_de_transferencia_escrever(
    texto: *const u8,
    tamanho: usize,
) -> i64 {
    // SAFETY: pelo contrato da função.
    let texto = (!texto.is_null())
        .then(|| String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(texto, tamanho) }));
    do_processo()
        .area_de_transferencia()
        .escrever(texto.as_deref())
}

/// # Safety
/// `texto` e `tamanho` são os de `host_area_de_transferencia_ler`, e o texto não é usado depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_texto_liberar(texto: *mut u8, tamanho: usize) {
    let bytes = std::ptr::slice_from_raw_parts_mut(texto, tamanho);
    // SAFETY: o ponteiro e o tamanho são os do Box de `host_area_de_transferencia_ler`.
    drop(unsafe { Box::from_raw(bytes) });
}

/// Abre o endereço no navegador do Mac; 0, ou o motivo de não abrir (`HOST_RECUSA_*`).
///
/// # Safety
/// `endereco` aponta para `tamanho` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_abrir_endereco(endereco: *const u8, tamanho: usize) -> i32 {
    // SAFETY: pelo contrato da função.
    let bytes = unsafe { std::slice::from_raw_parts(endereco, tamanho) };
    let aberto = std::str::from_utf8(bytes)
        .map_err(|_| Recusa::Endereco)
        .and_then(|endereco| do_processo().abrir_endereco(endereco));
    aberto.map_or_else(|recusa| recusa as i32, |()| 0)
}

/// O último endereço mandado ao navegador, para os testes; devolve o tamanho dele, ou 0.
///
/// # Safety
/// `destino` tem espaço para `tamanho` bytes, maior que zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_ultimo_endereco(destino: *mut c_char, tamanho: usize) -> usize {
    let endereco = do_processo().ultimo_endereco().unwrap_or_default();
    // SAFETY: pelo contrato da função.
    unsafe { copiar_texto(&endereco, destino, tamanho) }
}

/// Texto pronto feito pelo processo, para os testes.
///
/// # Safety
/// `texto` é um texto UTF-8 terminado em NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_sintetizar_texto(texto: *const c_char) {
    // SAFETY: pelo contrato da função.
    let texto = unsafe { CStr::from_ptr(texto) }.to_string_lossy();
    do_processo().sintetizar(EntradaSintetica::Texto(texto.into_owned()));
}

/// O fim do app pedido pelo processo, para os testes: pelo botão de fechar da janela ou por sair do
/// app.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_fechar(sair: bool) {
    do_processo().sintetizar(if sair {
        EntradaSintetica::Sair
    } else {
        EntradaSintetica::FecharJanela
    });
}

/// O fim do app pedido pelo sistema, no fim da sessão do usuário, para os testes.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_fim_da_sessao() {
    do_processo().sintetizar(EntradaSintetica::FimDaSessao);
}

/// O pedido de abrir o app de novo que o sistema manda ao processo vivo, para os testes.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_reabrir() {
    do_processo().sintetizar(EntradaSintetica::Reabrir);
}

/// A thread principal para de vez, e com ela o motor das páginas, para os testes do prazo.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_principal_parada() {
    do_processo().sintetizar(EntradaSintetica::PrincipalParada);
}

/// Registra, uma vez, o que termina antes de o processo sair. A função recebe quantos milissegundos
/// tem, e volta neles.
#[unsafe(no_mangle)]
pub extern "C" fn host_processo_ao_sair(ao_sair: AoSair) {
    fechamento::ao_sair(ao_sair);
}

/// Termina o processo do app com o código. De qualquer thread, menos a principal; não volta.
#[unsafe(no_mangle)]
pub extern "C" fn host_processo_sair(codigo: i32) -> ! {
    fechamento::sair(codigo)
}

/// Uma janela do app, como a entrada a vê.
#[repr(C)]
pub struct HostJanelaDoApp {
    canal: u64,
    area: Retangulo,
    tocaveis: *const Retangulo,
    quantos_tocaveis: usize,
    modal: bool,
    avisada_de_fora: bool,
    focavel: bool,
}

/// As janelas do app mudaram: a camada da de baixo (0 sem nenhuma), as das outras por cima dela e
/// quem recebe a entrada, sempre da de baixo à de cima.
///
/// # Safety
/// `filhas` e `janelas` têm os elementos ditos, e `tocaveis` de cada janela também; os três podem
/// ser nulos se não têm nenhum.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_janelas_arrumar(
    base: u64,
    filhas: *const CamadaFilha,
    quantas_filhas: usize,
    janelas: *const HostJanelaDoApp,
    quantas_janelas: usize,
) {
    /// # Safety
    /// `dados` tem `tamanho` elementos legíveis, ou é nulo sem nenhum.
    unsafe fn fatia<'a, T>(dados: *const T, tamanho: usize) -> &'a [T] {
        if tamanho == 0 {
            return &[];
        }
        // SAFETY: pelo contrato da função.
        unsafe { std::slice::from_raw_parts(dados, tamanho) }
    }
    // SAFETY: pelo contrato da função.
    let (filhas, janelas) = unsafe {
        (
            fatia(filhas, quantas_filhas),
            fatia(janelas, quantas_janelas),
        )
    };
    let janelas = janelas
        .iter()
        .map(|j| JanelaDoApp {
            canal: j.canal,
            area: j.area,
            // SAFETY: pelo contrato da função.
            tocaveis: unsafe { fatia(j.tocaveis, j.quantos_tocaveis) }.to_vec(),
            modal: j.modal,
            avisada_de_fora: j.avisada_de_fora,
            focavel: j.focavel,
        })
        .collect();
    do_processo().arrumar((base != 0).then_some(base), filhas, janelas);
}

/// O botão esquerdo do mouse feito pelo processo, para os testes (`HOST_BOTAO_*`).
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_botao(acao: i32, x_pt: f64, y_pt: f64) {
    let acao = match acao {
        0 => AcaoDoBotao::Aperta,
        1 => AcaoDoBotao::Arrasta,
        2 => AcaoDoBotao::Solta,
        _ => panic!("ação de botão desconhecida: {acao}"),
    };
    do_processo().sintetizar(EntradaSintetica::Botao { acao, x_pt, y_pt });
}

/// A roda do mouse, em linhas, ou o trackpad, em pontos, feitos pelo processo, para os testes, na
/// posição em pontos a partir do canto superior esquerdo da área de conteúdo.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_rolagem(
    x_pt: f64,
    y_pt: f64,
    direita: f64,
    baixo: f64,
    trackpad: bool,
) {
    do_processo().sintetizar(EntradaSintetica::Rolagem {
        x_pt,
        y_pt,
        direita,
        baixo,
        trackpad,
    });
}

/// O ganho ou a perda do foco do teclado feito pelo processo, para os testes.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_foco(foco: bool) {
    do_processo().sintetizar(EntradaSintetica::Foco(foco));
}

/// A borda da janela arrastada pelo processo, para os testes, até o tamanho em pontos.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_tamanho(largura_pt: f64, altura_pt: f64) {
    do_processo().sintetizar(EntradaSintetica::Tamanho {
        largura_pt,
        altura_pt,
    });
}

/// A janela levada pelo processo, para os testes, a uma tela com outra escala.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_escala(escala: f64) {
    do_processo().sintetizar(EntradaSintetica::Escala(escala));
}

#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_escala_do_monitor(escala: f64) {
    do_processo().sintetizar(EntradaSintetica::EscalaDoMonitor(escala));
}

/// A janela toda coberta, ou de volta à vista, para os testes.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_coberta(coberta: bool) {
    do_processo().sintetizar(EntradaSintetica::Coberta(coberta));
}

/// O sistema passado à aparência escura ou à clara, para os testes.
#[unsafe(no_mangle)]
pub extern "C" fn host_sintetizar_escura(escura: bool) {
    do_processo().sintetizar(EntradaSintetica::Escura(escura));
}

/// A cor, em ARGB, do que a janela mostra onde ainda não há quadro.
#[unsafe(no_mangle)]
pub extern "C" fn host_hospedeiro_definir_fundo(argb: u32) {
    do_processo().definir_fundo(argb);
}

/// A superfície da janela, ou nulo com o errno do Android em `*erro`.
///
/// # Safety
/// `erro` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_superficie_criar(
    camada: u64,
    largura: u32,
    altura: u32,
    densidade_dpi: u32,
    erro: *mut i32,
) -> *mut Superficie {
    match do_processo().criar_superficie(camada, largura, altura, densidade_dpi) {
        Ok(superficie) => Box::into_raw(Box::new(superficie)),
        Err(e) => {
            // SAFETY: pelo contrato da função.
            unsafe { *erro = errno(&e) };
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `superficie` veio de `host_superficie_criar` e não é usada depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_superficie_destruir(superficie: *mut Superficie) {
    // SAFETY: pelo contrato da função.
    drop(unsafe { Box::from_raw(superficie) });
}

#[repr(C)]
pub struct HostBuffer {
    indice: u32,
    largura: u32,
    altura: u32,
    linha_bytes: u32,
    idade: u32,
    espera_ns: i64,
    pixels: *mut u8,
}

/// Tira um buffer livre para desenho, esperando até `prazo_ns` se todos estiverem ocupados.
/// Devolve 0 e o buffer, ou o errno do Android.
///
/// # Safety
/// `superficie` é uma superfície viva, usada por uma thread de cada vez; `saida` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_superficie_tirar(
    superficie: *mut Superficie,
    prazo_ns: i64,
    saida: *mut HostBuffer,
) -> i32 {
    let prazo = Duration::from_nanos(prazo_ns.max(0) as u64);
    // SAFETY: pelo contrato da função.
    match unsafe { (*superficie).tirar(prazo) } {
        Ok(b) => {
            // SAFETY: pelo contrato da função.
            unsafe {
                *saida = HostBuffer {
                    indice: b.indice as u32,
                    largura: b.largura,
                    altura: b.altura,
                    linha_bytes: b.linha_bytes as u32,
                    idade: b.idade,
                    espera_ns: b.espera.as_nanos() as i64,
                    pixels: b.pixels,
                };
            }
            0
        }
        Err(e) => errno(&e),
    }
}

/// Entrega à janela o buffer tirado. Devolve 0 ou o errno do Android.
///
/// # Safety
/// `superficie` é uma superfície viva, usada por uma thread de cada vez.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_superficie_entregar(superficie: *mut Superficie, indice: u32) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { (*superficie).entregar(indice as usize) }.map_or_else(|e| errno(&e), |()| 0)
}

/// Devolve o buffer tirado sem entregar. Devolve 0 ou o errno do Android.
///
/// # Safety
/// `superficie` é uma superfície viva, usada por uma thread de cada vez.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_superficie_devolver(superficie: *mut Superficie, indice: u32) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { (*superficie).devolver(indice as usize) }.map_or_else(|e| errno(&e), |()| 0)
}

#[cfg(test)]
mod testes {
    #[test]
    fn os_numeros_do_cabecalho_em_c_sao_os_do_rust() {
        let cabecalho = include_str!("../include/host/hospedeiro.h");
        let esperado = format!(
            "HOST_MAXIMO_DE_BUFFERS = {} }}",
            crate::hospedeiro::MAXIMO_DE_BUFFERS
        );
        assert!(cabecalho.contains(&esperado), "{esperado}");
        for (nome, modo) in [
            ("HOST_MODO_SEM_JANELA", 0),
            ("HOST_MODO_JANELA", 1),
            ("HOST_MODO_JANELA_DE_TESTE", 2),
        ] {
            assert!(cabecalho.contains(&format!("{nome} = {modo},")), "{nome}");
            assert!(crate::hospedeiro::Modo::de_numero(modo).is_some());
        }
        for (nome, valor) in [
            ("HOST_EVENTO_TOQUE", super::EVENTO_TOQUE),
            ("HOST_EVENTO_FOCO", super::EVENTO_FOCO),
            ("HOST_EVENTO_TAMANHO", super::EVENTO_TAMANHO),
            ("HOST_EVENTO_TECLA", super::EVENTO_TECLA),
            ("HOST_EVENTO_TEXTO", super::EVENTO_TEXTO),
            ("HOST_EVENTO_FECHAR", super::EVENTO_FECHAR),
            ("HOST_EVENTO_ROLAGEM", super::EVENTO_ROLAGEM),
        ] {
            assert!(cabecalho.contains(&format!("{nome} = {valor},")), "{nome}");
        }
    }
}
