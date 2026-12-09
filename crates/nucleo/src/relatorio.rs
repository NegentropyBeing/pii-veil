//! Relatório da execução (D24). Só nomes de arquivos, nomes de colunas e contagens —
//! nunca valores dos dados (D32).

use std::fmt::Write as _;
use std::path::PathBuf;

use crate::executar::ChaveGerada;
use crate::{CifraReceita, Idioma, NomeTecnica, Perda, Tipo, textos};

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
    /// Executar com cifragem reversível: a seção `[cifra]` gravada na receita usada (modo,
    /// verificador, sal e parâmetros — nunca a chave nem a senha), para quem salvar a
    /// receita de novo poder reverter com ela.
    pub cifra: Option<CifraReceita>,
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
    let chave = match c {
        None => "delimitador_nenhum",
        Some(',') => "delimitador_virgula",
        Some(';') => "delimitador_ponto_e_virgula",
        Some('\t') => "delimitador_tabulacao",
        Some('|') => "delimitador_barra_vertical",
        Some(_) => "delimitador_outro",
    };
    textos::texto(i, chave)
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
        let t = |chave: &str| textos::texto(i, chave);
        let tc = |chave: &str, valores: &[(&str, &str)]| textos::texto_com(i, chave, valores);
        let mut md = String::new();
        let titulo = if self.reversao {
            t("relatorio_titulo_reversao")
        } else {
            t("relatorio_titulo")
        };
        let _ = writeln!(md, "{titulo}\n");
        let _ = writeln!(md, "> {}\n", t("relatorio_aviso"));
        for a in &self.arquivos {
            let _ = writeln!(
                md,
                "## {} → {}\n",
                nome_arquivo(&a.entrada),
                nome_arquivo(&a.saida)
            );
            let resumo = tc(
                "relatorio_resumo",
                &[
                    ("codificacao", a.codificacao),
                    ("delimitador", delimitador(a.delimitador, i)),
                    ("registros", &a.registros.to_string()),
                ],
            );
            let _ = writeln!(md, "- {resumo}\n");
            if a.colunas.is_empty() {
                let _ = writeln!(md, "{}\n", t("relatorio_nenhuma_coluna"));
            } else {
                let _ = writeln!(md, "{}", t("relatorio_cabecalho"));
                let _ = writeln!(md, "|---|---|---|---:|---:|---:|");
                for c in &a.colunas {
                    let _ = writeln!(
                        md,
                        "| {} | {} | {} | {} | {} | {} |",
                        celula(&match &c.aba {
                            Some(aba) => format!("{aba} › {}", c.nome),
                            None => c.nome.clone(),
                        }),
                        c.tipo.nome_em(i),
                        c.tecnica.nome_em(i),
                        c.tratados,
                        c.nulos,
                        c.ignorados
                    );
                }
                let _ = writeln!(md);
                for c in a.colunas.iter().filter(|c| c.curtos > 0) {
                    let chave = if c.curtos_redigidos {
                        "relatorio_curtos_redigidos"
                    } else {
                        "relatorio_curtos_cifrados"
                    };
                    let texto = tc(chave, &[("coluna", &c.nome), ("n", &c.curtos.to_string())]);
                    let _ = writeln!(md, "{texto}\n");
                }
                for c in a.colunas.iter().filter(|c| c.colisoes > 0) {
                    let texto = tc(
                        "relatorio_colisoes",
                        &[("coluna", &c.nome), ("n", &c.colisoes.to_string())],
                    );
                    let _ = writeln!(md, "{texto}\n");
                }
                if a.colunas.iter().any(|c| c.ignorados > 0) {
                    let _ = writeln!(md, "{}\n", t("relatorio_ignorados"));
                }
            }
            if !a.perdas.is_empty() {
                let _ = writeln!(md, "{}\n", t("relatorio_perdas"));
                for p in &a.perdas {
                    let _ = writeln!(md, "- {}", p.texto(i));
                }
                let _ = writeln!(md);
            }
            if !a.nao_recuperaveis.is_empty() {
                let texto = tc(
                    "relatorio_nao_recuperaveis",
                    &[("colunas", &lista(&a.nao_recuperaveis))],
                );
                let _ = writeln!(md, "{texto}\n");
            }
            if !a.ausentes.is_empty() {
                let texto = tc("relatorio_ausentes", &[("colunas", &lista(&a.ausentes))]);
                let _ = writeln!(md, "{texto}\n");
            }
        }
        md
    }
}
