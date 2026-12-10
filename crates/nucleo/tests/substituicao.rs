//! Substituição por lógicas (D6, D13–D15, D22, D37), pela costura `executar`.

use std::collections::{HashMap, HashSet};
use std::fs;

use pii_veil_nucleo::{ArquivoEntrada, Erro, Opcoes, Receita, Relatorio, executar};
use proptest::prelude::*;
use tempfile::TempDir;

/// Executa sobre vários arquivos `(nome, conteúdo)`; devolve as saídas e o relatório.
fn rodar(arquivos: &[(&str, &str)], colunas_toml: &str) -> Result<(Vec<String>, Relatorio), Erro> {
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
            semente: Some(11),
            ..Opcoes::default()
        },
    )?;
    let saidas = rel
        .arquivos
        .iter()
        .map(|a| fs::read_to_string(&a.saida).unwrap())
        .collect();
    Ok((saidas, rel))
}

fn coluna_toml(nome: &str, extra: &str) -> String {
    format!("[[colunas]]\nnome = \"{nome}\"\ntecnica = \"substituicao\"\n{extra}")
}

fn linhas(csv: &str) -> Vec<String> {
    csv.lines().skip(1).map(str::to_string).collect()
}

fn sem_acentos_minusculo(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            o => o,
        })
        .collect()
}

// Validadores independentes (oráculo dos testes).
fn cpf_valido(v: &str) -> bool {
    let d: Vec<u32> = v.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.len() != 11 || d.iter().all(|&x| x == d[0]) {
        return false;
    }
    let dv = |n: usize| {
        (0..n)
            .map(|i| d[i] * (n as u32 + 1 - i as u32))
            .sum::<u32>()
            * 10
            % 11
            % 10
    };
    dv(9) == d[9] && dv(10) == d[10]
}

fn cnpj_valido(v: &str) -> bool {
    let c: Vec<u32> = v
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c as u32 - 48)
        .collect();
    if c.len() != 14 {
        return false;
    }
    let dv = |pesos: &[u32]| {
        let r = pesos.iter().zip(&c).map(|(p, x)| p * x).sum::<u32>() % 11;
        if r < 2 { 0 } else { 11 - r }
    };
    dv(&[5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]) == c[12]
        && dv(&[6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]) == c[13]
}

// ------------------------------------------------------------------ nomes

/// Partículas só aparecem nestas combinações naturais (D59).
const COMBINACOES: &[(&str, &[&str])] = &[
    ("da", &["silva", "costa", "rocha", "cunha", "fonseca"]),
    ("das", &["neves"]),
    (
        "de",
        &[
            "souza", "oliveira", "almeida", "carvalho", "moraes", "freitas", "lima", "assis",
            "andrade", "melo", "castro", "barros", "moura",
        ],
    ),
    ("do", &["nascimento", "prado", "amaral", "vale"]),
    ("dos", &["santos"]),
];

fn particula(palavra: &str) -> Option<&'static [&'static str]> {
    let p = palavra.to_lowercase();
    COMBINACOES.iter().find(|(x, _)| *x == p).map(|(_, s)| *s)
}

/// Palavras do nome gerado, sem título e sem partículas.
fn palavras_do_nome(nome: &str) -> Vec<String> {
    nome.split_whitespace()
        .filter(|w| particula(w).is_none() && !w.ends_with('.'))
        .map(str::to_string)
        .collect()
}

