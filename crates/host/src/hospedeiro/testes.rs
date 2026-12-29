// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::eventos::{AcaoDoToque, Evento};
use super::janelas::Retangulo;
use super::paginas::testes::TexturaDeTeste;
use super::paginas::{LugarDaPagina, Pagina};
use super::sem_janela::{MemoriaComum, hospedeiro_de_teste};
use super::*;

fn hospedeiro_sem_janela() -> &'static Hospedeiro {
    hospedeiro_de_teste(BASE)
}

/// A camada da janela da Activity.
const BASE: u64 = 7;

/// O próximo evento, sem a janela do app a que vai.
fn tirar(hospedeiro: &Hospedeiro) -> Option<Evento> {
    hospedeiro.tirar_evento().map(|e| e.evento)
}

const PRAZO: Duration = Duration::from_millis(20);

#[test]
fn densidade_de_160_dpi_por_ponto() {
    assert_eq!(densidade_para_escala(1.0), 160);
    assert_eq!(densidade_para_escala(1.5), 240);
    assert_eq!(densidade_para_escala(2.0), 320);
    assert_eq!(densidade_para_escala(3.0), 480);
}

#[test]
fn tela_sem_janela_e_a_de_escala_2_a_60_hz() {
    let tela = hospedeiro_sem_janela().tela();
    assert_eq!(
        tela,
        Tela {
            largura_px: 720,
            altura_px: 1280,
            densidade_dpi: 320,
            periodo_ns: 16_666_666,
            escura: false,
        }
    );
}

#[test]
fn modos_pelo_numero_da_interface_em_c() {
    assert_eq!(Modo::de_numero(0), Some(Modo::SemJanela));
    assert_eq!(Modo::de_numero(1), Some(Modo::Janela));
    assert_eq!(Modo::de_numero(2), Some(Modo::JanelaDeTeste));
    assert_eq!(Modo::de_numero(3), None);
}

#[test]
fn buffers_trocam_e_a_idade_conta_as_entregas() {
    let hospedeiro = hospedeiro_sem_janela();
    let mut superficie = hospedeiro.criar_superficie(BASE, 4, 2, 320).unwrap();
    let primeiro = superficie.tirar(PRAZO).unwrap();
    assert_eq!((primeiro.indice, primeiro.idade), (0, 0));
    assert_eq!(primeiro.espera, Duration::ZERO);
    assert_eq!(
        (primeiro.largura, primeiro.altura, primeiro.linha_bytes),
        (4, 2, 16)
    );
    superficie.entregar(0).unwrap();
    let segundo = superficie.tirar(PRAZO).unwrap();
    assert_eq!(
        (segundo.indice, segundo.idade),
        (1, 0),
        "o da janela não é reescrito"
    );
    superficie.entregar(1).unwrap();
    let terceiro = superficie.tirar(PRAZO).unwrap();
    assert_eq!(
        (terceiro.indice, terceiro.idade),
        (0, 2),
        "o livre de conteúdo mais recente, de duas entregas atrás"
    );
    superficie.devolver(0).unwrap();
    let quarto = superficie.tirar(PRAZO).unwrap();
    assert_eq!(
        (quarto.indice, quarto.idade),
        (0, 0),
        "devolvido sem entregar, o conteúdo não vale"
    );
    assert_eq!(hospedeiro.quadros_entregues(), 2);
}

