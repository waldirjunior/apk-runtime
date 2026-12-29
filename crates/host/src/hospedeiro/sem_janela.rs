// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O hospedeiro sem janela, para os testes: a tela de uma janela de `LARGURA_PT × ALTURA_PT` pontos
//! numa tela de escala 2 a 60 Hz, os buffers em memória comum, nunca em uso pelo sistema, e a janela
//! como o título e o ícone recebidos e se já mostrou um quadro. A entrada é só a que o teste faz
//! (`sintetizar`), convertida em pixels como a da janela do sistema. Além da memória e das threads, só
//! depende da fila de eventos, comum às duas implementações.

use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use super::eventos::FilaDeEventos;
use super::janelas::Retangulo;
use super::paginas::LugarDaPagina;
use super::{
    ALTURA_MINIMA_PT, ALTURA_PT, AreaDeTransferencia, CamadaFilha, EntradaSintetica, Imagem,
    Implementacao, LARGURA_MINIMA_PT, LARGURA_PT, Memoria, PONTOS_POR_LINHA, Tarefa, Tela, em_rgba,
    fechamento, tecla_do_app,
};
use crate::quadros::{RITMO, agora_ns};

const ESCALA: f64 = 2.0;
const PERIODO_NS: i64 = 1_000_000_000 / 60;

pub struct MemoriaComum {
    bytes: Box<[UnsafeCell<u8>]>,
    linha_bytes: usize,
}

// SAFETY: a memória só é escrita entre `abrir_escrita` e `fechar_escrita`, por quem tirou o buffer
// da superfície, e só é lida (`copiar`) quando é o buffer da janela, que ninguém escreve.
unsafe impl Sync for MemoriaComum {}

impl MemoriaComum {
    pub fn nova(largura: u32, altura: u32) -> MemoriaComum {
        let linha_bytes = largura as usize * 4;
        MemoriaComum {
            bytes: (0..linha_bytes * altura as usize)
                .map(|_| UnsafeCell::new(0))
                .collect(),
            linha_bytes,
        }
    }
}

impl Memoria for MemoriaComum {
    fn abrir_escrita(&self) -> *mut u8 {
        UnsafeCell::raw_get(self.bytes.as_ptr())
    }

    fn fechar_escrita(&self) {}

    fn linha_bytes(&self) -> usize {
        self.linha_bytes
    }

    fn em_uso(&self) -> bool {
        false
    }

    fn copiar(&self, largura: u32, altura: u32, destino: &mut [u8]) {
        let linha = largura as usize * 4;
        let origem = UnsafeCell::raw_get(self.bytes.as_ptr());
        for y in 0..altura as usize {
            // SAFETY: a linha y existe no buffer (altura e largura são as da superfície que o
            // criou) e ninguém a escreve durante a cópia.
            let fonte =
                unsafe { std::slice::from_raw_parts(origem.add(y * self.linha_bytes), linha) };
            destino[y * linha..(y + 1) * linha].copy_from_slice(fonte);
        }
    }
}

struct Janela {
    titulo: Option<String>,
    icone_bytes: usize,
    largura_pt: f64,
    altura_pt: f64,
    escala: f64,
    escura: bool,
    fundo: u32,
    base: Option<u64>,
    filhas: Vec<CamadaFilha>,
    paginas: HashMap<u64, LugarDaPagina>,
    /// O último quadro de cada camada, com a largura e a altura.
    quadros: HashMap<u64, (Arc<dyn Memoria>, u32, u32)>,
}

impl Janela {
    fn tela(&self) -> Tela {
        Tela::da_janela(
            self.largura_pt,
            self.altura_pt,
            self.escala,
            PERIODO_NS,
            self.escura,
        )
    }

    fn tem(&self, camada: u64) -> bool {
        self.base == Some(camada)
            || self.filhas.iter().any(|f| f.camada == camada)
            || self.paginas.contains_key(&camada)
    }