#[test]
fn nomes_sao_provaveis_com_particulas_naturais() {
    let mut entrada = String::from(
        "nome\n\
         CECILIA DE TOURINHO FOGACA\n\
         Nelson da Fernandes Rocha\n\
         JOÃO PEREIRA\n\
         ana\n\
         Dr. Paulo Mendes\n\
         dra. helena souza\n",
    );
    for i in 0..200 {
        entrada.push_str(&format!("Fulano{i} de Beltrano{i} da Sicrano{i}\n"));
    }
    let (saidas, _) = rodar(
        &[("d.csv", &entrada)],
        &coluna_toml("nome", "substituto = \"nome\"\n"),
    )
    .unwrap();
    let novos = linhas(&saidas[0]);
    let originais = linhas(&entrada);
    assert_eq!(novos.len(), originais.len());

    let mut com_particula = 0;
    let mut com_dois_sobrenomes = 0;
    for (o, n) in originais.iter().zip(&novos) {
        assert_ne!(o, n, "{o} deveria mudar");
        let ws: Vec<&str> = n.split_whitespace().collect();
        for (k, w) in ws.iter().enumerate() {
            if let Some(sobrenomes) = particula(w) {
                com_particula += 1;
                assert!(k > 0 && k + 1 < ws.len(), "{o} → {n}");
                let seguinte = sem_acentos_minusculo(ws[k + 1]);
                assert!(sobrenomes.contains(&seguinte.as_str()), "{o} → {n}");
            }
        }
        let partes = palavras_do_nome(n).len();
        if palavras_do_nome(o).len() == 1 {
            assert_eq!(partes, 1, "{o} → {n}");
        } else {
            assert!((2..=3).contains(&partes), "{o} → {n}");
            com_dois_sobrenomes += usize::from(partes == 3);
        }
    }
    assert!(com_particula > 0 && com_dois_sobrenomes > 0);

    let letras = |s: &str| s.chars().filter(|c| c.is_alphabetic()).collect::<String>();
    assert!(
        letras(&novos[0]).chars().all(char::is_uppercase),
        "{}",
        novos[0]
    );
    assert!(novos[0].is_ascii(), "{}", novos[0]);
    assert!(
        letras(&novos[2]).chars().all(char::is_uppercase),
        "{}",
        novos[2]
    );
    assert!(novos[3].chars().all(char::is_lowercase), "{}", novos[3]);
    assert!(novos[4].starts_with("Dr. "), "{}", novos[4]);
    assert!(
        novos[5].starts_with("dra. ") && novos[5].chars().all(|c| !c.is_uppercase()),
        "{}",
        novos[5]
    );
}

#[test]
fn nomes_sem_acento_continuam_sem_acento() {
    let mut entrada = String::from("nome\n");
    for i in 0..60 {
        entrada.push_str(&format!("Beatriz Lima {i}\nJoao Pereira Costa {i}\n"));
    }
    let (saidas, _) = rodar(
        &[("d.csv", &entrada)],
        &coluna_toml("nome", "substituto = \"nome\"\n"),
    )
    .unwrap();
    assert!(saidas[0].is_ascii(), "{}", saidas[0]);
}

// ------------------------------------------------------------------ consistência

#[test]
fn consistencia_entre_linhas_colunas_e_arquivos() {
    let pacientes = "nome;cpf;responsavel\n\
                     Maria Souza;123.456.789-09;Carlos Lima\n\
                     MARIA SOUZA;12345678909;Maria Souza\n\
                     Carlos Lima;987.654.321-00;\n";
    let exames = "cpf_paciente;medico\n123.456.789-09;Carlos Lima\n98765432100;Ana Dias\n";
    let toml = coluna_toml("nome", "substituto = \"nome\"\n")
        + &coluna_toml("responsavel", "substituto = \"nome\"\n")
        + &coluna_toml("medico", "substituto = \"nome\"\n")
        + &coluna_toml("cpf", "substituto = \"cpf\"\n")
        + &coluna_toml("cpf_paciente", "substituto = \"cpf\"\n");
    let (s, _) = rodar(&[("p.csv", pacientes), ("e.csv", exames)], &toml).unwrap();
    let p: Vec<Vec<String>> = linhas(&s[0])
        .iter()
        .map(|l| l.split(';').map(String::from).collect())
        .collect();
    let e: Vec<Vec<String>> = linhas(&s[1])
        .iter()
        .map(|l| l.split(';').map(String::from).collect())
        .collect();
    let igual = |a: &str, b: &str| sem_acentos_minusculo(a) == sem_acentos_minusculo(b);

    // Mesma pessoa, outra caixa: mesmo substituto (na caixa de cada ocorrência).
    assert!(igual(&p[0][0], &p[1][0]), "{} × {}", p[0][0], p[1][0]);
    assert_eq!(p[1][0], p[1][0].to_uppercase());
    // Colunas ligadas na mesma execução (nome × responsavel × medico).
    assert!(igual(&p[0][0], &p[1][2]));
    assert!(igual(&p[0][2], &p[2][0]));
    assert!(igual(&p[0][2], &e[0][1]));
    // CPF com e sem pontuação, e entre arquivos (cpf × cpf_paciente).
    let digitos = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    assert_eq!(digitos(&p[0][1]), digitos(&p[1][1]));
    assert_eq!(p[1][1].len(), 11);
    assert_eq!(p[0][1], e[0][0]);
    assert_eq!(digitos(&p[2][1]), digitos(&e[1][0]));
    // Nulos continuam nulos.
    assert!(p[2][2].is_empty());
}

