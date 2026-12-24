// SPDX-License-Identifier: Apache-2.0
// Adapted from aglose/apksim (native/)
// and modified by the APK Runtime project; see NOTICE.

//! O carregador: abre uma biblioteca do app com as dependências, liga os símbolos na ordem do
//! carregador do Android (`bionic/linker/linker.cpp`, lido como referência), roda os inicializadores
//! e a descarrega quando ninguém mais a usa.
//!
//! - As bibliotecas de sistema entram por parâmetro, como tabelas de símbolos; as do app, pela
//!   [`Arquivos`], que só dá as da Instalação.
//! - A ordem de busca de um símbolo é a do Android: as bibliotecas abertas com `RTLD_GLOBAL` e, em
//!   largura, a biblioteca que está sendo aberta e as dependências dela. É a mesma para todas as que
//!   entram juntas: uma definição fraca de C++ (a tabela de tipo de uma exceção, por exemplo) fica
//!   com um endereço só.
//! - Símbolo fraco sem definição vira zero; símbolo forte sem definição falha o carregamento com o
//!   nome dele e o da biblioteca.
//! - A lista das carregadas é trocada inteira a cada mudança: quem a percorre
//!   (`dl_iterate_phdr`, no meio de uma exceção) usa a cópia que pegou, sem trava.

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};

use crate::arquivos::{Arquivos, PASTA_DO_SISTEMA};
use crate::elf::{NomeDeSimbolo, Resultado, nome_da_relocacao};
use crate::modulo::{Dependencia, Modulo};
use crate::sistema::{BibliotecaDeSistema, DEPENDENCIAS};
use crate::trava::TravaRecursiva;

use shims::registro;

mod relocacao {
    pub const NONE: u32 = 0;
    pub const ABS64: u32 = 257;
    pub const GLOB_DAT: u32 = 1025;
    pub const JUMP_SLOT: u32 = 1026;
    pub const RELATIVE: u32 = 1027;
}

/// Uma biblioteca aberta, de qualquer dos dois tipos.
#[derive(Clone)]
pub enum Aberta {
    DoApp(Arc<Modulo>),
    DoSistema(Arc<BibliotecaDeSistema>),
}

impl Aberta {
    /// O endereço do objeto, que identifica a biblioteca enquanto está aberta (o `void*` do
    /// `dlopen`).
    pub fn alca(&self) -> usize {
        match self {
            Aberta::DoApp(m) => Arc::as_ptr(m) as usize,
            Aberta::DoSistema(s) => Arc::as_ptr(s) as usize,
        }
    }

    fn procurar(&self, nome: &NomeDeSimbolo) -> Option<(usize, Option<&'static str>)> {
        match self {
            Aberta::DoApp(m) => m.procurar(nome).map(|(e, s)| (e, s.tipo_nao_atendido())),
            Aberta::DoSistema(s) => s.procurar(nome.texto).map(|e| (e, None)),
        }
    }
}

/// O jeito de abrir, do `dlopen`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modo {
    /// `RTLD_GLOBAL`.
    pub global: bool,
    /// `RTLD_NOLOAD`: só devolve a que já está carregada.
    pub so_carregada: bool,
    /// `RTLD_NODELETE`.
    pub permanente: bool,
}

/// Uma biblioteca carregada e quantas vezes foi aberta.
struct Registro {
    modulo: Arc<Modulo>,
    aberturas: usize,
}

pub struct Carregador {
    arquivos: Box<dyn Arquivos>,
    sistema: Vec<Arc<BibliotecaDeSistema>>,
    /// Uma mudança por vez; tomada também enquanto rodam inicializadores e finalizadores.
    trava: TravaRecursiva,
    registros: Mutex<Vec<Registro>>,
    /// As carregadas, na ordem de carga.
    lista: RwLock<Arc<Vec<Arc<Modulo>>>>,
    carregadas: AtomicU64,
    descarregadas: AtomicU64,
    codigo_pendente: CodigoPendente,
}

/// Quantas chamadas ao código da imagem nesta faixa de endereços ainda vão acontecer sem que nenhuma
/// biblioteca a use: os destrutores de variável por thread, que a `libc` guarda até a thread acabar.
pub type CodigoPendente = fn(Range<usize>) -> usize;

fn posse<T>(resultado: std::sync::LockResult<T>) -> T {
    resultado.unwrap_or_else(|e| e.into_inner())
}

