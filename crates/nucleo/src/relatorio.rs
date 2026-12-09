//! Relatório da execução (D24). Só nomes de arquivos, nomes de colunas e contagens —
//! nunca valores dos dados (D32).

use std::fmt::Write as _;
use std::path::PathBuf;

use crate::executar::ChaveGerada;
use crate::{Idioma, NomeTecnica, Perda, Tipo};

#[derive(Debug, Clone, PartialEq)]
pub struct Relatorio {
    pub arquivos: Vec<RelatorioArquivo>,
    /// Onde o relatório em Markdown foi gravado.
    pub caminho: PathBuf,
    /// Executar: onde a receita usada foi gravada (necessária para reverter).
    pub receita: Option<PathBuf>,
    /// Executar com chave gerada: a chave, para o usuário guardar. Nunca vai para o
    /// Markdown nem para nenhum arquivo (D17).
    pub chave_gerada: Option<ChaveGerada>,
    /// Relatório de uma reversão.
    pub reversao: bool,
    /// Idioma do Markdown (D30).
    pub idioma: Idioma,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelatorioArquivo {
    pub entrada: PathBuf,
    pub saida: PathBuf,
    pub codificacao: &'static str,
    /// Delimitador do CSV/TSV (`None` em Parquet e XLSX).
    pub delimitador: Option<char>,
    /// XLSX regravado: o que se perdeu (D12). Vazio quando o arquivo foi copiado intacto.
    pub perdas: Vec<Perda>,
    /// Registros de dados (sem o cabeçalho).
    pub registros: usize,
    pub colunas: Vec<RelatorioColuna>,
    /// Colunas da receita que não existem neste arquivo.
    pub ausentes: Vec<String>,
    /// Reverter: colunas tratadas com técnicas irreversíveis (ficam como estão).
    pub nao_recuperaveis: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelatorioColuna {
    pub nome: String,
    /// Aba (XLSX).
    pub aba: Option<String>,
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
    /// Cifragem reversível: valores com menos de 1 milhão de possibilidades (D35).
    pub curtos: usize,
    /// Os valores curtos foram redigidos (não reversíveis) em vez de cifrados.
    pub curtos_redigidos: bool,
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

fn delimitador(c: Option<char>, i: Idioma) -> &'static str {
    let Some(c) = c else {
        return i.escolher("nenhum", "none");
    };
    match c {
        ',' => i.escolher("vírgula (`,`)", "comma (`,`)"),
        ';' => i.escolher("ponto e vírgula (`;`)", "semicolon (`;`)"),
        '\t' => i.escolher("tabulação", "tab"),
        '|' => i.escolher("barra vertical (`|`)", "vertical bar (`|`)"),
        _ => i.escolher("outro", "other"),
    }
}

fn tipo(t: Tipo, i: Idioma) -> &'static str {
    match i {
        Idioma::Pt => t.nome(),
        Idioma::En => match t {
            Tipo::Texto => "text",
            Tipo::Inteiro => "integer",
            Tipo::Decimal => "decimal",
            Tipo::Data => "date",
        },
    }
}

fn tecnica(t: NomeTecnica, i: Idioma) -> &'static str {
    match i {
        Idioma::Pt => t.nome(),
        Idioma::En => match t {
            NomeTecnica::Redacao => "redaction",
            NomeTecnica::Embaralhamento => "row shuffle",
            NomeTecnica::Ruido => "noise injection",
            NomeTecnica::Temperar => "tempering",
            NomeTecnica::Substituicao => "rule-based substitution",
            NomeTecnica::CifraReversivel => "reversible encryption",
            NomeTecnica::CifraIrreversivel => "irreversible encryption",
        },
    }
}