    /// Compõe na foto uma janela do app, com o canto dela na posição dada, por cima das páginas dela.
    fn compor_janela(&self, foto: &mut Imagem, camada: u64, x: i32, y: i32) {
        for (pagina, lugar) in &self.paginas {
            if let Some(visivel) = lugar.visivel().filter(|_| lugar.dona == camada) {
                let recorte = Retangulo {
                    esquerda: x + visivel.esquerda,
                    topo: y + visivel.topo,
                    direita: x + visivel.direita,
                    fundo: y + visivel.fundo,
                };
                pintar(foto, recorte, lugar.fundo);
                let canto = (x + lugar.area.esquerda, y + lugar.area.topo);
                self.compor(foto, *pagina, canto, Some(recorte));
            }
        }
        self.compor(foto, camada, (x, y), None);
    }

    /// Compõe o quadro da camada na foto, com o canto dele na posição dada, dentro do recorte.
    fn compor(
        &self,
        foto: &mut Imagem,
        camada: u64,
        (x, y): (i32, i32),
        recorte: Option<Retangulo>,
    ) {
        let Some((memoria, largura, altura)) = self.quadros.get(&camada) else {
            return;
        };
        let linha = *largura as usize * 4;
        let mut quadro = vec![0; linha * *altura as usize];
        memoria.copiar(*largura, *altura, &mut quadro);
        for (i, pixel) in quadro.chunks_exact(4).enumerate() {
            let na_foto = |inicio: i32, desvio: usize, limite: u32| {
                usize::try_from(i64::from(inicio) + desvio as i64)
                    .ok()
                    .filter(|p| *p < limite as usize)
            };
            let largura = *largura as usize;
            let coluna = na_foto(x, i % largura, foto.largura);
            let da_foto = na_foto(y, i / largura, foto.altura);
            if let (Some(coluna), Some(da_foto)) = (coluna, da_foto)
                && recorte.is_none_or(|r| r.contem(coluna as f32, da_foto as f32))
            {
                let p = 4 * (da_foto * foto.largura as usize + coluna);
                sobrepor(&mut foto.pixels[p..p + 4], pixel);
            }
        }
    }
}

fn sem_laco_do_sistema() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "o hospedeiro sem janela não tem o laço do sistema na thread principal",
    )
}

/// Pinta na foto o retângulo com a cor, em ARGB.
fn pintar(foto: &mut Imagem, area: Retangulo, argb: u32) {
    let [vermelho, verde, azul, alfa] = em_rgba(argb);
    let com_alfa = |canal: u8| ((u32::from(canal) * u32::from(alfa) + 127) / 255) as u8;
    let pixel = [com_alfa(vermelho), com_alfa(verde), com_alfa(azul), alfa];
    for y in area.topo.max(0)..area.fundo.min(foto.altura as i32) {
        for x in area.esquerda.max(0)..area.direita.min(foto.largura as i32) {
            let p = 4 * (y as usize * foto.largura as usize + x as usize);
            sobrepor(&mut foto.pixels[p..p + 4], &pixel);
        }
    }
}

/// Um pixel com alfa pré-multiplicado por cima de outro.
fn sobrepor(embaixo: &mut [u8], em_cima: &[u8]) {
    let falta = 255 - u32::from(em_cima[3]);
    for (e, c) in embaixo.iter_mut().zip(em_cima) {
        *e = (u32::from(*c) + (u32::from(*e) * falta + 127) / 255).min(255) as u8;
    }
}

pub struct SemJanela {
    janela: Mutex<Janela>,
    visivel: AtomicBool,
    area: AreaEmMemoria,
    eventos: Arc<FilaDeEventos>,
}

/// Uma área de transferência só deste processo.
#[derive(Default)]
struct AreaEmMemoria {
    /// O texto e a geração dele.
    conteudo: Mutex<(Option<String>, i64)>,
}

impl AreaEmMemoria {
    fn conteudo(&self) -> MutexGuard<'_, (Option<String>, i64)> {
        self.conteudo.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl AreaDeTransferencia for AreaEmMemoria {
    fn geracao(&self) -> i64 {
        self.conteudo().1
    }

    fn tem_texto(&self) -> bool {
        self.conteudo().0.is_some()
    }

    fn ler(&self) -> Option<String> {
        self.conteudo().0.clone()
    }

    fn escrever(&self, texto: Option<&str>) -> i64 {
        let mut conteudo = self.conteudo();
        *conteudo = (texto.map(str::to_owned), conteudo.1 + 1);
        conteudo.1
    }
}

impl SemJanela {
    pub fn nova(eventos: Arc<FilaDeEventos>) -> SemJanela {
        SemJanela {
            eventos,
            area: AreaEmMemoria::default(),
            janela: Mutex::new(Janela {
                titulo: None,
                icone_bytes: 0,
                largura_pt: f64::from(LARGURA_PT),
                altura_pt: f64::from(ALTURA_PT),
                escala: ESCALA,
                escura: false,
                fundo: 0,
                base: None,
                filhas: Vec::new(),
                paginas: HashMap::new(),
                quadros: HashMap::new(),
            }),
            visivel: AtomicBool::new(false),
        }
    }

