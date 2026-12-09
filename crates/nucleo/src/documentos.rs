//! Documentos brasileiros: validação de dígitos verificadores de CPF e CNPJ.
//!
//! Usado na detecção de colunas suspeitas (D23) e, na substituição, para garantir que
//! nenhum documento gerado seja válido (D15).

fn digitos(valor: &str) -> Vec<u32> {
    valor.chars().filter_map(|c| c.to_digit(10)).collect()
}

fn todos_iguais(d: &[u32]) -> bool {
    d.windows(2).all(|w| w[0] == w[1])
}

/// CPF com 11 dígitos e dígitos verificadores corretos (pontuação ignorada).
pub(crate) fn cpf_valido(valor: &str) -> bool {
    let d = digitos(valor);
    if d.len() != 11 || todos_iguais(&d) {
        return false;
    }
    let dv = |n: usize| {
        let soma: u32 = (0..n).map(|i| d[i] * (n as u32 + 1 - i as u32)).sum();
        (soma * 10 % 11) % 10
    };
    dv(9) == d[9] && dv(10) == d[10]
}

/// CNPJ com 14 dígitos e dígitos verificadores corretos (pontuação ignorada).
pub(crate) fn cnpj_valido(valor: &str) -> bool {
    let d = digitos(valor);
    if d.len() != 14 || todos_iguais(&d) {
        return false;
    }
    let dv = |pesos: &[u32]| {
        let resto = pesos.iter().zip(&d).map(|(p, x)| p * x).sum::<u32>() % 11;
        if resto < 2 { 0 } else { 11 - resto }
    };
    dv(&[5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]) == d[12]
        && dv(&[6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]) == d[13]
}
