//! Heurísticas de detecção de colunas suspeitas de PII (D23): pelo nome da coluna e
//! pelo conteúdo de uma amostra. São só sugestões — a decisão é sempre do usuário.

use std::collections::HashSet;

use crate::documentos::{cnpj_valido, cpf_valido};
use crate::inspecionar::Categoria;
use crate::tipos::Tipo;

/// Fração mínima da amostra que precisa casar com um padrão de conteúdo.
const LIMIAR: f64 = 0.6;
/// Para nomes de pessoa, basta que esta fração comece com um primeiro nome comum
/// (nomes incomuns e vícios de digitação são frequentes).
const LIMIAR_NOME: f64 = 0.3;

pub(crate) fn sem_acentos(texto: &str) -> String {
    texto
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            outro => outro,
        })
        .collect()
}

fn tokens_do_nome(coluna: &str) -> Vec<String> {
    // camelCase → snake_case antes de separar.
    let mut separado = String::new();
    let mut anterior_minuscula = false;
    for c in coluna.chars() {
        if c.is_uppercase() && anterior_minuscula {
            separado.push('_');
        }
        anterior_minuscula = c.is_lowercase();
        separado.extend(c.to_lowercase());
    }
    sem_acentos(&separado)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// Categoria sugerida pelo nome da coluna.
pub(crate) fn por_nome(coluna: &str) -> Option<Categoria> {
    let t = tokens_do_nome(coluna);
    let tem = |lista: &[&str]| t.iter().any(|x| lista.contains(&x.as_str()));
    let regras: [(&[&str], Categoria); 9] = [
        (&["cpf"], Categoria::Cpf),
        (&["cnpj"], Categoria::Cnpj),
        (&["email", "mail"], Categoria::Email),
        (
            &[
                "telefone", "tel", "fone", "celular", "cel", "whatsapp", "phone", "mobile",
            ],
            Categoria::Telefone,
        ),
        (&["cep", "zip", "zipcode", "postal"], Categoria::Cep),
        (&["rg", "identidade"], Categoria::Rg),
        (
            &[
                "nascimento",
                "nasc",
                "aniversario",
                "birth",
                "birthday",
                "birthdate",
                "dob",
            ],
            Categoria::DataNascimento,
        ),
        (
            &[
                "matricula",
                "prontuario",
                "cns",
                "sus",
                "passaporte",
                "cnh",
                "pis",
                "nis",
                "pasep",
                "renavam",
                "passport",
            ],
            Categoria::Identificador,
        ),
        (
            &["endereco", "logradouro", "address", "rua"],
            Categoria::Endereco,
        ),
    ];
    if let Some((_, categoria)) = regras.iter().find(|(lista, _)| tem(lista)) {
        return Some(*categoria);
    }
    let nao_pessoa = [
        "cidade",
        "municipio",
        "estado",
        "uf",
        "pais",
        "empresa",
        "fantasia",
        "produto",
        "exame",
        "arquivo",
        "coluna",
        "campo",
        "id",
        "cod",
        "codigo",
        "crm",
        "num",
        "numero",
    ];
    let pessoa_explicita = ["nome", "name", "sobrenome", "surname", "fullname"];
    let pessoa_por_papel = [
        "medico",
        "medica",
        "responsavel",
        "mae",
        "pai",
        "titular",
        "contato",
    ];
    if (tem(&pessoa_explicita) || tem(&pessoa_por_papel)) && !tem(&nao_pessoa) {
        return Some(Categoria::NomePessoa);
    }
    None
}

/// Categoria sugerida pelo conteúdo (amostra de valores não nulos).
pub(crate) fn por_conteudo(valores: &[&str], tipo: Tipo) -> Option<Categoria> {
    let n = valores.len();
    // Datas só são PII pelo nome da coluna (ex.: nascimento): o conteúdo não distingue
    // uma data de nascimento de uma data de exame.
    if n == 0 || tipo == Tipo::Data {
        return None;
    }
    let fracao =
        |f: &dyn Fn(&str) -> bool| valores.iter().filter(|v| f(v.trim())).count() as f64 / n as f64;
    if fracao(&eh_email) >= LIMIAR {
        return Some(Categoria::Email);
    }
    if fracao(&eh_cnpj) >= LIMIAR {
        return Some(Categoria::Cnpj);
    }
    if fracao(&eh_cpf) >= LIMIAR {
        return Some(Categoria::Cpf);
    }
    // CPF e CNPJ só com dígitos podem ter sido inferidos como inteiros; os demais
    // padrões só fazem sentido em texto.
    if tipo != Tipo::Texto {
        return None;
    }
    if fracao(&eh_cep) >= LIMIAR {
        return Some(Categoria::Cep);
    }
    if fracao(&eh_telefone) >= LIMIAR {
        return Some(Categoria::Telefone);
    }
    if eh_identificador(valores) {
        return Some(Categoria::Identificador);
    }
    if fracao(&comeca_com_nome_comum) >= LIMIAR_NOME {
        return Some(Categoria::NomePessoa);
    }
    None
}

fn so(valor: &str, permitidos: &str) -> bool {
    valor
        .chars()
        .all(|c| c.is_ascii_digit() || permitidos.contains(c))
}

fn qtd_digitos(valor: &str) -> usize {
    valor.chars().filter(char::is_ascii_digit).count()
}

/// Mesmo formato que `molde`, onde `#` é dígito e o resto é literal.
fn casa(valor: &str, molde: &str) -> bool {
    valor.len() == molde.len()
        && valor.bytes().zip(molde.bytes()).all(|(v, m)| match m {
            b'#' => v.is_ascii_digit(),
            _ => v == m,
        })
}

fn eh_email(v: &str) -> bool {
    match v.split_once('@') {
        Some((antes, depois)) => {
            !antes.is_empty()
                && !depois.is_empty()
                && !depois.contains('@')
                && !v.chars().any(char::is_whitespace)
        }
        None => false,
    }
}

fn eh_cpf(v: &str) -> bool {
    if !so(v, ".- ") {
        return false;
    }
    let d = qtd_digitos(v);
    // Formatado, válido, ou formatado com um dígito a mais/menos (vício).
    casa(v, "###.###.###-##")
        || (d == 11 && cpf_valido(v))
        || ((10..=12).contains(&d) && v.contains('.') && v.contains('-'))
}

fn eh_cnpj(v: &str) -> bool {
    so(v, "./- ") && (casa(v, "##.###.###/####-##") || (qtd_digitos(v) == 14 && cnpj_valido(v)))
}

fn eh_cep(v: &str) -> bool {
    casa(v, "#####-###") || casa(v, "##.###-###")
}

fn eh_telefone(v: &str) -> bool {
    let d = qtd_digitos(v);
    so(v, "()+- ")
        && (8..=13).contains(&d)
        && v.contains(['(', '-', ' ', '+'])
        && !eh_cpf(v)
        && !eh_cep(v)
}

/// Códigos de tamanho fixo, alfanuméricos, quase todos distintos (ex.: matrícula
/// `4829173K`). Inteiros puros ficam de fora: costumam ser chaves internas.
fn eh_identificador(valores: &[&str]) -> bool {
    if valores.len() < 3 {
        return false;
    }
    let primeiro = valores[0].trim().chars().count();
    let forma_fixa = valores.iter().all(|v| {
        let v = v.trim();
        v.chars().count() == primeiro
            && v.chars().all(char::is_alphanumeric)
            && v.chars().any(|c| c.is_ascii_digit())
    });
    let distintos: HashSet<&str> = valores.iter().map(|v| v.trim()).collect();
    primeiro >= 6 && forma_fixa && distintos.len() as f64 >= 0.9 * valores.len() as f64
}

const PARTICULAS: [&str; 10] = [
    "da", "de", "do", "das", "dos", "e", "dr", "dra", "sr", "sra",
];

fn comeca_com_nome_comum(v: &str) -> bool {
    let normalizado = sem_acentos(&v.to_lowercase());
    normalizado
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| !c.is_alphanumeric()))
        .find(|t| !t.is_empty() && !PARTICULAS.contains(t))
        .is_some_and(|t| NOMES_COMUNS.contains(&t))
}

