//! Linha de comando do pii-veil (D28): uma casca fina sobre o núcleo.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use pii_veil_nucleo::{ArquivoEntrada, Inspecao, Opcoes, Receita, executar, inspecionar};

#[derive(Parser)]
#[command(
    name = "pii-veil",
    version,
    about = "Blinda PII em arquivos tabulares preservando a estrutura."
)]
struct Cli {
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Mostra o tipo de cada coluna e aponta as suspeitas de PII, sem alterar nada.
    Inspecionar {
        /// Arquivos a inspecionar.
        #[arg(required = true)]
        arquivos: Vec<PathBuf>,
    },
    /// Trata arquivos conforme uma receita e grava as saídas e um relatório.
    Executar {
        /// Receita em TOML.
        #[arg(long, short)]
        receita: PathBuf,
        /// Pasta de destino (padrão: a pasta de cada original).
        #[arg(long)]
        pasta_saida: Option<PathBuf>,
        /// Nome do arquivo de saída (só com um arquivo de entrada).
        #[arg(long, short)]
        saida: Option<PathBuf>,
        /// Caminho do relatório (padrão: <saída>.relatorio.md).
        #[arg(long)]
        relatorio: Option<PathBuf>,
        /// Substitui saídas existentes (os originais nunca são sobrescritos).
        #[arg(long)]
        sobrescrever: bool,
        /// Arquivos a tratar.
        #[arg(required = true)]
        arquivos: Vec<PathBuf>,
    },
}

fn main() -> ExitCode {
    match rodar(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(mensagem) => {
            eprintln!("erro: {mensagem}");
            ExitCode::FAILURE
        }
    }
}

fn rodar(cli: Cli) -> Result<(), String> {
    match cli.comando {
        Comando::Inspecionar { arquivos } => {
            let inspecao = inspecionar(&arquivos).map_err(|e| e.to_string())?;
            print!("{}", formatar_inspecao(&inspecao));
            Ok(())
        }
        Comando::Executar {
            receita,
            pasta_saida,
            saida,
            relatorio,
            sobrescrever,
            arquivos,
        } => {
            if saida.is_some() && arquivos.len() > 1 {
                return Err("--saida só pode ser usada com um único arquivo de entrada".into());
            }
            let receita = Receita::carregar(&receita).map_err(|e| e.to_string())?;
            let entradas: Vec<ArquivoEntrada> = arquivos
                .into_iter()
                .map(|a| {
                    let e = ArquivoEntrada::new(a);
                    match &saida {
                        Some(s) => e.com_saida(s),
                        None => e,
                    }
                })
                .collect();
            let opcoes = Opcoes {
                pasta_saida,
                relatorio,
                sobrescrever,
                semente: None,
            };
            let rel = executar(&receita, &entradas, &opcoes).map_err(|e| e.to_string())?;
            for a in &rel.arquivos {
                println!(
                    "✓ {} → {} ({} coluna(s) tratada(s))",
                    a.entrada.display(),
                    a.saida.display(),
                    a.colunas.len()
                );
            }
            println!("Relatório: {}", rel.caminho.display());
            Ok(())
        }
    }
}

/// Tabela de texto com as colunas de cada arquivo. Sem valores dos dados (D32).
fn formatar_inspecao(inspecao: &Inspecao) -> String {
    let mut saida = String::new();
    for a in &inspecao.arquivos {
        let delimitador = match a.delimitador {
            '\t' => "tab".to_string(),
            c => format!("'{c}'"),
        };
        saida.push_str(&format!(
            "{} — {}, delimitador {}, {} registro(s)\n",
            a.caminho.display(),
            a.codificacao,
            delimitador,
            a.registros
        ));
        let largura = a
            .colunas
            .iter()
            .map(|c| c.nome.chars().count())
            .max()
            .unwrap_or(0)
            .max("coluna".len());
        saida.push_str(&format!(
            "  {:<largura$}  {:<8}  {:>6}  suspeita de PII\n",
            "coluna", "tipo", "nulos"
        ));
        for c in &a.colunas {
            let suspeita = match c.suspeita {
                None => "—".to_string(),
                Some(s) => {
                    let origem = match (s.pelo_nome, s.pelo_conteudo) {
                        (true, true) => "nome + conteúdo",
                        (true, false) => "nome da coluna",
                        _ => "conteúdo",
                    };
                    format!("⚠ {} ({origem})", s.categoria.nome())
                }
            };
            let mascara = c
                .mascara_sugerida
                .as_deref()
                .map(|m| format!("  [máscara: {m}]"))
                .unwrap_or_default();
            saida.push_str(&format!(
                "  {:<largura$}  {:<8}  {:>6}  {}{}\n",
                c.nome,
                c.tipo.nome(),
                c.nulos,
                suspeita,
                mascara
            ));
        }
        let n = a.colunas.iter().filter(|c| c.suspeita.is_some()).count();
        saida.push_str(&format!(
            "  {n} coluna(s) suspeita(s). A decisão é sempre sua.\n\n"
        ));
    }
    saida
}
