//! Embaralhamento (D7), ruído (D9/D20) e temperar (D10/D21), pela costura `executar`.

use std::collections::BTreeMap;
use std::fs;

use pii_veil_nucleo::{ArquivoEntrada, Erro, Opcoes, Receita, executar};
use proptest::prelude::*;
use tempfile::TempDir;

fn rodar(entrada: &str, coluna_toml: &str, semente: Option<u64>) -> Result<(String, String), Erro> {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("d.csv");
    fs::write(&p, entrada).unwrap();
    let receita = Receita::de_toml(&format!("versao = 1\n[[colunas]]\n{coluna_toml}"))?;
    let rel = executar(
        &receita,
        &[ArquivoEntrada::new(&p)],
        &Opcoes {
            semente,
            ..Opcoes::default()
        },
    )?;
    Ok((
        fs::read_to_string(dir.path().join("d_tratado.csv")).unwrap(),
        fs::read_to_string(rel.caminho).unwrap(),
    ))
}

fn tratar(entrada: &str, coluna_toml: &str) -> String {
    rodar(entrada, coluna_toml, Some(7)).unwrap().0
}

/// Valores da coluna `i` (sem o cabeçalho), separador `,`.
fn coluna(csv: &str, i: usize) -> Vec<String> {
    csv.lines()
        .skip(1)
        .map(|l| l.split(',').nth(i).unwrap_or("").to_string())
        .collect()
}

fn multiconjunto(v: &[String]) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for x in v.iter().filter(|x| !x.is_empty()) {
        *m.entry(x.clone()).or_default() += 1;
    }
    m
}

// ------------------------------------------------------------------ embaralhamento

#[test]
fn embaralhamento_preserva_valores_nulos_e_demais_colunas() {
    let mut entrada = String::from("id,nome\n");
    for i in 0..40 {
        let nome = if i % 7 == 0 {
            String::new()
        } else {
            format!("Pessoa {i}")
        };
        entrada.push_str(&format!("{i},{nome}\n"));
    }
    let saida = tratar(&entrada, "nome = \"nome\"\ntecnica = \"embaralhamento\"\n");
    let (antes, depois) = (coluna(&entrada, 1), coluna(&saida, 1));
    assert_eq!(multiconjunto(&antes), multiconjunto(&depois));
    for (a, d) in antes.iter().zip(&depois) {
        assert_eq!(a.is_empty(), d.is_empty(), "nulos ficam no lugar");
    }
    assert_ne!(antes, depois, "com 34 valores, a ordem muda");
    assert_eq!(coluna(&entrada, 0), coluna(&saida, 0));
}

#[test]
fn sem_semente_o_sorteio_varia_e_com_semente_se_repete() {
    let mut entrada = String::from("x\n");
    for i in 0..50 {
        entrada.push_str(&format!("{i}\n"));
    }
    let toml = "nome = \"x\"\ntecnica = \"embaralhamento\"\n";
    assert_eq!(
        rodar(&entrada, toml, Some(1)).unwrap().0,
        rodar(&entrada, toml, Some(1)).unwrap().0
    );
    assert_ne!(
        rodar(&entrada, toml, None).unwrap().0,
        rodar(&entrada, toml, None).unwrap().0
    );
}

#[test]
fn embaralhamento_vale_para_qualquer_tipo_e_recusa_parametros() {
    let saida = tratar(
        "d\n2024-01-01\n1999-12-31\n",
        "nome = \"d\"\ntecnica = \"embaralhamento\"\n",
    );
    assert_eq!(multiconjunto(&coluna(&saida, 0)).len(), 2);
    let erro = rodar(
        "x\n1\n",
        "nome = \"x\"\ntecnica = \"embaralhamento\"\nfator = 2\n",
        None,
    )
    .unwrap_err();
    assert!(
        matches!(
            erro,
            Erro::ParametroDeOutraTecnica {
                parametro: "fator",
                ..
            }
        ),
        "{erro}"
    );
}

// ------------------------------------------------------------------ ruído

#[test]
fn ruido_percentual_mantem_forma_dos_numeros() {
    let entrada = "renda;idade\n4520,50;37\n7810,00;52\n;61\n2390,75;\n";
    let saida = tratar(
        entrada,
        "nome = \"renda\"\ntecnica = \"ruido\"\npercentual = 10\n",
    );
    let linhas: Vec<&str> = saida.lines().collect();
    assert_eq!(linhas[0], "renda;idade");
    for (linha, original) in linhas[1..]
        .iter()
        .zip(["4520,50", "7810,00", "", "2390,75"])
    {
        let renda = linha.split(';').next().unwrap();
        if original.is_empty() {
            assert!(renda.is_empty());
            continue;
        }
        let (inteira, casas) = renda.split_once(',').expect("vírgula decimal mantida");
        assert_eq!(casas.len(), 2, "{renda}");
        let v: f64 = format!("{inteira}.{casas}").parse().unwrap();
        let o: f64 = original.replace(',', ".").parse().unwrap();
        assert!((v - o).abs() <= o * 0.10 + 0.01, "{v} fora de ±10% de {o}");
    }
    // A coluna não tratada fica igual, inclusive o nulo.
    let idades: Vec<&str> = saida
        .lines()
        .skip(1)
        .map(|l| l.split(';').nth(1).unwrap())
        .collect();
    assert_eq!(idades, ["37", "52", "61", ""]);
}

