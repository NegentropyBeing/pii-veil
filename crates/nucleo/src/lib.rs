//! Núcleo do pii-veil: blinda PII em arquivos tabulares preservando a estrutura (D3).
//!
//! Interface pública (D28): [`executar`] aplica uma [`Receita`] a arquivos e devolve um
//! [`Relatorio`]. Inspecionar e Reverter entram nas próximas fatias.
//!
//! Regra de segurança (D32): nenhum erro, relatório ou log contém valores dos dados —
//! apenas nomes de arquivos, nomes de colunas e contagens.

mod csv_bruto;
mod erro;
mod executar;
mod receita;
mod redacao;
mod relatorio;
mod tipos;

pub use erro::Erro;
pub use executar::{ArquivoEntrada, Opcoes, executar};
pub use receita::{ConfigColuna, NomeTecnica, Receita, SubstituirPor, VERSAO_RECEITA};
pub use relatorio::{Relatorio, RelatorioArquivo, RelatorioColuna};
pub use tipos::Tipo;
