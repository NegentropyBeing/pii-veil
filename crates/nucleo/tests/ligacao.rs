//! Ligação entre colunas (D13, D37, D46), pela costura `executar`: colunas ligadas
//! recebem o mesmo resultado para o mesmo valor. `ConfigColuna::ligacao` diz quais estão
//! ligadas, para a interface mostrar sem repetir a regra.

use std::fs;

use pii_veil_nucleo::{ArquivoEntrada, ConfigColuna, Opcoes, Receita, executar};
use tempfile::TempDir;

fn receita(a: &str, b: &str) -> Receita {
    Receita::de_toml(&format!(
        "versao = 1\n[[colunas]]\nnome = \"a\"\n{a}\n[[colunas]]\nnome = \"b\"\n{b}\n"
    ))
    .unwrap()
}

/// As colunas `a` e `b`, com os mesmos valores, saem iguais?
fn saem_iguais(receita: &Receita) -> bool {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.csv");
    let mut csv = String::from("a,b\n");
    for i in 0..30 {
        csv.push_str(&format!("Pessoa{i} Teste,Pessoa{i} Teste\n"));
    }
    fs::write(&p, csv).unwrap();
    let rel = executar(receita, &[ArquivoEntrada::new(&p)], &Opcoes::default()).unwrap();
    fs::read_to_string(&rel.arquivos[0].saida)
        .unwrap()
        .lines()
        .skip(1)
        .all(|l| {
            let (a, b) = l.split_once(',').unwrap();
            a == b
        })
}

#[test]
fn colunas_com_a_mesma_ligacao_recebem_o_mesmo_resultado() {
    let nome = "tecnica = \"substituicao\"\nsubstituto = \"nome\"";
    let mascara = |m: &str| {
        format!("tecnica = \"substituicao\"\nsubstituto = \"mascara\"\nmascara = \"{m}\"")
    };
    let casos: &[(&str, String, String, bool)] = &[
        ("mesmo substituto", nome.into(), nome.into(), true),
        (
            "grupos diferentes",
            format!("{nome}\ngrupo = \"x\""),
            format!("{nome}\ngrupo = \"y\""),
            false,
        ),
        (
            "mesmo grupo",
            format!("{nome}\ngrupo = \"x\""),
            format!("{nome}\ngrupo = \"x\""),
            true,
        ),
        (
            "sem consistência",
            format!("{nome}\nconsistente = false"),
            format!("{nome}\nconsistente = false"),
            false,
        ),
        (
            "mesma máscara",
            mascara("AA######"),
            mascara("AA######"),
            true,
        ),
        (
            "máscaras diferentes",
            mascara("AA######"),
            mascara("A#######"),
            false,
        ),
        (
            "cifragem reversível",
            "tecnica = \"cifra_reversivel\"".into(),
            "tecnica = \"cifra_reversivel\"".into(),
            true,
        ),
        (
            "cifragem reversível em grupos",
            "tecnica = \"cifra_reversivel\"\ngrupo = \"x\"".into(),
            "tecnica = \"cifra_reversivel\"\ngrupo = \"y\"".into(),
            false,
        ),
        (
            "cifragem irreversível",
            "tecnica = \"cifra_irreversivel\"".into(),
            "tecnica = \"cifra_irreversivel\"".into(),
            true,
        ),
        (
            "cifragens diferentes",
            "tecnica = \"cifra_irreversivel\"".into(),
            "tecnica = \"cifra_reversivel\"".into(),
            false,
        ),
    ];
    for (caso, a, b, ligadas) in casos {
        let r = receita(a, b);
        let ligacao = |c: &ConfigColuna| c.ligacao();
        let (la, lb) = (ligacao(&r.colunas[0]), ligacao(&r.colunas[1]));
        assert_eq!(la.is_some() && la == lb, *ligadas, "ligação: {caso}");
        assert_eq!(saem_iguais(&r), *ligadas, "execução: {caso}");
    }
}

#[test]
fn tecnicas_sem_consistencia_nao_tem_ligacao() {
    for tecnica in [
        "tecnica = \"redacao\"",
        "tecnica = \"embaralhamento\"",
        "tecnica = \"cifra_irreversivel\"\nconsistente = false",
    ] {
        let r = receita(tecnica, tecnica);
        assert_eq!(r.colunas[0].ligacao(), None, "{tecnica}");
    }
}
