//! Operação Executar (D28): aplica uma receita a arquivos e grava saídas + relatório.
//!
//! Tudo é validado antes de gravar qualquer coisa: se algo falha, nenhum arquivo é escrito.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::Erro;
use crate::csv_bruto::{Campo, Documento, Troca};
use crate::receita::Receita;
use crate::relatorio::{Relatorio, RelatorioArquivo, RelatorioColuna};
use crate::tecnicas::{self, Contexto, Resultado};
use crate::tipos;

/// Sufixo do nome de saída quando nenhum nome é informado (D24).
pub const SUFIXO_PADRAO: &str = "_tratado";

/// Um arquivo a tratar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArquivoEntrada {
    pub caminho: PathBuf,
    /// Nome ou caminho da saída. Um nome simples vai para a pasta de saída (ou a pasta
    /// do original); sem nome, usa-se `<nome>_tratado.<ext>`.
    pub saida: Option<PathBuf>,
}

impl ArquivoEntrada {
    pub fn new(caminho: impl Into<PathBuf>) -> Self {
        ArquivoEntrada {
            caminho: caminho.into(),
            saida: None,
        }
    }

    pub fn com_saida(mut self, saida: impl Into<PathBuf>) -> Self {
        self.saida = Some(saida.into());
        self
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opcoes {
    /// Pasta de destino. Sem ela, cada saída vai para a pasta do seu original.
    pub pasta_saida: Option<PathBuf>,
    /// Caminho do relatório. Sem ele: `<primeira saída>.relatorio.md`.
    pub relatorio: Option<PathBuf>,
    /// Permite substituir saídas que já existem. Os originais nunca são sobrescritos.
    pub sobrescrever: bool,
    /// Semente do sorteio (embaralhamento, ruído). Só para testes e reprodutibilidade:
    /// sem ela, o sorteio usa entropia do sistema e não pode ser repetido.
    pub semente: Option<u64>,
}

/// Aplica a receita aos arquivos, grava as saídas e o relatório, e devolve o relatório.
pub fn executar(
    receita: &Receita,
    arquivos: &[ArquivoEntrada],
    opcoes: &Opcoes,
) -> Result<Relatorio, Erro> {
    if arquivos.is_empty() {
        return Err(Erro::SemArquivos);
    }

    let mut documentos = Vec::with_capacity(arquivos.len());
    for a in arquivos {
        let bytes = std::fs::read(&a.caminho).map_err(|e| Erro::io(&a.caminho, e))?;
        documentos.push(Documento::ler(bytes));
    }
    let cabecalhos: Vec<Vec<String>> = documentos.iter().map(cabecalho).collect();
    for coluna in &receita.colunas {
        if !cabecalhos.iter().any(|c| c.contains(&coluna.nome)) {
            return Err(Erro::ColunaNaoEncontrada(coluna.nome.clone()));
        }
    }

    let saidas: Vec<PathBuf> = arquivos.iter().map(|a| resolver_saida(a, opcoes)).collect();
    let caminho_relatorio = opcoes
        .relatorio
        .clone()
        .unwrap_or_else(|| relatorio_padrao(&saidas[0]));
    validar_destinos(arquivos, &saidas, &caminho_relatorio, opcoes.sobrescrever)?;

    let mut ctx = Contexto::new(match opcoes.semente {
        Some(semente) => StdRng::seed_from_u64(semente),
        None => rand::make_rng(),
    });
    let mut preparados = Vec::with_capacity(arquivos.len());
    for (i, a) in arquivos.iter().enumerate() {
        preparados.push(preparar(
            receita,
            &a.caminho,
            &documentos[i],
            &cabecalhos[i],
            saidas[i].clone(),
            &mut ctx,
        )?);
    }

    for (bytes, info) in &preparados {
        std::fs::write(&info.saida, bytes).map_err(|e| Erro::io(&info.saida, e))?;
    }
    let relatorio = Relatorio {
        arquivos: preparados.into_iter().map(|(_, info)| info).collect(),
        caminho: caminho_relatorio,
    };
    std::fs::write(&relatorio.caminho, relatorio.markdown())
        .map_err(|e| Erro::io(&relatorio.caminho, e))?;
    Ok(relatorio)
}

pub(crate) fn cabecalho(doc: &Documento) -> Vec<String> {
    doc.registros
        .first()
        .map(|r| r.iter().map(|c| doc.valor(c).unwrap_or_default()).collect())
        .unwrap_or_default()
}

fn preparar(
    receita: &Receita,
    entrada: &Path,
    doc: &Documento,
    cabecalho: &[String],
    saida: PathBuf,
    ctx: &mut Contexto,
) -> Result<(Vec<u8>, RelatorioArquivo), Erro> {
    let mut trocas = Vec::new();
    let mut colunas = Vec::new();
    let mut ausentes = Vec::new();

    for cfg in &receita.colunas {
        let indices: Vec<usize> = cabecalho
            .iter()
            .enumerate()
            .filter(|(_, n)| **n == cfg.nome)
            .map(|(i, _)| i)
            .collect();
        let ci = match indices.as_slice() {
            [] => {
                ausentes.push(cfg.nome.clone());
                continue;
            }
            [ci] => *ci,
            _ => {
                return Err(Erro::ColunaAmbigua {
                    coluna: cfg.nome.clone(),
                    arquivo: entrada.to_path_buf(),
                });
            }
        };

        // Linhas irregulares (sem essa coluna) ficam como estão.
        let celulas: Vec<(usize, &Campo, Option<String>)> = doc
            .registros
            .iter()
            .enumerate()
            .skip(1)
            .filter_map(|(ri, r)| r.get(ci).map(|c| (ri, c, doc.valor(c))))
            .collect();
        let tipo = cfg
            .tipo
            .unwrap_or_else(|| tipos::inferir(celulas.iter().filter_map(|c| c.2.as_deref())));
        let valores: Vec<Option<String>> = celulas.iter().map(|c| c.2.clone()).collect();
        let resultados = tecnicas::transformar(cfg, tipo, doc.delimitador, &valores, ctx)?;

        let (mut tratados, mut nulos, mut ignorados) = (0, 0, 0);
        for ((ri, campo, valor), resultado) in celulas.iter().zip(resultados) {
            let novo = match resultado {
                Resultado::Manter if valor.is_none() => {
                    nulos += 1;
                    continue;
                }
                Resultado::Manter => {
                    ignorados += 1;
                    continue;
                }
                Resultado::Trocar(novo) => novo,
            };
            let bytes =
                doc.codificar(novo.as_deref(), campo)
                    .ok_or_else(|| Erro::NaoRepresentavel {
                        coluna: cfg.nome.clone(),
                        arquivo: entrada.to_path_buf(),
                        codificacao: doc.codificacao.nome(),
                    })?;
            trocas.push(Troca {
                registro: *ri,
                campo: ci,
                bytes,
            });
            tratados += 1;
        }
        colunas.push(RelatorioColuna {
            nome: cfg.nome.clone(),
            tipo,
            tecnica: cfg.tecnica,
            tratados,
            nulos,
            ignorados,
            colisoes: ctx.colisoes,
        });
    }

    let info = RelatorioArquivo {
        entrada: entrada.to_path_buf(),
        saida,
        codificacao: doc.codificacao.nome(),
        delimitador: doc.delimitador as char,
        registros: doc.registros.len().saturating_sub(1),
        colunas,
        ausentes,
    };
    Ok((doc.reescrever(trocas), info))
}

fn resolver_saida(a: &ArquivoEntrada, opcoes: &Opcoes) -> PathBuf {
    let base = opcoes.pasta_saida.clone().unwrap_or_else(|| {
        a.caminho
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    });
    match &a.saida {
        Some(s) if s.is_absolute() || s.parent().is_some_and(|p| !p.as_os_str().is_empty()) => {
            s.clone()
        }
        Some(s) => base.join(s),
        None => base.join(nome_padrao(&a.caminho)),
    }
}

fn nome_padrao(entrada: &Path) -> OsString {
    let mut nome = entrada.file_stem().unwrap_or_default().to_os_string();
    nome.push(SUFIXO_PADRAO);
    if let Some(ext) = entrada.extension() {
        nome.push(".");
        nome.push(ext);
    }
    nome
}

fn relatorio_padrao(primeira_saida: &Path) -> PathBuf {
    let mut nome = primeira_saida
        .file_stem()
        .unwrap_or_default()
        .to_os_string();
    nome.push(".relatorio.md");
    primeira_saida.with_file_name(nome)
}

/// Forma comparável de um caminho (absoluto; sem diferenciar maiúsculas no Windows).
fn identidade(caminho: &Path) -> PathBuf {
    let absoluto = caminho.canonicalize().unwrap_or_else(|_| {
        let pai = match caminho.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        match (pai.canonicalize(), caminho.file_name()) {
            (Ok(p), Some(nome)) => p.join(nome),
            _ => caminho.to_path_buf(),
        }
    });
    if cfg!(windows) {
        PathBuf::from(absoluto.to_string_lossy().to_lowercase())
    } else {
        absoluto
    }
}

fn validar_destinos(
    arquivos: &[ArquivoEntrada],
    saidas: &[PathBuf],
    relatorio: &Path,
    sobrescrever: bool,
) -> Result<(), Erro> {
    let entradas: HashSet<PathBuf> = arquivos.iter().map(|a| identidade(&a.caminho)).collect();
    let mut vistos = HashSet::new();
    for destino in saidas.iter().map(PathBuf::as_path).chain([relatorio]) {
        let id = identidade(destino);
        if entradas.contains(&id) {
            return Err(Erro::SaidaIgualEntrada(destino.to_path_buf()));
        }
        if !vistos.insert(id) {
            return Err(Erro::SaidaRepetida(destino.to_path_buf()));
        }
        if destino.exists() && !sobrescrever {
            return Err(Erro::SaidaExiste(destino.to_path_buf()));
        }
    }
    Ok(())
}
