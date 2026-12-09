use serde::{Deserialize, Serialize};

use crate::{Idioma, textos};

/// Tipo lógico de uma coluna.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    Texto,
    Inteiro,
    Decimal,
    Data,
}

impl Tipo {
    /// O identificador fixo do tipo na receita (`tipo = "texto"`), também usado como
    /// chave dos textos de cada idioma.
    pub fn identificador(self) -> &'static str {
        match self {
            Tipo::Texto => "texto",
            Tipo::Inteiro => "inteiro",
            Tipo::Decimal => "decimal",
            Tipo::Data => "data",
        }
    }

    /// O nome do tipo no idioma, como no relatório.
    pub fn nome_em(self, idioma: Idioma) -> &'static str {
        textos::texto(idioma, &format!("tipo_{}", self.identificador()))
    }

    /// O nome do tipo em português (mensagens de erro).
    pub fn nome(self) -> &'static str {
        self.nome_em(Idioma::Pt)
    }
}

/// Classifica um único valor.
///
/// Identificadores com zero à esquerda (`"0123"`) são texto: tratá-los como número
/// destruiria o vício (D3).
pub(crate) fn classificar(valor: &str) -> Tipo {
    let v = valor.trim();
    if v.is_empty() {
        return Tipo::Texto;
    }
    if eh_data(v) {
        return Tipo::Data;
    }
    let sem_sinal = v.strip_prefix(['+', '-']).unwrap_or(v);
    let so_digitos = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if so_digitos(sem_sinal) {
        let zero_a_esquerda = sem_sinal.len() > 1 && sem_sinal.starts_with('0');
        return if zero_a_esquerda || sem_sinal.len() > 18 {
            Tipo::Texto
        } else {
            Tipo::Inteiro
        };
    }
    if let Some((inteira, fracao)) = sem_sinal.split_once(['.', ','])
        && so_digitos(inteira)
        && so_digitos(fracao)
    {
        return Tipo::Decimal;
    }
    Tipo::Texto
}

/// `AAAA-MM-DD` ou `DD/MM/AAAA`.
fn eh_data(v: &str) -> bool {
    let b = v.as_bytes();
    let d = |i: usize| b[i].is_ascii_digit();
    match b.len() {
        10 if b[4] == b'-' && b[7] == b'-' => (0..4).chain(5..7).chain(8..10).all(d),
        10 if b[2] == b'/' && b[5] == b'/' => (0..2).chain(3..5).chain(6..10).all(d),
        _ => false,
    }
}

/// Infere o tipo de uma coluna a partir dos valores não nulos.
pub(crate) fn inferir<'a>(valores: impl IntoIterator<Item = &'a str>) -> Tipo {
    let mut resultado: Option<Tipo> = None;
    for v in valores {
        let c = classificar(v);
        resultado = Some(match (resultado, c) {
            (None, c) => c,
            (Some(a), b) if a == b => a,
            (Some(Tipo::Inteiro), Tipo::Decimal) | (Some(Tipo::Decimal), Tipo::Inteiro) => {
                Tipo::Decimal
            }
            _ => return Tipo::Texto,
        });
    }
    resultado.unwrap_or(Tipo::Texto)
}

/// O valor pode ocupar uma coluna do tipo dado?
pub(crate) fn compativel(valor: &str, tipo: Tipo) -> bool {
    match (classificar(valor), tipo) {
        (_, Tipo::Texto) => true,
        (Tipo::Inteiro, Tipo::Inteiro | Tipo::Decimal) => true,
        (a, b) => a == b,
    }
}
