//! Relatório da execução (D24). Só nomes de arquivos, nomes de colunas e contagens —
//! nunca valores dos dados (D32).

use std::fmt::Write as _;
use std::path::PathBuf;

use crate::{NomeTecnica, Tipo};

#[derive(Debug, Clone, PartialEq)]
pub struct Relatorio {
    pub arquivos: Vec<RelatorioArquivo>,
    /// Onde o relatório em Markdown foi gravado.
    pub caminho: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelatorioArquivo {
    pub entrada: PathBuf,
    pub saida: PathBuf,
    pub codificacao: &'static str,
    pub delimitador: char,
    /// Registros de dados (sem o cabeçalho).
    pub registros: usize,
    pub colunas: Vec<RelatorioColuna>,
    /// Colunas da receita que não existem neste arquivo.
    pub ausentes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelatorioColuna {
    pub nome: String,
    pub tipo: Tipo,
    pub tecnica: NomeTecnica,
    /// Valores não nulos que passaram pela técnica.
    pub tratados: usize,
    pub nulos: usize,
    /// Valores que não puderam ser interpretados no tipo da coluna (vícios, como
    /// `31/02/2020` numa coluna de datas) e ficaram como estavam.
    pub ignorados: usize,
    /// Substituição consistente: originais distintos que receberam um substituto já usado
    /// (o espaço de substitutos era pequeno demais, ex.: nomes de uma só palavra).
    pub colisoes: usize,
}

fn nome_arquivo(caminho: &std::path::Path) -> String {
    caminho
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| caminho.display().to_string())
}

fn celula(texto: &str) -> String {
    texto.replace('|', "\\|")
}

fn delimitador(c: char) -> &'static str {
    match c {
        ',' => "vírgula (`,`)",
        ';' => "ponto e vírgula (`;`)",
        '\t' => "tabulação",
        '|' => "barra vertical (`|`)",
        _ => "outro",
    }
}

impl Relatorio {
    pub fn markdown(&self) -> String {
        let mut md = String::new();
        let _ = writeln!(md, "# Relatório do pii-veil\n");
        let _ = writeln!(
            md,
            "> Este relatório não contém valores dos dados — apenas nomes de arquivos, nomes de colunas e contagens.\n"
        );
        for a in &self.arquivos {
            let _ = writeln!(
                md,
                "## {} → {}\n",
                nome_arquivo(&a.entrada),
                nome_arquivo(&a.saida)
            );
            let _ = writeln!(
                md,
                "- Codificação: {} · Delimitador: {} · Registros: {}\n",
                a.codificacao,
                delimitador(a.delimitador),
                a.registros
            );
            if a.colunas.is_empty() {
                let _ = writeln!(
                    md,
                    "Nenhuma coluna tratada: o arquivo de saída é idêntico ao original.\n"
                );
            } else {
                let _ = writeln!(
                    md,
                    "| Coluna | Tipo | Técnica | Valores tratados | Nulos mantidos | Ignorados |"
                );
                let _ = writeln!(md, "|---|---|---|---:|---:|---:|");
                for c in &a.colunas {
                    let _ = writeln!(
                        md,
                        "| {} | {} | {} | {} | {} | {} |",
                        celula(&c.nome),
                        c.tipo.nome(),
                        c.tecnica.nome(),
                        c.tratados,
                        c.nulos,
                        c.ignorados
                    );
                }
                let _ = writeln!(md);
                for c in a.colunas.iter().filter(|c| c.colisoes > 0) {
                    let _ = writeln!(
                        md,
                        "Atenção: na coluna `{}`, {} valor(es) distinto(s) receberam um substituto já usado por outro — contagens de valores distintos podem diminuir.\n",
                        c.nome, c.colisoes
                    );
                }
                if a.colunas.iter().any(|c| c.ignorados > 0) {
                    let _ = writeln!(
                        md,
                        "Ignorados: valores que não puderam ser interpretados no tipo da coluna e ficaram como estavam.\n"
                    );
                }
            }
            if !a.ausentes.is_empty() {
                let nomes: Vec<String> = a.ausentes.iter().map(|n| format!("`{n}`")).collect();
                let _ = writeln!(
                    md,
                    "Colunas da receita ausentes neste arquivo: {}.\n",
                    nomes.join(", ")
                );
            }
        }
        md
    }
}
