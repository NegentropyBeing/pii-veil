//! Camada comum de arquivos (D12, D38): um arquivo tem abas, uma aba tem colunas, e uma
//! coluna tem células com o valor em texto. As técnicas trabalham só com essa visão; cada
//! formato sabe ler e regravar a si mesmo.
//!
//! - CSV/TSV: leitor que preserva bytes (D38, D40).
//! - Parquet: tipos nativos preservados (via Arrow).
//! - XLSX: todas as abas; valores, tipos e formatos de número/data preservados; o que se
//!   perde ao regravar é inventariado (D12).
//!
//! Um arquivo sem nenhuma mudança é copiado byte a byte, em qualquer formato.

use std::path::Path;

use crate::csv_bruto::{Documento, SEM_DELIMITADOR, Troca};
use crate::formato_xlsx::Origem;
use crate::{Erro, Perda, Tipo, formato_parquet, formato_xlsx};

pub(crate) struct Celula {
    /// Identifica a linha para a regravação (no CSV, o índice do registro).
    pub linha: usize,
    pub valor: Option<String>,
}

pub(crate) struct Aba {
    /// Nome da aba (XLSX); `None` nos formatos de tabela única.
    pub nome: Option<String>,
    pub cabecalho: Vec<String>,
    pub colunas: Vec<Vec<Celula>>,
    /// Tipo nativo da coluna, quando o formato tem (Parquet); senão, inferido.
    pub tipos: Vec<Option<Tipo>>,
    /// A coluna pode ser tratada (tipos compostos do Parquet não podem).
    pub suportadas: Vec<bool>,
    pub registros: usize,
}

pub(crate) struct Mudanca {
    pub aba: usize,
    pub coluna: usize,
    pub linha: usize,
    pub valor: Option<String>,
}

enum Formato {
    Csv(Documento),
    Parquet(formato_parquet::Tabela),
    Xlsx(formato_xlsx::Pasta),
}

pub(crate) struct Arquivo {
    pub abas: Vec<Aba>,
    pub codificacao: &'static str,
    /// Delimitador do CSV/TSV (`None` também num texto de uma coluna só).
    pub delimitador: Option<u8>,
    /// XLSX: o que se perde se o arquivo for regravado (D12).
    pub perdas: Vec<Perda>,
    /// Planilhas que não são .xlsx são gravadas como .xlsx (D49).
    pub extensao_saida: Option<&'static str>,
    original: Vec<u8>,
    formato: Formato,
}

impl Arquivo {
    /// Lê o arquivo identificando o formato pelo **conteúdo**, não pela extensão: muitos
    /// sistemas exportam CSV/TSV com extensão .xls, e esses continuam texto (D49).
    pub(crate) fn ler(caminho: &Path) -> Result<Arquivo, Erro> {
        let bytes = std::fs::read(caminho).map_err(|e| Erro::io(caminho, e))?;
        match detectar(&bytes, caminho)? {
            Deteccao::Parquet => {
                let (tabela, aba) = formato_parquet::ler(&bytes, caminho)?;
                Ok(Arquivo {
                    abas: vec![aba],
                    codificacao: "Parquet",
                    delimitador: None,
                    perdas: Vec::new(),
                    extensao_saida: None,
                    original: bytes,
                    formato: Formato::Parquet(tabela),
                })
            }
            Deteccao::Planilha(origem) => {
                let (pasta, abas, perdas) = formato_xlsx::ler(&bytes, caminho, origem)?;
                let convertida = origem != Origem::Xlsx;
                Ok(Arquivo {
                    abas,
                    codificacao: if convertida {
                        "planilha (convertida para XLSX)"
                    } else {
                        "XLSX"
                    },
                    delimitador: None,
                    perdas,
                    extensao_saida: convertida.then_some("xlsx"),
                    original: bytes,
                    formato: Formato::Xlsx(pasta),
                })
            }
            Deteccao::Texto => {
                let doc = Documento::ler(bytes.clone());
                Ok(Arquivo {
                    abas: vec![aba_csv(&doc)],
                    codificacao: doc.codificacao.nome(),
                    delimitador: (doc.delimitador != SEM_DELIMITADOR).then_some(doc.delimitador),
                    perdas: Vec::new(),
                    extensao_saida: None,
                    original: bytes,
                    formato: Formato::Csv(doc),
                })
            }
        }
    }

    pub(crate) fn registros(&self) -> usize {
        self.abas.iter().map(|a| a.registros).sum()
    }