impl Carregador {
    pub fn novo(arquivos: Box<dyn Arquivos>, sistema: Vec<BibliotecaDeSistema>) -> Self {
        Self {
            arquivos,
            sistema: sistema.into_iter().map(Arc::new).collect(),
            trava: TravaRecursiva::default(),
            registros: Mutex::new(Vec::new()),
            lista: RwLock::new(Arc::new(Vec::new())),
            carregadas: AtomicU64::new(0),
            descarregadas: AtomicU64::new(0),
            codigo_pendente: |_| 0,
        }
    }

    /// O mesmo carregador, que mantém na memória a biblioteca com código pendente até ele rodar.
    pub fn com_codigo_pendente(self, codigo_pendente: CodigoPendente) -> Self {
        Self {
            codigo_pendente,
            ..self
        }
    }

    /// As bibliotecas do app carregadas, na ordem de carga.
    pub fn lista(&self) -> Arc<Vec<Arc<Modulo>>> {
        posse(self.lista.read()).clone()
    }

    /// Quantas entraram e quantas saíram desde o começo: quem guarda cópia da lista (o desenrolador
    /// de pilha) sabe por aqui se ela ainda vale.
    pub fn contagem(&self) -> (u64, u64) {
        (
            self.carregadas.load(Ordering::Acquire),
            self.descarregadas.load(Ordering::Acquire),
        )
    }

    pub fn modulo_no_endereco(&self, endereco: usize) -> Option<Arc<Modulo>> {
        self.lista().iter().find(|m| m.contem(endereco)).cloned()
    }

    pub fn sistema(&self) -> &[Arc<BibliotecaDeSistema>] {
        &self.sistema
    }

    fn do_sistema(&self, nome: &str) -> Option<Arc<BibliotecaDeSistema>> {
        self.sistema.iter().find(|s| s.nome == nome).cloned()
    }

    /// A biblioteca aberta com esta alça.
    pub fn pela_alca(&self, alca: usize) -> Option<Aberta> {
        self.lista()
            .iter()
            .cloned()
            .map(Aberta::DoApp)
            .chain(self.sistema.iter().cloned().map(Aberta::DoSistema))
            .find(|a| a.alca() == alca)
    }

    /// Abre a biblioteca, pelo caminho ou só pelo nome, com as dependências dela.
    pub fn abrir(&self, pedido: &str, modo: Modo) -> Resultado<Aberta> {
        let _guarda = self.trava.tomar();
        let nao_achada = |motivo: &str| {
            let detalhe = if motivo.is_empty() {
                String::new()
            } else {
                format!(": {motivo}")
            };
            format!("dlopen failed: library \"{pedido}\" not found{detalhe}")
        };
        let nome = match pedido.rsplit_once('/') {
            None => Some(pedido),
            Some((pasta, nome)) => (pasta == PASTA_DO_SISTEMA).then_some(nome),
        };
        if let Some(sistema) = nome.and_then(|n| self.do_sistema(n)) {
            return Ok(Aberta::DoSistema(sistema));
        }
        let lista = self.lista();
        let pelo_nome = lista
            .iter()
            .find(|m| !pedido.contains('/') && m.nome == pedido);
        let carregada = match pelo_nome {
            Some(modulo) => Some(modulo.clone()),
            None => {
                let caminho = self.canonico(pedido).map_err(|e| nao_achada(&e))?;
                lista.iter().find(|m| m.caminho == caminho).cloned()
            }
        };
        if let Some(modulo) = &carregada {
            self.conferir_se_fica(modulo)
                .map_err(|motivo| format!("dlopen failed: {motivo}"))?;
        }
        let modulo = match carregada {
            Some(modulo) => modulo,
            None if modo.so_carregada => return Err(nao_achada("RTLD_NOLOAD")),
            None => self.carregar(pedido, modo.global)?,
        };
        if modo.global {
            modulo.global.store(true, Ordering::Release);
        }
        {
            let mut registros = posse(self.registros.lock());
            if let Some(r) = registros
                .iter_mut()
                .find(|r| Arc::ptr_eq(&r.modulo, &modulo))
            {
                r.aberturas += 1;
                if modo.permanente || modulo.elf.permanente || modulo.global.load(Ordering::Acquire)
                {
                    // Uma abertura que nunca é fechada. A global também fica, como no Android: as que
                    // carregaram depois podem ter ligado símbolos a ela sem depender dela.
                    r.aberturas += 1;
                }
            }
        }
        self.iniciar(&modulo);
        Ok(Aberta::DoApp(modulo))
    }

