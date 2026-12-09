//! Parâmetros do ruído (D9, D20): intensidade em percentual, valor absoluto ou desvio
//! padrão, e limites opcionais. Em datas, a intensidade é em dias e não há percentual
//! nem limites.

use gpui_kit::component::{
    Sizable as _, h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pii_veil_nucleo::{ConfigColuna, NomeTecnica, Tipo};

use super::{Coluna, Painel, ao_escolher, config_basica, entrada, numero, texto_numero, valor};
use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::t;
use crate::ui::{self, Opcao};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Intensidade {
    Percentual,
    Absoluto,
    DesvioPadrao,
}

pub struct Ruido {
    intensidade: Intensidade,
    valor: Entity<InputState>,
    minimo: Entity<InputState>,
    maximo: Entity<InputState>,
    _assinaturas: Vec<Subscription>,
}

fn extrair(p: &mut Painel) -> Option<&mut Ruido> {
    match p {
        Painel::Ruido(r) => Some(r),
        _ => None,
    }
}

impl Ruido {
    /// Padrões do protótipo: ±5% em números, ±10 dias em datas.
    pub fn novo(
        cfg: Option<&ConfigColuna>,
        coluna: &Coluna,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Self {
        let (intensidade, quanto) = match cfg {
            Some(c) => match (c.percentual, c.absoluto, c.desvio_padrao) {
                (Some(v), _, _) => (Intensidade::Percentual, Some(v)),
                (_, Some(v), _) => (Intensidade::Absoluto, Some(v)),
                (_, _, Some(v)) => (Intensidade::DesvioPadrao, Some(v)),
                _ => (Intensidade::Absoluto, None),
            },
            None if coluna.tipo == Tipo::Data => (Intensidade::Absoluto, Some(10.0)),
            None => (Intensidade::Percentual, Some(5.0)),
        };
        let texto = |v: Option<f64>| v.map(texto_numero).unwrap_or_default();
        let (valor, a1) = entrada(texto(quanto), "", window, cx);
        let minimo_placeholder = t(cx, "minimo");
        let maximo_placeholder = t(cx, "maximo");
        let (minimo, a2) = entrada(
            texto(cfg.and_then(|c| c.minimo)),
            minimo_placeholder,
            window,
            cx,
        );
        let (maximo, a3) = entrada(
            texto(cfg.and_then(|c| c.maximo)),
            maximo_placeholder,
            window,
            cx,
        );
        Ruido {
            intensidade,
            valor,
            minimo,
            maximo,
            _assinaturas: vec![a1, a2, a3],
        }
    }

    pub fn config(&self, coluna: &Coluna, cx: &App) -> ConfigColuna {
        let mut c = config_basica(coluna.nome, NomeTecnica::Ruido);
        let quanto = numero(&valor(&self.valor, cx));
        match self.intensidade {
            Intensidade::Percentual => c.percentual = quanto,
            Intensidade::Absoluto => c.absoluto = quanto,
            Intensidade::DesvioPadrao => c.desvio_padrao = quanto,
        }
        if coluna.tipo != Tipo::Data {
            c.minimo = numero(&valor(&self.minimo, cx));
            c.maximo = numero(&valor(&self.maximo, cx));
        }
        c
    }

    pub fn render(&self, coluna: &Coluna, cx: &mut Context<Janela>) -> impl IntoElement {
        let p = paleta(cx);
        let data = coluna.tipo == Tipo::Data;
        let rotulo = |i: Intensidade| match (i, data) {
            (Intensidade::Percentual, _) => "ruido_percentual",
            (Intensidade::Absoluto, false) => "ruido_absoluto",
            (Intensidade::Absoluto, true) => "ruido_absoluto_dias",
            (Intensidade::DesvioPadrao, false) => "ruido_desvio",
            (Intensidade::DesvioPadrao, true) => "ruido_desvio_dias",
        };
        let janela = cx.entity().downgrade();
        let mut lista = vec![Intensidade::Absoluto, Intensidade::DesvioPadrao];
        if !data {
            lista.insert(0, Intensidade::Percentual);
        }
        let opcoes = lista
            .into_iter()
            .map(|i| Opcao {
                rotulo: t(cx, rotulo(i)),
                marcada: self.intensidade == i,
                desabilitada: false,
                ao_escolher: ao_escolher(&janela, coluna.nome, extrair, move |r| r.intensidade = i),
            })
            .collect();
        v_flex()
            .child(
                h_flex()
                    .gap(px(16.))
                    .items_start()
                    .child(
                        ui::campo(p, t(cx, "intensidade")).child(h_flex().child(ui::escolha(
                            SharedString::from(format!("intensidade-{}", coluna.nome)),
                            t(cx, rotulo(self.intensidade)),
                            opcoes,
                        ))),
                    )
                    .child(
                        ui::campo(p, t(cx, "valor"))
                            .child(div().w(px(110.)).child(Input::new(&self.valor).small())),
                    ),
            )
            .when(!data, |d| {
                d.child(
                    ui::campo(p, t(cx, "limites")).child(
                        h_flex()
                            .gap(px(8.))
                            .child(div().w(px(110.)).child(Input::new(&self.minimo).small()))
                            .child(div().w(px(110.)).child(Input::new(&self.maximo).small())),
                    ),
                )
            })
    }
}
