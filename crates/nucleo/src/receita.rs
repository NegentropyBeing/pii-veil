//! Receita (D24): a configuração reutilizável de uma execução, em TOML.
//!
//! Nunca contém chave, senha ou valores dos dados.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Erro, Tipo};

/// Versão atual do formato da receita.
pub const VERSAO_RECEITA: u32 = 1;

/// Configuração de uma execução.
///
/// ```toml
/// versao = 1
///
/// [[colunas]]
/// nome = "nome"
/// tecnica = "redacao"
/// simbolo = "*"          # opcional, padrão "*"
///
/// [[colunas]]
/// nome = "salario"
/// tecnica = "redacao"
/// substituir_por = "nulo" # "fixo" (padrão) ou "nulo", para números e datas
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receita {
    pub versao: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colunas: Vec<ConfigColuna>,
}

/// Tratamento de uma coluna, identificada pelo nome no cabeçalho.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigColuna {
    pub nome: String,
    pub tecnica: NomeTecnica,
    /// Força o tipo da coluna em vez de inferi-lo dos dados.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tipo: Option<Tipo>,
    /// Redação de texto: símbolo que substitui cada letra e dígito (padrão `*`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simbolo: Option<String>,
    /// Redação de número ou data: valor fixo (padrão) ou nulo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub substituir_por: Option<SubstituirPor>,
    /// Redação de número ou data com `substituir_por = "fixo"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valor_fixo: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NomeTecnica {
    /// D8: letras e dígitos viram um símbolo fixo (texto); valor fixo ou nulo (número, data).
    Redacao,
}

impl NomeTecnica {
    pub fn nome(self) -> &'static str {
        match self {
            NomeTecnica::Redacao => "redação",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubstituirPor {
    #[default]
    Fixo,
    Nulo,
}

impl Receita {
    /// Receita sem nenhuma coluna tratada: a execução devolve os arquivos idênticos.
    pub fn vazia() -> Self {
        Receita {
            versao: VERSAO_RECEITA,
            colunas: Vec::new(),
        }
    }

    pub fn de_toml(texto: &str) -> Result<Self, Erro> {
        let receita: Receita = toml::from_str(texto).map_err(|e| Erro::Receita(e.to_string()))?;
        if receita.versao != VERSAO_RECEITA {
            return Err(Erro::VersaoReceita(receita.versao));
        }
        let mut vistos = HashSet::new();
        for coluna in &receita.colunas {
            if !vistos.insert(coluna.nome.as_str()) {
                return Err(Erro::ColunaRepetidaNaReceita(coluna.nome.clone()));
            }
        }
        Ok(receita)
    }

    pub fn carregar(caminho: &Path) -> Result<Self, Erro> {
        let texto = std::fs::read_to_string(caminho).map_err(|e| Erro::io(caminho, e))?;
        Self::de_toml(&texto)
    }

    pub fn para_toml(&self) -> String {
        toml::to_string_pretty(self).expect("a receita sempre é serializável")
    }
}