    /// O caminho canônico do arquivo pedido, das pastas de busca se o pedido é só um nome.
    fn canonico(&self, pedido: &str) -> Resultado<String> {
        if pedido.contains('/') {
            return self.arquivos.canonico(pedido);
        }
        self.arquivos
            .pastas()
            .iter()
            .map(|pasta| self.arquivos.canonico(&format!("{pasta}/{pedido}")))
            .find(Result::is_ok)
            .unwrap_or_else(|| Err(String::new()))
    }

    /// Recusa a biblioteca que está saindo da memória, ou que usa uma que está: só um destrutor
    /// chega a pedi-la.
    fn conferir_se_fica(&self, modulo: &Arc<Modulo>) -> Resultado<()> {
        let saindo = self
            .em_largura(Aberta::DoApp(modulo.clone()))
            .into_iter()
            .find_map(|aberta| match aberta {
                Aberta::DoApp(m) if m.saindo.load(Ordering::Acquire) => Some(m),
                _ => None,
            });
        saindo.map_or(Ok(()), |m| {
            Err(format!("library \"{}\" is being unloaded", m.caminho))
        })
    }

    /// Lê e monta a biblioteca, das pastas de busca se o pedido é só um nome.
    fn montar(&self, pedido: &str) -> Resultado<Modulo> {
        let biblioteca = if pedido.contains('/') {
            self.arquivos.ler(pedido)
        } else {
            self.arquivos
                .pastas()
                .iter()
                .map(|pasta| self.arquivos.ler(&format!("{pasta}/{pedido}")))
                .find(Result::is_ok)
                .unwrap_or_else(|| Err(String::new()))
        }
        .map_err(|motivo| {
            let detalhe = if motivo.is_empty() {
                motivo
            } else {
                format!(": {motivo}")
            };
            format!("library \"{pedido}\" not found{detalhe}")
        })?;
        let caminho = biblioteca.caminho.clone();
        Modulo::montar(biblioteca.caminho, &biblioteca.bytes)
            .map_err(|motivo| format!("\"{caminho}\": {motivo}"))
    }

    /// Monta a biblioteca e as dependências que faltam, liga todas, as põe na lista e diz no log quais
    /// são, com a etiqueta que o ART do Android usa. Se algo falha, nada do que foi montado fica.
    fn carregar(&self, pedido: &str, global: bool) -> Resultado<Arc<Modulo>> {
        let falha = |motivo: String| format!("dlopen failed: {motivo}");
        let antes = self.lista();
        let mut novos = vec![self.montar(pedido).map_err(falha)?];
        let mut dependencias: Vec<Vec<Escolha>> = Vec::new();
        while dependencias.len() < novos.len() {
            let atual = dependencias.len();
            let mut escolhas = Vec::new();
            for nome in novos[atual].elf.dependencias.clone() {
                escolhas.push(self.escolher(&nome, &antes, &mut novos).map_err(|motivo| {
                    falha(format!("{motivo}: needed by \"{}\"", novos[atual].caminho))
                })?);
            }
            dependencias.push(escolhas);
        }
        let ordem = self.ordem_de_busca(&antes, &novos, &dependencias);
        let mut palavras = Vec::with_capacity(novos.len());
        for modulo in &novos {
            palavras.push(self.ligar(modulo, &ordem, &novos).map_err(falha)?);
        }
        for (modulo, palavras) in novos.iter_mut().zip(palavras) {
            let caminho = modulo.caminho.clone();
            modulo
                .relocar(&palavras)
                .map_err(|motivo| falha(format!("\"{caminho}\": {motivo}")))?;
        }

        let novos: Vec<Arc<Modulo>> = novos.into_iter().map(Arc::new).collect();
        for (modulo, escolhas) in novos.iter().zip(dependencias) {
            let ligadas = escolhas
                .into_iter()
                .map(|escolha| match escolha {
                    Escolha::Nova(i) => Dependencia::DoApp(Arc::downgrade(&novos[i])),
                    Escolha::Carregada(m) => Dependencia::DoApp(Arc::downgrade(&m)),
                    Escolha::Sistema(s) => Dependencia::DoSistema(s),
                })
                .collect();
            assert!(
                modulo.dependencias.set(ligadas).is_ok()
                    && modulo.raiz.set(Arc::downgrade(&novos[0])).is_ok(),
                "biblioteca ligada duas vezes"
            );
        }
        if global {
            novos[0].global.store(true, Ordering::Release);
        }
        posse(self.registros.lock()).extend(novos.iter().map(|m| Registro {
            modulo: m.clone(),
            aberturas: 0,
        }));
        self.publicar();
        self.carregadas
            .fetch_add(novos.len() as u64, Ordering::AcqRel);
        for modulo in &novos {
            let texto = registro::em_c(format!("carregada: {}", modulo.caminho));
            registro::escrever(registro::INFORMACAO, c"nativeloader", &texto);
        }
        Ok(novos[0].clone())
    }

