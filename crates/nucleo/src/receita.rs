//! Receita (D24): a configuração reutilizável de uma execução, em TOML.
//!
//! Nunca contém chave, senha ou valores dos dados.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Erro, Idioma, ProblemaReceita, Tipo};

/// Versão atual do formato da receita.
pub const VERSAO_RECEITA: u32 = 1;

/// Configuração de uma execução.
///
/// ```toml
/// versao = 1
///
/// [[colunas]]
/// nome = "nome"
/// tecnica = "redacao"
/// simbolo = "*"          # opcional, padrão "*"
///
/// [[colunas]]
/// nome = "salario"
/// tecnica = "redacao"
/// substituir_por = "nulo" # "fixo" (padrão) ou "nulo", para números e datas
///
/// [[colunas]]
/// nome = "renda"
/// tecnica = "ruido"
/// percentual = 5          # ou absoluto = 100, ou desvio_padrao = 50
/// minimo = 0
///
/// [[colunas]]
/// nome = "idade"
/// tecnica = "temperar"
/// forma = "precisao"      # "precisao", "dispersao" ou "peso"
/// multiplo = 5
/// arredondamento = "abaixo"
///
/// [[colunas]]
/// nome = "cpf"
/// tecnica = "substituicao"
/// substituto = "cpf"      # "nome", "cpf", "cnpj" ou "mascara" (com mascara = "#######A")
/// consistente = true      # padrão
///
/// [[colunas]]
/// nome = "matricula"
/// tecnica = "cifra_reversivel"   # ou "cifra_irreversivel"
/// valores_curtos = "cifrar"      # ou "redigir"
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receita {
    pub versao: u32,
    /// Idioma em que a receita foi gravada (D30). Só informativo: chaves e valores do
    /// TOML são os mesmos em qualquer idioma, para a receita valer em qualquer interface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idioma: Option<Idioma>,
    /// Gravado pelo app quando há cifragem reversível (D17): como derivar e verificar a
    /// chave. **Nunca** contém a chave nem a senha. Necessário para Reverter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cifra: Option<CifraReceita>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colunas: Vec<ConfigColuna>,
}

/// Dados públicos da chave de uma execução com cifragem reversível.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CifraReceita {
    /// `"chave"` (chave aleatória exibida uma vez) ou `"senha"` (Argon2id).
    pub modo: ModoChave,
    /// Verificador da chave: permite recusar chave ou senha errada. Não revela a chave.
    pub verificador: String,
    /// Sal do Argon2id (hexadecimal), no modo senha.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memoria_kib: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iteracoes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paralelismo: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModoChave {
    Chave,
    Senha,
}

/// Tratamento de uma coluna, identificada pelo nome no cabeçalho.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigColuna {
    pub nome: String,
    pub tecnica: NomeTecnica,
    /// Força o tipo da coluna em vez de inferi-lo dos dados.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tipo: Option<Tipo>,
    /// Redação de texto: símbolo que substitui cada letra e dígito (padrão `*`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simbolo: Option<String>,
    /// Redação de número ou data: valor fixo (padrão) ou nulo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub substituir_por: Option<SubstituirPor>,
    /// Redação de número ou data com `substituir_por = "fixo"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valor_fixo: Option<String>,

    /// Ruído (D20): desvio máximo em % do valor (números).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percentual: Option<f64>,
    /// Ruído (D20): desvio máximo absoluto (números) ou em dias (datas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absoluto: Option<f64>,
    /// Ruído (D20): desvio padrão de uma normal (números; dias para datas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desvio_padrao: Option<f64>,
    /// Ruído: limite inferior opcional do resultado (números).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimo: Option<f64>,
    /// Ruído: limite superior opcional do resultado (números).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximo: Option<f64>,

    /// Temperar (D21): qual forma aplicar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forma: Option<FormaTemperar>,
    /// Temperar / precisão (números): arredonda para múltiplos deste valor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multiplo: Option<f64>,
    /// Temperar / precisão (números): ao múltiplo mais próximo (padrão) ou abaixo (faixas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arredondamento: Option<Arredondamento>,
    /// Temperar / precisão (datas): trunca para o primeiro dia do mês ou do ano.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncar: Option<Truncar>,
    /// Temperar / dispersão ou peso: o fator aplicado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fator: Option<f64>,

    /// Substituição (D6): que tipo de valor fictício gerar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub substituto: Option<Substituto>,
    /// Substituição (D13): o mesmo original vira sempre o mesmo substituto na execução
    /// (padrão: sim).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consistente: Option<bool>,
    /// Substituição (D37): colunas com o mesmo substituto e o mesmo grupo compartilham a
    /// consistência, inclusive entre arquivos. Padrão: um grupo único por substituto
    /// (colunas ligadas). Use nomes diferentes para desligar a ligação.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grupo: Option<String>,
    /// Substituição com `substituto = "mascara"` (D16): `#` dígito, `A` maiúscula,
    /// `a` minúscula, `*` letra ou dígito, `[ABC]`/`[A-F]` conjunto, `\x` literal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mascara: Option<String>,

    /// Cifragem reversível (D35): o que fazer com valores de menos de 1 milhão de
    /// possibilidades numa coluna que passa no limite — cifrar mesmo assim (padrão,
    /// proteção fraca) ou redigir (não reversíveis).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valores_curtos: Option<ValoresCurtos>,
}