#[test]
fn ruido_em_datas_usa_dias_e_mantem_o_formato() {
    let entrada = "nasc\n14/03/1985\n31/02/2020\n2001-01-01\n";
    let (saida, relatorio) = rodar(
        entrada,
        "nome = \"nasc\"\ntecnica = \"ruido\"\nabsoluto = 10\n",
        Some(3),
    )
    .unwrap();
    let v = coluna(&saida, 0);
    assert_eq!(&v[0][2..3], "/");
    assert_eq!(v[1], "31/02/2020", "data impossível (vício) fica como está");
    assert_eq!(&v[2][4..5], "-");
    assert!(
        relatorio.contains("| nasc | data | injeção de ruído | 2 | 0 | 1 |"),
        "{relatorio}"
    );
}

#[test]
fn ruido_recusa_configuracoes_invalidas() {
    let casos = [
        ("x\n1\n", "tecnica = \"ruido\"\n"),
        (
            "x\n1\n",
            "tecnica = \"ruido\"\npercentual = 5\nabsoluto = 2\n",
        ),
        ("x\n1\n", "tecnica = \"ruido\"\npercentual = -5\n"),
        (
            "x\n1\n",
            "tecnica = \"ruido\"\nabsoluto = 1\nminimo = 10\nmaximo = 0\n",
        ),
        ("x\nabc\n", "tecnica = \"ruido\"\nabsoluto = 1\n"),
        ("x\n2024-01-01\n", "tecnica = \"ruido\"\npercentual = 5\n"),
        (
            "x\n2024-01-01\n",
            "tecnica = \"ruido\"\nabsoluto = 5\nminimo = 0\n",
        ),
        (
            "x\n1\n",
            "tecnica = \"ruido\"\nabsoluto = 1\nmultiplo = 5\n",
        ),
    ];
    for (entrada, toml) in casos {
        let r = rodar(entrada, &format!("nome = \"x\"\n{toml}"), None);
        assert!(r.is_err(), "deveria falhar: {toml}");
    }
}

// ------------------------------------------------------------------ temperar

#[test]
fn temperar_reduzindo_precisao() {
    let toml = |extra: &str| {
        format!("nome = \"x\"\ntecnica = \"temperar\"\nforma = \"precisao\"\n{extra}")
    };
    assert_eq!(
        tratar("x\n\"4520,50\"\n\"4549,99\"\n", &toml("multiplo = 100\n")),
        "x\n\"4500,00\"\n\"4500,00\"\n"
    );
    assert_eq!(
        tratar(
            "x\n37\n35\n39\n40\n",
            &toml("multiplo = 5\narredondamento = \"abaixo\"\n")
        ),
        "x\n35\n35\n35\n40\n"
    );
    assert_eq!(
        tratar("x\n14/03/1985\n2001-12-31\n", &toml("truncar = \"mes\"\n")),
        "x\n01/03/1985\n2001-12-01\n"
    );
    assert_eq!(
        tratar("x\n14/03/1985\n2001-12-31\n", &toml("truncar = \"ano\"\n")),
        "x\n01/01/1985\n2001-01-01\n"
    );
}

#[test]
fn temperar_reescalando_dispersao_mantem_a_media() {
    // Média 25; 17,5/22,5/27,5/32,5 arredondam para o par → soma 100, média mantida.
    let entrada = "x\n10\n20\n30\n40\n\n";
    let toml = "nome = \"x\"\ntecnica = \"temperar\"\nforma = \"dispersao\"\nfator = 0.5\n";
    assert_eq!(tratar(entrada, toml), "x\n18\n22\n28\n32\n\n");
    let zero = "nome = \"x\"\ntecnica = \"temperar\"\nforma = \"dispersao\"\nfator = 0\n";
    assert_eq!(
        tratar("x\n\"1,5\"\n\"2,5\"\n", zero),
        "x\n\"2,0\"\n\"2,0\"\n"
    );
}

#[test]
fn temperar_aplicando_peso() {
    let toml = "nome = \"x\"\ntecnica = \"temperar\"\nforma = \"peso\"\nfator = 1.1\n";
    assert_eq!(tratar("x\n100\n-50\n", toml), "x\n110\n-55\n");
}

#[test]
fn temperar_recusa_configuracoes_invalidas() {
    let casos = [
        ("x\n1\n", "forma = \"precisao\"\n"),
        ("x\n1\n", "forma = \"precisao\"\nmultiplo = 0\n"),
        ("x\n1\n", "forma = \"precisao\"\nmultiplo = 5\nfator = 2\n"),
        ("x\n1\n", "multiplo = 5\n"),
        ("x\n2024-01-01\n", "forma = \"precisao\"\nmultiplo = 5\n"),
        ("x\n2024-01-01\n", "forma = \"peso\"\nfator = 2\n"),
        ("x\nabc\n", "forma = \"peso\"\nfator = 2\n"),
        ("x\n1\n", "forma = \"dispersao\"\n"),
        ("x\n1\n", "forma = \"peso\"\nfator = 2\nsimbolo = \"#\"\n"),
    ];
    for (entrada, toml) in casos {
        let r = rodar(
            entrada,
            &format!("nome = \"x\"\ntecnica = \"temperar\"\n{toml}"),
            None,
        );
        assert!(r.is_err(), "deveria falhar: {toml}");
    }
}