    /// Troca a lista pela dos registros.
    fn publicar(&self) {
        let atual = posse(self.registros.lock())
            .iter()
            .map(|r| r.modulo.clone())
            .collect();
        *posse(self.lista.write()) = Arc::new(atual);
    }

    /// Quem atende o `DT_NEEDED`: uma de sistema, uma já carregada, uma desta leva ou uma nova.
    fn escolher(
        &self,
        nome: &str,
        antes: &[Arc<Modulo>],
        novos: &mut Vec<Modulo>,
    ) -> Resultado<Escolha> {
        if let Some(sistema) = self.do_sistema(nome) {
            return Ok(Escolha::Sistema(sistema));
        }
        let carregada = |modulo: &Arc<Modulo>| {
            self.conferir_se_fica(modulo)
                .map(|()| Escolha::Carregada(modulo.clone()))
        };
        if let Some(modulo) = antes.iter().find(|m| m.nome == nome) {
            return carregada(modulo);
        }
        if let Some(i) = novos.iter().position(|m| m.nome == nome) {
            return Ok(Escolha::Nova(i));
        }
        // O nome do arquivo pode não ser o que a biblioteca diz ter, e um link simbólico leva a
        // outro arquivo.
        if let Ok(caminho) = self.canonico(nome) {
            if let Some(modulo) = antes.iter().find(|m| m.caminho == caminho) {
                return carregada(modulo);
            }
            if let Some(i) = novos.iter().position(|m| m.caminho == caminho) {
                return Ok(Escolha::Nova(i));
            }
        }
        novos.push(self.montar(nome)?);
        Ok(Escolha::Nova(novos.len() - 1))
    }

    /// As globais e, em largura, a biblioteca aberta e as dependências dela, cada uma uma vez.
    fn ordem_de_busca(
        &self,
        antes: &[Arc<Modulo>],
        novos: &[Modulo],
        dependencias: &[Vec<Escolha>],
    ) -> Vec<Escolha> {
        let mut ordem: Vec<Escolha> = Vec::new();
        for m in antes
            .iter()
            .filter(|m| m.global.load(Ordering::Acquire) && !m.saindo.load(Ordering::Acquire))
        {
            ordem.push(Escolha::Carregada(m.clone()));
        }
        let mut fila = VecDeque::from([Escolha::Nova(0)]);
        // As globais já estão na ordem, mas as dependências delas não.
        let mut vistas: Vec<usize> = Vec::new();
        while let Some(escolha) = fila.pop_front() {
            let id = escolha.identidade(novos);
            if vistas.contains(&id) {
                continue;
            }
            vistas.push(id);
            match &escolha {
                Escolha::Nova(i) => fila.extend(dependencias[*i].iter().cloned()),
                Escolha::Carregada(m) => fila.extend(
                    self.dependencias_de(&Aberta::DoApp(m.clone()))
                        .map(Escolha::from),
                ),
                Escolha::Sistema(s) => fila.extend(
                    self.dependencias_de(&Aberta::DoSistema(s.clone()))
                        .map(Escolha::from),
                ),
            }
            if !ordem.iter().any(|o| o.identidade(novos) == id) {
                ordem.push(escolha);
            }
        }
        ordem
    }

    fn dependencias_de(&self, aberta: &Aberta) -> impl Iterator<Item = Aberta> + use<> {
        let dependencias: Vec<Aberta> = match aberta {
            Aberta::DoApp(m) => m
                .dependencias
                .get()
                .into_iter()
                .flatten()
                .filter_map(|d| match d {
                    Dependencia::DoApp(m) => m.upgrade().map(Aberta::DoApp),
                    Dependencia::DoSistema(s) => Some(Aberta::DoSistema(s.clone())),
                })
                .collect(),
            Aberta::DoSistema(_) => DEPENDENCIAS
                .iter()
                .filter_map(|nome| self.do_sistema(nome))
                .map(Aberta::DoSistema)
                .collect(),
        };
        dependencias.into_iter()
    }

