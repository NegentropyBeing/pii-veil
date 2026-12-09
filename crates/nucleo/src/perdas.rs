//! O que se perde ao regravar uma planilha (D12, D48, D49). Os textos ficam nos arquivos
//! de cada idioma (D25).

use std::fmt;

use crate::{Idioma, textos};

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
    /// O identificador fixo do item, chave dos textos de cada idioma (D25).
    pub fn identificador(self) -> &'static str {
        match self {
            Perda::MudaFormato { .. } => "muda_formato",
            Perda::Formulas(_) => "formulas",
            Perda::FormatosDeNumero => "formatos_de_numero",
            Perda::CoresFontesBordas => "cores_fontes_bordas",
            Perda::GraficosImagensComentariosSeHouver => "graficos_imagens_comentarios_se_houver",
            Perda::FormatacaoValidacaoMescladasSeHouver => {
                "formatacao_validacao_mescladas_se_houver"
            }
            Perda::Graficos => "graficos",
            Perda::Imagens => "imagens",
            Perda::Comentarios => "comentarios",
            Perda::TabelasDoExcel => "tabelas_do_excel",
            Perda::TabelasDinamicas => "tabelas_dinamicas",
            Perda::FormatacaoCondicional => "formatacao_condicional",
            Perda::ValidacaoDeDados => "validacao_de_dados",
            Perda::CelulasMescladas => "celulas_mescladas",
            Perda::Hiperlinks => "hiperlinks",
            Perda::Macros => "macros",
            Perda::NomesDefinidos => "nomes_definidos",
            Perda::LargurasAlturasPaineis => "larguras_alturas_paineis",
        }
    }

    /// O texto do item no idioma, como no relatório.
    pub fn texto(self, idioma: Idioma) -> String {
        let (de, n) = match self {
            Perda::MudaFormato { de } => (de, 0),
            Perda::Formulas(n) => ("", n),
            _ => ("", 0),
        };
        textos::texto_com(
            idioma,
            &format!("perda_{}", self.identificador()),
            &[("de", de), ("n", &n.to_string())],
        )
    }
}

/// Em português.
impl fmt::Display for Perda {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.texto(Idioma::Pt))
    }
}
