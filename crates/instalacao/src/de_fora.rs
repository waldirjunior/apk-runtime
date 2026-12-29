// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O texto que não é nosso: o que um APK, um arquivo, o GitHub ou um programa diz. Numa tela ou numa mensagem ele
//! vem sem o que não se vê, numa linha só e com tamanho máximo. No meio de uma frase nossa vem entre aspas, para
//! ninguém ler como do APK Runtime o que outro escreveu.

/// O maior nome de um app, de um arquivo ou de quem assinou.
pub const MAIOR_NOME: usize = 80;
/// O maior texto que se mostra inteiro, com o nosso em volta.
pub const MAIOR_MENSAGEM: usize = 700;
/// Quantos nomes de uma lista aparecem.
const MAIS_NOMES: usize = 5;

/// O texto sem o que não se vê: os caracteres de controle e os de formatação, com que dois nomes
/// diferentes parecem o mesmo ou um aparece ao contrário, e os espaços a mais.
pub fn so_o_visivel(texto: &str) -> String {
    let visivel: String = texto
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !eh_invisivel(*c))
        .collect();
    visivel.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Os caracteres de formatação do Unicode 16 (categoria `Cf`) e os outros que não se desenham
/// (`Default_Ignorable_Code_Point`), com o do braile sem pontos.
fn eh_invisivel(c: char) -> bool {
    matches!(u32::from(c),
        0xad | 0x34f | 0x600..=0x605 | 0x61c | 0x6dd | 0x70f | 0x890..=0x891 | 0x8e2
        | 0x115f..=0x1160 | 0x17b4..=0x17b5 | 0x180b..=0x180f | 0x200b..=0x200f | 0x202a..=0x202e
        | 0x2060..=0x206f | 0x2800 | 0x3164 | 0xfe00..=0xfe0f | 0xfeff | 0xffa0 | 0xfff0..=0xfffb
        | 0x110bd | 0x110cd | 0x13430..=0x1343f | 0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a
        | 0xe0000..=0xe0fff)
}

/// O texto que aparece sozinho: um título, uma célula, uma mensagem inteira.
pub fn limpo(texto: &str, maior: usize) -> String {
    let visivel = so_o_visivel(texto);
    match visivel.char_indices().nth(maior) {
        None => visivel,
        Some(_) => {
            let comeco: String = visivel.chars().take(maior - 1).collect();
            format!("{}…", comeco.trim_end())
        }
    }
}

/// O texto no meio de uma frase nossa.
pub fn citado(texto: &str) -> String {
    let sem_aspas: String = limpo(texto, MAIOR_NOME)
        .chars()
        .map(|c| if eh_aspa(c) { '\'' } else { c })
        .collect();
    format!("“{sem_aspas}”")
}

/// O que costuma ser uma palavra só, como uma versão, uma tag ou uma biblioteca: entre aspas se não for.
pub fn termo(texto: &str) -> String {
    let palavra = |b: u8| b.is_ascii_alphanumeric() || b"-_.+~/@".contains(&b);
    let texto = limpo(texto, MAIOR_NOME);
    if !texto.is_empty() && texto.bytes().all(palavra) {
        texto
    } else {
        citado(&texto)
    }
}

/// Os termos em lista, e quantos ficaram de fora.
pub fn lista<'a>(termos: impl IntoIterator<Item = &'a str>) -> String {
    let mut termos = termos.into_iter();
    let ditos: Vec<String> = termos.by_ref().take(MAIS_NOMES).map(termo).collect();
    let ditos = ditos.join(", ");
    match termos.count() {
        0 => ditos,
        mais => format!("{ditos} e mais {mais}"),
    }
}

/// As que fecham uma citação nossa, ou parecem fechar.
fn eh_aspa(c: char) -> bool {
    matches!(
        c,
        '"' | '“' | '”' | '„' | '‟' | '«' | '»' | '〝' | '〞' | '〟' | '＂' | '″'
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_texto_de_fora_fica_numa_linha_visivel_e_curta() {
        assert_eq!(limpo(" a\n\n\tb\u{202e}\u{200b} c\0 ", 10), "a b c");
        assert_eq!(limpo("ação", 4), "ação");
        assert_eq!(limpo("ações", 4), "açõ…");
        assert_eq!(limpo("abc def", 5), "abc…");
        assert_eq!(limpo(&"x".repeat(1 << 20), 5), "xxxx…");
        assert_eq!(limpo("", 5), "");
    }

    #[test]
    fn a_citacao_nao_se_fecha_por_dentro() {
        assert_eq!(
            citado("Orca” instalado. “Ligue \"já\""),
            "“Orca' instalado. 'Ligue 'já'”"
        );
        assert_eq!(citado(&"x".repeat(500)).chars().count(), MAIOR_NOME + 2);
    }

    #[test]
    fn so_a_palavra_simples_vem_sem_aspas() {
        for simples in ["1.7", "0.0.8-rc1+a", "app-v1.0", "org.apache.http.legacy"] {
            assert_eq!(termo(simples), simples);
        }
        assert_eq!(termo("1. Ligue já"), "“1. Ligue já”");
        assert_eq!(termo("1.\u{200b}0"), "1.0");
        assert_eq!(termo(""), "“”");
        assert_eq!(termo(&"1".repeat(81)).chars().count(), MAIOR_NOME + 2);
        assert_eq!(lista(["a", "b c"]), "a, “b c”");
        assert_eq!(lista(vec!["a"; 7]), "a, a, a, a, a e mais 2");
    }
}
