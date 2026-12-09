//! Núcleo do pii-veil: blinda PII em arquivos tabulares preservando a estrutura (D3).
//!
//! Interface pública (D28): [`executar`] aplica uma [`Receita`] a arquivos e devolve um
//! [`Relatorio`]; [`inspecionar`] descreve as colunas e aponta as suspeitas de PII;
//! [`reverter`] recupera as colunas com cifragem reversível.
//!
//! Regra de segurança (D32): nenhum erro, relatório ou log contém valores dos dados —
//! apenas nomes de arquivos, nomes de colunas e contagens.

mod cifra;
mod csv_bruto;
mod datas;
mod deteccao;
mod documentos;
mod erro;
mod executar;
mod formato_parquet;
mod formato_xlsx;
mod idioma;
mod inspecionar;
mod mascara;
mod nomes;
mod numeros;
mod perdas;
mod receita;
mod redacao;
mod relatorio;
mod substituicao;
mod tabela;
mod tecnicas;
mod textos;
mod tipos;

pub use erro::{Erro, ProblemaReceita};
pub use executar::{
    ArquivoEntrada, ChaveGerada, Opcoes, Progresso, Segredo, executar, reverter, simular,
};
pub use idioma::Idioma;
pub use inspecionar::{
    Categoria, Inspecao, InspecaoArquivo, InspecaoColuna, Suspeita, Valores, inspecionar,
};
pub use perdas::Perda;
pub use receita::{
    Arredondamento, CifraReceita, ConfigColuna, FormaTemperar, Ligacao, ModoChave, NomeTecnica,
    Receita, SubstituirPor, Substituto, Truncar, VERSAO_RECEITA, ValoresCurtos,
};
pub use relatorio::{Relatorio, RelatorioArquivo, RelatorioColuna};
pub use tipos::Tipo;
