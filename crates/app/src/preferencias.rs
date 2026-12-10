//! Preferências lembradas entre aberturas (D29, D30): tema e idioma escolhidos à mão.
//!
//! Gravadas em `%APPDATA%\pii-veil\preferencias.toml`. Sem escolha gravada, o app segue o
//! Windows: tema claro/escuro do sistema e idioma de exibição (português → português;
//! qualquer outro → inglês).

use std::path::PathBuf;

use pii_veil_nucleo::Idioma;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tema {
    Claro,
    Escuro,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferencias {
    /// `None`: segue o tema do Windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tema: Option<Tema>,
    /// `None`: segue o idioma do Windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idioma: Option<Idioma>,
}

fn caminho() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(base)
            .join("pii-veil")
            .join("preferencias.toml"),
    )
}

impl Preferencias {
    /// Lê as preferências; arquivo ausente ou inválido = nenhuma escolha gravada.
    pub fn carregar() -> Self {
        caminho()
            .and_then(|c| std::fs::read_to_string(c).ok())
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Grava as preferências. Falhar aqui não deve atrapalhar o uso: a escolha só não
    /// será lembrada na próxima abertura.
    pub fn salvar(&self) {
        let Some(c) = caminho() else { return };
        if let Some(pasta) = c.parent() {
            let _ = std::fs::create_dir_all(pasta);
        }
        if let Ok(texto) = toml::to_string(self) {
            let _ = std::fs::write(c, texto);
        }
    }
}

/// Idioma de exibição do Windows: português → português; qualquer outro → inglês (D30).
pub fn idioma_do_sistema() -> Idioma {
    match sys_locale::get_locale() {
        Some(l) if l.to_lowercase().starts_with("pt") => Idioma::Pt,
        _ => Idioma::En,
    }
}
