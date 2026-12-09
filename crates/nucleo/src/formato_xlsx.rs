//! Planilhas: leitura com `calamine` (.xlsx, .xlsm, .xlsb, .xls, .ods), regravação sempre
//! em .xlsx com `rust_xlsxwriter` (D12, D49). Datas são lidas pelo calendário (o
//! `calamine` resolve o sistema 1904) e gravadas no sistema 1900.
//!
//! Mantidos: todas as abas, valores, tipos das células (número, texto, data, booleano) e
//! formatos de número/data de cada célula. Fórmulas são gravadas como o valor calculado.
//! O resto do que se perde (cores, gráficos, formatação condicional…) é inventariado a
//! partir do próprio arquivo, para o aviso antes de tratar e para o relatório.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::Path;

use calamine::{Data, ExcelDateTime, Reader, Sheets, open_workbook_auto_from_rs};
use rust_xlsxwriter::{Format, Workbook, Worksheet};

use crate::tabela::{Aba, Celula, Mudanca};
use crate::{Erro, datas, numeros};

/// Serial do Excel (sistema 1900) de 01/01/1970.
const DIA_EXCEL_1970: f64 = 25_569.0;

/// De onde veio a planilha. Tudo que não é .xlsx é convertido para .xlsx ao regravar.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origem {
    Xlsx,
    Xlsm,
    Xlsb,
    Xls,
    Ods,
}

impl Origem {
    fn extensao(self) -> &'static str {
        match self {
            Origem::Xlsx => ".xlsx",
            Origem::Xlsm => ".xlsm",
            Origem::Xlsb => ".xlsb",
            Origem::Xls => ".xls",
            Origem::Ods => ".ods",
        }
    }
}

/// Serial (sistema 1900) de uma data ISO do .ods: `AAAA-MM-DD[THH:MM:SS[.fff]]`.
fn serial_iso(s: &str) -> Option<f64> {
    let dias = datas::ler(s.get(..10)?)?.dias as f64;
    let hora = match s.get(10..) {
        None | Some("") => 0.0,
        Some(resto) => {
            let t = resto.strip_prefix('T')?;
            let mut partes = t.split(':');
            let h: f64 = partes.next()?.parse().ok()?;
            let m: f64 = partes.next()?.parse().ok()?;
            let seg: f64 = partes.next().unwrap_or("0").parse().ok()?;
            (h * 3600.0 + m * 60.0 + seg) / 86_400.0
        }
    };
    Some(dias + DIA_EXCEL_1970 + hora)
}

/// Serial no sistema 1900 (com a fração do dia), qualquer que seja o sistema da origem.
fn serial_1900(dt: &ExcelDateTime) -> f64 {
    let (a, m, d, h, mi, s, ms) = dt.to_ymd_hms_milli();
    let dias = datas::dias_de(a.into(), m.into(), d.into()) as f64;
    let fracao =
        (f64::from(h) * 3600.0 + f64::from(mi) * 60.0 + f64::from(s) + f64::from(ms) / 1000.0)
            / 86_400.0;
    dias + DIA_EXCEL_1970 + fracao
}
const FORMATO_DATA_PADRAO: &str = "yyyy-mm-dd";
const FORMATO_DURACAO_PADRAO: &str = "[h]:mm:ss";

struct AbaXlsx {
    nome: String,
    inicio: (u32, u32),
    linhas: Vec<Vec<Data>>,
    formatos: HashMap<(u32, u32), String>,
}

pub(crate) struct Pasta {
    abas: Vec<AbaXlsx>,
}

fn invalido(caminho: &Path) -> Erro {
    Erro::FormatoInvalido {
        arquivo: caminho.to_path_buf(),
        formato: "XLSX",
    }
}