/// A ligação de consistência de uma coluna (D13, D37, D46): colunas com a mesma ligação
/// recebem o mesmo resultado para o mesmo valor, inclusive entre arquivos.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Ligacao {
    tecnica: NomeTecnica,
    substituto: Option<Substituto>,
    grupo: String,
}

impl Ligacao {
    /// O grupo da ligação (da receita, ou a máscara na substituição por máscara).
    pub(crate) fn grupo(&self) -> &str {
        &self.grupo
    }
}

impl ConfigColuna {
    /// A ligação da coluna, ou `None` se ela não compartilha resultados com outras.
    ///
    /// Substituição consistente: sem `grupo`, ficam ligadas as colunas com o mesmo
    /// substituto (e, com máscara, a mesma máscara). Cifragens: sem `grupo`, ficam
    /// ligadas todas as da mesma cifragem (a reversível é sempre consistente).
    pub fn ligacao(&self) -> Option<Ligacao> {
        let consistente = self.consistente.unwrap_or(true);
        let grupo = || self.grupo.clone().unwrap_or_default();
        match self.tecnica {
            NomeTecnica::Substituicao if consistente => Some(Ligacao {
                tecnica: self.tecnica,
                substituto: Some(self.substituto?),
                grupo: self
                    .grupo
                    .clone()
                    .or_else(|| self.mascara.clone())
                    .unwrap_or_default(),
            }),
            NomeTecnica::CifraReversivel => Some(Ligacao {
                tecnica: self.tecnica,
                substituto: None,
                grupo: grupo(),
            }),
            NomeTecnica::CifraIrreversivel if consistente => Some(Ligacao {
                tecnica: self.tecnica,
                substituto: None,
                grupo: grupo(),
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValoresCurtos {
    #[default]
    Cifrar,
    Redigir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NomeTecnica {
    /// D8: letras e dígitos viram um símbolo fixo (texto); valor fixo ou nulo (número, data).
    Redacao,
    /// D7: os valores da coluna são permutados entre as linhas; nulos ficam no lugar.
    Embaralhamento,
    /// D9/D20: desvio aleatório em números e datas.
    Ruido,
    /// D10/D21: ruído direcionado — reduzir precisão, reescalar dispersão, aplicar peso.
    Temperar,
    /// D6: valor fictício e plausível, gerado por regras. Irreversível.
    Substituicao,
    /// D4: FF1 preservando o formato; recuperável com a chave pelo Reverter.
    CifraReversivel,
    /// D5: mesma cifra com chave aleatória descartada; não recuperável.
    CifraIrreversivel,
}

impl NomeTecnica {
    /// Todas as técnicas, na ordem em que a interface as oferece.
    pub const TODAS: [NomeTecnica; 7] = [
        NomeTecnica::Redacao,
        NomeTecnica::Embaralhamento,
        NomeTecnica::Ruido,
        NomeTecnica::Temperar,
        NomeTecnica::Substituicao,
        NomeTecnica::CifraReversivel,
        NomeTecnica::CifraIrreversivel,
    ];

    /// Se a técnica se aplica a colunas do tipo (D53): redação e embaralhamento em
    /// todos; ruído e temperar em números e datas; substituição e cifragens em texto e
    /// inteiro. Fora disso, a execução recusa com [`Erro::TecnicaIncompativel`].
    pub fn aceita(self, tipo: Tipo) -> bool {
        match self {
            NomeTecnica::Redacao | NomeTecnica::Embaralhamento => true,
            NomeTecnica::Ruido | NomeTecnica::Temperar => tipo != Tipo::Texto,
            NomeTecnica::Substituicao
            | NomeTecnica::CifraReversivel
            | NomeTecnica::CifraIrreversivel => matches!(tipo, Tipo::Texto | Tipo::Inteiro),
        }
    }

    pub fn nome(self) -> &'static str {
        match self {
            NomeTecnica::Redacao => "redação",
            NomeTecnica::Embaralhamento => "embaralhamento entre linhas",
            NomeTecnica::Ruido => "injeção de ruído",
            NomeTecnica::Temperar => "temperar",
            NomeTecnica::Substituicao => "substituição por lógicas",
            NomeTecnica::CifraReversivel => "cifragem reversível",
            NomeTecnica::CifraIrreversivel => "cifragem irreversível",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Substituto {
    /// Nome de pessoa (D14): partes, partículas, caixa, acentos e gênero preservados.
    Nome,
    /// CPF com dígitos verificadores sempre errados (D15).
    Cpf,
    /// CNPJ (numérico ou alfanumérico) com dígitos verificadores sempre errados (D15).
    Cnpj,
    /// Valor gerado conforme uma máscara da coluna (D16), ex.: `#######A`.
    Mascara,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormaTemperar {
    /// Arredondar números a múltiplos, ou truncar datas.
    Precisao,
    /// Aproximar (fator < 1) ou afastar (fator > 1) os valores da média.
    Dispersao,
    /// Multiplicar os valores por um fator.
    Peso,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arredondamento {
    #[default]
    Proximo,
    /// Para baixo: agrupa em faixas representadas pelo limite inferior (ex.: 37 → 35).
    Abaixo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Truncar {
    Mes,
    Ano,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubstituirPor {
    #[default]
    Fixo,
    Nulo,
}

impl Receita {
    /// Receita sem nenhuma coluna tratada: a execução devolve os arquivos idênticos.
    pub fn vazia() -> Self {
        Receita {
            versao: VERSAO_RECEITA,
            idioma: None,
            cifra: None,
            colunas: Vec::new(),
        }
    }

    pub fn de_toml(texto: &str) -> Result<Self, Erro> {
        let receita = ler_toml(texto)?;
        if receita.versao != VERSAO_RECEITA {
            return Err(Erro::VersaoReceita(receita.versao));
        }
        let mut vistos = HashSet::new();
        for coluna in &receita.colunas {
            if !vistos.insert(coluna.nome.as_str()) {
                return Err(Erro::ColunaRepetidaNaReceita(coluna.nome.clone()));
            }
        }
        Ok(receita)
    }

    pub fn carregar(caminho: &Path) -> Result<Self, Erro> {
        let texto = std::fs::read_to_string(caminho).map_err(|e| Erro::io(caminho, e))?;
        Self::de_toml(&texto)
    }

    /// O TOML da receita, com um cabeçalho comentado no idioma da receita (padrão:
    /// português).
    pub fn para_toml(&self) -> String {
        let cabecalho = self.idioma.unwrap_or_default().escolher(
            "# Receita do pii-veil: configuração reutilizável de um tratamento.\n\
             # Não contém chave, senha nem valores dos dados. É necessária para reverter.\n\
             # Chaves e valores são identificadores fixos, válidos em qualquer idioma.\n\n",
            "# pii-veil recipe: reusable configuration of a treatment.\n\
             # It holds no key, passphrase or data values. It is required to revert.\n\
             # Keys and values are fixed identifiers (in Portuguese), valid in any language.\n\n",
        );
        let corpo = toml::to_string_pretty(self).expect("a receita sempre é serializável");
        format!("{cabecalho}{corpo}")
    }
}

/// Lê o TOML da receita. A mensagem do `toml` cita a linha do arquivo — que pode ser de
/// um arquivo de dados escolhido por engano —, então só a posição e o tipo de problema
/// são guardados (D32).
fn ler_toml(texto: &str) -> Result<Receita, Erro> {
    let erro = match toml::from_str::<toml::Table>(texto) {
        Err(e) => (ProblemaReceita::Sintaxe, e),
        Ok(_) => match toml::from_str::<Receita>(texto) {
            Ok(receita) => return Ok(receita),
            Err(e) => (problema_de_estrutura(e.message()), e),
        },
    };
    let (problema, e) = erro;
    let (linha, coluna) = match e.span() {
        Some(trecho) => {
            let antes = texto.get(..trecho.start).unwrap_or(texto);
            let linha = antes.matches('\n').count() + 1;
            let coluna = antes.rsplit('\n').next().unwrap_or("").chars().count() + 1;
            (Some(linha), Some(coluna))
        }
        None => (None, None),
    };
    Err(Erro::Receita {
        problema,
        linha,
        coluna,
    })
}

/// O tipo de problema, pelas mensagens padronizadas do serde (o texto em si é descartado).
fn problema_de_estrutura(mensagem: &str) -> ProblemaReceita {
    if mensagem.starts_with("unknown field") {
        ProblemaReceita::CampoDesconhecido
    } else if mensagem.starts_with("missing field") {
        ProblemaReceita::CampoAusente
    } else {
        ProblemaReceita::ValorInvalido
    }
}
