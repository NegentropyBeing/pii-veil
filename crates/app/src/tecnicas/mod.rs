//! Painéis de parâmetros por técnica, na etapa Configurar.
//!
//! Cada técnica editável tem seu módulo com o estado dos campos, a montagem da
//! [`ConfigColuna`] e o desenho dos parâmetros. Para acrescentar uma técnica (#12, #13):
//! crie o módulo, uma variante em [`Painel`], inclua-a em [`oferecidas`] e trate-a nos
//! `match` abaixo. O resto da etapa (bloco expansível, escolha da técnica, "antes →
//! depois", receita) não muda.

pub mod cifra;
mod redacao;

use gpui_kit::{AnyElement, App, Context, IntoElement as _, SharedString, Window};
use pii_veil_nucleo::{ConfigColuna, NomeTecnica, Tipo};

use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::t;
use crate::ui;

/// O estado dos parâmetros de uma coluna.
pub enum Painel {
    Redacao(redacao::Redacao),
    CifraReversivel(cifra::CifraReversivel),
    CifraIrreversivel(cifra::CifraIrreversivel),
    /// Técnica vinda de uma receita que esta versão ainda não sabe editar: os parâmetros
    /// são usados exatamente como vieram.
    DaReceita(ConfigColuna),
}

/// As técnicas oferecidas para um tipo de coluna, na ordem do protótipo. Só as
/// compatíveis com o tipo aparecem (história 14).
pub fn oferecidas(tipo: Tipo) -> Vec<NomeTecnica> {
    let mut lista = vec![NomeTecnica::Redacao];
    if cifra::serve(tipo) {
        lista.extend([NomeTecnica::CifraReversivel, NomeTecnica::CifraIrreversivel]);
    }
    lista
}

/// A técnica sugerida ao marcar uma coluna.
pub fn padrao(tipo: Tipo) -> NomeTecnica {
    oferecidas(tipo)[0]
}

pub fn nome(cx: &App, tecnica: NomeTecnica) -> SharedString {
    t(cx, &format!("tec_{}", chave(tecnica)))
}

pub fn dica(cx: &App, tecnica: NomeTecnica) -> SharedString {
    t(cx, &format!("dica_{}", chave(tecnica)))
}

fn chave(tecnica: NomeTecnica) -> &'static str {
    match tecnica {
        NomeTecnica::Redacao => "redacao",
        NomeTecnica::Embaralhamento => "embaralhamento",
        NomeTecnica::Ruido => "ruido",
        NomeTecnica::Temperar => "temperar",
        NomeTecnica::Substituicao => "substituicao",
        NomeTecnica::CifraReversivel => "cifra_reversivel",
        NomeTecnica::CifraIrreversivel => "cifra_irreversivel",
    }
}

/// Uma configuração só com nome e técnica; os parâmetros ficam nos padrões do núcleo.
pub fn config_basica(nome: &str, tecnica: NomeTecnica) -> ConfigColuna {
    ConfigColuna {
        nome: nome.to_string(),
        tecnica,
        tipo: None,
        simbolo: None,
        substituir_por: None,
        valor_fixo: None,
        percentual: None,
        absoluto: None,
        desvio_padrao: None,
        minimo: None,
        maximo: None,
        forma: None,
        multiplo: None,
        arredondamento: None,
        truncar: None,
        fator: None,
        substituto: None,
        consistente: None,
        grupo: None,
        mascara: None,
        valores_curtos: None,
    }
}

/// Contexto do desenho de um painel: a coluna e o que se sabe dela.
pub struct Coluna<'a> {
    pub nome: &'a str,
    pub tipo: Tipo,
    /// Primeiros valores do arquivo, para escolher padrões (ex.: formato de data).
    pub amostra: &'a [Option<String>],
    /// Cifragem reversível bloqueada em algum arquivo (D19).
    pub bloqueada: bool,
    /// Valores curtos somados em todos os arquivos (D35).
    pub curtos: usize,
}

impl Painel {
    pub fn novo(
        tecnica: NomeTecnica,
        coluna: &Coluna,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Painel {
        match tecnica {
            NomeTecnica::Redacao => {
                Painel::Redacao(redacao::Redacao::nova(None, coluna, window, cx))
            }
            NomeTecnica::CifraReversivel => {
                Painel::CifraReversivel(cifra::CifraReversivel::nova(None))
            }
            NomeTecnica::CifraIrreversivel => {
                Painel::CifraIrreversivel(cifra::CifraIrreversivel::nova(None))
            }
            outra => Painel::DaReceita(config_basica(coluna.nome, outra)),
        }
    }

    pub fn de_receita(
        cfg: &ConfigColuna,
        coluna: &Coluna,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Painel {
        match cfg.tecnica {
            NomeTecnica::Redacao => {
                Painel::Redacao(redacao::Redacao::nova(Some(cfg), coluna, window, cx))
            }
            NomeTecnica::CifraReversivel => {
                Painel::CifraReversivel(cifra::CifraReversivel::nova(Some(cfg)))
            }
            NomeTecnica::CifraIrreversivel => {
                Painel::CifraIrreversivel(cifra::CifraIrreversivel::nova(Some(cfg)))
            }
            _ => Painel::DaReceita(ConfigColuna {
                nome: coluna.nome.to_string(),
                ..cfg.clone()
            }),
        }
    }

    pub fn tecnica(&self) -> NomeTecnica {
        match self {
            Painel::Redacao(_) => NomeTecnica::Redacao,
            Painel::CifraReversivel(_) => NomeTecnica::CifraReversivel,
            Painel::CifraIrreversivel(_) => NomeTecnica::CifraIrreversivel,
            Painel::DaReceita(cfg) => cfg.tecnica,
        }
    }

    /// A configuração da coluna para a receita.
    pub fn config(&self, coluna: &Coluna, cx: &App) -> ConfigColuna {
        match self {
            Painel::Redacao(r) => r.config(coluna, cx),
            Painel::CifraReversivel(c) => c.config(coluna),
            Painel::CifraIrreversivel(c) => c.config(coluna),
            Painel::DaReceita(cfg) => cfg.clone(),
        }
    }

    /// Os campos de parâmetros da técnica.
    pub fn render(&self, coluna: &Coluna, cx: &mut Context<Janela>) -> AnyElement {
        match self {
            Painel::Redacao(r) => r.render(coluna, cx).into_any_element(),
            Painel::CifraReversivel(c) => c.render(coluna, cx).into_any_element(),
            Painel::CifraIrreversivel(c) => c.render(coluna, cx).into_any_element(),
            Painel::DaReceita(_) => {
                ui::nota(paleta(cx), t(cx, "receita_sem_painel")).into_any_element()
            }
        }
    }
}