/// O valor da célula como texto para as técnicas; `None` = vazia (ou erro do Excel).
fn texto(d: &Data) -> Option<String> {
    match d {
        Data::Int(i) => Some(i.to_string()),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => Some((*f as i64).to_string()),
        Data::Float(f) => Some(f.to_string()),
        Data::String(s) if s.is_empty() => None,
        Data::String(s) => Some(s.clone()),
        Data::Bool(b) => Some(b.to_string()),
        Data::DateTime(dt) if dt.is_datetime() => {
            let (a, m, d, h, mi, s, _) = dt.to_ymd_hms_milli();
            let data = format!("{a:04}-{m:02}-{d:02}");
            Some(if (h, mi, s) == (0, 0, 0) {
                data
            } else {
                format!("{data} {h:02}:{mi:02}:{s:02}")
            })
        }
        Data::DateTime(dt) => Some(dt.as_f64().to_string()),
        Data::DateTimeIso(s) => Some(match s.strip_suffix("T00:00:00") {
            Some(data) => data.to_string(),
            None => s.replace('T', " "),
        }),
        Data::DurationIso(s) => Some(s.clone()),
        Data::Error(_) | Data::Empty => None,
    }
}

pub(crate) fn ler(
    bytes: &[u8],
    caminho: &Path,
    origem: Origem,
) -> Result<(Pasta, Vec<Aba>, Vec<String>), Erro> {
    let mut livro =
        open_workbook_auto_from_rs(Cursor::new(bytes.to_vec())).map_err(|_| invalido(caminho))?;
    let mut abas = Vec::new();
    let mut vistas = Vec::new();
    let mut formulas = 0;
    for nome in livro.sheet_names() {
        let intervalo = livro
            .worksheet_range(&nome)
            .map_err(|_| invalido(caminho))?;
        formulas += livro
            .worksheet_formula(&nome)
            .map(|r| r.used_cells().filter(|(_, _, f)| !f.is_empty()).count())
            .unwrap_or(0);
        // Formatos de número por célula: só o leitor de .xlsx/.xlsm os expõe.
        let estilos = match &mut livro {
            Sheets::Xlsx(x) => x.worksheet_style(&nome).ok(),
            _ => None,
        };
        let inicio = intervalo.start().unwrap_or((0, 0));
        let linhas: Vec<Vec<Data>> = intervalo.rows().map(<[Data]>::to_vec).collect();
        let mut formatos = HashMap::new();
        if let Some(estilos) = &estilos {
            for (r, linha) in linhas.iter().enumerate() {
                for c in 0..linha.len() {
                    let pos = (inicio.0 + r as u32, inicio.1 + c as u32);
                    if let Some(f) = estilos.get(pos).and_then(|s| s.number_format.as_ref())
                        && !f.format_code.eq_ignore_ascii_case("general")
                    {
                        formatos.insert(pos, f.format_code.clone());
                    }
                }
            }
        }

        let cabecalho: Vec<String> = linhas
            .first()
            .map(|l| l.iter().map(|d| texto(d).unwrap_or_default()).collect())
            .unwrap_or_default();
        let colunas = (0..cabecalho.len())
            .map(|c| {
                linhas
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(r, l)| Celula {
                        linha: r,
                        valor: l.get(c).and_then(texto),
                    })
                    .collect()
            })
            .collect();
        vistas.push(Aba {
            nome: Some(nome.clone()),
            tipos: vec![None; cabecalho.len()],
            suportadas: vec![true; cabecalho.len()],
            cabecalho,
            colunas,
            registros: linhas.len().saturating_sub(1),
        });
        abas.push(AbaXlsx {
            nome,
            inicio,
            linhas,
            formatos,
        });
    }
    let perdas = inventario(bytes, formulas, origem);
    Ok((Pasta { abas }, vistas, perdas))
}