    /// A biblioteca e as dependências, em largura.
    fn em_largura(&self, raiz: Aberta) -> Vec<Aberta> {
        let mut ordem: Vec<Aberta> = Vec::new();
        let mut fila = VecDeque::from([raiz]);
        while let Some(aberta) = fila.pop_front() {
            if ordem.iter().any(|o| o.alca() == aberta.alca()) {
                continue;
            }
            fila.extend(self.dependencias_de(&aberta));
            ordem.push(aberta);
        }
        ordem
    }

    /// As palavras que as relocações da biblioteca escrevem: o endereço na imagem e o valor.
    fn ligar(
        &self,
        modulo: &Modulo,
        ordem: &[Escolha],
        novos: &[Modulo],
    ) -> Resultado<Vec<(u64, u64)>> {
        let arquivo = &modulo.caminho;
        let tabelas = modulo.tabelas();
        let mut resolvidos: Vec<Option<u64>> = vec![None; modulo.elf.quantos_simbolos() as usize];
        let relocacoes = modulo
            .relocacoes()
            .map_err(|motivo| format!("\"{arquivo}\": {motivo}"))?;
        let mut palavras = Vec::with_capacity(relocacoes.len());
        for r in relocacoes {
            let valor = match r.tipo {
                relocacao::NONE => continue,
                relocacao::RELATIVE => (modulo.base() as u64).wrapping_add_signed(r.adendo),
                relocacao::ABS64 | relocacao::GLOB_DAT | relocacao::JUMP_SLOT => {
                    let alvo = match resolvidos.get(r.simbolo as usize) {
                        None => {
                            return Err(format!(
                                "\"{arquivo}\": relocação com símbolo {} fora da tabela",
                                r.simbolo
                            ));
                        }
                        Some(Some(alvo)) => *alvo,
                        Some(None) => {
                            let alvo = self.resolver(modulo, tabelas, r.simbolo, ordem, novos)?;
                            resolvidos[r.simbolo as usize] = Some(alvo);
                            alvo
                        }
                    };
                    alvo.wrapping_add_signed(r.adendo)
                }
                outro => {
                    return Err(format!(
                        "\"{arquivo}\": {} não atendida",
                        nome_da_relocacao(outro)
                    ));
                }
            };
            palavras.push((r.onde, valor));
        }
        Ok(palavras)
    }

    fn resolver(
        &self,
        modulo: &Modulo,
        tabelas: &[u8],
        indice: u32,
        ordem: &[Escolha],
        novos: &[Modulo],
    ) -> Resultado<u64> {
        // O símbolo zero é o vazio: o valor é só o adendo.
        if indice == 0 {
            return Ok(0);
        }
        let caminho = &modulo.caminho;
        let invalido = || format!("\"{caminho}\": símbolo {indice} inválido");
        let simbolo = modulo.elf.simbolo(tabelas, indice).ok_or_else(invalido)?;
        let texto = modulo
            .elf
            .nome_do_simbolo(tabelas, &simbolo)
            .ok_or_else(invalido)?;
        let nao_atendido = |tipo: &str| {
            format!(
                "\"{caminho}\": símbolo \"{}\" de tipo {tipo}, que o Runtime não atende",
                String::from_utf8_lossy(texto)
            )
        };
        if let Some(tipo) = simbolo.tipo_nao_atendido() {
            return Err(nao_atendido(tipo));
        }
        if simbolo.local() && simbolo.definido() {
            return Ok((modulo.base() as u64).wrapping_add(simbolo.valor));
        }
        let nome = NomeDeSimbolo::novo(texto);
        let propria = modulo
            .elf
            .simbolica
            .then(|| modulo.procurar(&nome))
            .flatten()
            .map(|(e, s)| (e, s.tipo_nao_atendido()));
        let achado = propria.or_else(|| {
            ordem.iter().find_map(|escolha| match escolha {
                Escolha::Nova(i) => novos[*i]
                    .procurar(&nome)
                    .map(|(e, s)| (e, s.tipo_nao_atendido())),
                Escolha::Carregada(m) => Aberta::DoApp(m.clone()).procurar(&nome),
                Escolha::Sistema(s) => s.procurar(texto).map(|e| (e, None)),
            })
        });
        match achado {
            Some((_, Some(tipo))) => Err(nao_atendido(tipo)),
            Some((endereco, None)) => Ok(endereco as u64),
            None if simbolo.fraco() => Ok(0),
            None => Err(format!(
                "cannot locate symbol \"{}\" referenced by \"{caminho}\"",
                String::from_utf8_lossy(texto)
            )),
        }
    }

