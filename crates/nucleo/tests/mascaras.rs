//! Máscaras customizadas (D16), pela costura pública: `executar` e `inspecionar`.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use pii_veil_nucleo::{ArquivoEntrada, Erro, Opcoes, Receita, executar, inspecionar};
use proptest::prelude::*;
use tempfile::TempDir;

fn rodar(arquivos: &[(&str, &str)], colunas_toml: &str) -> Result<Vec<String>, Erro> {
    let dir = TempDir::new().unwrap();
    let entradas: Vec<ArquivoEntrada> = arquivos
        .iter()
        .map(|(nome, conteudo)| {
            let p = dir.path().join(nome);
            fs::write(&p, conteudo).unwrap();
            ArquivoEntrada::new(p)
        })
        .collect();
    let receita = Receita::de_toml(&format!("versao = 1\n{colunas_toml}"))?;
    let rel = executar(
        &receita,
        &entradas,
        &Opcoes {
            semente: Some(5),
            ..Opcoes::default()
        },
    )?;
    Ok(rel
        .arquivos
        .iter()
        .map(|a| fs::read_to_string(&a.saida).unwrap())
        .collect())
}

fn coluna(nome: &str, mascara: &str, extra: &str) -> String {
    format!(
        "[[colunas]]\nnome = \"{nome}\"\ntecnica = \"substituicao\"\nsubstituto = \"mascara\"\nmascara = '{mascara}'\n{extra}"
    )
}

fn valores(csv: &str) -> Vec<String> {
    csv.lines().skip(1).map(str::to_string).collect()
}

/// Oráculo independente: o valor segue a máscara (sintaxe simplificada dos testes).
fn segue(valor: &str, mascara: &str) -> bool {
    let mut m = mascara.chars().peekable();
    let mut v = valor.chars();
    while let Some(p) = m.next() {
        let Some(c) = v.next() else { return false };
        let ok = match p {
            '#' => c.is_ascii_digit(),
            'A' => c.is_ascii_uppercase(),
            'a' => c.is_ascii_lowercase(),
            '*' => c.is_ascii_alphanumeric(),
            '\\' => Some(c) == m.next(),
            '[' => {
                let conjunto: String = m.by_ref().take_while(|x| *x != ']').collect();
                let cs: Vec<char> = conjunto.chars().collect();
                if cs.len() == 3 && cs[1] == '-' {
                    (cs[0]..=cs[2]).contains(&c)
                } else {
                    cs.contains(&c)
                }
            }
            literal => c == literal,
        };
        if !ok {
            return false;
        }
    }
    v.next().is_none()
}

#[test]
fn valores_gerados_seguem_a_mascara() {
    let entrada = "matricula\n4829173K\n1938475B\n5573910A\n0028461C\n";
    let s = rodar(&[("d.csv", entrada)], &coluna("matricula", "#######A", "")).unwrap();
    let novos = valores(&s[0]);
    for (o, n) in valores(entrada).iter().zip(&novos) {
        assert!(segue(n, "#######A"), "{n}");
        assert_ne!(o, n);
    }
}

#[test]
fn conjuntos_literais_e_escape() {
    let entrada = "cod\nPR-1234/B#\nPR-9876/C#\n";
    let s = rodar(
        &[("d.csv", entrada)],
        &coluna("cod", r"PR-####/[A-C]\#", ""),
    )
    .unwrap();
    for n in valores(&s[0]) {
        assert!(segue(&n, r"PR-####/[A-C]\#"), "{n}");
        assert!(n.starts_with("PR-") && n.ends_with('#'), "{n}");
    }
}

#[test]
fn valores_fora_da_mascara_sao_tratados_caractere_a_caractere() {
    let entrada = "matricula\n12345A\nabc-99x\n4829173K\n";
    let s = rodar(&[("d.csv", entrada)], &coluna("matricula", "#######A", "")).unwrap();
    let novos = valores(&s[0]);
    for (o, n) in valores(entrada).iter().zip(&novos) {
        assert_eq!(o.chars().count(), n.chars().count(), "{o} → {n}");
        for (a, b) in o.chars().zip(n.chars()) {
            assert_eq!(a.is_ascii_digit(), b.is_ascii_digit(), "{o} → {n}");
            assert_eq!(a.is_uppercase(), b.is_uppercase(), "{o} → {n}");
            assert_eq!(a.is_lowercase(), b.is_lowercase(), "{o} → {n}");
            if !a.is_alphanumeric() {
                assert_eq!(a, b);
            }
        }
    }
    assert!(segue(&novos[2], "#######A"));
}