pub(crate) fn gravar(p: &Pasta, mudancas: &[Mudanca], caminho: &Path) -> Result<Vec<u8>, Erro> {
    let falha = |_| invalido(caminho);
    let mut livro = Workbook::new();
    let mut cache: HashMap<String, Format> = HashMap::new();
    for (ai, aba) in p.abas.iter().enumerate() {
        let trocas: HashMap<(usize, usize), &Option<String>> = mudancas
            .iter()
            .filter(|m| m.aba == ai)
            .map(|m| ((m.linha, m.coluna), &m.valor))
            .collect();
        let folha = livro.add_worksheet();
        folha.set_name(&aba.nome).map_err(falha)?;
        for (r, linha) in aba.linhas.iter().enumerate() {
            for (c, original) in linha.iter().enumerate() {
                let (lr, lc) = (aba.inicio.0 + r as u32, aba.inicio.1 + c as u32);
                let formato = aba.formatos.get(&(lr, lc)).map(|codigo| {
                    cache
                        .entry(codigo.clone())
                        .or_insert_with(|| Format::new().set_num_format(codigo))
                        .clone()
                });
                let col = u16::try_from(lc).map_err(|_| invalido(caminho))?;
                match trocas.get(&(r, c)) {
                    Some(novo) => escrever_novo(folha, lr, col, original, novo, formato.as_ref()),
                    None => escrever_original(folha, lr, col, original, formato.as_ref()),
                }
                .map_err(falha)?;
            }
        }
    }
    livro.save_to_buffer().map_err(falha)
}

fn numero(
    folha: &mut Worksheet,
    r: u32,
    c: u16,
    v: f64,
    formato: Option<&Format>,
) -> Result<(), rust_xlsxwriter::XlsxError> {
    match formato {
        Some(f) => folha.write_number_with_format(r, c, v, f).map(|_| ()),
        None => folha.write_number(r, c, v).map(|_| ()),
    }
}

fn data(
    folha: &mut Worksheet,
    r: u32,
    c: u16,
    serial: f64,
    formato: Option<&Format>,
) -> Result<(), rust_xlsxwriter::XlsxError> {
    let padrao = Format::new().set_num_format(FORMATO_DATA_PADRAO);
    numero(folha, r, c, serial, Some(formato.unwrap_or(&padrao)))
}

fn escrever_original(
    folha: &mut Worksheet,
    r: u32,
    c: u16,
    d: &Data,
    formato: Option<&Format>,
) -> Result<(), rust_xlsxwriter::XlsxError> {
    match d {
        Data::Int(i) => numero(folha, r, c, *i as f64, formato),
        Data::Float(f) => numero(folha, r, c, *f, formato),
        Data::String(s) => folha.write_string(r, c, s).map(|_| ()),
        Data::Bool(b) => folha.write_boolean(r, c, *b).map(|_| ()),
        Data::DateTime(dt) if dt.is_datetime() => data(folha, r, c, serial_1900(dt), formato),
        Data::DateTime(dt) => {
            // Duração: mantém a natureza de tempo com um formato de duração.
            let padrao = Format::new().set_num_format(FORMATO_DURACAO_PADRAO);
            numero(folha, r, c, dt.as_f64(), Some(formato.unwrap_or(&padrao)))
        }
        Data::DateTimeIso(s) => match serial_iso(s) {
            Some(serial) => data(folha, r, c, serial, formato),
            None => folha.write_string(r, c, s).map(|_| ()),
        },
        Data::DurationIso(s) => folha.write_string(r, c, s).map(|_| ()),
        Data::Error(e) => folha.write_string(r, c, e.to_string()).map(|_| ()),
        Data::Empty => Ok(()),
    }
}

/// Grava um valor tratado mantendo o tipo da célula original sempre que possível:
/// número continua número, data continua data, texto continua texto (zeros à esquerda).
fn escrever_novo(
    folha: &mut Worksheet,
    r: u32,
    c: u16,
    original: &Data,
    novo: &Option<String>,
    formato: Option<&Format>,
) -> Result<(), rust_xlsxwriter::XlsxError> {
    let Some(v) = novo else {
        return Ok(());
    };
    match original {
        Data::Int(_) | Data::Float(_) => match numeros::ler(v) {
            Some(n) => numero(folha, r, c, n.valor, formato),
            None => folha.write_string(r, c, v).map(|_| ()),
        },
        Data::DateTime(_) | Data::DateTimeIso(_) if !matches!(original, Data::DateTime(dt) if !dt.is_datetime()) => {
            match datas::ler(v) {
                Some(d) => data(folha, r, c, d.dias as f64 + DIA_EXCEL_1970, formato),
                None => folha.write_string(r, c, v).map(|_| ()),
            }
        }
        Data::DateTime(dt) if dt.is_datetime() => match datas::ler(v) {
            Some(d) => data(folha, r, c, d.dias as f64 + DIA_EXCEL_1970, formato),
            None => folha.write_string(r, c, v).map(|_| ()),
        },
        _ => folha.write_string(r, c, v).map(|_| ()),
    }
}

