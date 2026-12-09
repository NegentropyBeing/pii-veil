//! O interruptor "Consistente" (D13) e a ligação entre colunas (D37), comuns às técnicas
//! que geram substitutos: ligado, o mesmo valor vira sempre o mesmo substituto na
//! execução, também nas colunas ligadas; desligado, cada ocorrência é independente.

use gpui_kit::component::{checkbox::Checkbox, h_flex, switch::Switch, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pii_veil_nucleo::ConfigColuna;

use super::{Coluna, Painel};
use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::{t, tf};
use crate::ui;

pub struct Consistencia {
    pub consistente: bool,
    /// Grupo de ligação explícito. `None` = ligada automaticamente às colunas
    /// equivalentes (D37); o nome da própria coluna = ligação desligada.
    pub grupo: Option<String>,
    /// Cifragem reversível: sempre consistente (D13), sem interruptor — só a ligação.
    pub sempre: bool,
}

impl Consistencia {
    /// Ligada por padrão (D13), ou como veio da receita.
    pub fn nova(cfg: Option<&ConfigColuna>) -> Self {
        Consistencia {
            consistente: cfg.and_then(|c| c.consistente).unwrap_or(true),
            grupo: cfg.and_then(|c| c.grupo.clone()),
            sempre: false,
        }
    }

    /// Sempre ligada, como a cifragem reversível exige para reverter.
    pub fn sempre_ligada(cfg: Option<&ConfigColuna>) -> Self {
        Consistencia {
            consistente: true,
            grupo: cfg.and_then(|c| c.grupo.clone()),
            sempre: true,
        }
    }

    pub fn aplicar(&self, c: &mut ConfigColuna) {
        // Na cifragem reversível o núcleo não aceita o parâmetro `consistente`.
        if !self.sempre {
            c.consistente = Some(self.consistente);
        }
        // O núcleo só aceita grupo com consistência ligada.
        c.grupo = self.grupo.clone().filter(|_| self.consistente);
    }

    pub fn render(&self, coluna: &Coluna, cx: &mut Context<Janela>) -> impl IntoElement {
        let p = paleta(cx);
        let janela = cx.entity().downgrade();
        let alterar = move |nome: String, f: fn(&mut Consistencia, bool, &str)| {
            let janela = janela.clone();
            move |v: &bool, _: &mut Window, cx: &mut App| {
                let _ = janela.update(cx, |j, cx| {
                    if let Some(c) = j.painel_mut(&nome).and_then(Painel::consistencia_mut) {
                        f(c, *v, &nome);
                    }
                    j.config_mudou(cx);
                });
            }
        };
        let nome = coluna.nome;
        let ligada = self.grupo.is_none();
        // A opção de ligação só aparece quando há o que ligar ou um grupo já definido.
        let mostrar_ligacao = self.consistente && (!coluna.ligadas.is_empty() || !ligada);
        let interruptor = if self.sempre {
            ui::nota(p, t(cx, "cifra_sempre_consistente")).into_any_element()
        } else {
            h_flex()
                .gap(px(6.))
                .child(
                    Switch::new(SharedString::from(format!("consistente-{nome}")))
                        .checked(self.consistente)
                        .label(t(cx, "consistente"))
                        .on_click(alterar(nome.to_string(), |c, v, _| c.consistente = v)),
                )
                .child(ui::dica(
                    SharedString::from(format!("dica-consistente-{nome}")),
                    t(cx, "dica_consistente"),
                    cx,
                ))
                .into_any_element()
        };
        v_flex()
            .mt(px(10.))
            .gap(px(6.))
            .child(interruptor)
            .when(mostrar_ligacao, |d| {
                d.child(
                    h_flex()
                        .gap(px(6.))
                        .child(
                            Checkbox::new(SharedString::from(format!("ligada-{nome}")))
                                .checked(ligada)
                                .label(t(cx, "ligar_colunas"))
                                .on_click(alterar(nome.to_string(), |c, v, nome| {
                                    c.grupo = (!v).then(|| nome.to_string());
                                })),
                        )
                        .child(ui::dica(
                            SharedString::from(format!("dica-ligacao-{nome}")),
                            t(cx, "dica_ligacao"),
                            cx,
                        )),
                )
                .when_some(self.grupo.as_ref().filter(|g| *g != nome), |d, g| {
                    d.child(ui::pequeno(p, tf(cx, "grupo_receita", &[("grupo", g)])))
                })
                .when(!coluna.ligadas.is_empty(), |d| {
                    d.child(ui::pequeno(
                        p,
                        tf(cx, "ligada_a", &[("colunas", &coluna.ligadas.join(", "))]),
                    ))
                })
            })
    }
}
