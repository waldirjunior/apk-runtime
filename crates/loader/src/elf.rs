// SPDX-License-Identifier: Apache-2.0
// Adapted from aglose/apksim (native/)
// and modified by the APK Runtime project; see NOTICE.

//! Leitura e conferência de uma biblioteca ELF do Android arm64. Tudo o que o carregador usa do
//! arquivo passa por aqui e sai conferido contra os limites dele: um arquivo truncado ou malformado
//! vira erro com o motivo, nunca acesso fora do lugar.

use std::ops::Range;

/// O alinhamento de segmento que o carregador aceita: a página do macOS arm64 e a do Android de
/// 16 KB.
pub const PAGINA: u64 = host::imagem::PAGINA as u64;

const EM_AARCH64: u16 = 183;
const ET_DYN: u16 = 3;
const PT_LOAD: u32 = 1;
const PT_DYNAMIC: u32 = 2;
const PT_TLS: u32 = 7;
const PT_GNU_RELRO: u32 = 0x6474_e552;
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const PF_R: u32 = 4;
const SHT_PROGBITS: u32 = 1;
const SHF_EXECINSTR: u64 = 4;
const TAMANHO_DO_SIMBOLO: usize = 24;
const TAMANHO_DA_RELOCACAO: usize = 24;
const TAMANHO_DO_CABECALHO_DE_PROGRAMA: usize = 56;
const TAMANHO_DO_CABECALHO_DE_SECAO: usize = 64;

const DF_SYMBOLIC: u64 = 2;
const DF_TEXTREL: u64 = 4;
const DF_1_GLOBAL: u64 = 2;
const DF_1_NODELETE: u64 = 8;

mod dt {
    pub const NULL: u64 = 0;
    pub const NEEDED: u64 = 1;
    pub const PLTRELSZ: u64 = 2;
    pub const HASH: u64 = 4;
    pub const STRTAB: u64 = 5;
    pub const SYMTAB: u64 = 6;
    pub const RELA: u64 = 7;
    pub const RELASZ: u64 = 8;
    pub const RELAENT: u64 = 9;
    pub const STRSZ: u64 = 10;
    pub const SYMENT: u64 = 11;
    pub const INIT: u64 = 12;
    pub const FINI: u64 = 13;
    pub const SONAME: u64 = 14;
    pub const SYMBOLIC: u64 = 16;
    pub const REL: u64 = 17;
    pub const PLTREL: u64 = 20;
    pub const TEXTREL: u64 = 22;
    pub const JMPREL: u64 = 23;
    pub const INIT_ARRAY: u64 = 25;
    pub const FINI_ARRAY: u64 = 26;
    pub const INIT_ARRAYSZ: u64 = 27;
    pub const FINI_ARRAYSZ: u64 = 28;
    pub const FLAGS: u64 = 30;
    pub const RELR: u64 = 36;
    pub const ANDROID_REL: u64 = 0x6000_000f;
    pub const ANDROID_RELA: u64 = 0x6000_0011;
    pub const ANDROID_RELASZ: u64 = 0x6000_0012;
    pub const ANDROID_RELR: u64 = 0x6fff_e000;
    pub const GNU_HASH: u64 = 0x6fff_fef5;
    pub const FLAGS_1: u64 = 0x6fff_fffb;
}

pub type Resultado<T> = Result<T, String>;

/// Um cabeçalho de programa, no layout do ELF64, que é o que `dl_iterate_phdr` entrega.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CabecalhoDePrograma {
    pub tipo: u32,
    pub permissoes: u32,
    pub deslocamento: u64,
    pub endereco: u64,
    pub endereco_fisico: u64,
    pub no_arquivo: u64,
    pub na_memoria: u64,
    pub alinhamento: u64,
}

impl CabecalhoDePrograma {
    pub fn executavel(&self) -> bool {
        self.permissoes & PF_X != 0
    }