#[test]
fn um_buffer_tirado_por_vez_e_so_ele_e_entregue() {
    let mut superficie = hospedeiro_sem_janela()
        .criar_superficie(BASE, 2, 2, 320)
        .unwrap();
    superficie.tirar(PRAZO).unwrap();
    assert_eq!(
        superficie.tirar(PRAZO).unwrap_err().kind(),
        io::ErrorKind::ResourceBusy
    );
    assert_eq!(
        superficie.entregar(1).unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
    superficie.entregar(0).unwrap();
    assert_eq!(
        superficie.entregar(0).unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );
}

#[test]
fn uma_superficie_por_janela() {
    let hospedeiro = hospedeiro_sem_janela();
    let primeira = hospedeiro.criar_superficie(BASE, 2, 2, 320).unwrap();
    assert_eq!(
        hospedeiro
            .criar_superficie(BASE, 2, 2, 320)
            .err()
            .unwrap()
            .kind(),
        io::ErrorKind::ResourceBusy
    );
    drop(primeira);
    hospedeiro.criar_superficie(BASE, 2, 2, 320).unwrap();
    assert_eq!(
        hospedeiro
            .criar_superficie(BASE, 0, 2, 320)
            .err()
            .unwrap()
            .kind(),
        io::ErrorKind::InvalidInput
    );
}

#[test]
fn o_ultimo_quadro_entregue_e_o_que_foi_desenhado() {
    let hospedeiro = hospedeiro_sem_janela();
    assert!(hospedeiro.copiar_ultimo_quadro().is_none());
    let mut superficie = hospedeiro.criar_superficie(BASE, 2, 1, 320).unwrap();
    let buffer = superficie.tirar(PRAZO).unwrap();
    // SAFETY: o buffer tem 2 pixels de 4 bytes e está aberto para escrita.
    unsafe { std::ptr::copy_nonoverlapping([1u8, 2, 3, 4, 5, 6, 7, 8].as_ptr(), buffer.pixels, 8) };
    superficie.entregar(buffer.indice).unwrap();
    assert_eq!(
        hospedeiro.copiar_ultimo_quadro(),
        Some(Imagem {
            largura: 2,
            altura: 1,
            pixels: vec![1, 2, 3, 4, 5, 6, 7, 8],
        })
    );
}

#[test]
fn janela_sem_janela_guarda_titulo_icone_e_o_primeiro_quadro() {
    let hospedeiro = hospedeiro_sem_janela();
    assert_eq!(hospedeiro.descrever_janela(), "nenhuma janela aberta");
    hospedeiro.abrir_janela("Olá", Some(&[0x89, b'P', b'N', b'G']));
    assert_eq!(
        hospedeiro.descrever_janela(),
        "sem janela: título \"Olá\", ícone de 4 bytes, conteúdo de 360x640 pontos, \
         escala 2, fundo #00000000, ainda sem quadro"
    );
    hospedeiro.definir_fundo(0xfffa_fafa);
    let mut superficie = hospedeiro.criar_superficie(BASE, 1, 1, 320).unwrap();
    superficie.tirar(PRAZO).unwrap();
    superficie.entregar(0).unwrap();
    assert_eq!(
        hospedeiro.descrever_janela(),
        "sem janela: título \"Olá\", ícone de 4 bytes, conteúdo de 360x640 pontos, \
         escala 2, fundo #fffafafa, visível"
    );
}

/// Uma implementação cujos buffers o sistema diz estarem em uso enquanto `ocupado` for verdadeiro.
struct Ocupada {
    ocupado: Arc<AtomicBool>,
}

struct MemoriaOcupada {
    memoria: MemoriaComum,
    ocupado: Arc<AtomicBool>,
}

impl Memoria for MemoriaOcupada {
    fn abrir_escrita(&self) -> *mut u8 {
        self.memoria.abrir_escrita()
    }
    fn fechar_escrita(&self) {}
    fn linha_bytes(&self) -> usize {
        self.memoria.linha_bytes()
    }
    fn em_uso(&self) -> bool {
        self.ocupado.load(Ordering::Acquire)
    }
    fn copiar(&self, largura: u32, altura: u32, destino: &mut [u8]) {
        self.memoria.copiar(largura, altura, destino);
    }
}

impl Implementacao for Ocupada {
    fn tela(&self) -> Tela {
        hospedeiro_sem_janela().tela()
    }
    fn definir_fundo(&self, _argb: u32) {}
    fn fotografar(&self) -> Imagem {
        unreachable!("o teste não fotografa a janela")
    }
    fn abrir_janela(&self, _titulo: &str, _icone_png: Option<&[u8]>) {}
    fn descrever_janela(&self) -> String {
        String::new()
    }
    fn nova_memoria(&self, largura: u32, altura: u32) -> io::Result<Arc<dyn Memoria>> {
        Ok(Arc::new(MemoriaOcupada {
            memoria: MemoriaComum::nova(largura, altura),
            ocupado: Arc::clone(&self.ocupado),
        }))
    }
    fn arrumar(&self, _base: Option<u64>, _filhas: &[CamadaFilha]) {}
    fn mostrar(
        &self,
        _camada: u64,
        _memoria: Arc<dyn Memoria>,
        _tamanho: (u32, u32),
        _densidade_dpi: u32,
    ) {
    }
    fn area_de_transferencia(&self) -> &dyn AreaDeTransferencia {
        unreachable!("o teste não copia nem cola")
    }
    fn arrumar_pagina(&self, _pagina: u64, _lugar: Option<LugarDaPagina>) {}
    fn na_principal(&self, _tarefa: Tarefa) -> io::Result<()> {
        unreachable!("o teste não usa a thread principal")
    }
    fn trocar_laco(&self, _laco: Tarefa) -> io::Result<()> {
        unreachable!("o teste não troca o laço")
    }
    fn sumir(&self) {}
    fn atender_o_que_chegou(&self) {}
    fn sintetizar(&self, _entrada: EntradaSintetica) {
        unreachable!("o teste não faz entrada")
    }
    fn executar(&self) -> ! {
        unreachable!("o teste não roda o laço")
    }
}

#[test]
fn com_todos_em_uso_espera_o_prazo_e_nao_passa_de_tres_buffers() {
    let ocupado = Arc::new(AtomicBool::new(true));
    let implementacao = Box::new(Ocupada {
        ocupado: Arc::clone(&ocupado),
    });
    let hospedeiro: &'static Hospedeiro = Box::leak(Box::new(Hospedeiro::novo(
        implementacao,
        Arc::new(FilaDeEventos::nova().unwrap()),
        true,
    )));
    let mut superficie = hospedeiro.criar_superficie(BASE, 2, 2, 320).unwrap();
    for esperado in 0..MAXIMO_DE_BUFFERS {
        let buffer = superficie.tirar(PRAZO).unwrap();
        assert_eq!(buffer.indice, esperado);
        superficie.entregar(buffer.indice).unwrap();
    }
    assert_eq!(
        superficie.tirar(PRAZO).unwrap_err().kind(),
        io::ErrorKind::TimedOut
    );
    assert_eq!(
        superficie.tirar(Duration::ZERO).unwrap_err().kind(),
        io::ErrorKind::TimedOut
    );
    let liberar = Arc::clone(&ocupado);
    let soltura = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(5));
        liberar.store(false, Ordering::Release);
    });
    let livre = superficie.tirar(Duration::from_secs(5)).unwrap();
    soltura.join().unwrap();
    assert!(
        livre.espera >= Duration::from_millis(5),
        "esperou {:?}",
        livre.espera
    );
    assert_eq!(
        (livre.indice, livre.idade),
        (1, 2),
        "o mais recente que não é o da janela"
    );
}

