//! Testes pela costura pública: `simular`, o "antes → depois" da interface — a técnica de
//! uma coluna aplicada a poucos valores, em memória, sem gravar nada.

use pii_veil_nucleo::{ConfigColuna, Erro, Receita, Tipo, simular};

fn config(toml: &str) -> ConfigColuna {
    Receita::de_toml(&format!("versao = 1\n[[colunas]]\nnome = \"c\"\n{toml}"))
        .unwrap()
        .colunas
        .remove(0)
}

fn valores(v: &[Option<&str>]) -> Vec<Option<String>> {
    v.iter().map(|v| v.map(String::from)).collect()
}

#[test]
fn redacao_de_texto_mostra_o_depois_de_cada_valor() {
    let depois = simular(
        &config("tecnica = \"redacao\"\nsimbolo = \"#\""),
        Tipo::Texto,
        &valores(&[Some("Ana Lima"), None, Some("123.456-7")]),
    )
    .unwrap();
    assert_eq!(
        depois,
        valores(&[Some("### ####"), None, Some("###.###-#")])
    );
}

#[test]
fn redacao_de_numeros_e_datas() {
    let nulo = simular(
        &config("tecnica = \"redacao\"\nsubstituir_por = \"nulo\""),
        Tipo::Inteiro,
        &valores(&[Some("42"), None]),
    )
    .unwrap();
    assert_eq!(nulo, valores(&[None, None]));

    let fixo = simular(
        &config("tecnica = \"redacao\""),
        Tipo::Data,
        &valores(&[Some("14/03/1985"), None]),
    )
    .unwrap();
    // O valor fixo padrão segue o formato da coluna (DD/MM/AAAA).
    assert_eq!(fixo, valores(&[Some("01/01/1900"), None]));
}

#[test]
fn parametros_invalidos_dao_o_mesmo_erro_do_executar() {
    let erro = simular(
        &config("tecnica = \"redacao\"\nsimbolo = \"ab\""),
        Tipo::Texto,
        &valores(&[Some("x")]),
    )
    .unwrap_err();
    assert!(matches!(erro, Erro::SimboloInvalido { .. }), "{erro}");

    let erro = simular(
        &config("tecnica = \"ruido\"\npercentual = 5"),
        Tipo::Texto,
        &valores(&[Some("x")]),
    )
    .unwrap_err();
    assert!(matches!(erro, Erro::TecnicaIncompativel { .. }), "{erro}");
}

#[test]
fn limites_do_ruido_que_nao_sao_numeros_sao_recusados() {
    // Um limite ilegível não pode ser ignorado em silêncio: o usuário acharia que ele vale.
    for limite in ["minimo = nan", "maximo = nan", "minimo = inf"] {
        let erro = simular(
            &config(&format!("tecnica = \"ruido\"\nabsoluto = 1\n{limite}")),
            Tipo::Inteiro,
            &valores(&[Some("5")]),
        )
        .unwrap_err();
        assert!(
            matches!(erro, Erro::ParametroInvalido { .. }),
            "{limite}: {erro}"
        );
    }
}
