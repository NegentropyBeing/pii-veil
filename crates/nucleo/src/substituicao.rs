//! Substituição por lógicas (D6): nomes fictícios (D14) e CPF/CNPJ sempre inválidos
//! (D15), com consistência opcional entre linhas, colunas ligadas e arquivos (D13, D37).
//!
//! Consistência: cada grupo de colunas ligadas tem uma tabela em memória (original →
//! substituto) que só existe durante a execução — nada é gravado, nada sobrevive. A
//! tabela também evita que dois originais distintos recebam o mesmo substituto, para
//! que contagens e cruzamentos continuem corretos; quando o espaço de substitutos é
//! pequeno demais, a colisão é contada no relatório.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use rand::RngExt;
use rand::rngs::StdRng;

use crate::deteccao::sem_acentos;
use crate::documentos::{dv_cnpj, dv_cpf, valor_cnpj};
use crate::mascara::{Mascara, Posicao};
use crate::nomes::{FEMININOS, MASCULINOS, SOBRENOMES};
use crate::receita::Substituto;

/// Tentativas de sortear um substituto ainda não usado antes de aceitar a colisão.
const TENTATIVAS: usize = 64;

#[derive(Default)]
pub(crate) struct Tabela {
    por_original: HashMap<String, String>,
    usados: HashSet<String>,
}

/// Substituto canônico de `chave`. Com tabela, é estável e, se possível, inédito.
/// Devolve também se houve colisão com o substituto de outro original.
fn canonico(
    tabela: Option<&mut Tabela>,
    chave: &str,
    mut gerar: impl FnMut() -> String,
    identidade: impl Fn(&str) -> String,
) -> (String, bool) {
    let Some(t) = tabela else {
        return (gerar(), false);
    };
    if let Some(s) = t.por_original.get(chave) {
        return (s.clone(), false);
    }
    let mut candidato = gerar();
    let mut colidiu = true;
    for _ in 0..TENTATIVAS {
        if !t.usados.contains(&identidade(&candidato)) {
            colidiu = false;
            break;
        }
        candidato = gerar();
    }
    t.usados.insert(identidade(&candidato));
    t.por_original.insert(chave.to_string(), candidato.clone());
    (candidato, colidiu)
}

// ------------------------------------------------------------------ nomes (D14, D59)

/// Partículas reconhecidas no original: não contam como palavra do nome.
const PARTICULAS: [&str; 6] = ["da", "de", "do", "das", "dos", "e"];

/// Títulos no começo do nome, mantidos como estão.
const TITULOS: [&str; 4] = ["dr", "dra", "sr", "sra"];

/// Sobrenomes que costumam vir com partícula, e qual (D59): a partícula só aparece
/// nessas combinações, nunca diante de um sobrenome qualquer.
const COM_PARTICULA: [(&str, &str); 24] = [
    ("Silva", "da"),
    ("Costa", "da"),
    ("Rocha", "da"),
    ("Cunha", "da"),
    ("Fonseca", "da"),
    ("Neves", "das"),
    ("Souza", "de"),
    ("Oliveira", "de"),
    ("Almeida", "de"),
    ("Carvalho", "de"),
    ("Moraes", "de"),
    ("Freitas", "de"),
    ("Lima", "de"),
    ("Assis", "de"),
    ("Andrade", "de"),
    ("Melo", "de"),
    ("Castro", "de"),
    ("Barros", "de"),
    ("Moura", "de"),
    ("Nascimento", "do"),
    ("Prado", "do"),
    ("Amaral", "do"),
    ("Vale", "do"),
    ("Santos", "dos"),
];

static FEMININOS_NORM: LazyLock<HashSet<String>> =
    LazyLock::new(|| FEMININOS.iter().map(|n| normalizar(n)).collect());
static MASCULINOS_NORM: LazyLock<HashSet<String>> =
    LazyLock::new(|| MASCULINOS.iter().map(|n| normalizar(n)).collect());