#[test]
fn a_entrada_sem_janela_chega_em_pixels_na_fila() {
    let hospedeiro = hospedeiro_sem_janela();
    hospedeiro.sintetizar(EntradaSintetica::Foco(true));
    hospedeiro.sintetizar(EntradaSintetica::Botao {
        acao: AcaoDoBotao::Aperta,
        x_pt: 180.5,
        y_pt: 30.0,
    });
    assert_eq!(tirar(hospedeiro), Some(Evento::Foco(true)));
    let Some(Evento::Toque(toque)) = tirar(hospedeiro) else {
        panic!("o aperto do botão não virou toque");
    };
    assert_eq!(
        (toque.acao, toque.x, toque.y),
        (AcaoDoToque::Desce, 361.0, 60.0),
        "escala 2"
    );
    assert_eq!(tirar(hospedeiro), None);
}

/// Uma tecla apertada ou solta, com o Ctrl apertado ou não naquele instante.
fn letra_c(apertada: bool, ctrl: bool) -> EntradaSintetica {
    EntradaSintetica::Tecla {
        apertada,
        codigo_do_macos: 0x08,
        texto: "c".into(),
        sem_modificadoras: "c".into(),
        modificadoras: Modificadoras {
            ctrl,
            ..Modificadoras::default()
        },
    }
}

