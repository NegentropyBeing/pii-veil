//! Números como aparecem no arquivo: o valor e a forma de escrevê-lo.
//!
//! Ao gravar um número alterado, a forma original é mantida (D3): separador decimal
//! (`,` ou `.`), quantidade de casas, sinal `+` explícito e espaços em volta.

use crate::tipos::Tipo;

#[derive(Debug, Clone)]
pub(crate) struct Numero {
    pub valor: f64,
    casas: usize,
    virgula: bool,
    mais: bool,
    antes: String,
    depois: String,
}

/// Lê `[espaços][+|-]dígitos[(,|.)dígitos][espaços]`.
pub(crate) fn ler(texto: &str) -> Option<Numero> {
    let inicio = texto.len() - texto.trim_start().len();
    let fim = texto.trim_end().len();
    if inicio >= fim {
        return None;
    }
    let nucleo = &texto[inicio..fim];
    let (mais, sem_sinal) = match nucleo.as_bytes()[0] {
        b'+' => (true, &nucleo[1..]),
        b'-' => (false, nucleo),
        _ => (false, nucleo),
    };
    let corpo = sem_sinal.strip_prefix('-').unwrap_or(sem_sinal);
    let digitos = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (casas, virgula) = match corpo.split_once([',', '.']) {
        Some((inteira, fracao)) if digitos(inteira) && digitos(fracao) => {
            (fracao.len(), corpo.contains(','))
        }
        None if digitos(corpo) => (0, false),
        _ => return None,
    };
    let valor: f64 = sem_sinal.replace(',', ".").parse().ok()?;
    Some(Numero {
        valor,
        casas,
        virgula,
        mais,
        antes: texto[..inicio].to_string(),
        depois: texto[fim..].to_string(),
    })
}

impl Numero {
    /// Escreve `valor` na mesma forma do número original. Colunas inteiras ficam sem casas.
    pub(crate) fn escrever(&self, valor: f64, tipo: Tipo) -> String {
        let casas = if tipo == Tipo::Inteiro { 0 } else { self.casas };
        let mut texto = format!("{valor:.casas$}");
        if texto.starts_with('-') && texto[1..].bytes().all(|b| b == b'0' || b == b'.') {
            texto.remove(0); // sem "-0"
        }
        if self.virgula {
            texto = texto.replace('.', ",");
        }
        if self.mais && !texto.starts_with('-') {
            texto.insert(0, '+');
        }
        format!("{}{texto}{}", self.antes, self.depois)
    }
}
