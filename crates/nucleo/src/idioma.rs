//! Idioma dos documentos gravados — relatório e receita (D30).

use serde::{Deserialize, Serialize};

/// Português (padrão) ou inglês.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Idioma {
    #[default]
    Pt,
    En,
}
