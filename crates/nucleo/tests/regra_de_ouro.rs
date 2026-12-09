//! Testes de propriedade da regra de ouro (D3) para a redação, com valores viciados.
//!
//! O CSV de entrada é gerado com o crate `csv` (estilos de aspas, delimitadores e fins de
//! linha variados) e a saída é lida de volta com ele: um leitor independente do nosso.

use std::fs;

use pii_veil_nucleo::{ArquivoEntrada, Opcoes, Receita, executar};
use proptest::prelude::*;
use tempfile::TempDir;

/// Valores com vícios: acentos, espaços duplos, pontuação, aspas, delimitadores,
/// quebras de linha, dígitos. `None` = nulo (campo vazio).
fn valor() -> impl Strategy<Value = Option<String>> {
    prop_oneof![
        1 => Just(None),
        6 => "[ a-zA-Z0-9ÀÉÍÓÚÃÕÇàéíóúãõç.,;:\\-@/()'\"\t\n]{1,14}".prop_map(Some),
    ]
}

#[derive(Debug, Clone)]
struct Tabela {
    linhas: Vec<Vec<Option<String>>>,
    delimitador: u8,
    crlf: bool,
    estilo: u8,
}

fn tabela() -> impl Strategy<Value = Tabela> {
    (2usize..5)
        .prop_flat_map(|ncol| {
            (
                prop::collection::vec(prop::collection::vec(valor(), ncol), 0..15),
                prop::sample::select(vec![b',', b';', b'\t']),
                any::<bool>(),
                0u8..3,
            )
        })
        .prop_map(|(linhas, delimitador, crlf, estilo)| Tabela {
            linhas,
            delimitador,
            crlf,
            estilo,
        })
}

fn escrever_csv(t: &Tabela) -> Vec<u8> {
    let ncol = t.linhas.first().map_or(2, Vec::len).max(2);
    let mut w = csv::WriterBuilder::new()
        .delimiter(t.delimitador)
        .terminator(if t.crlf {
            csv::Terminator::CRLF
        } else {
            csv::Terminator::Any(b'\n')
        })
        .quote_style(match t.estilo {
            0 => csv::QuoteStyle::Necessary,
            1 => csv::QuoteStyle::Always,
            _ => csv::QuoteStyle::NonNumeric,
        })
        .from_writer(Vec::new());
    w.write_record((0..ncol).map(|i| format!("c{i}"))).unwrap();
    for linha in &t.linhas {
        let mut l = linha.clone();
        l.resize(ncol, None);
        w.write_record(l.iter().map(|v| v.clone().unwrap_or_default()))
            .unwrap();
    }
    w.into_inner().unwrap()
}

fn ler_csv(bytes: &[u8], delimitador: u8) -> Vec<Vec<String>> {
    csv::ReaderBuilder::new()
        .delimiter(delimitador)
        .has_headers(false)
        .flexible(true)
        .from_reader(bytes)
        .records()
        .map(|r| r.unwrap().iter().map(str::to_string).collect())
        .collect()
}

fn executar_em(entrada: &[u8], toml: &str) -> Vec<u8> {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("t.csv");
    fs::write(&p, entrada).unwrap();
    let receita = Receita::de_toml(&format!("versao = 1\n{toml}")).unwrap();
    executar(&receita, &[ArquivoEntrada::new(&p)], &Opcoes::default()).unwrap();
    fs::read(dir.path().join("t_tratado.csv")).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Redação de texto: comprimento, classe de cada caractere e pontuação preservados
    /// na coluna tratada; demais colunas e a estrutura idênticas.
    #[test]
    fn redacao_de_texto_respeita_a_regra_de_ouro(t in tabela()) {
        let entrada = escrever_csv(&t);
        let saida = executar_em(
            &entrada,
            "[[colunas]]\nnome = \"c0\"\ntecnica = \"redacao\"\ntipo = \"texto\"\n",
        );
        let antes = ler_csv(&entrada, t.delimitador);
        let depois = ler_csv(&saida, t.delimitador);
        prop_assert_eq!(antes.len(), depois.len());
        for (a, d) in antes.iter().zip(&depois).skip(1) {
            prop_assert_eq!(a.len(), d.len());
            prop_assert_eq!(&a[1..], &d[1..]);
            prop_assert_eq!(a[0].chars().count(), d[0].chars().count());
            for (ca, cd) in a[0].chars().zip(d[0].chars()) {
                if ca.is_alphanumeric() {
                    prop_assert_eq!(cd, '*');
                } else {
                    prop_assert_eq!(cd, ca);
                }
            }
        }
        // Só a primeira coluna pode mudar de bytes: com ela redigida de volta à forma
        // original, o arquivo seria o mesmo — então o tamanho total só pode variar pelos
        // caracteres multibyte trocados por '*'.
        prop_assert!(saida.len() <= entrada.len());
    }

    /// Redação de número: todo valor não nulo vira o valor fixo; nulos continuam nulos.
    #[test]
    fn redacao_de_numero_mantem_nulos(valores in prop::collection::vec(prop::option::of(-99999i64..99999), 1..20)) {
        let mut entrada = String::from("id,n\n");
        for (i, v) in valores.iter().enumerate() {
            entrada.push_str(&format!("{i},{}\n", v.map(|x| x.to_string()).unwrap_or_default()));
        }
        let saida = executar_em(
            entrada.as_bytes(),
            "[[colunas]]\nnome = \"n\"\ntecnica = \"redacao\"\ntipo = \"inteiro\"\nvalor_fixo = \"7\"\n",
        );
        let depois = ler_csv(&saida, b',');
        for (i, v) in valores.iter().enumerate() {
            let esperado = if v.is_some() { "7" } else { "" };
            prop_assert_eq!(depois[i + 1][1].as_str(), esperado);
            prop_assert_eq!(depois[i + 1][0].clone(), i.to_string());
        }
    }

    /// Bytes arbitrários (aspas soltas, CR/LF misturados, Latin-1, linhas irregulares):
    /// com receita vazia, a saída é idêntica à entrada.
    #[test]
    fn bytes_arbitrarios_ida_e_volta(corpo in prop::collection::vec(
        prop::sample::select(b"ab1 ,;\t|\"\r\n\xe9\xc3\xa3".to_vec()), 0..200)
    ) {
        let mut entrada = b"x,y\n".to_vec();
        entrada.extend(corpo);
        prop_assert_eq!(executar_em(&entrada, ""), entrada);
    }

    /// Bytes arbitrários com redação: nunca entra em pânico e mantém o número de registros
    /// quando a entrada é UTF-8 válido.
    #[test]
    fn bytes_arbitrarios_com_redacao_nao_quebram(corpo in prop::collection::vec(
        prop::sample::select(b"ab1 ,\"\r\n".to_vec()), 0..200)
    ) {
        let mut entrada = b"x,y\n".to_vec();
        entrada.extend(corpo);
        let saida = executar_em(&entrada, "[[colunas]]\nnome = \"x\"\ntecnica = \"redacao\"\ntipo = \"texto\"\n");
        let linhas = |b: &[u8]| b.iter().filter(|&&c| c == b'\n' || c == b'\r').count();
        prop_assert_eq!(linhas(&saida), linhas(&entrada));
    }
}