#[test]
fn o_atalho_repetido_nao_e_repeticao_quando_o_ctrl_sobe_antes_da_letra() {
    let hospedeiro = hospedeiro_sem_janela();
    hospedeiro.sintetizar(EntradaSintetica::Foco(true));
    tirar(hospedeiro);
    for _ in 0..2 {
        hospedeiro.sintetizar(letra_c(true, true));
        hospedeiro.sintetizar(letra_c(false, false));
    }
    let teclas: Vec<_> = std::iter::from_fn(|| tirar(hospedeiro))
        .map(|e| match e {
            Evento::Tecla(t) => (t.desce, t.codigo, t.repeticao),
            outro => panic!("{outro:?}"),
        })
        .collect();
    const C: i32 = 31;
    assert_eq!(
        teclas,
        [(true, C, 0), (false, C, 0), (true, C, 0), (false, C, 0)]
    );
}

#[test]
fn a_tela_do_app_muda_quando_o_tamanho_e_lido() {
    let hospedeiro = hospedeiro_sem_janela();
    let inicial = hospedeiro.tela();
    hospedeiro.sintetizar(EntradaSintetica::Tamanho {
        largura_pt: 500.0,
        altura_pt: 100.0,
    });
    assert_eq!(hospedeiro.tela(), inicial, "o app ainda não leu o evento");
    let nova = Tela {
        largura_px: 1000,
        altura_px: 640,
        ..inicial
    };
    assert_eq!(tirar(hospedeiro), Some(Evento::Tamanho(nova)));
    assert_eq!(hospedeiro.tela(), nova, "altura mínima de 320 pontos");
    hospedeiro.sintetizar(EntradaSintetica::Escala(1.0));
    tirar(hospedeiro);
    let tela = hospedeiro.tela();
    assert_eq!(
        (tela.largura_px, tela.altura_px, tela.densidade_dpi),
        (500, 320, 160)
    );
}

#[test]
fn a_aparencia_escura_chega_ao_app_como_uma_mudanca_da_tela() {
    let hospedeiro = hospedeiro_sem_janela();
    let clara = hospedeiro.tela();
    hospedeiro.sintetizar(EntradaSintetica::Escura(true));
    assert!(
        hospedeiro.tela().escura,
        "anunciada antes de a janela abrir"
    );
    tirar(hospedeiro);
    hospedeiro.abrir_janela("app", None);
    hospedeiro.sintetizar(EntradaSintetica::Escura(false));
    assert!(hospedeiro.tela().escura, "o app ainda não leu o evento");
    assert_eq!(tirar(hospedeiro), Some(Evento::Tamanho(clara)));
    assert_eq!(hospedeiro.tela(), clara);
}

#[test]
fn a_foto_da_janela_tem_o_quadro_no_canto_e_o_fundo_no_resto() {
    let hospedeiro = hospedeiro_sem_janela();
    hospedeiro.definir_fundo(0xff01_0203);
    let mut superficie = hospedeiro.criar_superficie(BASE, 2, 1, 320).unwrap();
    let buffer = superficie.tirar(PRAZO).unwrap();
    // SAFETY: o buffer tem 2 x 1 pixels de 4 bytes.
    unsafe {
        buffer
            .pixels
            .cast::<[u8; 8]>()
            .write([9, 9, 9, 255, 9, 9, 9, 255])
    };
    superficie.entregar(buffer.indice).unwrap();
    let foto = hospedeiro.fotografar();
    assert_eq!((foto.largura, foto.altura), (720, 1280));
    assert_eq!(
        foto.pixels[..12],
        [9, 9, 9, 255, 9, 9, 9, 255, 1, 2, 3, 255]
    );
    assert_eq!(foto.pixels[720 * 4..][..4], [1, 2, 3, 255], "segunda linha");
}

