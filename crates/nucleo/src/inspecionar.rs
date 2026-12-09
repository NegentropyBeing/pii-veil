//! Operação Inspecionar (D23, D28): descreve as colunas de cada arquivo e aponta as
//! suspeitas de PII. Só nomes, tipos e contagens — nunca valores dos dados (D32).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::tabela::{Aba, Arquivo};
use crate::tipos::{self, Tipo};
use crate::{Erro, cifra, deteccao, mascara};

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
    pub perdas: Vec<String>,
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
            colunas: arquivo.abas.iter().flat_map(inspecionar_colunas).collect(),
        });
    }
    Ok(Inspecao { arquivos })
}

fn inspecionar_colunas(aba: &Aba) -> Vec<InspecaoColuna> {
    aba.cabecalho
        .iter()
        .enumerate()
        .map(|(ci, nome)| {
            let celulas = &aba.colunas[ci];
            let presentes: Vec<&str> = celulas.iter().filter_map(|c| c.valor.as_deref()).collect();
            let tipo = aba.tipos[ci].unwrap_or_else(|| tipos::inferir(presentes.iter().copied()));
            let amostra = &presentes[..presentes.len().min(AMOSTRA)];
            InspecaoColuna {
                suspeita: suspeita(nome, amostra, tipo),
                cifra_reversivel_bloqueada: matches!(tipo, Tipo::Texto | Tipo::Inteiro)
                    && presentes
                        .iter()
                        .filter(|v| cifra::curto(v, tipo == Tipo::Inteiro))
                        .count()
                        * 2
                        > presentes.len(),
                mascara_sugerida: (tipo == Tipo::Texto)
                    .then(|| mascara::sugerir(amostra))
                    .flatten(),
                nulos: celulas.len() - presentes.len(),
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
