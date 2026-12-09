//! Linha de comando do pii-veil (D28): uma casca fina sobre o núcleo.
//!
//! Segredos (D17, D32): a chave e a senha são lidas sem eco no terminal ou, para
//! automação, das variáveis de ambiente `PII_VEIL_CHAVE` e `PII_VEIL_SENHA`. Nunca por
//! argumento de linha de comando (que fica no histórico e na lista de processos).

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use pii_veil_nucleo::{
    ArquivoEntrada, Inspecao, ModoChave, Opcoes, Receita, Relatorio, Segredo, executar,
    inspecionar, reverter,
};
use zeroize::Zeroizing;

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

#[derive(Args)]
struct Saidas {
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
    /// Arquivos de entrada.
    #[arg(required = true)]
    arquivos: Vec<PathBuf>,
}

#[derive(Subcommand)]
enum Comando {
    /// Mostra o tipo de cada coluna e aponta as suspeitas de PII, sem alterar nada.
    Inspecionar {
        /// Arquivos a inspecionar.
        #[arg(required = true)]
        arquivos: Vec<PathBuf>,
    },
    /// Trata arquivos conforme uma receita e grava as saídas, um relatório e a receita
    /// usada. Com cifragem reversível e sem --senha/--chave, gera uma chave nova e a
    /// mostra uma única vez.
    Executar {
        #[command(flatten)]
        saidas: Saidas,
        /// Deriva a chave de uma senha (pedida no terminal ou em PII_VEIL_SENHA).
        #[arg(long, conflicts_with = "chave")]
        senha: bool,
        /// Usa uma chave existente (pedida no terminal ou em PII_VEIL_CHAVE), para manter
        /// a consistência com uma execução anterior.
        #[arg(long)]
        chave: bool,
    },
    /// Recupera os valores originais das colunas com cifragem reversível, usando a receita
    /// gravada pelo `executar` e a mesma chave ou senha.
    Reverter {
        #[command(flatten)]
        saidas: Saidas,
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
            saidas,
            senha,
            chave,
        } => {
            let (receita, entradas, mut opcoes) = preparar(saidas)?;
            let usa_cifra = receita
                .colunas
                .iter()
                .any(|c| c.tecnica == pii_veil_nucleo::NomeTecnica::CifraReversivel);
            opcoes.segredo = match (usa_cifra, senha, chave) {
                (true, true, _) => Segredo::Senha(ler_segredo("PII_VEIL_SENHA", "Senha: ", true)?),
                (true, _, true) => Segredo::Chave(ler_segredo("PII_VEIL_CHAVE", "Chave: ", false)?),
                _ => Segredo::GerarChave,
            };
            let rel = executar(&receita, &entradas, &opcoes).map_err(|e| e.to_string())?;
            resumo(&rel, "tratada(s)");
            if let Some(c) = &rel.receita {
                println!("Receita usada: {} (necessária para reverter)", c.display());
            }
            if let Some(chave) = &rel.chave_gerada {
                eprintln!();
                eprintln!(
                    "════════════════════════════════════════════════════════════════════════════"
                );
                eprintln!(
                    " GUARDE ESTA CHAVE AGORA. Ela não foi gravada e não será exibida de novo."
                );
                eprintln!(" Sem ela, não é possível reverter.");
                eprintln!();
                eprintln!("   {}", chave.texto());
                eprintln!(
                    "════════════════════════════════════════════════════════════════════════════"
                );
            }
            Ok(())
        }
        Comando::Reverter { saidas } => {
            let (receita, entradas, mut opcoes) = preparar(saidas)?;
            let modo = receita
                .cifra
                .as_ref()
                .map(|c| c.modo)
                .ok_or_else(|| pii_veil_nucleo::Erro::ReceitaSemCifra.to_string())?;
            opcoes.segredo = match modo {
                ModoChave::Senha => {
                    Segredo::Senha(ler_segredo("PII_VEIL_SENHA", "Senha: ", false)?)
                }
                ModoChave::Chave => {
                    Segredo::Chave(ler_segredo("PII_VEIL_CHAVE", "Chave: ", false)?)
                }
            };
            let rel = reverter(&receita, &entradas, &opcoes).map_err(|e| e.to_string())?;
            resumo(&rel, "revertida(s)");
            Ok(())
        }
    }
}

