//! Parâmetros da cifragem reversível (D4, D19, D35) e irreversível (D5, D13).
//!
//! A reversível é sempre consistente; o único parâmetro é a política de valores curtos,
//! oferecida só quando a coluna tem valores curtos e não está bloqueada. A irreversível
//! tem o interruptor "Consistente". O grupo de colunas ligadas (D37) vindo de uma
//! receita é mantido como está.

use gpui_kit::component::{
    checkbox::Checkbox,
    h_flex,
    radio::{Radio, RadioGroup},
    v_flex,
};
use gpui_kit::*;
use pii_veil_nucleo::{ConfigColuna, NomeTecnica, Tipo, ValoresCurtos};

use super::{Coluna, Painel, config_basica};
use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::{numero, t, tf};
use crate::ui;

/// As técnicas de cifragem servem a colunas de texto e inteiras.
pub fn serve(tipo: Tipo) -> bool {
    matches!(tipo, Tipo::Texto | Tipo::Inteiro)
}

pub struct CifraReversivel {
    valores_curtos: ValoresCurtos,
    grupo: Option<String>,
}

impl CifraReversivel {
    pub fn nova(cfg: Option<&ConfigColuna>) -> Self {
        CifraReversivel {
            valores_curtos: cfg.and_then(|c| c.valores_curtos).unwrap_or_default(),
            grupo: cfg.and_then(|c| c.grupo.clone()),
        }
    }

    pub fn config(&self, coluna: &Coluna) -> ConfigColuna {
        let mut c = config_basica(coluna.nome, NomeTecnica::CifraReversivel);
        c.grupo = self.grupo.clone();
        // A política só vale quando há valores curtos; o padrão do núcleo é cifrar.
        if self.valores_curtos == ValoresCurtos::Redigir {
            c.valores_curtos = Some(ValoresCurtos::Redigir);
        }
        c
    }

    pub fn render(&self, coluna: &Coluna, cx: &mut Context<Janela>) -> impl IntoElement {
        let p = paleta(cx);
        let mut corpo = v_flex().child(ui::nota(p, t(cx, "cifra_sempre_consistente")).mt(px(4.)));
        if coluna.curtos > 0 && !coluna.bloqueada {
            let janela = cx.entity().downgrade();
            let nome = coluna.nome.to_string();
            let selecionada = match self.valores_curtos {
                ValoresCurtos::Cifrar => 0,
                ValoresCurtos::Redigir => 1,
            };
            corpo = corpo.child(
                ui::campo(
                    p,
                    h_flex()
                        .gap(px(6.))
                        .child(t(cx, "cifra_valores_curtos"))
                        .child(ui::dica(
                            SharedString::from(format!("dica-curtos-{}", coluna.nome)),
                            t(cx, "cifra_dica_valores_curtos"),
                            cx,
                        )),
                )
                .child(ui::nota_aviso(
                    p,
                    tf(cx, "cifra_n_curtos", &[("n", &numero(cx, coluna.curtos))]),
                ))
                .child(
                    RadioGroup::vertical(SharedString::from(format!("curtos-{}", coluna.nome)))
                        .child(Radio::new("cifrar").label(t(cx, "cifra_curtos_cifrar")))
                        .child(Radio::new("redigir").label(t(cx, "cifra_curtos_redigir")))
                        .selected_index(Some(selecionada))
                        .on_click(move |i: &usize, _, cx| {
                            let valor = if *i == 1 {
                                ValoresCurtos::Redigir
                            } else {
                                ValoresCurtos::Cifrar
                            };
                            let _ = janela.update(cx, |j, cx| {
                                if let Some(Painel::CifraReversivel(r)) = j.painel_mut(&nome) {
                                    r.valores_curtos = valor;
                                }
                                j.config_mudou(cx);
                            });
                        }),
                ),
            );
        }
        corpo
    }
}

pub struct CifraIrreversivel {
    consistente: bool,
    grupo: Option<String>,
}

impl CifraIrreversivel {
    pub fn nova(cfg: Option<&ConfigColuna>) -> Self {
        CifraIrreversivel {
            consistente: cfg.and_then(|c| c.consistente).unwrap_or(true),
            grupo: cfg.and_then(|c| c.grupo.clone()),
        }
    }

    pub fn config(&self, coluna: &Coluna) -> ConfigColuna {
        let mut c = config_basica(coluna.nome, NomeTecnica::CifraIrreversivel);
        if self.consistente {
            c.grupo = self.grupo.clone();
        } else {
            // Sem consistência não há grupo (o núcleo recusa a combinação).
            c.consistente = Some(false);
        }
        c
    }

    pub fn render(&self, coluna: &Coluna, cx: &mut Context<Janela>) -> impl IntoElement {
        let janela = cx.entity().downgrade();
        let nome = coluna.nome.to_string();
        h_flex()
            .gap(px(6.))
            .my(px(10.))
            .child(
                Checkbox::new(SharedString::from(format!("consistente-{}", coluna.nome)))
                    .label(t(cx, "cifra_consistente"))
                    .checked(self.consistente)
                    .on_click(move |marcado: &bool, _, cx| {
                        let marcado = *marcado;
                        let _ = janela.update(cx, |j, cx| {
                            if let Some(Painel::CifraIrreversivel(c)) = j.painel_mut(&nome) {
                                c.consistente = marcado;
                            }
                            j.config_mudou(cx);
                        });
                    }),
            )
            .child(ui::dica(
                SharedString::from(format!("dica-consistente-{}", coluna.nome)),
                t(cx, "cifra_dica_consistente"),
                cx,
            ))
    }
}

/// O aviso de cifragem reversível bloqueada (D19), mostrado em qualquer técnica da
/// coluna, com a explicação no "?".
pub fn aviso_bloqueada(coluna: &Coluna, cx: &App) -> Option<AnyElement> {
    if !coluna.bloqueada || !serve(coluna.tipo) {
        return None;
    }
    let p = paleta(cx);
    Some(
        h_flex()
            .gap(px(6.))
            .mt(px(4.))
            .child(ui::nota_aviso(p, t(cx, "cifra_bloqueada")))
            .child(ui::dica(
                SharedString::from(format!("dica-bloqueada-{}", coluna.nome)),
                t(cx, "cifra_dica_bloqueada"),
                cx,
            ))
            .into_any_element(),
    )
}

/// O rótulo de uma técnica na lista de escolha e se ela pode ser escolhida: a
/// cifragem reversível aparece desabilitada, "— bloqueada", em colunas bloqueadas.
pub fn opcao(tecnica: NomeTecnica, coluna: &Coluna, cx: &App) -> Option<(SharedString, bool)> {
    (tecnica == NomeTecnica::CifraReversivel && coluna.bloqueada).then(|| {
        (
            tf(
                cx,
                "cifra_opcao_bloqueada",
                &[("tecnica", &super::nome(cx, tecnica))],
            ),
            true,
        )
    })
}