#[test]
fn uma_janela_por_cima_tem_a_propria_superficie_e_sai_quando_sai_da_lista() {
    const POPUP: u64 = 9;
    let hospedeiro = hospedeiro_sem_janela();
    hospedeiro.definir_fundo(0xff00_0000);
    let filha = CamadaFilha {
        camada: POPUP,
        x: 1,
        y: 1,
        largura: 1,
        altura: 1,
        escurecer: 0.0,
    };
    let desenhar = |camada, cor: [u8; 4], lado: u32| {
        let mut superficie = hospedeiro
            .criar_superficie(camada, lado, lado, 320)
            .unwrap();
        let buffer = superficie.tirar(PRAZO).unwrap();
        for i in 0..(lado * lado) as usize {
            // SAFETY: o buffer tem lado x lado pixels de 4 bytes.
            unsafe { buffer.pixels.add(4 * i).cast::<[u8; 4]>().write(cor) };
        }
        superficie.entregar(buffer.indice).unwrap();
    };
    let atividade = JanelaDoApp::da_tela(1, 720, 1280);
    let popup = JanelaDoApp {
        canal: 2,
        area: Retangulo {
            esquerda: 1,
            topo: 1,
            direita: 2,
            fundo: 2,
        },
        ..atividade.clone()
    };
    hospedeiro.arrumar(Some(BASE), &[filha], vec![atividade.clone(), popup]);
    desenhar(BASE, [200, 100, 0, 255], 4);
    // Preto com metade do alfa, por cima da cor de baixo.
    desenhar(POPUP, [0, 0, 0, 128], 1);
    let pixel =
        |x: usize, y: usize| hospedeiro.fotografar().pixels[4 * (y * 720 + x)..][..4].to_vec();
    assert_eq!(pixel(0, 0), [200, 100, 0, 255]);
    assert_eq!(pixel(1, 1), [100, 50, 0, 255], "a de cima por cima");
    assert_eq!(pixel(2, 2), [200, 100, 0, 255]);
    let ultimo = hospedeiro.copiar_ultimo_quadro().unwrap();
    assert_eq!(ultimo.largura, 4, "o da janela de baixo");
    let escura = CamadaFilha {
        escurecer: 0.5,
        ..filha
    };
    hospedeiro.arrumar(Some(BASE), &[escura], vec![atividade.clone()]);
    assert_eq!(pixel(0, 0), [100, 50, 0, 255], "o que está abaixo escurece");
    hospedeiro.arrumar(Some(BASE), &[], vec![atividade]);
    desenhar(POPUP, [9, 9, 9, 255], 1);
    assert_eq!(pixel(1, 1), [200, 100, 0, 255], "saiu da tela");
}

/// Uma implementação que só põe os quadros na janela quando o teste manda, como a fila da thread
/// principal faz.
#[derive(Default)]
struct Adiada {
    pendentes: Mutex<Vec<Arc<dyn Memoria>>>,
}

impl Implementacao for &'static Adiada {
    fn tela(&self) -> Tela {
        hospedeiro_sem_janela().tela()
    }
    fn definir_fundo(&self, _argb: u32) {}
    fn fotografar(&self) -> Imagem {
        unreachable!("o teste não fotografa a janela")
    }
    fn abrir_janela(&self, _titulo: &str, _icone_png: Option<&[u8]>) {}
    fn descrever_janela(&self) -> String {
        String::new()
    }
    fn nova_memoria(&self, largura: u32, altura: u32) -> io::Result<Arc<dyn Memoria>> {
        Ok(Arc::new(MemoriaComum::nova(largura, altura)))
    }
    fn arrumar(&self, _base: Option<u64>, _filhas: &[CamadaFilha]) {}
    fn arrumar_pagina(&self, _pagina: u64, _lugar: Option<LugarDaPagina>) {}
    fn na_principal(&self, _tarefa: Tarefa) -> io::Result<()> {
        unreachable!("o teste não usa a thread principal")
    }
    fn trocar_laco(&self, _laco: Tarefa) -> io::Result<()> {
        unreachable!("o teste não troca o laço")
    }
    fn mostrar(
        &self,
        _camada: u64,
        memoria: Arc<dyn Memoria>,
        _tamanho: (u32, u32),
        _densidade_dpi: u32,
    ) {
        self.pendentes.lock().unwrap().push(memoria);
    }
    fn area_de_transferencia(&self) -> &dyn AreaDeTransferencia {
        unreachable!("o teste não copia nem cola")
    }
    fn sumir(&self) {}
    fn atender_o_que_chegou(&self) {}
    fn sintetizar(&self, _entrada: EntradaSintetica) {
        unreachable!("o teste não faz entrada")
    }
    fn executar(&self) -> ! {
        unreachable!("o teste não roda o laço")
    }
}