fn preparar(s: Saidas) -> Result<(Receita, Vec<ArquivoEntrada>, Opcoes), String> {
    if s.saida.is_some() && s.arquivos.len() > 1 {
        return Err("--saida só pode ser usada com um único arquivo de entrada".into());
    }
    let receita = Receita::carregar(&s.receita).map_err(|e| e.to_string())?;
    let entradas = s
        .arquivos
        .into_iter()
        .map(|a| {
            let e = ArquivoEntrada::new(a);
            match &s.saida {
                Some(nome) => e.com_saida(nome),
                None => e,
            }
        })
        .collect();
    let opcoes = Opcoes {
        pasta_saida: s.pasta_saida,
        relatorio: s.relatorio,
        sobrescrever: s.sobrescrever,
        ..Opcoes::default()
    };
    Ok((receita, entradas, opcoes))
}

fn resumo(rel: &Relatorio, verbo: &str) {
    for a in &rel.arquivos {
        println!(
            "✓ {} → {} ({} coluna(s) {verbo})",
            a.entrada.display(),
            a.saida.display(),
            a.colunas.len()
        );
    }
    println!("Relatório: {}", rel.caminho.display());
}

/// Lê um segredo da variável de ambiente ou, sem ela, do terminal sem eco.
fn ler_segredo(variavel: &str, prompt: &str, confirmar: bool) -> Result<Zeroizing<String>, String> {
    if let Ok(valor) = std::env::var(variavel) {
        return Ok(Zeroizing::new(valor));
    }
    let lido = Zeroizing::new(
        rpassword::prompt_password(prompt)
            .map_err(|e| format!("não foi possível ler do terminal: {e}"))?,
    );
    if confirmar {
        let de_novo = Zeroizing::new(
            rpassword::prompt_password("Repita: ")
                .map_err(|e| format!("não foi possível ler do terminal: {e}"))?,
        );
        if *lido != *de_novo {
            return Err("as duas digitações não conferem".into());
        }
    }
    Ok(lido)
}

/// Tabela de texto com as colunas de cada arquivo. Sem valores dos dados (D32).
fn formatar_inspecao(inspecao: &Inspecao) -> String {
    let mut saida = String::new();
    for a in &inspecao.arquivos {
        let formato = match a.delimitador {
            Some('\t') => format!("{}, delimitador tab", a.codificacao),
            Some(c) => format!("{}, delimitador '{c}'", a.codificacao),
            None if matches!(a.codificacao, "UTF-8" | "Windows-1252") => {
                format!("{}, uma coluna (sem delimitador)", a.codificacao)
            }
            None => a.codificacao.to_string(),
        };
        saida.push_str(&format!(
            "{} — {}, {} registro(s)\n",
            a.caminho.display(),
            formato,
            a.registros
        ));
        if !a.perdas.is_empty() {
            saida.push_str(
                "  ⚠ Ao tratar esta planilha, ela será regravada como .xlsx e perderá:\n",
            );
            for p in &a.perdas {
                saida.push_str(&format!("    - {p}\n"));
            }
        }
        let rotulo = |c: &pii_veil_nucleo::InspecaoColuna| match &c.aba {
            Some(aba) => format!("{aba} › {}", c.nome),
            None => c.nome.clone(),
        };
        let largura = a
            .colunas
            .iter()
            .map(|c| rotulo(c).chars().count())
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
            let mut mascara = c
                .mascara_sugerida
                .as_deref()
                .map(|m| format!("  [máscara: {m}]"))
                .unwrap_or_default();
            if c.cifra_reversivel_bloqueada && c.suspeita.is_some() {
                mascara.push_str("  [cifra reversível bloqueada]");
            }
            saida.push_str(&format!(
                "  {:<largura$}  {:<8}  {:>6}  {}{}\n",
                rotulo(c),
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
