//! Operação Inspecionar (D23, D28): descreve as colunas de cada arquivo e aponta as
//! suspeitas de PII. Só nomes, tipos e contagens — nunca valores dos dados (D32).

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::tabela::Arquivo;
use crate::tipos::{self, Tipo};
use crate::{Erro, Perda, cifra, deteccao, mascara};

/// Quantos valores não nulos de cada coluna entram na detecção por conteúdo.
const AMOSTRA: usize = 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct Inspecao {
    pub arquivos: Vec<InspecaoArquivo>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InspecaoArquivo {
    pub caminho: PathBuf,
    pub codificacao: &'static str,
    /// Delimitador do CSV/TSV (`None` em Parquet e XLSX).
    pub delimitador: Option<char>,
    /// XLSX: o que se perderá se o arquivo for regravado (D12).
    pub perdas: Vec<Perda>,
    /// Registros de dados (sem o cabeçalho).
    pub registros: usize,
    pub colunas: Vec<InspecaoColuna>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InspecaoColuna {
    pub nome: String,
    /// Aba (XLSX).
    pub aba: Option<String>,
    /// Tipo inferido — o mesmo que Executar usaria sem `tipo` na receita.
    pub tipo: Tipo,
    pub nulos: usize,
    pub suspeita: Option<Suspeita>,
    /// Máscara sugerida para substituição (D16), em colunas de texto cujos valores têm
    /// quase todos o mesmo comprimento. Ex.: `#######A`, `###.###.###-##`.
    pub mascara_sugerida: Option<String>,
    /// Cifragem reversível bloqueada (D19): a maioria dos valores tem menos de 1 milhão
    /// de possibilidades. Só se aplica a colunas de texto ou inteiras.
    pub cifra_reversivel_bloqueada: bool,
    /// Valores não nulos com menos de 1 milhão de possibilidades (D35): fracos se
    /// cifrados de forma reversível. Só conta em colunas de texto ou inteiras.
    pub valores_curtos: usize,
    /// Os valores da coluna, para a Prévia da interface. `Debug` não os mostra (D32).
    pub valores: Valores,
}

/// Os valores de uma coluna, um por registro de dados, na ordem do arquivo (`None` =
/// nulo, ou célula ausente numa linha irregular). Clonar é barato (compartilhado).
///
/// Nunca aparecem em `Debug`, para não vazarem em logs (D32).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Valores(Arc<Vec<Option<String>>>);

impl Valores {
    /// Quantos registros a coluna tem.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// O valor do registro `linha` (a partir de 0); `None` se nulo ou fora do arquivo.
    pub fn get(&self, linha: usize) -> Option<&str> {
        self.0.get(linha).and_then(Option::as_deref)
    }

    /// Os `n` primeiros valores (ou todos, se houver menos), ex.: para o "antes → depois".
    pub fn primeiros(&self, n: usize) -> Vec<Option<String>> {
        self.0[..n.min(self.0.len())].to_vec()
    }
}

impl fmt::Debug for Valores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Valores({} registros, ***)", self.0.len())
    }
}

/// Por que a coluna parece conter PII. É uma sugestão: a decisão é do usuário.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suspeita {
    pub categoria: Categoria,
    pub pelo_nome: bool,
    pub pelo_conteudo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Categoria {
    NomePessoa,
    Cpf,
    Cnpj,
    Rg,
    Email,
    Telefone,
    Cep,
    Endereco,
    DataNascimento,
    /// Identificador com padrão fixo (matrícula, prontuário, cartão SUS…).
    Identificador,
}

impl Categoria {
    pub fn nome(self) -> &'static str {
        match self {
            Categoria::NomePessoa => "nome de pessoa",
            Categoria::Cpf => "CPF",
            Categoria::Cnpj => "CNPJ",
            Categoria::Rg => "RG",
            Categoria::Email => "e-mail",
            Categoria::Telefone => "telefone",
            Categoria::Cep => "CEP",
            Categoria::Endereco => "endereço",
            Categoria::DataNascimento => "data de nascimento",
            Categoria::Identificador => "identificador com padrão fixo",
        }
    }
}

/// Inspeciona os arquivos sem alterar nada.
pub fn inspecionar(caminhos: &[PathBuf]) -> Result<Inspecao, Erro> {
    if caminhos.is_empty() {
        return Err(Erro::SemArquivos);
    }
    let mut arquivos = Vec::with_capacity(caminhos.len());
    for caminho in caminhos {
        let arquivo = Arquivo::ler(caminho)?;
        arquivos.push(InspecaoArquivo {
            caminho: caminho.clone(),
            codificacao: arquivo.codificacao,
            delimitador: arquivo.delimitador.map(char::from),
            perdas: arquivo.perdas.clone(),
            registros: arquivo.registros(),
            colunas: (0..arquivo.abas.len())
                .flat_map(|ai| inspecionar_colunas(&arquivo, ai))
                .collect(),
        });
    }
    Ok(Inspecao { arquivos })
}

fn inspecionar_colunas(arquivo: &Arquivo, ai: usize) -> Vec<InspecaoColuna> {
    let aba = &arquivo.abas[ai];
    aba.cabecalho
        .iter()
        .enumerate()
        .map(|(ci, nome)| {
            let celulas = &aba.colunas[ci];
            let presentes: Vec<&str> = celulas.iter().filter_map(|c| c.valor.as_deref()).collect();
            let tipo = aba.tipos[ci].unwrap_or_else(|| tipos::inferir(presentes.iter().copied()));
            let amostra = &presentes[..presentes.len().min(AMOSTRA)];
            let curtos = if matches!(tipo, Tipo::Texto | Tipo::Inteiro) {
                presentes
                    .iter()
                    .filter(|v| cifra::curto(v, tipo == Tipo::Inteiro))
                    .count()
            } else {
                0
            };
            InspecaoColuna {
                suspeita: suspeita(nome, amostra, tipo),
                cifra_reversivel_bloqueada: curtos * 2 > presentes.len(),
                valores_curtos: curtos,
                mascara_sugerida: (tipo == Tipo::Texto)
                    .then(|| mascara::sugerir(amostra))
                    .flatten(),
                nulos: celulas.len() - presentes.len(),
                valores: Valores(Arc::new(arquivo.valores_por_registro(ai, ci))),
                nome: nome.clone(),
                aba: aba.nome.clone(),
                tipo,
            }
        })
        .collect()
}

fn suspeita(nome: &str, amostra: &[&str], tipo: Tipo) -> Option<Suspeita> {
    let pelo_nome = deteccao::por_nome(nome);
    let pelo_conteudo = deteccao::por_conteudo(amostra, tipo);
    // O conteúdo é mais específico; o nome desempata quando o conteúdo não diz nada.
    let categoria = pelo_conteudo.or(pelo_nome)?;
    Some(Suspeita {
        categoria,
        pelo_nome: pelo_nome == Some(categoria),
        pelo_conteudo: pelo_conteudo == Some(categoria),
    })
}