#[test]
fn o_buffer_entregue_e_ainda_nao_posto_na_janela_nao_e_reescrito() {
    let adiada: &'static Adiada = Box::leak(Box::default());
    let hospedeiro: &'static Hospedeiro = Box::leak(Box::new(Hospedeiro::novo(
        Box::new(adiada),
        Arc::new(FilaDeEventos::nova().unwrap()),
        true,
    )));
    let mut superficie = hospedeiro.criar_superficie(BASE, 2, 2, 320).unwrap();
    for esperado in 0..MAXIMO_DE_BUFFERS {
        let buffer = superficie.tirar(PRAZO).unwrap();
        assert_eq!(buffer.indice, esperado, "os anteriores estão a caminho");
        superficie.entregar(buffer.indice).unwrap();
    }
    assert_eq!(
        superficie.tirar(PRAZO).unwrap_err().kind(),
        io::ErrorKind::TimedOut
    );
    // Posto o segundo na janela, no lugar do primeiro, ele fica livre.
    drop(adiada.pendentes.lock().unwrap().remove(0));
    assert_eq!(superficie.tirar(PRAZO).unwrap().indice, 0);
}

#[test]
fn a_geracao_da_area_de_transferencia_muda_a_cada_conteudo() {
    let hospedeiro = hospedeiro_sem_janela();
    let area = hospedeiro.area_de_transferencia();
    assert_eq!((area.tem_texto(), area.ler()), (false, None));
    let do_app = area.escrever(Some("ação"));
    assert_eq!(area.geracao(), do_app);
    assert_eq!((area.tem_texto(), area.ler()), (true, Some("ação".into())));
    hospedeiro.sintetizar(EntradaSintetica::Copiado("de outro app".into()));
    assert_ne!(area.geracao(), do_app);
    assert_eq!(area.ler().as_deref(), Some("de outro app"));
    area.escrever(None);
    assert_eq!((area.tem_texto(), area.ler()), (false, None));
}

/// Pinta a superfície nova da camada, de largura x altura, com a cor de cada pixel.
fn pintar(
    hospedeiro: &'static Hospedeiro,
    camada: u64,
    (largura, altura): (u32, u32),
    cor: impl Fn(u32, u32) -> [u8; 4],
) {
    let mut superficie = hospedeiro
        .criar_superficie(camada, largura, altura, 320)
        .unwrap();
    let buffer = superficie.tirar(PRAZO).unwrap();
    for y in 0..altura {
        for x in 0..largura {
            let i = 4 * (y * largura + x) as usize;
            // SAFETY: o buffer tem largura x altura pixels de 4 bytes, com linhas contíguas.
            unsafe { buffer.pixels.add(i).cast::<[u8; 4]>().write(cor(x, y)) };
        }
    }
    superficie.entregar(buffer.indice).unwrap();
}