fn normalizar(texto: &str) -> String {
    sem_acentos(&texto.to_lowercase())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Palavras do nome (sem partículas e sem pontuação nas pontas), na ordem.
fn nucleos(texto: &str) -> Vec<&str> {
    texto
        .split(|c: char| c.is_whitespace() || c == '-')
        .map(|w| w.trim_matches(|c: char| !c.is_alphabetic()))
        .filter(|n| !n.is_empty() && !PARTICULAS.contains(&normalizar(n).as_str()))
        .collect()
}

/// Separa um título inicial ("Dr. ", "dra. ") do resto do nome.
fn separar_titulo(texto: &str) -> (&str, &str) {
    if let Some(fim) = texto.find(char::is_whitespace) {
        let palavra = texto[..fim].trim_end_matches('.');
        if TITULOS.contains(&normalizar(palavra).as_str()) {
            let resto = texto[fim..].trim_start();
            return (&texto[..texto.len() - resto.len()], resto);
        }
    }
    ("", texto)
}

fn feminino(primeiro: &str) -> bool {
    let n = normalizar(primeiro);
    if FEMININOS_NORM.contains(&n) {
        true
    } else if MASCULINOS_NORM.contains(&n) {
        false
    } else {
        n.ends_with('a')
    }
}

/// Nome provável (D59): primeiro nome do gênero pedido e, se `completo`, mais 1 ou 2
/// sobrenomes distintos, às vezes com a partícula que cada um costuma ter.
fn gerar_nome(completo: bool, feminino: bool, rng: &mut StdRng) -> String {
    let lista = if feminino { FEMININOS } else { MASCULINOS };
    let mut partes = vec![lista[rng.random_range(0..lista.len())].to_string()];
    if !completo {
        return partes.remove(0);
    }
    let quantos = if rng.random_bool(0.6) { 2 } else { 1 };
    let mut usados: Vec<&str> = Vec::new();
    while usados.len() < quantos {
        let s = SOBRENOMES[rng.random_range(0..SOBRENOMES.len())];
        if usados.contains(&s) {
            continue;
        }
        usados.push(s);
        match COM_PARTICULA.iter().find(|(x, _)| *x == s) {
            Some((_, p)) if rng.random_bool(0.5) => partes.push(format!("{p} {s}")),
            _ => partes.push(s.to_string()),
        }
    }
    partes.join(" ")
}

/// Mesma caixa do original: TUDO MAIÚSCULO, tudo minúsculo, ou como na matriz.
fn com_caixa(modelo: &str, nome: &str) -> String {
    let letras = || modelo.chars().filter(|c| c.is_alphabetic());
    if letras().all(char::is_uppercase) {
        nome.to_uppercase()
    } else if letras().all(char::is_lowercase) {
        nome.to_lowercase()
    } else {
        nome.to_string()
    }
}

/// Troca o nome por um nome provável (D59). Mantém espaços nas pontas, título, caixa,
/// presença de acentos e gênero do primeiro nome; o número de partes não é mantido.
fn substituir_nome(valor: &str, tabela: Option<&mut Tabela>, rng: &mut StdRng) -> (String, bool) {
    let corpo = valor.trim();
    let inicio = valor.len() - valor.trim_start().len();
    let (antes, depois) = (&valor[..inicio], &valor[inicio + corpo.len()..]);
    let (titulo, nome) = separar_titulo(corpo);
    let nucleos = nucleos(nome);
    if nucleos.is_empty() {
        return (valor.to_string(), false);
    }
    let (completo, fem) = (nucleos.len() > 1, feminino(nucleos[0]));
    let (novo, colidiu) = canonico(
        tabela,
        &normalizar(valor),
        || gerar_nome(completo, fem, rng),
        normalizar,
    );
    let mut novo = com_caixa(nome, &novo);
    if !valor.chars().any(|c| c.is_alphabetic() && !c.is_ascii()) {
        novo = sem_acentos_completo(&novo);
    }
    (format!("{antes}{titulo}{novo}{depois}"), colidiu)
}

/// Remove acentos também de maiúsculas (a matriz usa "Ângela", "Élio"…).
fn sem_acentos_completo(texto: &str) -> String {
    texto
        .chars()
        .map(|c| {
            let minuscula: String = c.to_lowercase().collect();
            let base = sem_acentos(&minuscula);
            if c.is_uppercase() {
                base.to_uppercase()
            } else {
                base
            }
        })
        .collect()
}

// ------------------------------------------------------------------ CPF/CNPJ (D15)

#[derive(Clone, Copy, PartialEq, Eq)]
enum Documento {
    Cpf,
    Cnpj,
}

fn gerar_documento(chave: &str, doc: Documento, inteiro: bool, rng: &mut StdRng) -> String {
    let mut novo: Vec<char> = chave
        .chars()
        .enumerate()
        .map(|(i, c)| {
            if c.is_ascii_digit() {
                // Numa coluna inteira, não criar zero à esquerda (mudaria o tipo, D3).
                let menor = if i == 0 && inteiro && c != '0' { 1 } else { 0 };
                char::from_digit(rng.random_range(menor..=9), 10).unwrap()
            } else {
                (b'A' + rng.random_range(0..26u8)) as char
            }
        })
        .collect();
    // Dígitos verificadores sempre errados: nunca um documento válido (D15).
    let digitos = |cs: &[char]| -> Option<Vec<u32>> { cs.iter().map(|c| c.to_digit(10)).collect() };
    match doc {
        Documento::Cpf if novo.len() == 11 => {
            if let Some(base) = digitos(&novo) {
                let valido = dv_cpf(&base);
                forcar_dv_invalido(&mut novo, valido, rng);
            }
        }
        Documento::Cnpj if novo.len() == 14 && novo[12..].iter().all(char::is_ascii_digit) => {
            let base: Option<Vec<u32>> = novo.iter().map(|&c| valor_cnpj(c)).collect();
            if let Some(base) = base {
                let valido = dv_cnpj(&base);
                forcar_dv_invalido(&mut novo, valido, rng);
            }
        }
        _ => {}
    }
    novo.into_iter().collect()
}

fn forcar_dv_invalido(novo: &mut [char], valido: (u32, u32), rng: &mut StdRng) {
    let n = novo.len();
    loop {
        let (a, b) = (rng.random_range(0..=9u32), rng.random_range(0..=9u32));
        if (a, b) != valido {
            novo[n - 2] = char::from_digit(a, 10).unwrap();
            novo[n - 1] = char::from_digit(b, 10).unwrap();
            return;
        }
    }
}

fn substituir_documento(
    valor: &str,
    doc: Documento,
    inteiro: bool,
    tabela: Option<&mut Tabela>,
    rng: &mut StdRng,
) -> (String, bool) {
    // Mesmo documento com ou sem pontuação → mesma chave e mesmo substituto.
    let chave: String = valor
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if chave.is_empty() {
        return (valor.to_string(), false);
    }
    let (novo, colidiu) = canonico(
        tabela,
        &chave,
        || gerar_documento(&chave, doc, inteiro, rng),
        str::to_string,
    );
    let mut caracteres = novo.chars();
    let saida = valor
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                let n = caracteres.next().unwrap_or(c);
                if c.is_lowercase() {
                    n.to_ascii_lowercase()
                } else {
                    n
                }
            } else {
                c
            }
        })
        .collect();
    (saida, colidiu)
}