    fn janela(&self) -> MutexGuard<'_, Janela> {
        self.janela.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Implementacao for SemJanela {
    fn tela(&self) -> Tela {
        self.janela().tela()
    }

    fn definir_fundo(&self, argb: u32) {
        self.janela().fundo = argb;
    }

    fn abrir_janela(&self, titulo: &str, icone_png: Option<&[u8]>) {
        let mut janela = self.janela();
        janela.titulo = Some(titulo.to_owned());
        janela.icone_bytes = icone_png.map_or(0, <[u8]>::len);
    }

    fn descrever_janela(&self) -> String {
        let janela = self.janela();
        match &janela.titulo {
            None => "nenhuma janela aberta".to_owned(),
            Some(titulo) => format!(
                "sem janela: título \"{titulo}\", ícone de {} bytes, conteúdo de {}x{} pontos, \
                 escala {}, fundo #{:08x}, {}",
                janela.icone_bytes,
                janela.largura_pt,
                janela.altura_pt,
                janela.escala,
                janela.fundo,
                if self.visivel.load(Ordering::Acquire) {
                    "visível"
                } else {
                    "ainda sem quadro"
                }
            ),
        }
    }

    fn fotografar(&self) -> Imagem {
        let janela = self.janela();
        let tela = janela.tela();
        let mut foto = Imagem {
            largura: tela.largura_px,
            altura: tela.altura_px,
            pixels: em_rgba(janela.fundo)
                .repeat(tela.largura_px as usize * tela.altura_px as usize),
        };
        if let Some(base) = janela.base {
            janela.compor_janela(&mut foto, base, 0, 0);
        }
        for filha in &janela.filhas {
            let sombra = [0, 0, 0, (filha.escurecer * 255.0).round() as u8];
            if sombra[3] > 0 {
                foto.pixels
                    .chunks_exact_mut(4)
                    .for_each(|p| sobrepor(p, &sombra));
            }
            janela.compor_janela(&mut foto, filha.camada, filha.x, filha.y);
        }
        foto
    }

    fn nova_memoria(&self, largura: u32, altura: u32) -> io::Result<Arc<dyn Memoria>> {
        Ok(Arc::new(MemoriaComum::nova(largura, altura)))
    }

    fn mostrar(
        &self,
        camada: u64,
        memoria: Arc<dyn Memoria>,
        (largura, altura): (u32, u32),
        _densidade_dpi: u32,
    ) {
        let mut janela = self.janela();
        if janela.tem(camada) {
            janela.quadros.insert(camada, (memoria, largura, altura));
        }
        self.visivel.store(true, Ordering::Release);
    }

    fn arrumar(&self, base: Option<u64>, filhas: &[CamadaFilha]) {
        let mut janela = self.janela();
        janela.base = base;
        janela.filhas = filhas.to_vec();
        let mut quadros = std::mem::take(&mut janela.quadros);
        quadros.retain(|camada, _| janela.tem(*camada));
        janela.quadros = quadros;
    }

    fn area_de_transferencia(&self) -> &dyn AreaDeTransferencia {
        &self.area
    }

    fn arrumar_pagina(&self, pagina: u64, lugar: Option<LugarDaPagina>) {
        let mut janela = self.janela();
        match lugar {
            Some(lugar) => {
                janela.paginas.insert(pagina, lugar);
            }
            None => {
                janela.paginas.remove(&pagina);
                janela.quadros.remove(&pagina);
            }
        }
    }

    // O laço daqui não atende tarefa nem se troca: o motor da página pede o do sistema.
    fn na_principal(&self, _tarefa: Tarefa) -> io::Result<()> {
        Err(sem_laco_do_sistema())
    }

    fn trocar_laco(&self, _laco: Tarefa) -> io::Result<()> {
        Err(sem_laco_do_sistema())
    }

    fn sumir(&self) {
        self.visivel.store(false, Ordering::Release);
    }

    fn atender_o_que_chegou(&self) {}

    fn sintetizar(&self, entrada: EntradaSintetica) {
        let mut janela = self.janela();
        match entrada {
            EntradaSintetica::Botao { acao, x_pt, y_pt } => self.eventos.botao(
                acao,
                (x_pt * janela.escala) as f32,
                (y_pt * janela.escala) as f32,
                agora_ns(),
            ),
            EntradaSintetica::Rolagem {
                x_pt,
                y_pt,
                direita,
                baixo,
                trackpad,
            } => {
                let pixels = janela.escala * if trackpad { 1.0 } else { PONTOS_POR_LINHA };
                self.eventos.rolagem(
                    ((x_pt * janela.escala) as f32, (y_pt * janela.escala) as f32),
                    (direita * pixels, baixo * pixels),
                    0,
                    agora_ns(),
                );
            }
            EntradaSintetica::Foco(foco) => self.eventos.foco(foco, agora_ns()),
            EntradaSintetica::Tamanho {
                largura_pt,
                altura_pt,
            } => {
                janela.largura_pt = largura_pt.max(f64::from(LARGURA_MINIMA_PT));
                janela.altura_pt = altura_pt.max(f64::from(ALTURA_MINIMA_PT));
                self.eventos.tamanho(janela.tela());
            }
            EntradaSintetica::Escala(escala) | EntradaSintetica::EscalaDoMonitor(escala) => {
                janela.escala = escala;
                self.eventos.tamanho(janela.tela());
            }
            EntradaSintetica::Escura(escura) => {
                janela.escura = escura;
                self.eventos.tamanho(janela.tela());
            }
            EntradaSintetica::Tecla {
                apertada,
                codigo_do_macos,
                texto,
                sem_modificadoras,
                modificadoras,
            } => {
                let caractere = sem_modificadoras.chars().next();
                let bits = modificadoras.do_android();
                if !apertada {
                    self.eventos.tecla_solta(codigo_do_macos, bits, agora_ns());
                    return;
                }
                match tecla_do_app(codigo_do_macos, caractere, modificadoras) {
                    Some(codigo) => {
                        self.eventos
                            .tecla_apertada(codigo_do_macos, codigo, bits, agora_ns());
                    }
                    None => self.eventos.texto(texto, agora_ns()),
                }
            }
            EntradaSintetica::Modificadoras(apertadas) => {
                self.eventos
                    .modificadoras(apertadas.do_android(), agora_ns());
            }
            EntradaSintetica::Texto(texto) => self.eventos.texto(texto, agora_ns()),
            EntradaSintetica::Copiado(texto) => {
                self.area.escrever(Some(&texto));
            }
            EntradaSintetica::Coberta(coberta) => {
                RITMO.cobrir(coberta).expect("ritmo dos quadros");
            }
            EntradaSintetica::Reabrir => {
                fechamento::reabrir();
            }
            EntradaSintetica::PrincipalParada => {
                unreachable!("sem janela, a thread principal já está parada")
            }
            EntradaSintetica::FecharJanela
            | EntradaSintetica::Sair
            | EntradaSintetica::FimDaSessao => {
                fechamento::pedir(&self.eventos);
            }
        }
    }

    fn executar(&self) -> ! {
        loop {
            std::thread::park();
        }
    }
}

/// Um hospedeiro sem janela só do teste, com a janela da Activity na camada dada.
#[cfg(test)]
pub fn hospedeiro_de_teste(base: u64) -> &'static super::Hospedeiro {
    let eventos = Arc::new(FilaDeEventos::nova().unwrap());
    let implementacao = Box::new(SemJanela::nova(Arc::clone(&eventos)));
    let hospedeiro = Box::leak(Box::new(super::Hospedeiro::novo(
        implementacao,
        eventos,
        true,
    )));
    let atividade = super::janelas::JanelaDoApp::da_tela(1, 720, 1280);
    hospedeiro.arrumar(Some(base), &[], vec![atividade]);
    hospedeiro
}
