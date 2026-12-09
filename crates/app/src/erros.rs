//! Mensagens de erro do núcleo no idioma da interface. Como as do núcleo, nunca contêm
//! valores dos dados (D32): só caminhos, nomes de colunas e parâmetros.

use std::path::Path;

use gpui_kit::{App, SharedString};
use pii_veil_nucleo::{Erro, Perda, ProblemaReceita, Tipo};

use crate::textos::{t, tf};

fn caminho(p: &Path) -> String {
    p.display().to_string()
}

fn nome(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| caminho(p))
}

pub fn nome_tipo(cx: &App, tipo: Tipo) -> SharedString {
    t(cx, &format!("tipo_{}", tipo.identificador()))
}

/// Um item do inventário de perdas de uma planilha, pelos textos da interface (D25).
pub fn perda(cx: &App, perda: Perda) -> SharedString {
    let (de, n) = match perda {
        Perda::MudaFormato { de } => (de, 0),
        Perda::Formulas(n) => ("", n),
        _ => ("", 0),
    };
    tf(
        cx,
        &format!("perda_{}", perda.identificador()),
        &[("de", de), ("n", &n.to_string())],
    )
}

/// O tipo de problema de uma receita inválida — nunca o texto do arquivo (D32).
fn problema_receita(p: ProblemaReceita) -> &'static str {
    match p {
        ProblemaReceita::Sintaxe => "receita_problema_sintaxe",
        ProblemaReceita::CampoDesconhecido => "receita_problema_campo_desconhecido",
        ProblemaReceita::CampoAusente => "receita_problema_campo_ausente",
        ProblemaReceita::ValorInvalido => "receita_problema_valor_invalido",
        ProblemaReceita::ParametrosDeSenha => "receita_problema_parametros_de_senha",
    }
}

pub fn mensagem(cx: &App, e: &Erro) -> SharedString {
    let tipo = |t: &Tipo| nome_tipo(cx, *t).to_string();
    match e {
        Erro::Io { caminho: c, fonte } => tf(
            cx,
            "erro_io",
            &[("caminho", &caminho(c)), ("motivo", &fonte.to_string())],
        ),
        Erro::Receita {
            problema,
            linha,
            coluna,
        } => {
            let local = match (linha, coluna) {
                (Some(l), Some(c)) => tf(
                    cx,
                    "erro_receita_local",
                    &[("linha", &l.to_string()), ("coluna", &c.to_string())],
                )
                .to_string(),
                _ => String::new(),
            };
            let motivo = t(cx, problema_receita(*problema));
            tf(
                cx,
                "erro_receita",
                &[("local", &local), ("motivo", &motivo)],
            )
        }
        Erro::VersaoReceita(v) => tf(cx, "erro_versao_receita", &[("versao", &v.to_string())]),
        Erro::ColunaRepetidaNaReceita(c) => {
            tf(cx, "erro_coluna_repetida_receita", &[("coluna", c)])
        }
        Erro::ColunaNaoEncontrada(c) => tf(cx, "erro_coluna_nao_encontrada", &[("coluna", c)]),
        Erro::ColunaAmbigua { coluna, arquivo } => tf(
            cx,
            "erro_coluna_ambigua",
            &[("coluna", coluna), ("arquivo", &nome(arquivo))],
        ),
        Erro::SimboloInvalido { coluna } => tf(cx, "erro_simbolo_invalido", &[("coluna", coluna)]),
        Erro::ValorFixoInvalido { coluna, tipo: t } => tf(
            cx,
            "erro_valor_fixo_invalido",
            &[("coluna", coluna), ("tipo", &tipo(t))],
        ),
        Erro::ParametroNaoAplicavel {
            coluna,
            parametro,
            tipo: t,
        } => tf(
            cx,
            "erro_parametro_nao_aplicavel",
            &[
                ("coluna", coluna),
                ("parametro", parametro),
                ("tipo", &tipo(t)),
            ],
        ),
        Erro::TecnicaIncompativel {
            coluna,
            tecnica,
            tipo: t,
        } => tf(
            cx,
            "erro_tecnica_incompativel",
            &[("coluna", coluna), ("tecnica", tecnica), ("tipo", &tipo(t))],
        ),
        Erro::ParametroDeOutraTecnica {
            coluna,
            parametro,
            tecnica,
        } => tf(
            cx,
            "erro_parametro_de_outra_tecnica",
            &[
                ("coluna", coluna),
                ("parametro", parametro),
                ("tecnica", tecnica),
            ],
        ),
        Erro::ParametroObrigatorio { coluna, parametro } => tf(
            cx,
            "erro_parametro_obrigatorio",
            &[("coluna", coluna), ("parametro", parametro)],
        ),
        Erro::ParametroInvalido {
            coluna, parametro, ..
        } => tf(
            cx,
            "erro_parametro_invalido",
            &[("coluna", coluna), ("parametro", parametro)],
        ),
        Erro::NaoRepresentavel {
            coluna,
            arquivo,
            codificacao,
        } => tf(
            cx,
            "erro_nao_representavel",
            &[
                ("coluna", coluna),
                ("arquivo", &nome(arquivo)),
                ("codificacao", codificacao),
            ],
        ),
        Erro::SaidaIgualEntrada(c) => {
            tf(cx, "erro_saida_igual_entrada", &[("caminho", &caminho(c))])
        }
        Erro::SaidaExiste(c) => tf(cx, "erro_saida_existe", &[("caminho", &caminho(c))]),
        Erro::SaidaRepetida(c) => tf(cx, "erro_saida_repetida", &[("caminho", &caminho(c))]),
        Erro::SemArquivos => t(cx, "erro_sem_arquivos"),
        Erro::DominioPequeno { coluna } => tf(cx, "erro_dominio_pequeno", &[("coluna", coluna)]),
        Erro::SegredoIncorreto => t(cx, "erro_segredo_incorreto"),
        Erro::SegredoAusente => t(cx, "erro_segredo_ausente"),
        Erro::ModoDeSegredo { .. } => t(cx, "erro_modo_de_segredo"),
        Erro::ChaveInvalida => t(cx, "erro_chave_invalida"),
        Erro::SenhaVazia => t(cx, "erro_senha_vazia"),
        Erro::FormatoNaoSuportado(a) => {
            tf(cx, "erro_formato_nao_suportado", &[("arquivo", &nome(a))])
        }
        Erro::FormatoHtml(a) => tf(cx, "erro_formato_html", &[("arquivo", &nome(a))]),
        Erro::FormatoInvalido { arquivo, formato } => tf(
            cx,
            "erro_formato_invalido",
            &[("arquivo", &nome(arquivo)), ("formato", formato)],
        ),
        Erro::ValorForaDoTipo { coluna, arquivo } => tf(
            cx,
            "erro_valor_fora_do_tipo",
            &[("coluna", coluna), ("arquivo", &nome(arquivo))],
        ),
        Erro::ColunaNaoSuportada { coluna, arquivo } => tf(
            cx,
            "erro_coluna_nao_suportada",
            &[("coluna", coluna), ("arquivo", &nome(arquivo))],
        ),
        Erro::ReceitaSemCifra => t(cx, "erro_receita_sem_cifra"),
    }
}
