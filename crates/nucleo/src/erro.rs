use std::path::{Path, PathBuf};

use crate::Tipo;

/// Erros do núcleo.
///
/// Nenhuma variante carrega valores dos dados (D32): só caminhos, nomes de colunas,
/// parâmetros da receita e contagens.
#[derive(Debug, thiserror::Error)]
pub enum Erro {
    #[error("não foi possível acessar {caminho}: {fonte}")]
    Io {
        caminho: PathBuf,
        #[source]
        fonte: std::io::Error,
    },

    /// Receita que não pôde ser lida. Só diz onde e que tipo de problema há — nunca o
    /// texto do arquivo, que pode ser um arquivo de dados escolhido por engano (D32).
    #[error("receita inválida{}: {problema}", local(*.linha, *.coluna))]
    Receita {
        problema: ProblemaReceita,
        /// Linha e coluna (a partir de 1) do problema no arquivo, quando conhecidas.
        linha: Option<usize>,
        coluna: Option<usize>,
    },

    #[error("versão de receita não suportada: {0} (esperada: {esperada})", esperada = crate::VERSAO_RECEITA)]
    VersaoReceita(u32),

    #[error("a coluna \"{0}\" aparece mais de uma vez na receita")]
    ColunaRepetidaNaReceita(String),

    #[error("a coluna \"{0}\" da receita não existe em nenhum dos arquivos")]
    ColunaNaoEncontrada(String),

    #[error("a coluna \"{coluna}\" aparece mais de uma vez no cabeçalho de {arquivo}")]
    ColunaAmbigua { coluna: String, arquivo: PathBuf },

    #[error(
        "coluna \"{coluna}\": o símbolo de redação deve ser um único caractere visível, diferente do delimitador e de aspas"
    )]
    SimboloInvalido { coluna: String },

    #[error("coluna \"{coluna}\": o valor fixo informado não é um valor do tipo {t}", t = .tipo.nome())]
    ValorFixoInvalido { coluna: String, tipo: Tipo },

    #[error("coluna \"{coluna}\": o parâmetro \"{parametro}\" não se aplica a colunas do tipo {t}", t = .tipo.nome())]
    ParametroNaoAplicavel {
        coluna: String,
        parametro: &'static str,
        tipo: Tipo,
    },

    #[error("coluna \"{coluna}\": a técnica {tecnica} não se aplica a colunas do tipo {t}", t = .tipo.nome())]
    TecnicaIncompativel {
        coluna: String,
        tecnica: &'static str,
        tipo: Tipo,
    },

    #[error("coluna \"{coluna}\": o parâmetro \"{parametro}\" não pertence à técnica {tecnica}")]
    ParametroDeOutraTecnica {
        coluna: String,
        parametro: &'static str,
        tecnica: &'static str,
    },

    #[error("coluna \"{coluna}\": falta o parâmetro {parametro}")]
    ParametroObrigatorio {
        coluna: String,
        parametro: &'static str,
    },

    #[error("coluna \"{coluna}\": parâmetro \"{parametro}\" inválido: {motivo}")]
    ParametroInvalido {
        coluna: String,
        parametro: &'static str,
        motivo: &'static str,
    },

    #[error(
        "coluna \"{coluna}\" em {arquivo}: o novo valor não pode ser representado na codificação {codificacao} do arquivo"
    )]
    NaoRepresentavel {
        coluna: String,
        arquivo: PathBuf,
        codificacao: &'static str,
    },

    #[error("a saída {0} é um dos arquivos de entrada; o original nunca é sobrescrito")]
    SaidaIgualEntrada(PathBuf),

    #[error("a saída {0} já existe (use a opção de sobrescrever para substituí-la)")]
    SaidaExiste(PathBuf),

    #[error("dois arquivos teriam a mesma saída: {0}")]
    SaidaRepetida(PathBuf),

    #[error("nenhum arquivo de entrada informado")]
    SemArquivos,

    #[error(
        "coluna \"{coluna}\": cifragem reversível bloqueada — a maioria dos valores tem menos de 1 milhão de possibilidades (D19). Use substituição, redação ou embaralhamento"
    )]
    DominioPequeno { coluna: String },

    #[error("chave ou senha incorreta para esta receita; nada foi gravado")]
    SegredoIncorreto,

    #[error("para reverter, informe a chave ou a senha usada no tratamento")]
    SegredoAusente,

    #[error("esta receita foi cifrada com {esperado}; informe {esperado}")]
    ModoDeSegredo { esperado: &'static str },

    #[error("a chave deve ter 64 dígitos hexadecimais (hífens e espaços são ignorados)")]
    ChaveInvalida,

    #[error("a senha não pode ser vazia")]
    SenhaVazia,

    #[error(
        "{0}: formato não suportado (use CSV/TSV, Parquet ou planilhas .xlsx, .xlsm, .xlsb, .xls ou .ods)"
    )]
    FormatoNaoSuportado(PathBuf),

    #[error(
        "{0}: o arquivo parece ser uma página HTML/XML com extensão de planilha; abra no Excel e salve como .xlsx ou .csv"
    )]
    FormatoHtml(PathBuf),

    #[error("{arquivo}: arquivo {formato} inválido ou corrompido")]
    FormatoInvalido {
        arquivo: PathBuf,
        formato: &'static str,
    },

    #[error("coluna \"{coluna}\" em {arquivo}: o novo valor não cabe no tipo nativo da coluna")]
    ValorForaDoTipo { coluna: String, arquivo: PathBuf },

    #[error(
        "coluna \"{coluna}\" em {arquivo}: o tipo desta coluna (composto) não pode ser tratado"
    )]
    ColunaNaoSuportada { coluna: String, arquivo: PathBuf },

    #[error(
        "a receita não tem a seção [cifra]: use a receita gravada pelo pii-veil junto com o arquivo tratado"
    )]
    ReceitaSemCifra,
}

/// O tipo de problema de uma receita inválida.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
pub enum ProblemaReceita {
    #[error("o arquivo não é um TOML válido")]
    Sintaxe,
    #[error("há um campo desconhecido")]
    CampoDesconhecido,
    #[error("falta um campo obrigatório")]
    CampoAusente,
    #[error("um valor não é do tipo esperado ou não está entre os aceitos")]
    ValorInvalido,
    #[error("parâmetros de senha inválidos na seção [cifra]")]
    ParametrosDeSenha,
}

fn local(linha: Option<usize>, coluna: Option<usize>) -> String {
    match (linha, coluna) {
        (Some(l), Some(c)) => format!(" (linha {l}, coluna {c})"),
        (Some(l), None) => format!(" (linha {l})"),
        _ => String::new(),
    }
}

impl Erro {
    pub(crate) fn io(caminho: &Path, fonte: std::io::Error) -> Self {
        Erro::Io {
            caminho: caminho.to_path_buf(),
            fonte,
        }
    }

    /// Receita inválida sem posição conhecida.
    pub(crate) fn receita(problema: ProblemaReceita) -> Self {
        Erro::Receita {
            problema,
            linha: None,
            coluna: None,
        }
    }
}