    pub fn gravavel(&self) -> bool {
        self.permissoes & PF_W != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Simbolo {
    pub nome: u32,
    pub info: u8,
    pub secao: u16,
    pub valor: u64,
    pub tamanho: u64,
}

impl Simbolo {
    const STB_LOCAL: u8 = 0;
    const STB_GLOBAL: u8 = 1;
    const STB_WEAK: u8 = 2;
    const STT_TLS: u8 = 6;
    const STT_GNU_IFUNC: u8 = 10;

    fn ligacao(&self) -> u8 {
        self.info >> 4
    }

    pub fn definido(&self) -> bool {
        self.secao != 0
    }

    pub fn local(&self) -> bool {
        self.ligacao() == Self::STB_LOCAL
    }

    pub fn fraco(&self) -> bool {
        self.ligacao() == Self::STB_WEAK
    }

    /// Visível para as outras bibliotecas, como no carregador do Android: definido, global ou fraco.
    pub fn exportado(&self) -> bool {
        self.definido() && matches!(self.ligacao(), Self::STB_GLOBAL | Self::STB_WEAK)
    }

    /// O tipo que o carregador não sabe ligar, pelo nome.
    pub fn tipo_nao_atendido(&self) -> Option<&'static str> {
        match self.info & 15 {
            Self::STT_TLS => Some("STT_TLS"),
            Self::STT_GNU_IFUNC => Some("STT_GNU_IFUNC"),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relocacao {
    pub onde: u64,
    pub tipo: u32,
    pub simbolo: u32,
    pub adendo: i64,
}

impl Relocacao {
    fn nova(onde: u64, info: u64, adendo: i64) -> Self {
        Self {
            onde,
            tipo: info as u32,
            simbolo: (info >> 32) as u32,
            adendo,
        }
    }
}

/// Lê as relocações empacotadas do Android (`DT_ANDROID_RELA`, formato APS2, que o `lld` gera com
/// `--pack-dyn-relocs=android`): inteiros SLEB128 com as diferenças entre uma relocação e a
/// anterior, em grupos que dizem o que as do grupo têm em comum
/// (`bionic/linker/linker_reloc_iterators.h`, lido como referência).
fn desempacotar(bytes: &[u8], limite: u64) -> Resultado<Vec<Relocacao>> {
    const MESMO_INFO: u64 = 1;
    const MESMA_DISTANCIA: u64 = 2;
    const MESMO_ADENDO: u64 = 4;
    const COM_ADENDO: u64 = 8;
    let invalidas = || "relocações empacotadas inválidas".to_owned();
    let mut resto = bytes.strip_prefix(b"APS2").ok_or_else(invalidas)?.iter();
    let mut proximo = || -> Resultado<u64> {
        let (mut valor, mut posicao) = (0u64, 0);
        loop {
            let byte = *resto.next().ok_or_else(invalidas)?;
            if posicao < 64 {
                valor |= u64::from(byte & 0x7f) << posicao;
            }
            posicao += 7;
            if byte & 0x80 == 0 {
                if posicao < 64 && byte & 0x40 != 0 {
                    valor |= u64::MAX << posicao;
                }
                return Ok(valor);
            }
        }
    };
    let quantas = proximo()?;
    if quantas > limite {
        return Err(invalidas());
    }
    let mut onde = proximo()?;
    let (mut info, mut adendo) = (0, 0i64);
    let mut todas = Vec::new();
    while (todas.len() as u64) < quantas {
        let tamanho = proximo()?;
        if tamanho == 0 || tamanho > quantas - todas.len() as u64 {
            return Err(invalidas());
        }
        let marcas = proximo()?;
        let tem = |marca| marcas & marca != 0;
        let distancia = tem(MESMA_DISTANCIA).then(&mut proximo).transpose()?;
        if tem(MESMO_INFO) {
            info = proximo()?;
        }
        if !tem(COM_ADENDO) {
            adendo = 0;
        } else if tem(MESMO_ADENDO) {
            adendo = adendo.wrapping_add(proximo()? as i64);
        }
        for _ in 0..tamanho {
            let passo = distancia.map_or_else(&mut proximo, Ok)?;
            onde = onde.wrapping_add(passo);
            if !tem(MESMO_INFO) {
                info = proximo()?;
            }
            if tem(COM_ADENDO) && !tem(MESMO_ADENDO) {
                adendo = adendo.wrapping_add(proximo()? as i64);
            }
            todas.push(Relocacao::nova(onde, info, adendo));
        }
    }
    Ok(todas)
}

/// O nome de um tipo de relocação do arm64, para as mensagens.
pub fn nome_da_relocacao(tipo: u32) -> String {
    let nome = match tipo {
        0 => "R_AARCH64_NONE",
        257 => "R_AARCH64_ABS64",
        258 => "R_AARCH64_ABS32",
        259 => "R_AARCH64_ABS16",
        260 => "R_AARCH64_PREL64",
        261 => "R_AARCH64_PREL32",
        262 => "R_AARCH64_PREL16",
        1024 => "R_AARCH64_COPY",
        1025 => "R_AARCH64_GLOB_DAT",
        1026 => "R_AARCH64_JUMP_SLOT",
        1027 => "R_AARCH64_RELATIVE",
        1028 => "R_AARCH64_TLS_DTPMOD",
        1029 => "R_AARCH64_TLS_DTPREL",
        1030 => "R_AARCH64_TLS_TPREL",
        1031 => "R_AARCH64_TLSDESC",
        1032 => "R_AARCH64_IRELATIVE",
        _ => return format!("relocação de tipo {tipo}"),
    };
    nome.to_owned()
}

/// Uma faixa do arquivo com um vetor de estruturas de tamanho fixo.
type Faixa = Range<usize>;

#[derive(Clone, Debug, PartialEq, Eq)]
struct HashGnu {
    baldes: u32,
    primeiro: u32,
    palavras: u32,
    deslocamento: u32,
    filtro: usize,
    tabela_de_baldes: usize,
    cadeias: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct HashSysV {
    baldes: u32,
    tabela_de_baldes: usize,
    cadeias: usize,
}

/// O que o carregador usa de uma biblioteca. As tabelas de símbolos ficam no arquivo mapeado: os
/// métodos que as leem recebem os bytes delas ([`Elf::tabelas`]).
#[derive(Clone, Debug)]
pub struct Elf {
    pub cabecalhos: Box<[CabecalhoDePrograma]>,
    /// Do endereço zero ao fim do último segmento, em páginas.
    pub tamanho: u64,
    pub soname: Option<String>,
    pub dependencias: Vec<String>,
    /// As faixas de endereço das seções de instruções.
    pub codigo: Vec<Range<u64>>,
    /// As páginas que ficam só para leitura depois das relocações.
    pub relro: Option<Range<u64>>,
    pub inicio: Option<u64>,
    pub vetor_de_inicio: Range<u64>,
    pub fim: Option<u64>,
    pub vetor_de_fim: Range<u64>,
    pub simbolica: bool,
    pub global: bool,
    pub permanente: bool,
    /// O segmento só de leitura que contém as tabelas de símbolos e de relocações, e as faixas
    /// delas, relativas a ele.
    tabelas: usize,
    relocacoes: [Faixa; 2],
    empacotadas: Faixa,
    simbolos: Faixa,
    textos: Faixa,
    hash_gnu: Option<HashGnu>,
    hash_sysv: Option<HashSysV>,
}

fn u16_em(bytes: &[u8], em: usize) -> Resultado<u16> {
    vetor(bytes, em).map(u16::from_le_bytes)
}

fn u32_em(bytes: &[u8], em: usize) -> Resultado<u32> {
    vetor(bytes, em).map(u32::from_le_bytes)
}

fn u64_em(bytes: &[u8], em: usize) -> Resultado<u64> {
    vetor(bytes, em).map(u64::from_le_bytes)
}

fn vetor<const N: usize>(bytes: &[u8], em: usize) -> Resultado<[u8; N]> {
    em.checked_add(N)
        .and_then(|fim| bytes.get(em..fim))
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| "arquivo truncado".to_owned())
}

/// A string terminada em zero que começa em `em`.
fn texto_em(textos: &[u8], em: usize) -> Option<&[u8]> {
    let resto = textos.get(em..)?;
    resto.iter().position(|b| *b == 0).map(|fim| &resto[..fim])
}

fn vetor_de(bytes: &[u8], inicio: u64, quantos: usize, tamanho: usize) -> Resultado<Faixa> {
    let inicio = usize::try_from(inicio).map_err(|_| "deslocamento fora do arquivo")?;
    quantos
        .checked_mul(tamanho)
        .and_then(|t| inicio.checked_add(t))
        .filter(|fim| *fim <= bytes.len())
        .map(|fim| inicio..fim)
        .ok_or_else(|| "tabela fora do arquivo".to_owned())
}

fn ler_cabecalhos(arquivo: &[u8]) -> Resultado<Box<[CabecalhoDePrograma]>> {
    if arquivo.get(..4) != Some(b"\x7fELF") {
        return Err("não é um arquivo ELF".into());
    }
    if arquivo.len() < 64 {
        return Err("arquivo truncado".into());
    }
    if arquivo[4] != 2 || arquivo[5] != 1 {
        return Err("não é um ELF de 64 bits little-endian".into());
    }
    let maquina = u16_em(arquivo, 18)?;
    if maquina != EM_AARCH64 {
        return Err(format!(
            "é para a máquina ELF {maquina}, e não para arm64 (183)"
        ));
    }
    if u16_em(arquivo, 16)? != ET_DYN {
        return Err("não é uma biblioteca dinâmica (ET_DYN)".into());
    }
    if usize::from(u16_em(arquivo, 54)?) != TAMANHO_DO_CABECALHO_DE_PROGRAMA {
        return Err("tamanho de cabeçalho de programa inesperado".into());
    }
    let faixa = vetor_de(
        arquivo,
        u64_em(arquivo, 32)?,
        usize::from(u16_em(arquivo, 56)?),
        TAMANHO_DO_CABECALHO_DE_PROGRAMA,
    )?;
    arquivo[faixa]
        .chunks_exact(TAMANHO_DO_CABECALHO_DE_PROGRAMA)
        .map(|c| {
            Ok(CabecalhoDePrograma {
                tipo: u32_em(c, 0)?,
                permissoes: u32_em(c, 4)?,
                deslocamento: u64_em(c, 8)?,
                endereco: u64_em(c, 16)?,
                endereco_fisico: u64_em(c, 24)?,
                no_arquivo: u64_em(c, 32)?,
                na_memoria: u64_em(c, 40)?,
                alinhamento: u64_em(c, 48)?,
            })
        })
        .collect()
}

/// Confere os segmentos de carga e devolve o tamanho da imagem.
fn conferir_segmentos(arquivo: &[u8], cabecalhos: &[CabecalhoDePrograma]) -> Resultado<u64> {
    let mut fim_anterior = 0;
    let mut algum = false;
    for c in cabecalhos.iter().filter(|c| c.tipo == PT_LOAD) {
        if c.alinhamento < PAGINA || !c.alinhamento.is_power_of_two() {
            return Err(format!(
                "segmento alinhado a {:#x}: o Runtime só carrega bibliotecas alinhadas a 16 KB",
                c.alinhamento
            ));
        }
        if c.endereco % PAGINA != c.deslocamento % PAGINA {
            return Err(
                "segmento com endereço e deslocamento em posições diferentes da página".into(),
            );
        }
        if c.permissoes & (PF_W | PF_X) == PF_W | PF_X {
            return Err("segmento gravável e executável".into());
        }
        let fim = c
            .endereco
            .checked_add(c.na_memoria)
            .filter(|f| *f < 1 << 32)
            .ok_or("segmento grande demais")?;
        if c.no_arquivo > c.na_memoria || c.permissoes & PF_R == 0 {
            return Err("segmento de carga inválido".into());
        }
        vetor_de(
            arquivo,
            c.deslocamento,
            usize::try_from(c.no_arquivo).map_err(|_| "segmento grande demais")?,
            1,
        )
        .map_err(|_| "segmento fora do arquivo".to_owned())?;
        if c.endereco / PAGINA * PAGINA < fim_anterior {
            return Err("segmentos sobrepostos ou fora de ordem".into());
        }
        fim_anterior = fim.next_multiple_of(PAGINA);
        algum = true;
    }
    if !algum {
        return Err("sem segmento de carga".into());
    }
    if cabecalhos
        .iter()
        .any(|c| c.tipo == PT_TLS && c.na_memoria > 0)
    {
        return Err(
            "usa armazenamento por thread do ELF (PT_TLS), que o Runtime não atende".into(),
        );
    }
    Ok(fim_anterior)
}

/// As faixas de endereço das seções de instruções. Como o carregador do Android, exige a tabela de
/// seções; sem ela não há como separar instrução de constante no segmento executável.
fn secoes_de_codigo(
    arquivo: &[u8],
    cabecalhos: &[CabecalhoDePrograma],
) -> Resultado<Vec<Range<u64>>> {
    let quantas = usize::from(u16_em(arquivo, 60)?);
    if quantas == 0 || usize::from(u16_em(arquivo, 58)?) != TAMANHO_DO_CABECALHO_DE_SECAO {
        return Err("sem tabela de seções".into());
    }
    let faixa = vetor_de(
        arquivo,
        u64_em(arquivo, 40)?,
        quantas,
        TAMANHO_DO_CABECALHO_DE_SECAO,
    )?;
    let mut faixas = Vec::new();
    for secao in arquivo[faixa].chunks_exact(TAMANHO_DO_CABECALHO_DE_SECAO) {
        if u32_em(secao, 4)? != SHT_PROGBITS || u64_em(secao, 8)? & SHF_EXECINSTR == 0 {
            continue;
        }
        let (inicio, tamanho) = (u64_em(secao, 16)?, u64_em(secao, 32)?);
        let fim = inicio
            .checked_add(tamanho)
            .ok_or("seção fora do segmento")?;
        let dentro = cabecalhos.iter().any(|c| {
            c.tipo == PT_LOAD
                && c.executavel()
                && inicio >= c.endereco
                && fim <= c.endereco + c.no_arquivo
        });
        if !dentro || inicio % 4 != 0 {
            return Err("seção de instruções fora do segmento executável".into());
        }
        faixas.push(inicio..fim);
    }
    Ok(faixas)
}

/// A `.dynamic` lida, com os últimos valores de cada marca.
#[derive(Default)]
struct Dinamica {
    entradas: Vec<(u64, u64)>,
}

impl Dinamica {
    fn ler(arquivo: &[u8], cabecalhos: &[CabecalhoDePrograma]) -> Resultado<Dinamica> {
        let c = cabecalhos
            .iter()
            .find(|c| c.tipo == PT_DYNAMIC)
            .ok_or("sem segmento PT_DYNAMIC")?;
        let faixa = vetor_de(
            arquivo,
            c.deslocamento,
            usize::try_from(c.no_arquivo).map_err(|_| "PT_DYNAMIC grande demais")?,
            1,
        )?;
        let mut entradas = Vec::new();
        for e in arquivo[faixa].chunks_exact(16) {
            let (marca, valor) = (u64_em(e, 0)?, u64_em(e, 8)?);
            if marca == dt::NULL {
                break;
            }
            entradas.push((marca, valor));
        }
        Ok(Dinamica { entradas })
    }

    fn valor(&self, marca: u64) -> Option<u64> {
        self.entradas
            .iter()
            .rev()
            .find(|(m, _)| *m == marca)
            .map(|(_, v)| *v)
    }
}

/// O deslocamento no arquivo de um endereço com `tamanho` bytes, e o segmento dele.
fn no_arquivo(
    cabecalhos: &[CabecalhoDePrograma],
    endereco: u64,
    tamanho: u64,
) -> Resultado<(usize, usize)> {
    let fim = endereco.checked_add(tamanho).ok_or("endereço inválido")?;
    cabecalhos
        .iter()
        .enumerate()
        .find(|(_, c)| {
            c.tipo == PT_LOAD && endereco >= c.endereco && fim <= c.endereco + c.no_arquivo
        })
        .and_then(|(i, c)| {
            usize::try_from(c.deslocamento + (endereco - c.endereco))
                .ok()
                .map(|d| (i, d))
        })
        .ok_or_else(|| format!("endereço {endereco:#x} fora dos segmentos"))
}

/// Uma faixa de endereços de um vetor de ponteiros (`DT_INIT_ARRAY` e `DT_FINI_ARRAY`), dentro de um
/// segmento.
fn vetor_de_funcoes(
    cabecalhos: &[CabecalhoDePrograma],
    inicio: Option<u64>,
    tamanho: Option<u64>,
) -> Resultado<Range<u64>> {
    let (Some(inicio), Some(tamanho)) = (inicio, tamanho) else {
        return Ok(0..0);
    };
    if tamanho % 8 != 0 || inicio % 8 != 0 {
        return Err("vetor de inicializadores desalinhado".into());
    }
    no_arquivo(cabecalhos, inicio, tamanho)?;
    Ok(inicio..inicio + tamanho)
}

fn conferir_marcas(dinamica: &Dinamica) -> Resultado<()> {
    for (marca, nome) in [
        (dt::REL, "DT_REL"),
        (dt::RELR, "DT_RELR"),
        (dt::ANDROID_REL, "DT_ANDROID_REL"),
        (dt::ANDROID_RELR, "DT_ANDROID_RELR"),
    ] {
        if dinamica.valor(marca).is_some() {
            return Err(format!("usa relocações {nome}, que o Runtime não atende"));
        }
    }
    if dinamica.valor(dt::TEXTREL).is_some()
        || dinamica.valor(dt::FLAGS).unwrap_or(0) & DF_TEXTREL != 0
    {
        return Err("tem relocações no código (DT_TEXTREL)".into());
    }
    for (marca, esperado, nome) in [
        (dt::SYMENT, TAMANHO_DO_SIMBOLO as u64, "DT_SYMENT"),
        (dt::RELAENT, TAMANHO_DA_RELOCACAO as u64, "DT_RELAENT"),
        (dt::PLTREL, dt::RELA, "DT_PLTREL"),
    ] {
        if dinamica.valor(marca).is_some_and(|v| v != esperado) {
            return Err(format!("{nome} inesperado"));
        }
    }
    Ok(())
}

impl Elf {
    pub fn ler(arquivo: &[u8]) -> Resultado<Elf> {
        let cabecalhos = ler_cabecalhos(arquivo)?;
        let tamanho = conferir_segmentos(arquivo, &cabecalhos)?;
        let codigo = secoes_de_codigo(arquivo, &cabecalhos)?;
        let dinamica = Dinamica::ler(arquivo, &cabecalhos)?;
        conferir_marcas(&dinamica)?;

        let obrigatoria = |marca, nome: &str| {
            dinamica
                .valor(marca)
                .ok_or_else(|| format!("sem {nome} na .dynamic"))
        };
        let endereco_dos_textos = obrigatoria(dt::STRTAB, "DT_STRTAB")?;
        let endereco_dos_simbolos = obrigatoria(dt::SYMTAB, "DT_SYMTAB")?;
        let (segmento, textos) = no_arquivo(
            &cabecalhos,
            endereco_dos_textos,
            obrigatoria(dt::STRSZ, "DT_STRSZ")?,
        )?;
        let base = &cabecalhos[segmento];
        if base.gravavel() {
            return Err("tabela de símbolos em segmento gravável".into());
        }
        let inicio_do_segmento = base.deslocamento as usize;
        let tabelas = &arquivo[inicio_do_segmento..inicio_do_segmento + base.no_arquivo as usize];
        // As faixas passam a ser relativas ao segmento, que é como ele fica na memória.
        let relativo = |endereco: u64| -> Resultado<usize> {
            match no_arquivo(&cabecalhos, endereco, 0)? {
                (s, d) if s == segmento => Ok(d - inicio_do_segmento),
                _ => Err("tabelas de símbolos em segmentos diferentes".into()),
            }
        };
        let textos = textos - inicio_do_segmento
            ..textos - inicio_do_segmento + dinamica.valor(dt::STRSZ).unwrap_or(0) as usize;
        let inicio_dos_simbolos = relativo(endereco_dos_simbolos)?;
        let hash_gnu = dinamica
            .valor(dt::GNU_HASH)
            .map(|e| HashGnu::ler(tabelas, relativo(e)?))
            .transpose()?;
        let hash_sysv = dinamica
            .valor(dt::HASH)
            .map(|e| HashSysV::ler(tabelas, relativo(e)?))
            .transpose()?;
        let quantos = match (&hash_sysv, &hash_gnu) {
            (Some((_, quantos)), _) => *quantos,
            (None, Some(gnu)) => gnu.quantos_simbolos(tabelas)?,
            (None, None) => return Err("sem DT_GNU_HASH nem DT_HASH".into()),
        };
        let simbolos = vetor_de(
            tabelas,
            inicio_dos_simbolos as u64,
            quantos as usize,
            TAMANHO_DO_SIMBOLO,
        )?;

        let relocacoes = |inicio, tamanho: u64| -> Resultado<Faixa> {
            let Some(inicio) = dinamica.valor(inicio) else {
                return Ok(0..0);
            };
            let tamanho = dinamica.valor(tamanho).unwrap_or(0);
            vetor_de(tabelas, relativo(inicio)? as u64, tamanho as usize, 1)
        };
        let tabelas_de_relocacao = [
            relocacoes(dt::RELA, dt::RELASZ)?,
            relocacoes(dt::JMPREL, dt::PLTRELSZ)?,
        ];
        if tabelas_de_relocacao
            .iter()
            .any(|f| f.len() % TAMANHO_DA_RELOCACAO != 0)
        {
            return Err("tabela de relocações com tamanho inválido".into());
        }
        let nome = |posicao: u64| -> Resultado<String> {
            usize::try_from(posicao)
                .ok()
                .and_then(|p| texto_em(&tabelas[textos.clone()], p))
                .and_then(|t| std::str::from_utf8(t).ok())
                .map(str::to_owned)
                .ok_or_else(|| "nome de biblioteca inválido na .dynamic".to_owned())
        };
        let relro = cabecalhos
            .iter()
            .find(|c| c.tipo == PT_GNU_RELRO && c.na_memoria > 0)
            .map(|c| {
                // Como o carregador do Android: a página do começo à do fim, que o ligador garante
                // não ter dado gravável depois do RELRO.
                let faixa = c.endereco / PAGINA * PAGINA
                    ..c.endereco
                        .saturating_add(c.na_memoria)
                        .checked_next_multiple_of(PAGINA)
                        .unwrap_or(u64::MAX);
                let coberta = cabecalhos.iter().any(|s| {
                    s.tipo == PT_LOAD
                        && s.gravavel()
                        && faixa.start >= s.endereco / PAGINA * PAGINA
                        && faixa.end <= (s.endereco + s.na_memoria).next_multiple_of(PAGINA)
                });
                if coberta {
                    Ok(faixa)
                } else {
                    Err("PT_GNU_RELRO fora do segmento de dados".to_owned())
                }
            })
            .transpose()?;
        let funcao = |marca| dinamica.valor(marca).filter(|v| *v != 0);
        for endereco in [funcao(dt::INIT), funcao(dt::FINI)].into_iter().flatten() {
            let (s, _) = no_arquivo(&cabecalhos, endereco, 4)?;
            if !cabecalhos[s].executavel() {
                return Err("DT_INIT ou DT_FINI fora do código".into());
            }
        }
        let opcoes = dinamica.valor(dt::FLAGS_1).unwrap_or(0);

        Ok(Elf {
            tamanho,
            soname: dinamica.valor(dt::SONAME).map(nome).transpose()?,
            dependencias: dinamica
                .entradas
                .iter()
                .filter(|(m, _)| *m == dt::NEEDED)
                .map(|(_, v)| nome(*v))
                .collect::<Resultado<_>>()?,
            codigo,
            relro,
            inicio: funcao(dt::INIT),
            vetor_de_inicio: vetor_de_funcoes(
                &cabecalhos,
                dinamica.valor(dt::INIT_ARRAY),
                dinamica.valor(dt::INIT_ARRAYSZ),
            )?,
            fim: funcao(dt::FINI),
            vetor_de_fim: vetor_de_funcoes(
                &cabecalhos,
                dinamica.valor(dt::FINI_ARRAY),
                dinamica.valor(dt::FINI_ARRAYSZ),
            )?,
            simbolica: dinamica.valor(dt::SYMBOLIC).is_some()
                || dinamica.valor(dt::FLAGS).unwrap_or(0) & DF_SYMBOLIC != 0,
            global: opcoes & DF_1_GLOBAL != 0,
            permanente: opcoes & DF_1_NODELETE != 0,
            tabelas: segmento,
            relocacoes: tabelas_de_relocacao,
            empacotadas: relocacoes(dt::ANDROID_RELA, dt::ANDROID_RELASZ)?,
            simbolos,
            textos,
            hash_gnu,
            hash_sysv: hash_sysv.map(|(h, _)| h),
            cabecalhos,
        })
    }

    pub fn segmentos(&self) -> impl Iterator<Item = &CabecalhoDePrograma> {
        self.cabecalhos.iter().filter(|c| c.tipo == PT_LOAD)
    }

    /// O segmento, só para leitura, das tabelas de símbolos e de relocações: o carregador dá os bytes dele aos
    /// métodos que as leem.
    pub fn segmento_das_tabelas(&self) -> &CabecalhoDePrograma {
        &self.cabecalhos[self.tabelas]
    }

    /// As relocações, na ordem do carregador do Android: as empacotadas, as de dados e as de
    /// chamada.
    pub fn relocacoes(&self, tabelas: &[u8]) -> Resultado<Vec<Relocacao>> {
        let mut todas = Vec::new();
        if !self.empacotadas.is_empty() {
            // Um grupo diz quantas relocações tem sem gastar um byte com cada uma. Cada uma escreve
            // uma palavra dos dados que vieram do arquivo: mais que isso é um arquivo malformado.
            let limite = self
                .segmentos()
                .filter(|s| s.gravavel())
                .map(|s| s.no_arquivo / 8)
                .sum();
            todas = desempacotar(&tabelas[self.empacotadas.clone()], limite)?;
        }
        for faixa in self.relocacoes.clone() {
            for r in tabelas[faixa].chunks_exact(TAMANHO_DA_RELOCACAO) {
                todas.push(Relocacao::nova(
                    u64_em(r, 0)?,
                    u64_em(r, 8)?,
                    u64_em(r, 16)? as i64,
                ));
            }
        }
        Ok(todas)
    }

    pub fn quantos_simbolos(&self) -> u32 {
        (self.simbolos.len() / TAMANHO_DO_SIMBOLO) as u32
    }

    pub fn simbolo(&self, tabelas: &[u8], indice: u32) -> Option<Simbolo> {
        let em = self.simbolos.start + indice as usize * TAMANHO_DO_SIMBOLO;
        if indice >= self.quantos_simbolos() {
            return None;
        }
        let s = &tabelas[em..em + TAMANHO_DO_SIMBOLO];
        Some(Simbolo {
            nome: u32_em(s, 0).ok()?,
            info: s[4],
            secao: u16_em(s, 6).ok()?,
            valor: u64_em(s, 8).ok()?,
            tamanho: u64_em(s, 16).ok()?,
        })
    }

    pub fn nome_do_simbolo<'a>(&self, tabelas: &'a [u8], simbolo: &Simbolo) -> Option<&'a [u8]> {
        texto_em(&tabelas[self.textos.clone()], simbolo.nome as usize)
    }

    /// Onde o nome do símbolo, terminado em zero, começa nos bytes das tabelas.
    pub fn posicao_do_nome(&self, tabelas: &[u8], simbolo: &Simbolo) -> Option<usize> {
        self.nome_do_simbolo(tabelas, simbolo)
            .map(|_| self.textos.start + simbolo.nome as usize)
    }

    /// A definição do símbolo que esta biblioteca exporta com este nome.
    pub fn procurar(&self, tabelas: &[u8], nome: &NomeDeSimbolo) -> Option<Simbolo> {
        let serve = |indice: u32| {
            self.simbolo(tabelas, indice)
                .filter(|s| s.exportado() && self.nome_do_simbolo(tabelas, s) == Some(nome.texto))
        };
        if let Some(gnu) = &self.hash_gnu {
            return gnu.candidatos(tabelas, nome.hash_gnu)?.find_map(serve);
        }
        let sysv = self.hash_sysv.as_ref()?;
        let mut indice = u32_em(
            tabelas,
            sysv.tabela_de_baldes + (nome.hash_sysv() % sysv.baldes) as usize * 4,
        )
        .ok()?;
        // Uma cadeia tem no máximo um elemento por símbolo: mais que isso é um ciclo no arquivo.
        for _ in 0..self.quantos_simbolos() {
            if indice == 0 {
                return None;
            }
            if let Some(s) = serve(indice) {
                return Some(s);
            }
            indice = u32_em(tabelas, sysv.cadeias + indice as usize * 4).ok()?;
        }
        None
    }

    /// O símbolo definido que contém o endereço, para `dladdr`: o de começo mais próximo.
    pub fn simbolo_no_endereco(&self, tabelas: &[u8], endereco: u64) -> Option<Simbolo> {
        (0..self.quantos_simbolos())
            .filter_map(|i| self.simbolo(tabelas, i))
            .filter(|s| {
                s.definido()
                    && s.tipo_nao_atendido() != Some("STT_TLS")
                    && (endereco == s.valor
                        || (endereco > s.valor && endereco - s.valor < s.tamanho))
            })
            .max_by_key(|s| s.valor)
    }
}

impl HashGnu {
    fn ler(tabelas: &[u8], em: usize) -> Resultado<HashGnu> {
        let campo = |i: usize| u32_em(tabelas, em + i * 4);
        let (baldes, primeiro, palavras, deslocamento) =
            (campo(0)?, campo(1)?, campo(2)?, campo(3)?);
        if baldes == 0 || !palavras.is_power_of_two() || deslocamento >= u32::BITS {
            return Err("DT_GNU_HASH inválido".into());
        }
        let filtro = em + 16;
        let tabela_de_baldes = vetor_de(tabelas, filtro as u64, palavras as usize, 8)?.end;
        let cadeias = vetor_de(tabelas, tabela_de_baldes as u64, baldes as usize, 4)?.end;
        Ok(HashGnu {
            baldes,
            primeiro,
            palavras,
            deslocamento,
            filtro,
            tabela_de_baldes,
            cadeias,
        })
    }

    fn cadeia(&self, tabelas: &[u8], indice: u32) -> Resultado<u32> {
        let posicao = indice
            .checked_sub(self.primeiro)
            .ok_or("DT_GNU_HASH inválido")?;
        u32_em(tabelas, self.cadeias + posicao as usize * 4)
    }

    /// Quantos símbolos a tabela tem: um depois do último da cadeia que começa mais adiante.
    fn quantos_simbolos(&self, tabelas: &[u8]) -> Resultado<u32> {
        let mut ultimo = 0;
        for i in 0..self.baldes as usize {
            ultimo = ultimo.max(u32_em(tabelas, self.tabela_de_baldes + i * 4)?);
        }
        if ultimo == 0 {
            return Ok(self.primeiro);
        }
        let depois = |indice: u32| indice.checked_add(1).ok_or("DT_GNU_HASH inválido");
        while self.cadeia(tabelas, ultimo)? & 1 == 0 {
            ultimo = depois(ultimo)?;
        }
        Ok(depois(ultimo)?)
    }

    /// Os símbolos da cadeia com este hash, ou `None` se o filtro diz que não há.
    fn candidatos<'a>(
        &'a self,
        tabelas: &'a [u8],
        hash: u32,
    ) -> Option<impl Iterator<Item = u32> + 'a> {
        let palavra = u64_em(
            tabelas,
            self.filtro + (hash / 64 % self.palavras) as usize * 8,
        )
        .ok()?;
        let mascara = 1u64 << (hash % 64) | 1u64 << ((hash >> self.deslocamento) % 64);
        if palavra & mascara != mascara {
            return None;
        }
        let primeiro = u32_em(
            tabelas,
            self.tabela_de_baldes + (hash % self.baldes) as usize * 4,
        )
        .ok()
        .filter(|i| *i != 0)?;
        let mut proximo = Some(primeiro);
        Some(
            std::iter::from_fn(move || {
                let indice = proximo?;
                let elo = self.cadeia(tabelas, indice).ok()?;
                proximo = (elo & 1 == 0).then_some(indice + 1);
                Some((indice, elo))
            })
            .filter(move |(_, elo)| elo | 1 == hash | 1)
            .map(|(indice, _)| indice),
        )
    }
}

