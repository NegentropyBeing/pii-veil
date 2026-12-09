/// Redação de texto (D8): cada letra e dígito vira o símbolo; pontuação, espaços e
/// demais caracteres ficam na mesma posição, e o comprimento (em caracteres) se mantém.
pub(crate) fn redigir_texto(valor: &str, simbolo: char) -> String {
    valor
        .chars()
        .map(|c| if c.is_alphanumeric() { simbolo } else { c })
        .collect()
}
