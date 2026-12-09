//! Máscaras customizadas por coluna (D16).
//!
//! Sintaxe: `#` dígito · `A` letra maiúscula · `a` letra minúscula · `*` letra ou dígito ·
//! `[ABC]` ou `[A-F]` um caractere do conjunto · `\x` o caractere `x` literal · qualquer
//! outro caractere é literal. Ex.: matrícula `#######A`.

const DIGITOS: &str = "0123456789";
const MAIUSCULAS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const MINUSCULAS: &str = "abcdefghijklmnopqrstuvwxyz";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Posicao {
    Literal(char),
    Conjunto(Vec<char>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mascara(pub Vec<Posicao>);

/// Motivo de uma máscara inválida (sem valores dos dados).
pub(crate) type ErroMascara = &'static str;

pub(crate) fn interpretar(texto: &str) -> Result<Mascara, ErroMascara> {
    let mut posicoes = Vec::new();
    let mut chars = texto.chars().peekable();
    while let Some(c) = chars.next() {
        let p = match c {
            '\\' => Posicao::Literal(chars.next().ok_or("termina com \\ sem caractere")?),
            '#' => Posicao::Conjunto(DIGITOS.chars().collect()),
            'A' => Posicao::Conjunto(MAIUSCULAS.chars().collect()),
            'a' => Posicao::Conjunto(MINUSCULAS.chars().collect()),
            '*' => Posicao::Conjunto(
                format!("{MAIUSCULAS}{MINUSCULAS}{DIGITOS}")
                    .chars()
                    .collect(),
            ),
            '[' => {
                let mut corpo = Vec::new();
                loop {
                    match chars.next() {
                        Some(']') => break,
                        Some(x) => corpo.push(x),
                        None => return Err("colchete [ sem o ] de fechamento"),
                    }
                }
                let mut conjunto = Vec::new();
                let mut i = 0;
                while i < corpo.len() {
                    if i + 2 < corpo.len() && corpo[i + 1] == '-' {
                        let (de, ate) = (corpo[i], corpo[i + 2]);
                        if de > ate {
                            return Err("intervalo invertido dentro de [ ]");
                        }
                        conjunto.extend(de..=ate);
                        i += 3;
                    } else {
                        conjunto.push(corpo[i]);
                        i += 1;
                    }
                }
                conjunto.sort_unstable();
                conjunto.dedup();
                if conjunto.is_empty() {
                    return Err("conjunto [ ] vazio");
                }
                Posicao::Conjunto(conjunto)
            }
            outro => Posicao::Literal(outro),
        };
        posicoes.push(p);
    }
    if !posicoes.iter().any(|p| matches!(p, Posicao::Conjunto(_))) {
        return Err("não tem nenhuma posição variável (#, A, a, * ou [ ])");
    }
    Ok(Mascara(posicoes))
}

impl Mascara {
    /// O valor segue a máscara (mesmo número de caracteres e cada um no seu lugar)?
    pub(crate) fn encaixa(&self, valor: &str) -> bool {
        valor.chars().count() == self.0.len()
            && valor.chars().zip(&self.0).all(|(c, p)| match p {
                Posicao::Literal(l) => c == *l,
                Posicao::Conjunto(cs) => cs.contains(&c),
            })
    }
}

/// Sugere uma máscara a partir de uma amostra: quando ao menos 90% dos valores têm o
/// mesmo comprimento, cada posição vira `#`, `A`, `a` ou `*` (ou um literal, se for
/// sempre o mesmo sinal de pontuação). Só para colunas com cara de identificador:
/// valores majoritariamente distintos e ao menos duas posições variáveis.
pub(crate) fn sugerir(valores: &[&str]) -> Option<String> {
    let distintos: std::collections::HashSet<&str> = valores.iter().copied().collect();
    if valores.len() < 2 || distintos.len() * 2 < valores.len() {
        return None;
    }
    let mut contagem = std::collections::HashMap::<usize, usize>::new();
    for v in valores {
        *contagem.entry(v.chars().count()).or_default() += 1;
    }
    let (&comprimento, &n) = contagem.iter().max_by_key(|(len, n)| (**n, **len))?;
    if comprimento == 0 || (n as f64) < 0.9 * valores.len() as f64 {
        return None;
    }
    let mesmos: Vec<Vec<char>> = valores
        .iter()
        .map(|v| v.chars().collect::<Vec<_>>())
        .filter(|v| v.len() == comprimento)
        .collect();
    let mut mascara = String::new();
    let mut variaveis = 0;
    for i in 0..comprimento {
        let coluna: Vec<char> = mesmos.iter().map(|v| v[i]).collect();
        let todos = |f: fn(&char) -> bool| coluna.iter().all(f);
        if !coluna[0].is_alphanumeric() && coluna.iter().all(|c| *c == coluna[0]) {
            if "#Aa*[\\".contains(coluna[0]) {
                mascara.push('\\');
            }
            mascara.push(coluna[0]);
            continue;
        }
        variaveis += 1;
        mascara.push(if todos(char::is_ascii_digit) {
            '#'
        } else if todos(char::is_ascii_uppercase) {
            'A'
        } else if todos(char::is_ascii_lowercase) {
            'a'
        } else {
            '*'
        });
    }
    (variaveis >= 2).then_some(mascara)
}