#[test]
fn a_pagina_aparece_no_recorte_do_webview_por_baixo_do_que_o_app_desenha() {
    const VERDE: [u8; 4] = [0, 255, 0, 255];
    const AZUL: [u8; 4] = [0, 0, 255, 255];
    const FURO: [u8; 4] = [0; 4];
    let hospedeiro = hospedeiro_sem_janela();
    hospedeiro.definir_fundo(0xff00_0000);
    // O app desenha azul, com o recorte do WebView de (1, 1) a (4, 4) e uma View azul em (2, 2).
    pintar(hospedeiro, BASE, (6, 6), |x, y| {
        let no_webview = (1..4).contains(&x) && (1..4).contains(&y);
        if no_webview && (x, y) != (2, 2) {
            FURO
        } else {
            AZUL
        }
    });
    let mut pagina = Pagina::nova(hospedeiro);
    let id = pagina.identificador();
    let quadrado = |esquerda, topo, direita, fundo| Retangulo {
        esquerda,
        topo,
        direita,
        fundo,
    };
    let lugar = LugarDaPagina {
        dona: BASE,
        area: quadrado(1, 1, 4, 4),
        recorte: quadrado(0, 0, 6, 3),
        fundo: 0,
    };
    let pixel =
        |x: usize, y: usize| hospedeiro.fotografar().pixels[4 * (y * 720 + x)..][..4].to_vec();
    let preto = [0, 0, 0, 255];
    let tudo = quadrado(0, 0, 3, 3);
    let verde = TexturaDeTeste::nova(3, 3, |_, _| VERDE);
    pagina.entregar(&verde, tudo, 320).unwrap();
    assert_eq!(pixel(1, 1), preto, "a página ainda não tem lugar");
    hospedeiro.arrumar_pagina(id, Some(lugar));
    assert_eq!(pixel(1, 1), VERDE, "o quadro que veio antes do lugar");
    // O pixel do canto da página é vermelho, em BGRA na textura do motor.
    let com_canto = TexturaDeTeste::nova(3, 3, |x, y| match (x, y) {
        (0, 0) => [0, 0, 255, 255],
        _ => VERDE,
    });
    pagina.entregar(&com_canto, tudo, 320).unwrap();
    assert_eq!(pixel(1, 1), [255, 0, 0, 255], "o canto da página");
    assert_eq!(pixel(3, 2), VERDE);
    assert_eq!(pixel(2, 2), AZUL, "a View por cima da página");
    assert_eq!(pixel(0, 0), AZUL);
    assert_eq!(pixel(1, 3), preto, "fora do recorte");
    hospedeiro.arrumar_pagina(
        id,
        Some(LugarDaPagina {
            dona: BASE + 1,
            ..lugar
        }),
    );
    assert_eq!(pixel(1, 1), preto, "a janela dona não está na tela");
    hospedeiro.arrumar_pagina(id, Some(lugar));
    assert_eq!(pixel(3, 2), VERDE);
    // Uma página transparente deixa ver o fundo dela, que não sai do recorte.
    hospedeiro.arrumar_pagina(
        id,
        Some(LugarDaPagina {
            fundo: 0xff10_2030,
            ..lugar
        }),
    );
    let transparente = TexturaDeTeste::nova(3, 3, |_, _| [0, 0, 0, 0]);
    pagina.entregar(&transparente, tudo, 320).unwrap();
    assert_eq!(pixel(3, 2), [0x10, 0x20, 0x30, 255]);
    assert_eq!(pixel(1, 3), preto, "o fundo fora do recorte");
    hospedeiro.arrumar_pagina(id, None);
    assert_eq!(pixel(3, 2), preto, "a página saiu");
}

#[test]
fn sem_o_laco_do_sistema_a_tarefa_da_thread_principal_e_recusada() {
    let hospedeiro = hospedeiro_sem_janela();
    for recusa in [
        hospedeiro.na_principal(Box::new(|| unreachable!("tarefa recusada"))),
        hospedeiro.trocar_laco(Box::new(|| unreachable!("laço recusado"))),
    ] {
        assert_eq!(recusa.unwrap_err().kind(), io::ErrorKind::Unsupported);
    }
}

#[test]
fn endereco_da_web_so_por_acao_do_usuario_e_num_teste_so_guardado() {
    let hospedeiro = sem_janela::hospedeiro_de_teste(BASE);
    let clicar = || {
        for acao in [AcaoDoBotao::Aperta, AcaoDoBotao::Solta] {
            hospedeiro.sintetizar(EntradaSintetica::Botao {
                acao,
                x_pt: 1.0,
                y_pt: 1.0,
            });
        }
    };
    let endereco = "https://exemplo.invalid/a";
    clicar();
    assert_eq!(
        hospedeiro.abrir_endereco(endereco),
        Err(Recusa::ForaDaFrente)
    );
    hospedeiro.sintetizar(EntradaSintetica::Foco(true));
    assert_eq!(
        hospedeiro.abrir_endereco("file:///etc/hosts"),
        Err(Recusa::Endereco)
    );
    assert_eq!(hospedeiro.ultimo_endereco(), None);
    assert_eq!(hospedeiro.abrir_endereco(endereco), Ok(()));
    assert_eq!(hospedeiro.ultimo_endereco().as_deref(), Some(endereco));
    let outro = "https://exemplo.invalid/b";
    assert_eq!(
        hospedeiro.abrir_endereco(outro),
        Err(Recusa::SemAcaoDoUsuario)
    );
    clicar();
    assert_eq!(hospedeiro.abrir_endereco(outro), Ok(()));
}
