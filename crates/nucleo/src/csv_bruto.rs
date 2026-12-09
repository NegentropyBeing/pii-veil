//! Leitura e reescrita de CSV/TSV preservando os bytes originais.
//!
//! O arquivo nunca é reserializado: guardamos a posição (em bytes) de cada campo e,
//! na saída, copiamos o original trocando apenas os campos tratados. Assim, colunas não
//! tratadas, aspas, fins de linha (CRLF/LF/CR), BOM, linhas irregulares e codificação
//! permanecem exatamente como estavam (D3).

use encoding_rs::WINDOWS_1252;

/// Codificação do arquivo: UTF-8 quando os bytes são UTF-8 válido; caso contrário,
/// Windows-1252 (padrão de CSVs exportados pelo Excel em português).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Codificacao {
    Utf8,
    Windows1252,
}

impl Codificacao {
    pub(crate) fn nome(self) -> &'static str {
        match self {
            Codificacao::Utf8 => "UTF-8",
            Codificacao::Windows1252 => "Windows-1252",
        }
    }
}

/// Posição de um campo no arquivo (bytes `inicio..fim`, aspas incluídas).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Campo {
    pub inicio: usize,
    pub fim: usize,
    pub entre_aspas: bool,
}

pub(crate) struct Documento {
    pub bytes: Vec<u8>,
    pub codificacao: Codificacao,
    /// Delimitador de campos, ou [`SEM_DELIMITADOR`] (uma coluna só).
    pub delimitador: u8,
    /// Registros na ordem do arquivo; o primeiro é o cabeçalho.
    pub registros: Vec<Vec<Campo>>,
}

/// Uma troca: o campo `campo` do registro `registro` passa a ter estes bytes.
pub(crate) struct Troca {
    pub registro: usize,
    pub campo: usize,
    pub bytes: Vec<u8>,
}

const BOM_UTF8: &[u8] = b"\xEF\xBB\xBF";
const CANDIDATOS: [u8; 4] = *b",;\t|";

impl Documento {
    pub(crate) fn ler(bytes: Vec<u8>) -> Documento {
        let codificacao = if std::str::from_utf8(&bytes).is_ok() {
            Codificacao::Utf8
        } else {
            Codificacao::Windows1252
        };
        let inicio = if bytes.starts_with(BOM_UTF8) {
            BOM_UTF8.len()
        } else {
            0
        };
        let delimitador = detectar_delimitador(&bytes[inicio..]);
        let registros = analisar(&bytes, inicio, delimitador);
        Documento {
            bytes,
            codificacao,
            delimitador,
            registros,
        }
    }

    /// Valor decodificado de um campo; `None` quando o campo está vazio (nulo).
    /// Um campo `""` (aspas vazias) é texto vazio, não nulo.
    pub(crate) fn valor(&self, campo: &Campo) -> Option<String> {
        let bruto = &self.bytes[campo.inicio..campo.fim];
        if bruto.is_empty() {
            return None;
        }
        let conteudo = if campo.entre_aspas {
            tirar_aspas(bruto)
        } else {
            bruto.to_vec()
        };
        Some(self.decodificar(&conteudo))
    }

    fn decodificar(&self, bytes: &[u8]) -> String {
        match self.codificacao {
            Codificacao::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
            Codificacao::Windows1252 => WINDOWS_1252
                .decode_without_bom_handling(bytes)
                .0
                .into_owned(),
        }
    }

    /// Bytes de um novo valor para o lugar de `original`. Mantém as aspas se o original
    /// as tinha e só as acrescenta quando o valor exige. `None` = campo vazio (nulo).
    /// Devolve `None` se o valor não for representável na codificação do arquivo.
    pub(crate) fn codificar(&self, valor: Option<&str>, original: &Campo) -> Option<Vec<u8>> {
        let Some(valor) = valor else {
            return Some(Vec::new());
        };
        let bytes = match self.codificacao {
            Codificacao::Utf8 => valor.as_bytes().to_vec(),
            Codificacao::Windows1252 => {
                let (b, _, com_erro) = WINDOWS_1252.encode(valor);
                if com_erro {
                    return None;
                }
                b.into_owned()
            }
        };
        let precisa_aspas = original.entre_aspas
            || bytes.iter().any(|&b| {
                (self.delimitador != SEM_DELIMITADOR && b == self.delimitador)
                    || b == b'"'
                    || b == b'\n'
                    || b == b'\r'
            });
        if !precisa_aspas {
            return Some(bytes);
        }
        let mut saida = Vec::with_capacity(bytes.len() + 2);
        saida.push(b'"');
        for b in bytes {
            if b == b'"' {
                saida.push(b'"');
            }
            saida.push(b);
        }
        saida.push(b'"');
        Some(saida)
    }