#[test]
fn erros_das_novas_tecnicas_nao_contem_valores() {
    let entrada = "x\nZuleica\n";
    let erro = rodar(
        entrada,
        "nome = \"x\"\ntecnica = \"ruido\"\nabsoluto = 1\n",
        None,
    )
    .unwrap_err();
    assert!(matches!(erro, Erro::TecnicaIncompativel { .. }));
    assert!(!format!("{erro} {erro:?}").contains("Zuleica"));
}

// ------------------------------------------------------------------ propriedades

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Ruído em inteiros: continuam inteiros, dentro dos limites; nulos continuam nulos.
    #[test]
    fn ruido_em_inteiros_respeita_tipo_e_limites(
        valores in prop::collection::vec(prop::option::of(-1000i64..1000), 1..30),
        desvio in 0u32..500,
        semente in any::<u64>(),
    ) {
        let mut entrada = String::from("n\n");
        for v in &valores {
            entrada.push_str(&format!("{}\n", v.map(|x| x.to_string()).unwrap_or_default()));
        }
        let toml = format!(
            "nome = \"n\"\ntecnica = \"ruido\"\ntipo = \"inteiro\"\ndesvio_padrao = {desvio}\nminimo = -100\nmaximo = 100\n"
        );
        let (saida, _) = rodar(&entrada, &toml, Some(semente)).unwrap();
        let depois = coluna(&saida, 0);
        prop_assert_eq!(depois.len(), valores.len());
        for (v, d) in valores.iter().zip(&depois) {
            match v {
                None => prop_assert!(d.is_empty()),
                Some(_) => {
                    let x: i64 = d.parse().map_err(|_| TestCaseError::fail(format!("não é inteiro: {d}")))?;
                    prop_assert!((-100..=100).contains(&x));
                }
            }
        }
    }

    /// Ruído em decimais: mesma quantidade de casas e mesmo separador de cada valor.
    #[test]
    fn ruido_em_decimais_mantem_casas(
        valores in prop::collection::vec((0u32..100000, 1usize..4, any::<bool>()), 1..20),
        semente in any::<u64>(),
    ) {
        let escritos: Vec<String> = valores
            .iter()
            .map(|(n, casas, virgula)| {
                let s = format!("{:.*}", *casas, *n as f64 / 7.0);
                if *virgula { s.replace('.', ",") } else { s }
            })
            .collect();
        let entrada = format!("v\n{}\n", escritos.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join("\n"));
        let (saida, _) = rodar(&entrada, "nome = \"v\"\ntecnica = \"ruido\"\npercentual = 20\n", Some(semente)).unwrap();
        for (orig, linha) in escritos.iter().zip(saida.lines().skip(1)) {
            let novo = linha.trim_matches('"');
            let sep = if orig.contains(',') { ',' } else { '.' };
            let casas = |s: &str| s.split_once(sep).map(|(_, c)| c.len());
            prop_assert_eq!(casas(orig), casas(novo), "{} → {}", orig, novo);
        }
    }

    /// Ruído em datas: datas válidas, no mesmo formato, a no máximo N dias.
    #[test]
    fn ruido_em_datas_fica_no_intervalo(
        dias in prop::collection::vec((1950i32..2030, 1u32..13, 1u32..29), 1..20),
        limite in 0u32..400,
        semente in any::<u64>(),
    ) {
        let entrada = format!(
            "d\n{}\n",
            dias.iter().map(|(a, m, d)| format!("{d:02}/{m:02}/{a}")).collect::<Vec<_>>().join("\n")
        );
        let (saida, _) = rodar(&entrada, &format!("nome = \"d\"\ntecnica = \"ruido\"\nabsoluto = {limite}\n"), Some(semente)).unwrap();
        let para_dias = |s: &str| {
            let (d, m, a): (i64, i64, i64) = (s[0..2].parse().unwrap(), s[3..5].parse().unwrap(), s[6..10].parse().unwrap());
            // Aproximação suficiente para comparar distâncias pequenas.
            a * 372 + m * 31 + d
        };
        for (linha, (a, m, d)) in saida.lines().skip(1).zip(&dias) {
            prop_assert_eq!(linha.len(), 10);
            prop_assert_eq!(&linha[2..3], "/");
            let orig = format!("{d:02}/{m:02}/{a}");
            let distancia = (para_dias(linha) - para_dias(&orig)).abs();
            // Cada mês "aproximado" tem 31 dias; virar o mês pode somar até 3 dias de folga.
            prop_assert!(distancia <= limite as i64 + 4 * (1 + limite as i64 / 28), "{} → {}", orig, linha);
        }
    }
}
