//! Testes pela costura pública: `simular`, o "antes → depois" da interface — a técnica de
//! uma coluna aplicada a poucos valores, em memória, sem gravar nada.

use pii_veil_nucleo::{ConfigColuna, Erro, NomeTecnica, Receita, Tipo, simular};

fn config(toml: &str) -> ConfigColuna {
    Receita::de_toml(&format!("versao = 1\n[[colunas]]\nnome = \"c\"\n{toml}"))
        .unwrap()
        .colunas
        .remove(0)
}

/// Semente da simulação: a mesma semente dá sempre o mesmo "depois".
const SEMENTE: u64 = 7;

fn valores(v: &[Option<&str>]) -> Vec<Option<String>> {
    v.iter().map(|v| v.map(String::from)).collect()
}

#[test]
fn redacao_de_texto_mostra_o_depois_de_cada_valor() {
    let depois = simular(
        &config("tecnica = \"redacao\"\nsimbolo = \"#\""),
        Tipo::Texto,
        &valores(&[Some("Ana Lima"), None, Some("123.456-7")]),
        SEMENTE,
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
        SEMENTE,
    )
    .unwrap();
    assert_eq!(nulo, valores(&[None, None]));

    let fixo = simular(
        &config("tecnica = \"redacao\""),
        Tipo::Data,
        &valores(&[Some("14/03/1985"), None]),
        SEMENTE,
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
        SEMENTE,
    )
    .unwrap_err();
    assert!(matches!(erro, Erro::SimboloInvalido { .. }), "{erro}");

    let erro = simular(
        &config("tecnica = \"ruido\"\npercentual = 5"),
        Tipo::Texto,
        &valores(&[Some("x")]),
        SEMENTE,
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
            SEMENTE,
        )
        .unwrap_err();
        assert!(
            matches!(erro, Erro::ParametroInvalido { .. }),
            "{limite}: {erro}"
        );
    }
}

// ---------------------------------------------------------------- compatibilidade

/// Uma configuração válida de cada técnica, para qualquer tipo que ela aceite.
fn exemplo(tecnica: NomeTecnica) -> ConfigColuna {
    config(match tecnica {
        NomeTecnica::Redacao => "tecnica = \"redacao\"",
        NomeTecnica::Embaralhamento => "tecnica = \"embaralhamento\"",
        NomeTecnica::Ruido => "tecnica = \"ruido\"\nabsoluto = 1",
        NomeTecnica::Temperar => "tecnica = \"temperar\"\nforma = \"dispersao\"\nfator = 1",
        NomeTecnica::Substituicao => "tecnica = \"substituicao\"\nsubstituto = \"cpf\"",
        NomeTecnica::CifraReversivel => "tecnica = \"cifra_reversivel\"",
        NomeTecnica::CifraIrreversivel => "tecnica = \"cifra_irreversivel\"",
    })
}

fn valor_do_tipo(tipo: Tipo) -> &'static str {
    match tipo {
        Tipo::Texto => "ABCDEFGHIJKL",
        Tipo::Inteiro => "123456789012",
        Tipo::Decimal => "12.5",
        Tipo::Data => "2020-01-15",
    }
}

#[test]
fn tecnicas_aceitas_por_tipo_sao_as_que_o_nucleo_executa() {
    use NomeTecnica::*;
    // D53: redação e embaralhamento em todos; ruído e temperar em números e datas;
    // substituição e cifragens em texto e inteiro.
    let aceitas = |tipo| {
        NomeTecnica::TODAS
            .into_iter()
            .filter(|t| t.aceita(tipo))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        aceitas(Tipo::Texto),
        [
            Redacao,
            Embaralhamento,
            Substituicao,
            CifraReversivel,
            CifraIrreversivel
        ]
    );
    assert_eq!(aceitas(Tipo::Inteiro), NomeTecnica::TODAS);
    assert_eq!(
        aceitas(Tipo::Decimal),
        [Redacao, Embaralhamento, Ruido, Temperar]
    );
    assert_eq!(
        aceitas(Tipo::Data),
        [Redacao, Embaralhamento, Ruido, Temperar]
    );

    // E o que é aceito é exatamente o que a execução não recusa por tipo.
    for tipo in [Tipo::Texto, Tipo::Inteiro, Tipo::Decimal, Tipo::Data] {
        for tecnica in NomeTecnica::TODAS {
            let r = simular(
                &exemplo(tecnica),
                tipo,
                &valores(&[Some(valor_do_tipo(tipo))]),
                SEMENTE,
            );
            match r {
                Ok(_) => assert!(tecnica.aceita(tipo), "{tecnica:?} em {tipo:?}"),
                Err(Erro::TecnicaIncompativel { .. }) => {
                    assert!(!tecnica.aceita(tipo), "{tecnica:?} em {tipo:?}")
                }
                Err(e) => panic!("{tecnica:?} em {tipo:?}: {e}"),
            }
        }
    }
}

#[test]
fn mesma_semente_da_o_mesmo_depois() {
    // A interface redesenha a prévia a cada clique: o "depois" não pode mudar sozinho.
    let nomes = config("tecnica = \"substituicao\"\nsubstituto = \"nome\"");
    let amostra = valores(&[Some("Maria Souza"), Some("JOÃO PEREIRA"), None]);
    let primeiro = simular(&nomes, Tipo::Texto, &amostra, SEMENTE).unwrap();
    for _ in 0..20 {
        assert_eq!(
            simular(&nomes, Tipo::Texto, &amostra, SEMENTE).unwrap(),
            primeiro
        );
    }
    let outras: Vec<_> = (0..20)
        .map(|s| simular(&nomes, Tipo::Texto, &amostra, s).unwrap())
        .collect();
    assert!(
        outras.iter().any(|o| *o != primeiro),
        "a semente deve influir"
    );
}