#[test]
fn grupos_distintos_desligam_a_ligacao() {
    let mut a = String::from("x\n");
    let mut b = String::from("y\n");
    for i in 0..30 {
        a.push_str(&format!("Pessoa{i} Teste\n"));
        b.push_str(&format!("Pessoa{i} Teste\n"));
    }
    let ligadas =
        coluna_toml("x", "substituto = \"nome\"\n") + &coluna_toml("y", "substituto = \"nome\"\n");
    let (s, _) = rodar(&[("a.csv", &a), ("b.csv", &b)], &ligadas).unwrap();
    assert_eq!(linhas(&s[0]), linhas(&s[1]));

    let separadas = coluna_toml("x", "substituto = \"nome\"\ngrupo = \"a\"\n")
        + &coluna_toml("y", "substituto = \"nome\"\ngrupo = \"b\"\n");
    let (s, _) = rodar(&[("a.csv", &a), ("b.csv", &b)], &separadas).unwrap();
    assert_ne!(linhas(&s[0]), linhas(&s[1]));
}

#[test]
fn sem_consistencia_cada_ocorrencia_e_independente() {
    let entrada = format!("nome\n{}", "Maria Souza\n".repeat(30));
    let (s, _) = rodar(
        &[("d.csv", &entrada)],
        &coluna_toml("nome", "substituto = \"nome\"\nconsistente = false\n"),
    )
    .unwrap();
    let distintos: HashSet<String> = linhas(&s[0]).into_iter().collect();
    assert!(distintos.len() > 1);

    let (s, _) = rodar(
        &[("d.csv", &entrada)],
        &coluna_toml("nome", "substituto = \"nome\"\n"),
    )
    .unwrap();
    let distintos: HashSet<String> = linhas(&s[0]).into_iter().collect();
    assert_eq!(distintos.len(), 1);
}

#[test]
fn originais_distintos_recebem_substitutos_distintos() {
    let mut entrada = String::from("nome\n");
    for i in 0..500 {
        entrada.push_str(&format!("Fulano{i} Beltrano{i}\n"));
    }
    let (s, rel) = rodar(
        &[("d.csv", &entrada)],
        &coluna_toml("nome", "substituto = \"nome\"\n"),
    )
    .unwrap();
    let distintos: HashSet<String> = linhas(&s[0]).into_iter().collect();
    assert_eq!(distintos.len(), 500);
    assert_eq!(rel.arquivos[0].colunas[0].colisoes, 0);
}

#[test]
fn colisoes_inevitaveis_sao_relatadas() {
    // 300 nomes de uma palavra só: a matriz de primeiros nomes é menor que isso.
    let mut entrada = String::from("nome\n");
    for i in 0..300 {
        entrada.push_str(&format!("Fulano{i}\n"));
    }
    let (_, rel) = rodar(
        &[("d.csv", &entrada)],
        &coluna_toml("nome", "substituto = \"nome\"\n"),
    )
    .unwrap();
    assert!(rel.arquivos[0].colunas[0].colisoes > 0);
    let md = rel.markdown();
    assert!(md.contains("Atenção: na coluna `nome`"), "{md}");
}

// ------------------------------------------------------------------ CPF / CNPJ