// ------------------------------------------------------------------ interface

pub(crate) fn substituir(
    valor: &str,
    substituto: Substituto,
    mascara: Option<&Mascara>,
    inteiro: bool,
    tabela: Option<&mut Tabela>,
    rng: &mut StdRng,
) -> (String, bool) {
    match (substituto, mascara) {
        (Substituto::Nome, _) => substituir_nome(valor, tabela, rng),
        (Substituto::Cpf, _) => substituir_documento(valor, Documento::Cpf, inteiro, tabela, rng),
        (Substituto::Cnpj, _) => substituir_documento(valor, Documento::Cnpj, inteiro, tabela, rng),
        (Substituto::Mascara, Some(m)) => substituir_mascara(valor, m, inteiro, tabela, rng),
        (Substituto::Mascara, None) => (valor.to_string(), false),
    }
}

// ------------------------------------------------------------------ máscaras (D16)

fn sortear(conjunto: &[char], rng: &mut StdRng) -> char {
    conjunto[rng.random_range(0..conjunto.len())]
}

/// Valor que segue a máscara → gerado pela máscara. Fora dela (vício) → caractere a
/// caractere: dígito vira dígito, maiúscula vira maiúscula, minúscula vira minúscula.
fn gerar_mascara(valor: &str, mascara: &Mascara, inteiro: bool, rng: &mut StdRng) -> String {
    let sem_zero = |conjunto: &[char]| -> Vec<char> {
        conjunto.iter().copied().filter(|c| *c != '0').collect()
    };
    let primeiro_nao_zero = inteiro && !valor.starts_with('0');
    if mascara.encaixa(valor) {
        return mascara
            .0
            .iter()
            .enumerate()
            .map(|(i, p)| match p {
                Posicao::Literal(c) => *c,
                Posicao::Conjunto(cs) if i == 0 && primeiro_nao_zero && cs.len() > 1 => {
                    sortear(&sem_zero(cs), rng)
                }
                Posicao::Conjunto(cs) => sortear(cs, rng),
            })
            .collect();
    }
    const D: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
    valor
        .chars()
        .enumerate()
        .map(|(i, c)| {
            if c.is_ascii_digit() {
                if i == 0 && primeiro_nao_zero {
                    sortear(&D[1..], rng)
                } else {
                    sortear(&D, rng)
                }
            } else if c.is_uppercase() {
                (b'A' + rng.random_range(0..26u8)) as char
            } else if c.is_lowercase() {
                (b'a' + rng.random_range(0..26u8)) as char
            } else {
                c
            }
        })
        .collect()
}