    /// Roda os inicializadores das dependências e depois os da biblioteca.
    fn iniciar(&self, modulo: &Arc<Modulo>) {
        for m in dependencias_antes(std::slice::from_ref(modulo)) {
            // SAFETY: todas estão na lista, portanto relocadas, e a ordem põe as dependências antes.
            unsafe { m.iniciar() };
        }
    }

    /// Desfaz uma abertura. A biblioteca que ninguém mais abriu nem usa roda os finalizadores e sai
    /// da memória, com as dependências que só ela usava. A que ainda tem código pendente fica, e sai
    /// no próximo fechamento depois que ele rodar.
    ///
    /// Um destrutor pode abrir e fechar bibliotecas: quem sai é escolhido de novo a cada uma.
    pub fn fechar(&self, alca: usize) -> Resultado<()> {
        let _guarda = self.trava.tomar();
        let aberta = self
            .pela_alca(alca)
            .ok_or("dlclose failed: invalid handle")?;
        let Aberta::DoApp(modulo) = aberta else {
            return Ok(());
        };
        posse(self.registros.lock())
            .iter_mut()
            .find(|r| Arc::ptr_eq(&r.modulo, &modulo))
            .filter(|r| r.aberturas > 0)
            .ok_or("dlclose failed: invalid handle")?
            .aberturas -= 1;
        let mut saem: Vec<Arc<Modulo>> = Vec::new();
        while let Some(m) = self.proxima_a_sair(&saem) {
            m.saindo.store(true, Ordering::Release);
            // SAFETY: ninguém mais a abriu nem depende dela; quem fecha a última garante que não há
            // thread no código dela, como no `dlclose` do Android.
            unsafe { m.finalizar() };
            saem.push(m);
        }
        if !saem.is_empty() {
            posse(self.registros.lock()).retain(|r| !contem(&saem, &r.modulo));
            self.publicar();
            self.descarregadas
                .fetch_add(saem.len() as u64, Ordering::AcqRel);
        }
        Ok(())
    }

    /// A próxima biblioteca que ninguém abriu nem usa, fora as que este fechamento já finalizou:
    /// quem depende sai antes das dependências, na ordem inversa da inicialização. A que sai por
    /// outro fechamento, o que espera este destrutor acabar, ainda usa as dependências dela.
    fn proxima_a_sair(&self, finalizadas: &[Arc<Modulo>]) -> Option<Arc<Modulo>> {
        let registros = posse(self.registros.lock());
        let em_uso = |r: &&Registro| {
            !contem(finalizadas, &r.modulo)
                && (r.aberturas > 0
                    || r.modulo.saindo.load(Ordering::Acquire)
                    || (self.codigo_pendente)(r.modulo.faixa()) > 0)
        };
        let mut usadas: Vec<usize> = Vec::new();
        for r in registros.iter().filter(em_uso) {
            for aberta in self.em_largura(Aberta::DoApp(r.modulo.clone())) {
                if !usadas.contains(&aberta.alca()) {
                    usadas.push(aberta.alca());
                }
            }
        }
        let livres: Vec<Arc<Modulo>> = registros
            .iter()
            .map(|r| r.modulo.clone())
            .filter(|m| !usadas.contains(&(Arc::as_ptr(m) as usize)))
            .collect();
        dependencias_antes(&livres)
            .into_iter()
            .rev()
            .find(|m| contem(&livres, m) && !contem(finalizadas, m))
    }

    /// A biblioteca com que esta carregou, ou ela mesma, se a outra já saiu.
    fn raiz_de(&self, modulo: Arc<Modulo>) -> Arc<Modulo> {
        modulo
            .raiz
            .get()
            .and_then(Weak::upgrade)
            .filter(|raiz| contem(&self.lista(), raiz))
            .unwrap_or(modulo)
    }

    /// `dlsym` numa biblioteca aberta: nela e nas dependências, em largura.
    pub fn procurar(&self, aberta: &Aberta, nome: &str) -> Option<usize> {
        let nome = NomeDeSimbolo::novo(nome.as_bytes());
        self.em_largura(aberta.clone())
            .iter()
            .find_map(|a| a.procurar(&nome))
            .map(|(endereco, _)| endereco)
    }

