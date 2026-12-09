//! Textos dos documentos gravados — relatório, cabeçalho da receita e perdas da planilha
//! — em português e inglês, em arquivos separados (D25): `textos/pt.toml` e
//! `textos/en.toml`, embutidos na biblioteca.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::Idioma;

const PT: &str = include_str!("../textos/pt.toml");
const EN: &str = include_str!("../textos/en.toml");

type Tabela = HashMap<String, String>;

fn tabela(idioma: Idioma) -> &'static Tabela {
    static TABELAS: OnceLock<(Tabela, Tabela)> = OnceLock::new();
    // Fins de linha sempre `\n`, mesmo num checkout com CRLF (textos de várias linhas).
    let ler = |texto: &str, arquivo: &str| -> Tabela {
        let tabela: Tabela = toml::from_str(texto).unwrap_or_else(|_| panic!("{arquivo} válido"));
        tabela
            .into_iter()
            .map(|(chave, valor)| (chave, valor.replace("\r\n", "\n")))
            .collect()
    };
    let (pt, en) = TABELAS.get_or_init(|| (ler(PT, "textos/pt.toml"), ler(EN, "textos/en.toml")));
    match idioma {
        Idioma::Pt => pt,
        Idioma::En => en,
    }
}

/// O texto da chave no idioma. Os testes garantem que as duas tabelas têm as mesmas
/// chaves; uma chave ausente aparece entre colchetes, para ser notada.
pub(crate) fn texto(idioma: Idioma, chave: &str) -> &'static str {
    match tabela(idioma).get(chave) {
        Some(t) => t,
        None => {
            debug_assert!(false, "texto ausente: {chave}");
            "[?]"
        }
    }
}

/// Como [`texto`], trocando cada `{nome}` pelo valor dado.
pub(crate) fn texto_com(idioma: Idioma, chave: &str, valores: &[(&str, &str)]) -> String {
    let mut s = texto(idioma, chave).to_string();
    for (nome, valor) in valores {
        s = s.replace(&format!("{{{nome}}}"), valor);
    }
    s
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
            v.dedup();
            v
        };
        for (chave, pt) in tabela(Idioma::Pt) {
            let en = &tabela(Idioma::En)[chave];
            assert_eq!(marcadores(pt), marcadores(en), "{chave}");
        }
    }
}
