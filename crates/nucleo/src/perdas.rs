//! O que se perde ao regravar uma planilha (D12, D48, D49), em português ou inglês.

use std::fmt;

use crate::Idioma;

/// Um item do inventário de perdas de uma planilha regravada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Perda {
    /// Planilha que não é .xlsx (ex.: `.xls`) é gravada como .xlsx (D49).
    MudaFormato {
        de: &'static str,
    },
    /// Fórmulas (quantidade), gravadas como o valor calculado.
    Formulas(usize),
    /// Formatos de número (planilhas antigas: as datas continuam datas).
    FormatosDeNumero,
    CoresFontesBordas,
    /// Planilhas antigas, sem inventário detalhado.
    GraficosImagensComentariosSeHouver,
    /// Planilhas antigas, sem inventário detalhado.
    FormatacaoValidacaoMescladasSeHouver,
    Graficos,
    Imagens,
    Comentarios,
    TabelasDoExcel,
    TabelasDinamicas,
    FormatacaoCondicional,
    ValidacaoDeDados,
    CelulasMescladas,
    Hiperlinks,
    Macros,
    NomesDefinidos,
    LargurasAlturasPaineis,
}

impl Perda {
    pub fn texto(self, idioma: Idioma) -> String {
        let e = |pt: &str, en: &str| idioma.escolher(pt, en).to_string();
        match self {
            Perda::MudaFormato { de } => idioma.escolher(
                format!("o formato muda de {de} para .xlsx (não há como gravar {de})"),
                format!("the format changes from {de} to .xlsx ({de} cannot be written)"),
            ),
            Perda::Formulas(n) => idioma.escolher(
                format!("fórmulas ({n}), gravadas como o valor calculado"),
                format!("formulas ({n}), saved as the computed value"),
            ),
            Perda::FormatosDeNumero => e(
                "formatos de número (datas mantidas, com formato padrão)",
                "number formats (dates kept, with the default format)",
            ),
            Perda::CoresFontesBordas => e("cores, fontes e bordas", "colours, fonts and borders"),
            Perda::GraficosImagensComentariosSeHouver => e(
                "gráficos, imagens e comentários, se houver",
                "charts, images and comments, if any",
            ),
            Perda::FormatacaoValidacaoMescladasSeHouver => e(
                "formatação condicional, validação de dados e células mescladas, se houver",
                "conditional formatting, data validation and merged cells, if any",
            ),
            Perda::Graficos => e("gráficos", "charts"),
            Perda::Imagens => e("imagens", "images"),
            Perda::Comentarios => e("comentários", "comments"),
            Perda::TabelasDoExcel => e(
                "tabelas do Excel (filtros e estilos de tabela)",
                "Excel tables (filters and table styles)",
            ),
            Perda::TabelasDinamicas => e("tabelas dinâmicas", "pivot tables"),
            Perda::FormatacaoCondicional => e("formatação condicional", "conditional formatting"),
            Perda::ValidacaoDeDados => e("validação de dados", "data validation"),
            Perda::CelulasMescladas => e("células mescladas", "merged cells"),
            Perda::Hiperlinks => e("hiperlinks", "hyperlinks"),
            Perda::Macros => e("macros (VBA)", "macros (VBA)"),
            Perda::NomesDefinidos => e("nomes definidos", "defined names"),
            Perda::LargurasAlturasPaineis => e(
                "larguras de coluna, alturas de linha e painéis congelados",
                "column widths, row heights and frozen panes",
            ),
        }
    }
}

/// Em português.
impl fmt::Display for Perda {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.texto(Idioma::Pt))
    }
}
