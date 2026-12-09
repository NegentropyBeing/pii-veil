//! Datas como aparecem no arquivo (`AAAA-MM-DD` ou `DD/MM/AAAA`), em dias desde
//! 1970-01-01 para as contas, e de volta no mesmo formato (D3).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Formato {
    Iso,
    Br,
}

#[derive(Debug, Clone)]
pub(crate) struct Data {
    pub dias: i64,
    formato: Formato,
    antes: String,
    depois: String,
}

/// Lê uma data de calendário válida; `31/02/2020` (vício) não é lida.
pub(crate) fn ler(texto: &str) -> Option<Data> {
    let inicio = texto.len() - texto.trim_start().len();
    let fim = texto.trim_end().len();
    let v = texto.get(inicio..fim)?;
    let b = v.as_bytes();
    if b.len() != 10
        || !b
            .iter()
            .all(|c| c.is_ascii_digit() || *c == b'-' || *c == b'/')
    {
        return None;
    }
    let num = |r: std::ops::Range<usize>| v.get(r)?.parse::<i64>().ok();
    let (formato, a, m, d) = if b[4] == b'-' && b[7] == b'-' {
        (Formato::Iso, num(0..4)?, num(5..7)?, num(8..10)?)
    } else if b[2] == b'/' && b[5] == b'/' {
        (Formato::Br, num(6..10)?, num(3..5)?, num(0..2)?)
    } else {
        return None;
    };
    if !(1..=12).contains(&m) || d < 1 || d > dias_no_mes(a, m) {
        return None;
    }
    Some(Data {
        dias: dias_desde_civil(a, m, d),
        formato,
        antes: texto[..inicio].to_string(),
        depois: texto[fim..].to_string(),
    })
}

impl Data {
    pub(crate) fn escrever(&self, dias: i64) -> String {
        let (a, m, d) = civil_desde_dias(dias);
        let nucleo = match self.formato {
            Formato::Iso => format!("{a:04}-{m:02}-{d:02}"),
            Formato::Br => format!("{d:02}/{m:02}/{a:04}"),
        };
        format!("{}{nucleo}{}", self.antes, self.depois)
    }
}

/// Dias desde 1970-01-01 de uma data do calendário.
pub(crate) fn dias_de(a: i64, m: i64, d: i64) -> i64 {
    dias_desde_civil(a, m, d)
}

/// Primeiro dia do mês (`ano = false`) ou do ano (`ano = true`).
pub(crate) fn truncar(dias: i64, ano: bool) -> i64 {
    let (a, m, _) = civil_desde_dias(dias);
    dias_desde_civil(a, if ano { 1 } else { m }, 1)
}

fn bissexto(a: i64) -> bool {
    (a % 4 == 0 && a % 100 != 0) || a % 400 == 0
}

fn dias_no_mes(a: i64, m: i64) -> i64 {
    match m {
        2 if bissexto(a) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

// Algoritmos de H. Hinnant ("chrono-compatible low-level date algorithms").
fn dias_desde_civil(a: i64, m: i64, d: i64) -> i64 {
    let a = if m <= 2 { a - 1 } else { a };
    let era = a.div_euclid(400);
    let ano_da_era = a - era * 400;
    let mp = (m + 9) % 12;
    let dia_do_ano = (153 * mp + 2) / 5 + d - 1;
    let dia_da_era = ano_da_era * 365 + ano_da_era / 4 - ano_da_era / 100 + dia_do_ano;
    era * 146_097 + dia_da_era - 719_468
}

fn civil_desde_dias(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let dia_da_era = z - era * 146_097;
    let ano_da_era =
        (dia_da_era - dia_da_era / 1460 + dia_da_era / 36_524 - dia_da_era / 146_096) / 365;
    let dia_do_ano = dia_da_era - (365 * ano_da_era + ano_da_era / 4 - ano_da_era / 100);
    let mp = (5 * dia_do_ano + 2) / 153;
    let d = dia_do_ano - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let a = ano_da_era + era * 400 + if m <= 2 { 1 } else { 0 };
    (a, m, d)
}