/// Primeiros nomes frequentes no Brasil (minúsculos, sem acento). Lista curta, só para
/// a heurística de detecção — não é a matriz de geração de nomes fictícios (D14).
const NOMES_COMUNS: &[&str] = &[
    "maria",
    "ana",
    "francisca",
    "antonia",
    "adriana",
    "juliana",
    "marcia",
    "fernanda",
    "patricia",
    "aline",
    "sandra",
    "camila",
    "amanda",
    "bruna",
    "jessica",
    "leticia",
    "julia",
    "luciana",
    "vanessa",
    "mariana",
    "gabriela",
    "vera",
    "larissa",
    "claudia",
    "beatriz",
    "luana",
    "rita",
    "sonia",
    "renata",
    "eliane",
    "josefa",
    "simone",
    "natalia",
    "cristiane",
    "carla",
    "debora",
    "rosangela",
    "jaqueline",
    "rosa",
    "daniela",
    "aparecida",
    "marlene",
    "terezinha",
    "raimunda",
    "andreia",
    "fabiana",
    "lucia",
    "raquel",
    "ivone",
    "isabela",
    "helena",
    "carolina",
    "tatiana",
    "elaine",
    "silvia",
    "sabrina",
    "priscila",
    "monica",
    "regina",
    "angela",
    "kelly",
    "bianca",
    "alice",
    "laura",
    "sofia",
    "valentina",
    "manuela",
    "heloisa",
    "giovana",
    "joana",
    "paula",
    "cecilia",
    "lara",
    "yasmin",
    "isadora",
    "jose",
    "joao",
    "antonio",
    "francisco",
    "carlos",
    "paulo",
    "pedro",
    "lucas",
    "luiz",
    "marcos",
    "luis",
    "gabriel",
    "rafael",
    "daniel",
    "marcelo",
    "bruno",
    "eduardo",
    "felipe",
    "raimundo",
    "rodrigo",
    "manoel",
    "manuel",
    "mateus",
    "matheus",
    "andre",
    "fernando",
    "fabio",
    "leonardo",
    "gustavo",
    "guilherme",
    "leandro",
    "tiago",
    "thiago",
    "anderson",
    "ricardo",
    "marcio",
    "jorge",
    "sebastiao",
    "alexandre",
    "roberto",
    "edson",
    "diego",
    "vitor",
    "victor",
    "sergio",
    "claudio",
    "joaquim",
    "renato",
    "igor",
    "henrique",
    "otavio",
    "nelson",
    "miguel",
    "arthur",
    "davi",
    "heitor",
    "bernardo",
    "samuel",
    "enzo",
    "murilo",
    "caio",
    "vinicius",
    "julio",
    "cesar",
    "alex",
    "wellington",
    "wagner",
    "geraldo",
    "benedito",
    "luciano",
];