    /// Copia o arquivo original aplicando as trocas.
    pub(crate) fn reescrever(&self, mut trocas: Vec<Troca>) -> Vec<u8> {
        trocas.sort_by_key(|t| self.registros[t.registro][t.campo].inicio);
        let mut saida = Vec::with_capacity(self.bytes.len());
        let mut cursor = 0;
        for troca in trocas {
            let campo = self.registros[troca.registro][troca.campo];
            saida.extend_from_slice(&self.bytes[cursor..campo.inicio]);
            saida.extend_from_slice(&troca.bytes);
            cursor = campo.fim;
        }
        saida.extend_from_slice(&self.bytes[cursor..]);
        saida
    }
}

/// Sem delimitador: arquivo de uma coluna só.
pub(crate) const SEM_DELIMITADOR: u8 = 0;

/// Escolhe, entre `, ; \t |`, o que mais aparece fora de aspas na primeira linha (o
/// cabeçalho). Se nenhum aparece, o arquivo tem uma coluna só: valores como `4520,50`
/// não são divididos (#21).
fn detectar_delimitador(bytes: &[u8]) -> u8 {
    let mut contagem = [0usize; CANDIDATOS.len()];
    let mut em_aspas = false;
    for &b in bytes {
        match b {
            b'"' => em_aspas = !em_aspas,
            b'\n' | b'\r' if !em_aspas => break,
            _ if !em_aspas => {
                if let Some(i) = CANDIDATOS.iter().position(|&c| c == b) {
                    contagem[i] += 1;
                }
            }
            _ => {}
        }
    }
    let (i, &max) = contagem
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(&a.0)))
        .expect("há candidatos");
    if max == 0 {
        SEM_DELIMITADOR
    } else {
        CANDIDATOS[i]
    }
}

/// Separa registros e campos. Tolerante a vícios: aspas no meio de um campo sem aspas
/// são literais; texto após a aspa de fechamento pertence ao mesmo campo; aspas não
/// fechadas vão até o fim do arquivo; linhas podem ter números diferentes de campos.
fn analisar(bytes: &[u8], inicio: usize, delim: u8) -> Vec<Vec<Campo>> {
    let n = bytes.len();
    let mut registros = Vec::new();
    if inicio >= n {
        return registros;
    }
    let fim_de_campo = |b: u8| (delim != SEM_DELIMITADOR && b == delim) || b == b'\n' || b == b'\r';
    let mut registro = Vec::new();
    let mut i = inicio;
    loop {
        let comeco = i;
        let entre_aspas = bytes[i] == b'"';
        if entre_aspas {
            i += 1;
            while i < n {
                if bytes[i] == b'"' {
                    if i + 1 < n && bytes[i + 1] == b'"' {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
        }
        while i < n && !fim_de_campo(bytes[i]) {
            i += 1;
        }
        registro.push(Campo {
            inicio: comeco,
            fim: i,
            entre_aspas,
        });
        if i >= n {
            registros.push(registro);
            break;
        }
        if delim != SEM_DELIMITADOR && bytes[i] == delim {
            i += 1;
            if i >= n {
                registro.push(Campo {
                    inicio: n,
                    fim: n,
                    entre_aspas: false,
                });
                registros.push(registro);
                break;
            }
            continue;
        }
        // Fim de linha: \r\n, \n ou \r.
        if bytes[i] == b'\r' && i + 1 < n && bytes[i + 1] == b'\n' {
            i += 2;
        } else {
            i += 1;
        }
        registros.push(std::mem::take(&mut registro));
        if i >= n {
            break;
        }
    }
    registros
}

/// Conteúdo de um campo entre aspas: aspas duplicadas viram uma; o que vier depois da
/// aspa de fechamento (vício) é mantido como está.
fn tirar_aspas(bruto: &[u8]) -> Vec<u8> {
    let mut saida = Vec::with_capacity(bruto.len());
    let mut i = 1;
    while i < bruto.len() {
        if bruto[i] == b'"' {
            if i + 1 < bruto.len() && bruto[i + 1] == b'"' {
                saida.push(b'"');
                i += 2;
                continue;
            }
            saida.extend_from_slice(&bruto[i + 1..]);
            break;
        }
        saida.push(bruto[i]);
        i += 1;
    }
    saida
}