/// O que se perde ao regravar este arquivo (D12), detectado no próprio pacote XLSX.
fn inventario(bytes: &[u8], formulas: usize, origem: Origem) -> Vec<String> {
    let mut perdas = Vec::new();
    if origem != Origem::Xlsx {
        perdas.push(format!(
            "o formato muda de {} para .xlsx (não há como gravar {})",
            origem.extensao(),
            origem.extensao()
        ));
    }
    if matches!(origem, Origem::Xls | Origem::Xlsb | Origem::Ods) {
        // Formatos sem inventário detalhado: lista do que pode se perder.
        if formulas > 0 {
            perdas.push(format!(
                "fórmulas ({formulas}), gravadas como o valor calculado"
            ));
        }
        perdas.extend(
            [
                "formatos de número (datas mantidas, com formato padrão)",
                "cores, fontes e bordas",
                "gráficos, imagens e comentários, se houver",
                "formatação condicional, validação de dados e células mescladas, se houver",
                "larguras de coluna, alturas de linha e painéis congelados",
            ]
            .map(String::from),
        );
        return perdas;
    }
    let Ok(mut pacote) = zip::ZipArchive::new(Cursor::new(bytes)) else {
        return perdas;
    };
    let nomes: Vec<String> = pacote
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.into_owned()))
        .collect();
    let tem = |prefixo: &str| nomes.iter().any(|n| n.starts_with(prefixo));
    let mut ler = |nome: &str| {
        let mut s = String::new();
        if let Ok(mut f) = pacote.by_name(nome) {
            let _ = f.read_to_string(&mut s);
        }
        s
    };
    let planilhas: String = nomes
        .iter()
        .filter(|n| n.starts_with("xl/worksheets/sheet"))
        .map(|n| ler(n))
        .collect();
    let estilos = ler("xl/styles.xml");
    let livro = ler("xl/workbook.xml");
    let contagem = |xml: &str, tag: &str| -> usize {
        xml.find(&format!("<{tag} count=\""))
            .and_then(|i| {
                let resto = &xml[i + tag.len() + 9..];
                resto[..resto.find('"')?].parse().ok()
            })
            .unwrap_or(0)
    };

    if formulas > 0 {
        perdas.push(format!(
            "fórmulas ({formulas}), gravadas como o valor calculado"
        ));
    }
    if contagem(&estilos, "fills") > 2
        || contagem(&estilos, "fonts") > 1
        || contagem(&estilos, "borders") > 1
    {
        perdas.push("cores, fontes e bordas".to_string());
    }
    for (prefixo, perda) in [
        ("xl/charts/", "gráficos"),
        ("xl/media/", "imagens"),
        ("xl/comments", "comentários"),
        ("xl/threadedComments", "comentários"),
        (
            "xl/tables/",
            "tabelas do Excel (filtros e estilos de tabela)",
        ),
        ("xl/pivotTables/", "tabelas dinâmicas"),
    ] {
        if tem(prefixo) && !perdas.iter().any(|p| p == perda) {
            perdas.push(perda.to_string());
        }
    }
    for (marca, perda) in [
        ("<conditionalFormatting", "formatação condicional"),
        ("<dataValidations", "validação de dados"),
        ("<mergeCells", "células mescladas"),
        ("<hyperlinks", "hiperlinks"),
    ] {
        if planilhas.contains(marca) {
            perdas.push(perda.to_string());
        }
    }
    if tem("xl/vbaProject.bin") {
        perdas.push("macros (VBA)".to_string());
    }
    if livro.contains("<definedName") {
        perdas.push("nomes definidos".to_string());
    }
    perdas.push("larguras de coluna, alturas de linha e painéis congelados".to_string());
    perdas
}