#[test]
fn consistencia_e_ligacao_por_mascara() {
    let pacientes = "matricula;prontuario\n4829173K;AB-001\n4829173K;AB-002\n1938475B;AB-001\n";
    let exames = "matricula\n4829173K\n";
    let toml = coluna("matricula", "#######A", "") + &coluna("prontuario", "AA-###", "");
    let s = rodar(&[("p.csv", pacientes), ("e.csv", exames)], &toml).unwrap();
    let p: Vec<Vec<String>> = valores(&s[0])
        .iter()
        .map(|l| l.split(';').map(String::from).collect())
        .collect();
    // Mesma matrícula → mesmo substituto, inclusive no outro arquivo (mesma máscara = ligadas).
    assert_eq!(p[0][0], p[1][0]);
    assert_eq!(p[0][0], valores(&s[1])[0]);
    assert_ne!(p[0][0], p[2][0]);
    assert_eq!(p[0][1], p[2][1]);
    assert_ne!(p[0][1], p[1][1]);
}

#[test]
fn originais_distintos_recebem_substitutos_distintos() {
    let mut entrada = String::from("m\n");
    for i in 0..300 {
        entrada.push_str(&format!("{:07}X\n", i * 31));
    }
    let s = rodar(&[("d.csv", &entrada)], &coluna("m", "#######A", "")).unwrap();
    let unicos: HashSet<String> = valores(&s[0]).into_iter().collect();
    assert_eq!(unicos.len(), 300);
}

#[test]
fn mascaras_e_parametros_invalidos() {
    let casos = [
        coluna("x", "", ""),
        coluna("x", "ABC[", ""),
        coluna("x", "[]", ""),
        coluna("x", "[Z-A]", ""),
        coluna("x", "---", ""),
        coluna("x", r"##\", ""),
        "[[colunas]]\nnome = \"x\"\ntecnica = \"substituicao\"\nsubstituto = \"mascara\"\n".to_string(),
        "[[colunas]]\nnome = \"x\"\ntecnica = \"substituicao\"\nsubstituto = \"cpf\"\nmascara = \"###\"\n".to_string(),
        "[[colunas]]\nnome = \"x\"\ntecnica = \"redacao\"\nmascara = \"###\"\n".to_string(),
    ];
    for toml in casos {
        let r = rodar(&[("d.csv", "x\nZuleica123\n")], &toml);
        let erro = r.expect_err(&toml);
        assert!(!format!("{erro} {erro:?}").contains("Zuleica"));
    }
}

#[test]
fn inspecionar_sugere_mascaras_em_colunas_de_identificadores() {
    let exemplo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../exemplos/pacientes.csv");
    let i = inspecionar(&[exemplo]).unwrap();
    let sugestao = |nome: &str| {
        i.arquivos[0]
            .colunas
            .iter()
            .find(|c| c.nome == nome)
            .unwrap()
            .mascara_sugerida
            .clone()
    };
    assert_eq!(sugestao("matricula").as_deref(), Some("#######A"));
    for nome in ["nome", "email", "sexo", "cidade", "id_paciente"] {
        assert_eq!(sugestao(nome), None, "{nome}");
    }

    let dir = TempDir::new().unwrap();
    let p = dir.path().join("t.csv");
    fs::write(&p, "cpf;placa;cod\n123.456.789-09;ABC1D23;a#1\n987.654.321-00;XYZ9K87;b#2\n111.222.333-44;QWE4R56;c#3\n").unwrap();
    let i = inspecionar(&[p]).unwrap();
    let s: Vec<Option<String>> = i.arquivos[0]
        .colunas
        .iter()
        .map(|c| c.mascara_sugerida.clone())
        .collect();
    assert_eq!(
        s,
        [
            Some("###.###.###-##".into()),
            Some("AAA#A##".into()),
            Some(r"a\##".into())
        ]
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(150))]

    /// Para qualquer máscara e valores que a seguem, os substitutos também a seguem.
    #[test]
    fn substitutos_seguem_qualquer_mascara(
        mascara in "[#Aa*./-]{2,10}",
        semente in any::<u64>(),
    ) {
        prop_assume!(mascara.chars().any(|c| "#Aa*".contains(c)));
        let mut rng_simples = semente;
        let mut proximo = || { rng_simples = rng_simples.wrapping_mul(6364136223846793005).wrapping_add(1); (rng_simples >> 33) as usize };
        let gerar = |p: char, n: usize| match p {
            '#' => char::from(b'0' + (n % 10) as u8),
            'A' => char::from(b'A' + (n % 26) as u8),
            'a' | '*' => char::from(b'a' + (n % 26) as u8),
            literal => literal,
        };
        let valores_csv: Vec<String> = (0..10).map(|_| mascara.chars().map(|p| gerar(p, proximo())).collect()).collect();
        let entrada = format!("x\n{}\n", valores_csv.iter().map(|v| format!("\"{v}\"")).collect::<Vec<_>>().join("\n"));
        let s = rodar(&[("d.csv", &entrada)], &coluna("x", &mascara, "")).unwrap();
        for linha in valores(&s[0]) {
            let v = linha.trim_matches('"');
            prop_assert!(segue(v, &mascara), "{} não segue {}", v, mascara);
        }
    }
}