impl HashSysV {
    /// A tabela e o número de símbolos, que ela diz.
    fn ler(tabelas: &[u8], em: usize) -> Resultado<(HashSysV, u32)> {
        let (baldes, quantos) = (u32_em(tabelas, em)?, u32_em(tabelas, em + 4)?);
        if baldes == 0 {
            return Err("DT_HASH inválido".into());
        }
        let tabela_de_baldes = em + 8;
        let cadeias = vetor_de(tabelas, tabela_de_baldes as u64, baldes as usize, 4)?.end;
        vetor_de(tabelas, cadeias as u64, quantos as usize, 4)?;
        Ok((
            HashSysV {
                baldes,
                tabela_de_baldes,
                cadeias,
            },
            quantos,
        ))
    }
}

/// O nome de um símbolo procurado, com o hash GNU calculado uma vez para todas as bibliotecas.
pub struct NomeDeSimbolo<'a> {
    pub texto: &'a [u8],
    hash_gnu: u32,
}

impl<'a> NomeDeSimbolo<'a> {
    pub fn novo(texto: &'a [u8]) -> Self {
        let hash_gnu = texto.iter().fold(5381u32, |h, b| {
            h.wrapping_mul(33).wrapping_add(u32::from(*b))
        });
        Self { texto, hash_gnu }
    }

