//! Documentos brasileiros: dígitos verificadores de CPF e CNPJ.
//!
//! Usado na detecção de colunas suspeitas (D23) e na substituição, para garantir que
//! nenhum documento gerado seja válido (D15).
//!
//! O CNPJ pode ser alfanumérico (letras maiúsculas nas 12 primeiras posições, regra da
//! Receita Federal a partir de 2026): cada caractere vale o seu código ASCII menos 48.

fn digitos(valor: &str) -> Vec<u32> {
    valor.chars().filter_map(|c| c.to_digit(10)).collect()
}

fn todos_iguais(d: &[u32]) -> bool {
    d.windows(2).all(|w| w[0] == w[1])
}

/// Dígitos verificadores corretos para os 9 primeiros dígitos de um CPF.
pub(crate) fn dv_cpf(base: &[u32]) -> (u32, u32) {
    let dv = |d: &[u32]| {
        let n = d.len() as u32;
        let soma: u32 = d
            .iter()
            .enumerate()
            .map(|(i, x)| x * (n + 1 - i as u32))
            .sum();
        (soma * 10 % 11) % 10
    };
    let d1 = dv(&base[..9]);
    let mut com_d1 = base[..9].to_vec();
    com_d1.push(d1);
    (d1, dv(&com_d1))
}

/// CPF com 11 dígitos e dígitos verificadores corretos (pontuação ignorada).
pub(crate) fn cpf_valido(valor: &str) -> bool {
    let d = digitos(valor);
    d.len() == 11 && !todos_iguais(&d) && dv_cpf(&d) == (d[9], d[10])
}

/// Valor de um caractere de CNPJ (dígito ou letra maiúscula): ASCII − 48.
pub(crate) fn valor_cnpj(c: char) -> Option<u32> {
    (c.is_ascii_digit() || c.is_ascii_uppercase()).then(|| c as u32 - 48)
}

/// Dígitos verificadores corretos para os 12 primeiros caracteres de um CNPJ.
pub(crate) fn dv_cnpj(base: &[u32]) -> (u32, u32) {
    let dv = |d: &[u32], pesos: &[u32]| {
        let resto = pesos.iter().zip(d).map(|(p, x)| p * x).sum::<u32>() % 11;
        if resto < 2 { 0 } else { 11 - resto }
    };
    let d1 = dv(&base[..12], &[5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]);
    let mut com_d1 = base[..12].to_vec();
    com_d1.push(d1);
    (d1, dv(&com_d1, &[6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]))
}

/// CNPJ (numérico ou alfanumérico) com dígitos verificadores corretos.
pub(crate) fn cnpj_valido(valor: &str) -> bool {
    let chars: Vec<char> = valor
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if chars.len() != 14 || !chars[12..].iter().all(char::is_ascii_digit) {
        return false;
    }
    let Some(v): Option<Vec<u32>> = chars.iter().map(|&c| valor_cnpj(c)).collect() else {
        return false;
    };
    !todos_iguais(&v) && dv_cnpj(&v) == (v[12], v[13])
}
