//! Parquet (via Arrow): os valores são lidos como texto para as técnicas e voltam ao tipo
//! nativo de cada coluna ao regravar. Colunas não tratadas são regravadas sem conversão.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use arrow_array::{Array, ArrayRef, RecordBatch, StringArray};
use arrow_cast::{CastOptions, cast, cast_with_options};
use arrow_schema::{DataType, SchemaRef};
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

use crate::tabela::{Aba, Celula, Mudanca};
use crate::{Erro, Tipo};

pub(crate) struct Tabela {
    lotes: Vec<RecordBatch>,
    esquema: SchemaRef,
    compressao: Compression,
}

fn invalido(caminho: &Path) -> Erro {
    Erro::FormatoInvalido {
        arquivo: caminho.to_path_buf(),
        formato: "Parquet",
    }
}

fn tipo_nativo(t: &DataType) -> Option<Tipo> {
    match t {
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32
        | DataType::UInt64 => Some(Tipo::Inteiro),
        DataType::Float16
        | DataType::Float32
        | DataType::Float64
        | DataType::Decimal32(..)
        | DataType::Decimal64(..)
        | DataType::Decimal128(..)
        | DataType::Decimal256(..) => Some(Tipo::Decimal),
        DataType::Date32 | DataType::Date64 => Some(Tipo::Data),
        _ => None,
    }
}

/// Só tipos escalares podem ser tratados; compostos (listas, estruturas, binários…)
/// atravessam o arquivo sem alteração.
fn suportado(t: &DataType) -> bool {
    tipo_nativo(t).is_some()
        || matches!(
            t,
            DataType::Utf8
                | DataType::LargeUtf8
                | DataType::Utf8View
                | DataType::Boolean
                | DataType::Timestamp(..)
                | DataType::Time32(_)
                | DataType::Time64(_)
        )
}

pub(crate) fn ler(bytes: &[u8], caminho: &Path) -> Result<(Tabela, Aba), Erro> {
    let construtor = ParquetRecordBatchReaderBuilder::try_new(bytes::Bytes::copy_from_slice(bytes))
        .map_err(|_| invalido(caminho))?;
    let compressao = construtor
        .metadata()
        .row_groups()
        .first()
        .and_then(|g| g.columns().first())
        .map(|c| c.compression())
        .unwrap_or(Compression::SNAPPY);
    let esquema = construtor.schema().clone();
    let lotes: Vec<RecordBatch> = construtor
        .build()
        .map_err(|_| invalido(caminho))?
        .collect::<Result<_, _>>()
        .map_err(|_| invalido(caminho))?;

    let n = esquema.fields().len();
    let mut colunas: Vec<Vec<Celula>> = (0..n).map(|_| Vec::new()).collect();
    let mut suportadas: Vec<bool> = esquema
        .fields()
        .iter()
        .map(|f| suportado(f.data_type()))
        .collect();
    let mut deslocamento = 0;
    for lote in &lotes {
        for (ci, coluna) in lote.columns().iter().enumerate() {
            if !suportadas[ci] {
                continue;
            }
            match cast(coluna, &DataType::Utf8) {
                Ok(texto) => {
                    let texto = texto.as_any().downcast_ref::<StringArray>().unwrap();
                    colunas[ci].extend((0..texto.len()).map(|i| Celula {
                        linha: deslocamento + i,
                        valor: texto.is_valid(i).then(|| texto.value(i).to_string()),
                    }));
                }
                _ => {
                    suportadas[ci] = false;
                    colunas[ci].clear();
                }
            }
        }
        deslocamento += lote.num_rows();
    }
    let aba = Aba {
        nome: None,
        cabecalho: esquema.fields().iter().map(|f| f.name().clone()).collect(),
        tipos: esquema
            .fields()
            .iter()
            .map(|f| tipo_nativo(f.data_type()))
            .collect(),
        suportadas,
        colunas,
        registros: deslocamento,
    };
    Ok((
        Tabela {
            lotes,
            esquema,
            compressao,
        },
        aba,
    ))
}

pub(crate) fn gravar(
    t: &Tabela,
    mudancas: &[Mudanca],
    nome: &dyn Fn(&Mudanca) -> String,
    caminho: &Path,
) -> Result<Vec<u8>, Erro> {
    let mut por_coluna: HashMap<usize, HashMap<usize, &Mudanca>> = HashMap::new();
    for m in mudancas {
        por_coluna.entry(m.coluna).or_default().insert(m.linha, m);
    }
    let estrito = CastOptions {
        safe: false,
        ..CastOptions::default()
    };
    let mut saida = Vec::new();
    let propriedades = WriterProperties::builder()
        .set_compression(t.compressao)
        .build();
    let mut escritor = ArrowWriter::try_new(&mut saida, t.esquema.clone(), Some(propriedades))
        .map_err(|_| invalido(caminho))?;
    let mut deslocamento = 0;
    for lote in &t.lotes {
        let mut colunas: Vec<ArrayRef> = lote.columns().to_vec();
        for (&ci, trocas) in &por_coluna {
            let original = &lote.columns()[ci];
            let texto = cast(original, &DataType::Utf8).map_err(|_| invalido(caminho))?;
            let texto = texto.as_any().downcast_ref::<StringArray>().unwrap();
            let novo: StringArray = (0..texto.len())
                .map(|i| match trocas.get(&(deslocamento + i)) {
                    Some(m) => m.valor.clone(),
                    None => texto.is_valid(i).then(|| texto.value(i).to_string()),
                })
                .collect();
            let tipado =
                cast_with_options(&novo, original.data_type(), &estrito).map_err(|_| {
                    let m = trocas.values().next().unwrap();
                    Erro::ValorForaDoTipo {
                        coluna: nome(m),
                        arquivo: caminho.to_path_buf(),
                    }
                })?;
            colunas[ci] = Arc::clone(&tipado);
        }
        let novo_lote =
            RecordBatch::try_new(t.esquema.clone(), colunas).map_err(|_| invalido(caminho))?;
        escritor.write(&novo_lote).map_err(|_| invalido(caminho))?;
        deslocamento += lote.num_rows();
    }
    escritor.close().map_err(|_| invalido(caminho))?;
    Ok(saida)
}