#[test]
fn cnpj_alfanumerico_e_numerico() {
    let entrada = "cnpj\n12.ABC.345/01DE-35\n11.222.333/0001-81\n11222333000181\n";
    let (s, _) = rodar(
        &[("d.csv", entrada)],
        &coluna_toml("cnpj", "substituto = \"cnpj\"\n"),
    )
    .unwrap();
    let novos = linhas(&s[0]);
    for (o, n) in linhas(entrada).iter().zip(&novos) {
        assert_eq!(o.len(), n.len());
        for (a, b) in o.chars().zip(n.chars()) {
            assert_eq!(a.is_ascii_digit(), b.is_ascii_digit(), "{o} → {n}");
            assert_eq!(a.is_ascii_uppercase(), b.is_ascii_uppercase(), "{o} → {n}");
            if !a.is_ascii_alphanumeric() {
                assert_eq!(a, b);
            }
        }
        assert!(!cnpj_valido(n), "{n} é válido!");
    }
    let digitos = |s: &str| {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
    };
    assert_eq!(
        digitos(&novos[1]),
        digitos(&novos[2]),
        "mesmo CNPJ, formatos diferentes"
    );
}

#[test]
fn cpf_em_coluna_inteira_nao_ganha_zero_a_esquerda() {
    let mut entrada = String::from("cpf\n");
    for i in 0..200 {
        entrada.push_str(&format!("{}\n", 10_000_000_000u64 + i * 37_123_457));
    }
    let (s, rel) = rodar(
        &[("d.csv", &entrada)],
        &coluna_toml("cpf", "substituto = \"cpf\"\n"),
    )
    .unwrap();
    assert_eq!(
        rel.arquivos[0].colunas[0].tipo,
        pii_veil_nucleo::Tipo::Inteiro
    );
    for n in linhas(&s[0]) {
        assert!(!n.starts_with('0') && n.len() == 11, "{n}");
        assert!(!cpf_valido(&n));
    }
}

// ------------------------------------------------------------------ erros

#[test]
fn configuracoes_invalidas() {
    let casos = [
        ("x\nAna\n", coluna_toml("x", "")),
        ("x\n10\n", coluna_toml("x", "substituto = \"nome\"\n")),
        (
            "x\n1,5\n",
            coluna_toml("x", "substituto = \"cpf\"\ntipo = \"decimal\"\n"),
        ),
        (
            "x\nAna\n",
            coluna_toml(
                "x",
                "substituto = \"nome\"\nconsistente = false\ngrupo = \"g\"\n",
            ),
        ),
        (
            "x\nAna\n",
            coluna_toml("x", "substituto = \"nome\"\nfator = 2\n"),
        ),
        ("x\nAna\n", coluna_toml("x", "substituto = \"rg\"\n")),
    ];
    for (entrada, toml) in casos {
        let r = rodar(&[("d.csv", entrada)], &toml);
        assert!(r.is_err(), "deveria falhar: {toml}");
        if let Err(e) = r {
            assert!(!format!("{e} {e:?}").contains("Ana"), "{e}");
        }
    }
}

// ------------------------------------------------------------------ propriedades

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// CPF: nunca válido; mesmo comprimento e pontuação; dígitos viram dígitos.
    #[test]
    fn cpf_gerado_nunca_e_valido(valores in prop::collection::vec("[0-9]{3}\\.?[0-9]{3}\\.?[0-9]{3}-?[0-9]{1,3}", 1..40)) {
        let entrada = format!("cpf\n{}\n", valores.join("\n"));
        let (s, _) = rodar(&[("d.csv", &entrada)], &coluna_toml("cpf", "substituto = \"cpf\"\ntipo = \"texto\"\n")).unwrap();
        let mut mapa: HashMap<String, String> = HashMap::new();
        for (o, n) in valores.iter().zip(linhas(&s[0])) {
            prop_assert_eq!(o.len(), n.len());
            for (a, b) in o.chars().zip(n.chars()) {
                prop_assert_eq!(a.is_ascii_digit(), b.is_ascii_digit());
                if !a.is_ascii_digit() { prop_assert_eq!(a, b); }
            }
            prop_assert!(!cpf_valido(&n), "{} → {} é válido", o, n);
            // Consistência: o mesmo original (só dígitos) → os mesmos dígitos.
            let d = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
            let anterior = mapa.insert(d(o), d(&n));
            if let Some(a) = anterior { prop_assert_eq!(a, d(&n)); }
        }
    }
}
