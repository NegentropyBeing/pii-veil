//! Parâmetros da redação (D8): símbolo em texto; valor fixo ou nulo em números e datas.

use std::rc::Rc;

use gpui_kit::component::{
    Sizable as _, h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pii_veil_nucleo::{ConfigColuna, NomeTecnica, SubstituirPor, Tipo};

use super::{Coluna, Painel, config_basica};
use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::t;
use crate::ui::{self, Opcao};

pub struct Redacao {
    simbolo: Entity<InputState>,
    substituir_por: SubstituirPor,
    valor_fixo: Entity<InputState>,
    _assinaturas: Vec<Subscription>,
}

/// O valor fixo padrão do núcleo, no formato da coluna (o placeholder do campo).
fn fixo_padrao(coluna: &Coluna) -> &'static str {
    if coluna.tipo != Tipo::Data {
        return "0";
    }
    let barra = coluna
        .amostra
        .iter()
        .flatten()
        .next()
        .is_some_and(|v| v.contains('/'));
    if barra { "01/01/1900" } else { "1900-01-01" }
}

impl Redacao {
    pub fn nova(
        cfg: Option<&ConfigColuna>,
        coluna: &Coluna,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Self {
        let simbolo_inicial = cfg.and_then(|c| c.simbolo.clone()).unwrap_or_default();
        let fixo_inicial = cfg.and_then(|c| c.valor_fixo.clone()).unwrap_or_default();
        let simbolo = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("*")
                .default_value(simbolo_inicial)
        });
        let valor_fixo = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(fixo_padrao(coluna))
                .default_value(fixo_inicial)
        });
        let ao_mudar =
            |j: &mut Janela, _: Entity<InputState>, e: &InputEvent, cx: &mut Context<Janela>| {
                if matches!(e, InputEvent::Change) {
                    j.config_mudou(cx);
                }
            };
        Redacao {
            _assinaturas: vec![
                cx.subscribe(&simbolo, ao_mudar),
                cx.subscribe(&valor_fixo, ao_mudar),
            ],
            simbolo,
            substituir_por: cfg.and_then(|c| c.substituir_por).unwrap_or_default(),
            valor_fixo,
        }
    }

    pub fn config(&self, coluna: &Coluna, cx: &App) -> ConfigColuna {
        let mut c = config_basica(coluna.nome, NomeTecnica::Redacao);
        let texto = |e: &Entity<InputState>| {
            let v = e.read(cx).value().trim().to_string();
            (!v.is_empty()).then_some(v)
        };
        if coluna.tipo == Tipo::Texto {
            c.simbolo = texto(&self.simbolo);
        } else {
            c.substituir_por = Some(self.substituir_por);
            if self.substituir_por == SubstituirPor::Fixo {
                c.valor_fixo = texto(&self.valor_fixo);
            }
        }
        c
    }

    pub fn render(&self, coluna: &Coluna, cx: &mut Context<Janela>) -> impl IntoElement {
        let p = paleta(cx);
        if coluna.tipo == Tipo::Texto {
            return v_flex().child(
                ui::campo(p, t(cx, "simbolo"))
                    .child(div().w(px(60.)).child(Input::new(&self.simbolo).small())),
            );
        }
        let janela = cx.entity().downgrade();
        let opcao = |valor: SubstituirPor, chave: &str| {
            let janela = janela.clone();
            let nome = coluna.nome.to_string();
            Opcao {
                rotulo: t(cx, chave),
                marcada: self.substituir_por == valor,
                desabilitada: false,
                ao_escolher: Rc::new(move |_, cx| {
                    let _ = janela.update(cx, |j, cx| {
                        if let Some(Painel::Redacao(r)) = j.painel_mut(&nome) {
                            r.substituir_por = valor;
                        }
                        j.config_mudou(cx);
                    });
                }),
            }
        };
        let atual = t(
            cx,
            match self.substituir_por {
                SubstituirPor::Fixo => "valor_fixo",
                SubstituirPor::Nulo => "opcao_nulo",
            },
        );
        let opcoes = vec![
            opcao(SubstituirPor::Fixo, "valor_fixo"),
            opcao(SubstituirPor::Nulo, "opcao_nulo"),
        ];
        h_flex()
            .gap(px(16.))
            .items_start()
            .child(
                ui::campo(p, t(cx, "substituir_por")).child(h_flex().child(ui::escolha(
                    SharedString::from(format!("subst-{}", coluna.nome)),
                    atual,
                    opcoes,
                ))),
            )
            .when(self.substituir_por == SubstituirPor::Fixo, |d| {
                d.child(
                    ui::campo(p, t(cx, "valor_fixo")).child(
                        div()
                            .w(px(140.))
                            .child(Input::new(&self.valor_fixo).small()),
                    ),
                )
            })
    }
}
