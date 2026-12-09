//! Linha de comando do pii-veil (D28): uma casca fina sobre o núcleo.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use pii_veil_nucleo::{ArquivoEntrada, Opcoes, Receita, executar};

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
