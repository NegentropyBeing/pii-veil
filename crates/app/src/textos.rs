//! Textos da interface em português e inglês, em arquivos separados (D25):
//! `textos/pt.toml` e `textos/en.toml`, embutidos no executável.

use std::collections::HashMap;
use std::sync::OnceLock;

use gpui_kit::{App, Global, SharedString};
use pii_veil_nucleo::Idioma;

const PT: &str = include_str!("../textos/pt.toml");
const EN: &str = include_str!("../textos/en.toml");

type Tabela = HashMap<String, String>;

fn tabela(idioma: Idioma) -> &'static Tabela {
    static TABELAS: OnceLock<(Tabela, Tabela)> = OnceLock::new();
    let (pt, en) = TABELAS.get_or_init(|| {
        (
            toml::from_str(PT).expect("textos/pt.toml válido"),
            toml::from_str(EN).expect("textos/en.toml válido"),
        )
    });
    match idioma {
        Idioma::Pt => pt,
        Idioma::En => en,
    }
}

/// O idioma atual da interface (D30), guardado como global do app.
pub struct Lingua(pub Idioma);

impl Global for Lingua {}

pub fn idioma(cx: &App) -> Idioma {
    cx.try_global::<Lingua>().map_or(Idioma::Pt, |l| l.0)
}

/// O texto da chave no idioma atual. Chave ausente aparece entre colchetes, para ser
/// notada (os testes garantem que as duas tabelas têm as mesmas chaves).
pub fn t(cx: &App, chave: &str) -> SharedString {
    texto(idioma(cx), chave).into()
}

/// Como [`t`], trocando cada `{nome}` pelo valor dado.
pub fn tf(cx: &App, chave: &str, valores: &[(&str, &str)]) -> SharedString {
    let mut s = texto(idioma(cx), chave);
    for (nome, valor) in valores {
        s = s.replace(&format!("{{{nome}}}"), valor);
    }
    s.into()
}

pub fn texto(idioma: Idioma, chave: &str) -> String {
    tabela(idioma)
        .get(chave)
        .cloned()
        .unwrap_or_else(|| format!("[{chave}]"))
}

/// Número inteiro com separador de milhar do idioma: 18.342 / 18,342.
pub fn numero(cx: &App, n: usize) -> String {
    let separador = match idioma(cx) {
        Idioma::Pt => '.',
        Idioma::En => ',',
    };
    let digitos = n.to_string();
    let mut s = String::new();
    for (i, c) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i).is_multiple_of(3) {
            s.push(separador);
        }
        s.push(c);
    }
    s
}

/// Tamanho de arquivo legível: 812 B, 3,4 KB, 1,2 MB (vírgula decimal em português).
pub fn tamanho(cx: &App, bytes: u64) -> String {
    let (valor, unidade) = match bytes {
        b if b < 1024 => return format!("{b} B"),
        b if b < 1024 * 1024 => (b as f64 / 1024.0, "KB"),
        b if b < 1024 * 1024 * 1024 => (b as f64 / (1024.0 * 1024.0), "MB"),
        b => (b as f64 / (1024.0 * 1024.0 * 1024.0), "GB"),
    };
    let s = format!("{valor:.1} {unidade}");
    match idioma(cx) {
        Idioma::Pt => s.replace('.', ","),
        Idioma::En => s,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn os_dois_idiomas_tem_as_mesmas_chaves() {
        let mut pt: Vec<_> = tabela(Idioma::Pt).keys().collect();
        let mut en: Vec<_> = tabela(Idioma::En).keys().collect();
        pt.sort();
        en.sort();
        assert_eq!(pt, en);
    }

    #[test]
    fn marcadores_iguais_nos_dois_idiomas() {
        let marcadores = |s: &str| {
            let mut v: Vec<String> = s
                .split('{')
                .skip(1)
                .filter_map(|p| p.split_once('}').map(|(m, _)| m.to_string()))
                .collect();
            v.sort();
            v
        };
        for (chave, pt) in tabela(Idioma::Pt) {
            let en = &tabela(Idioma::En)[chave];
            assert_eq!(marcadores(pt), marcadores(en), "{chave}");
        }
    }
}