fn lista(nomes: &[String]) -> String {
    nomes
        .iter()
        .map(|n| format!("`{n}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

impl Relatorio {
    /// O relatório em Markdown, no idioma do relatório. Nunca contém valores dos dados
    /// nem a chave.
    pub fn markdown(&self) -> String {
        let i = self.idioma;
        let mut md = String::new();
        let titulo = match (self.reversao, i) {
            (true, Idioma::Pt) => "# Relatório de reversão do pii-veil",
            (false, Idioma::Pt) => "# Relatório do pii-veil",
            (true, Idioma::En) => "# pii-veil revert report",
            (false, Idioma::En) => "# pii-veil report",
        };
        let _ = writeln!(md, "{titulo}\n");
        let _ = writeln!(
            md,
            "> {}\n",
            i.escolher(
                "Este relatório não contém valores dos dados — apenas nomes de arquivos, nomes de colunas e contagens.",
                "This report contains no data values — only file names, column names and counts."
            )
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
                "- {} {} · {} {} · {} {}\n",
                i.escolher("Codificação:", "Encoding:"),
                a.codificacao,
                i.escolher("Delimitador:", "Delimiter:"),
                delimitador(a.delimitador, i),
                i.escolher("Registros:", "Records:"),
                a.registros
            );
            if a.colunas.is_empty() {
                let _ = writeln!(
                    md,
                    "{}\n",
                    i.escolher(
                        "Nenhuma coluna tratada: o arquivo de saída é idêntico ao original.",
                        "No column treated: the output file is identical to the original."
                    )
                );
            } else {
                let _ = writeln!(
                    md,
                    "{}",
                    i.escolher(
                        "| Coluna | Tipo | Técnica | Valores tratados | Nulos mantidos | Ignorados |",
                        "| Column | Type | Technique | Values treated | Nulls kept | Skipped |"
                    )
                );
                let _ = writeln!(md, "|---|---|---|---:|---:|---:|");
                for c in &a.colunas {
                    let _ = writeln!(
                        md,
                        "| {} | {} | {} | {} | {} | {} |",
                        celula(&match &c.aba {
                            Some(aba) => format!("{aba} › {}", c.nome),
                            None => c.nome.clone(),
                        }),
                        tipo(c.tipo, i),
                        tecnica(c.tecnica, i),
                        c.tratados,
                        c.nulos,
                        c.ignorados
                    );
                }
                let _ = writeln!(md);
                for c in a.colunas.iter().filter(|c| c.curtos > 0) {
                    let (nome, n) = (&c.nome, c.curtos);
                    let texto = match (c.curtos_redigidos, i) {
                        (true, Idioma::Pt) => format!(
                            "Na coluna `{nome}`, {n} valor(es) curto(s) (menos de 1 milhão de possibilidades) foram **redigidos**: não poderão ser revertidos."
                        ),
                        (false, Idioma::Pt) => format!(
                            "Na coluna `{nome}`, {n} valor(es) curto(s) (menos de 1 milhão de possibilidades) foram cifrados com **proteção fraca**."
                        ),
                        (true, Idioma::En) => format!(
                            "In column `{nome}`, {n} short value(s) (fewer than 1 million possibilities) were **redacted**: they cannot be reverted."
                        ),
                        (false, Idioma::En) => format!(
                            "In column `{nome}`, {n} short value(s) (fewer than 1 million possibilities) were encrypted with **weak protection**."
                        ),
                    };
                    let _ = writeln!(md, "{texto}\n");
                }
                for c in a.colunas.iter().filter(|c| c.colisoes > 0) {
                    let (nome, n) = (&c.nome, c.colisoes);
                    let texto = i.escolher(
                        format!(
                            "Atenção: na coluna `{nome}`, {n} valor(es) distinto(s) receberam um substituto já usado por outro — contagens de valores distintos podem diminuir."
                        ),
                        format!(
                            "Warning: in column `{nome}`, {n} distinct value(s) received a substitute already used by another — distinct-value counts may drop."
                        ),
                    );
                    let _ = writeln!(md, "{texto}\n");
                }
                if a.colunas.iter().any(|c| c.ignorados > 0) {
                    let _ = writeln!(
                        md,
                        "{}\n",
                        i.escolher(
                            "Ignorados: valores que não puderam ser interpretados no tipo da coluna e ficaram como estavam.",
                            "Skipped: values that could not be read as the column type and were left as they were."
                        )
                    );
                }
            }
            if !a.perdas.is_empty() {
                let _ = writeln!(
                    md,
                    "{}\n",
                    i.escolher(
                        "Perdas ao regravar o .xlsx:",
                        "Losses from rewriting the .xlsx:"
                    )
                );
                for p in &a.perdas {
                    let _ = writeln!(md, "- {}", Perda::texto(*p, i));
                }
                let _ = writeln!(md);
            }
            if !a.nao_recuperaveis.is_empty() {
                let nomes = lista(&a.nao_recuperaveis);
                let texto = i.escolher(
                    format!(
                        "Colunas não recuperáveis (técnicas irreversíveis), mantidas como estavam: {nomes}."
                    ),
                    format!(
                        "Columns that cannot be recovered (irreversible techniques), left as they were: {nomes}."
                    ),
                );
                let _ = writeln!(md, "{texto}\n");
            }
            if !a.ausentes.is_empty() {
                let nomes = lista(&a.ausentes);
                let texto = i.escolher(
                    format!("Colunas da receita ausentes neste arquivo: {nomes}."),
                    format!("Recipe columns missing from this file: {nomes}."),
                );
                let _ = writeln!(md, "{texto}\n");
            }
        }
        md
    }
}