    /// `dlsym(RTLD_DEFAULT)`: as globais, o grupo com que a biblioteca que chama carregou e as de
    /// sistema.
    pub fn procurar_em_todas(&self, chamador: usize, nome: &str) -> Option<usize> {
        let nome = NomeDeSimbolo::novo(nome.as_bytes());
        let lista = self.lista();
        let globais = lista
            .iter()
            .filter(|m| m.global.load(Ordering::Acquire))
            .cloned()
            .map(Aberta::DoApp);
        let locais = self
            .modulo_no_endereco(chamador)
            .map(|m| self.em_largura(Aberta::DoApp(self.raiz_de(m))))
            .unwrap_or_default();
        globais
            .chain(locais)
            .chain(self.sistema.iter().cloned().map(Aberta::DoSistema))
            .find_map(|a| a.procurar(&nome))
            .map(|(endereco, _)| endereco)
    }

    /// `dlsym(RTLD_NEXT)`: a próxima definição depois da biblioteca que chama, nas carregadas depois
    /// dela (com `RTLD_GLOBAL`), no resto do grupo com que ela carregou e nas de sistema.
    pub fn procurar_depois(&self, chamador: usize, nome: &str) -> Option<usize> {
        let nome = NomeDeSimbolo::novo(nome.as_bytes());
        let lista = self.lista();
        let posicao = lista.iter().position(|m| m.contem(chamador));
        let seguintes = lista
            .iter()
            .skip(posicao.map_or(0, |p| p + 1))
            .filter(|m| m.global.load(Ordering::Acquire))
            .cloned()
            .map(Aberta::DoApp);
        let do_grupo = posicao
            .map(|p| self.em_largura(Aberta::DoApp(self.raiz_de(lista[p].clone()))))
            .unwrap_or_default()
            .into_iter()
            .skip_while(|a| posicao.is_some_and(|p| a.alca() != Arc::as_ptr(&lista[p]) as usize))
            .skip(1);
        seguintes
            .chain(do_grupo)
            .chain(self.sistema.iter().cloned().map(Aberta::DoSistema))
            .find_map(|a| a.procurar(&nome))
            .map(|(endereco, _)| endereco)
    }
}

fn contem(modulos: &[Arc<Modulo>], modulo: &Arc<Modulo>) -> bool {
    modulos.iter().any(|m| Arc::ptr_eq(m, modulo))
}

/// As bibliotecas do app e as dependências delas, cada uma depois das que ela usa. Num ciclo vale a
/// ordem da primeira visita, como no Android.
fn dependencias_antes(raizes: &[Arc<Modulo>]) -> Vec<Arc<Modulo>> {
    fn visitar(modulo: &Arc<Modulo>, vistas: &mut Vec<usize>, ordem: &mut Vec<Arc<Modulo>>) {
        let id = Arc::as_ptr(modulo) as usize;
        if vistas.contains(&id) {
            return;
        }
        vistas.push(id);
        for dependencia in modulo.dependencias.get().into_iter().flatten() {
            if let Dependencia::DoApp(m) = dependencia
                && let Some(m) = m.upgrade()
            {
                visitar(&m, vistas, ordem);
            }
        }
        ordem.push(modulo.clone());
    }
    let (mut vistas, mut ordem) = (Vec::new(), Vec::new());
    for modulo in raizes {
        visitar(modulo, &mut vistas, &mut ordem);
    }
    ordem
}

/// Uma biblioteca durante a carga, quando as novas ainda não têm endereço fixo.
#[derive(Clone)]
enum Escolha {
    Nova(usize),
    Carregada(Arc<Modulo>),
    Sistema(Arc<BibliotecaDeSistema>),
}

impl Escolha {
    fn identidade(&self, novos: &[Modulo]) -> usize {
        match self {
            Escolha::Nova(i) => &raw const novos[*i] as usize,
            Escolha::Carregada(m) => Arc::as_ptr(m) as usize,
            Escolha::Sistema(s) => Arc::as_ptr(s) as usize,
        }
    }
}

impl From<Aberta> for Escolha {
    fn from(aberta: Aberta) -> Self {
        match aberta {
            Aberta::DoApp(m) => Escolha::Carregada(m),
            Aberta::DoSistema(s) => Escolha::Sistema(s),
        }
    }
}
