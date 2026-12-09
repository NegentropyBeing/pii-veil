//! Núcleo do pii-veil: blinda PII em arquivos tabulares preservando a estrutura (D3).
//!
//! Interface pública (D28): [`executar`] aplica uma [`Receita`] a arquivos e devolve um
//! [`Relatorio`]; [`inspecionar`] descreve as colunas e aponta as suspeitas de PII.
//! Reverter entra numa próxima fatia.
//!
//! Regra de segurança (D32): nenhum erro, relatório ou log contém valores dos dados —
//! apenas nomes de arquivos, nomes de colunas e contagens.

mod csv_bruto;
mod deteccao;
mod documentos;
mod erro;
mod executar;
mod inspecionar;
mod receita;
mod redacao;
mod relatorio;
mod tipos;

pub use erro::Erro;
pub use executar::{ArquivoEntrada, Opcoes, executar};
pub use inspecionar::{
    Categoria, Inspecao, InspecaoArquivo, InspecaoColuna, Suspeita, inspecionar,
};
pub use receita::{ConfigColuna, NomeTecnica, Receita, SubstituirPor, VERSAO_RECEITA};
pub use relatorio::{Relatorio, RelatorioArquivo, RelatorioColuna};
pub use tipos::Tipo;