    /// Os valores de uma coluna, um por registro de dados, alinhados às linhas do
    /// arquivo: num CSV com linhas irregulares, o registro sem a coluna vira `None`.
    pub(crate) fn valores_por_registro(&self, aba: usize, coluna: usize) -> Vec<Option<String>> {
        let aba = &self.abas[aba];
        // CSV e XLSX numeram a partir do cabeçalho (linha 0); Parquet, a partir dos dados.
        let primeira = match self.formato {
            Formato::Parquet(_) => 0,
            Formato::Csv(_) | Formato::Xlsx(_) => 1,
        };
        let mut valores = vec![None; aba.registros];
        for celula in &aba.colunas[coluna] {
            if let Some(v) = celula
                .linha
                .checked_sub(primeira)
                .and_then(|i| valores.get_mut(i))
            {
                v.clone_from(&celula.valor);
            }
        }
        valores
    }

    /// O arquivo de saída: cópia exata quando não há mudanças; senão, regravado.
    pub(crate) fn gravar(&self, mudancas: &[Mudanca], caminho: &Path) -> Result<Vec<u8>, Erro> {
        // Sem mudanças, cópia exata — exceto planilhas convertidas, que precisam virar .xlsx.
        if mudancas.is_empty() && self.extensao_saida.is_none() {
            return Ok(self.original.clone());
        }
        let nome = |m: &Mudanca| self.abas[m.aba].cabecalho[m.coluna].clone();
        match &self.formato {
            Formato::Csv(doc) => {
                let mut trocas = Vec::with_capacity(mudancas.len());
                for m in mudancas {
                    let campo = &doc.registros[m.linha][m.coluna];
                    let bytes = doc.codificar(m.valor.as_deref(), campo).ok_or_else(|| {
                        Erro::NaoRepresentavel {
                            coluna: nome(m),
                            arquivo: caminho.to_path_buf(),
                            codificacao: doc.codificacao.nome(),
                        }
                    })?;
                    trocas.push(Troca {
                        registro: m.linha,
                        campo: m.coluna,
                        bytes,
                    });
                }
                Ok(doc.reescrever(trocas))
            }
            Formato::Parquet(t) => formato_parquet::gravar(t, mudancas, &nome, caminho),
            Formato::Xlsx(p) => formato_xlsx::gravar(p, mudancas, caminho),
        }
    }
}

fn aba_csv(doc: &Documento) -> Aba {
    let cabecalho: Vec<String> = doc
        .registros
        .first()
        .map(|r| r.iter().map(|c| doc.valor(c).unwrap_or_default()).collect())
        .unwrap_or_default();
    // Linhas irregulares (sem a coluna) ficam de fora da coluna — e intactas.
    let colunas = (0..cabecalho.len())
        .map(|ci| {
            doc.registros
                .iter()
                .enumerate()
                .skip(1)
                .filter_map(|(ri, r)| {
                    r.get(ci).map(|c| Celula {
                        linha: ri,
                        valor: doc.valor(c),
                    })
                })
                .collect()
        })
        .collect();
    Aba {
        nome: None,
        tipos: vec![None; cabecalho.len()],
        suportadas: vec![true; cabecalho.len()],
        cabecalho,
        colunas,
        registros: doc.registros.len().saturating_sub(1),
    }
}

enum Deteccao {
    Texto,
    Parquet,
    Planilha(Origem),
}

/// Identifica o formato pela assinatura dos bytes.
fn detectar(bytes: &[u8], caminho: &Path) -> Result<Deteccao, Erro> {
    const CFB: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    if bytes.starts_with(b"PAR1") {
        return Ok(Deteccao::Parquet);
    }
    if bytes.starts_with(&CFB) {
        return Ok(Deteccao::Planilha(Origem::Xls));
    }
    if bytes.starts_with(b"PK\x03\x04") {
        let pacote = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| {
            Erro::FormatoInvalido {
                arquivo: caminho.to_path_buf(),
                formato: "ZIP",
            }
        })?;
        let tem = |n: &str| pacote.file_names().any(|f| f.is_ok_and(|f| f == n));
        return if tem("xl/workbook.xml") {
            Ok(Deteccao::Planilha(if tem("xl/vbaProject.bin") {
                Origem::Xlsm
            } else {
                Origem::Xlsx
            }))
        } else if tem("xl/workbook.bin") {
            Ok(Deteccao::Planilha(Origem::Xlsb))
        } else if tem("content.xml") {
            Ok(Deteccao::Planilha(Origem::Ods))
        } else {
            Err(Erro::FormatoNaoSuportado(caminho.to_path_buf()))
        };
    }
    let inicio: String = String::from_utf8_lossy(&bytes[..bytes.len().min(512)])
        .trim_start_matches('\u{feff}')
        .trim_start()
        .chars()
        .take(64)
        .collect::<String>()
        .to_lowercase();
    if ["<!doctype html", "<html", "<table", "<?xml"]
        .iter()
        .any(|m| inicio.starts_with(m))
    {
        return Err(Erro::FormatoHtml(caminho.to_path_buf()));
    }
    Ok(Deteccao::Texto)
}