fn substituir_mascara(
    valor: &str,
    mascara: &Mascara,
    inteiro: bool,
    tabela: Option<&mut Tabela>,
    rng: &mut StdRng,
) -> (String, bool) {
    canonico(
        tabela,
        valor,
        || gerar_mascara(valor, mascara, inteiro, rng),
        str::to_string,
    )
}

#[cfg(test)]
mod testes {
    use rand::SeedableRng;

    use super::*;

    fn primeiro(valor: &str, semente: u64) -> String {
        let mut rng = StdRng::seed_from_u64(semente);
        let (novo, _) = substituir_nome(valor, None, &mut rng);
        novo.split_whitespace().next().unwrap().to_string()
    }

    #[test]
    fn genero_do_primeiro_nome_e_preservado() {
        // Compara sem acento: originais sem acento geram nomes sem acento (D14).
        let em =
            |lista: &[&str], nome: String| lista.iter().any(|n| normalizar(n) == normalizar(&nome));
        for semente in 0..50 {
            assert!(em(FEMININOS, primeiro("Maria Souza", semente)));
            assert!(em(MASCULINOS, primeiro("João Souza", semente)));
            // Fora das matrizes: termina em "a" → feminino; senão, masculino.
            assert!(em(FEMININOS, primeiro("Zuleica Souza", semente)));
            assert!(em(MASCULINOS, primeiro("Xisto Souza", semente)));
        }
    }

    #[test]
    fn matrizes_sem_repeticao() {
        for lista in [FEMININOS, MASCULINOS, SOBRENOMES] {
            let unicos: HashSet<String> = lista.iter().map(|n| normalizar(n)).collect();
            assert_eq!(unicos.len(), lista.len());
        }
    }
}