    fn hash_sysv(&self) -> u32 {
        self.texto.iter().fold(0u32, |h, b| {
            let h = (h << 4).wrapping_add(u32::from(*b));
            let alto = h & 0xf000_0000;
            (h ^ alto >> 24) & !alto
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Um inteiro em SLEB128.
    fn sleb(mut valor: i64) -> Vec<u8> {
        let mut bytes = Vec::new();
        loop {
            let byte = (valor & 0x7f) as u8;
            valor >>= 7;
            if (valor == 0 && byte & 0x40 == 0) || (valor == -1 && byte & 0x40 != 0) {
                bytes.push(byte);
                return bytes;
            }
            bytes.push(byte | 0x80);
        }
    }

    fn pacote(valores: &[i64]) -> Vec<u8> {
        let mut bytes = b"APS2".to_vec();
        bytes.extend(valores.iter().flat_map(|v| sleb(*v)));
        bytes
    }

    #[test]
    fn cada_combinacao_de_grupo_empacotado() {
        let simbolo = |s: i64, tipo: i64| s << 32 | tipo;
        let bytes = pacote(&[
            9,
            0x1000, // nove, a partir de 0x1000
            2,
            1 | 2 | 8,
            8,
            1027,
            0x40,
            0x10, // relativas, a cada 8, cada uma com o adendo dela
            2,
            1,
            1025 | 7 << 32,
            0x100,
            -0x10, // mesmo info, sem adendo, cada uma com a distância
            2,
            2 | 4 | 8,
            16,
            5,
            simbolo(1, 257),
            simbolo(2, 257), // mesmo adendo
            3,
            8,
            1,
            simbolo(3, 257),
            -6,
            2,
            simbolo(4, 257),
            1,
            3,
            simbolo(5, 257),
            0,
        ]);
        let r = |onde, simbolo, tipo, adendo| Relocacao {
            onde,
            tipo,
            simbolo,
            adendo,
        };
        assert_eq!(
            desempacotar(&bytes, 9).unwrap(),
            [
                r(0x1008, 0, 1027, 0x40),
                r(0x1010, 0, 1027, 0x50),
                r(0x1110, 7, 1025, 0),
                r(0x1100, 7, 1025, 0),
                r(0x1110, 1, 257, 5),
                r(0x1120, 2, 257, 5),
                r(0x1121, 3, 257, -1),
                r(0x1123, 4, 257, 0),
                r(0x1126, 5, 257, 0),
            ]
        );
        assert!(desempacotar(&bytes, 8).is_err(), "mais que a imagem");
        for tamanho in 0..bytes.len() {
            assert!(desempacotar(&bytes[..tamanho], 9).is_err(), "{tamanho}");
        }
    }

    #[test]
    fn grupo_vazio_ou_maior_que_o_total_e_erro() {
        assert!(desempacotar(&pacote(&[1, 0, 0, 0]), 10).is_err());
        assert!(desempacotar(&pacote(&[1, 0, 2, 3, 8, 1027]), 10).is_err());
        assert!(desempacotar(b"APS1\0\0", 10).is_err());
        assert_eq!(desempacotar(&pacote(&[0, 0]), 10), Ok(Vec::new()));
    }

    /// Uma tabela com um balde vazio e as palavras dadas depois do cabeçalho.
    fn hash_gnu(primeiro: u32, deslocamento: u32, balde: u32, cadeia: &[u32]) -> Vec<u8> {
        let mut tabela: Vec<u32> = vec![1, primeiro, 1, deslocamento, u32::MAX, u32::MAX, balde];
        tabela.extend(cadeia);
        tabela.into_iter().flat_map(u32::to_le_bytes).collect()
    }

    #[test]
    fn deslocamento_do_hash_gnu_maior_que_o_hash_e_erro() {
        for deslocamento in [0, 31] {
            let tabela = hash_gnu(1, deslocamento, 1, &[1]);
            let hash = HashGnu::ler(&tabela, 0).unwrap();
            assert!(hash.candidatos(&tabela, 0).is_some());
        }
        for deslocamento in [32, 63, 64, u32::MAX] {
            assert!(HashGnu::ler(&hash_gnu(1, deslocamento, 1, &[1]), 0).is_err());
        }
    }

    #[test]
    fn cadeia_do_hash_gnu_que_passa_do_ultimo_indice_e_erro() {
        for cadeia in [&[1][..], &[0, 1]] {
            let tabela = hash_gnu(u32::MAX, 5, u32::MAX, cadeia);
            let hash = HashGnu::ler(&tabela, 0).unwrap();
            assert!(hash.quantos_simbolos(&tabela).is_err());
        }
    }

    #[test]
    fn relocacao_desconhecida_tem_o_numero_no_nome() {
        assert_eq!(nome_da_relocacao(1031), "R_AARCH64_TLSDESC");
        assert_eq!(nome_da_relocacao(9999), "relocação de tipo 9999");
    }
}
