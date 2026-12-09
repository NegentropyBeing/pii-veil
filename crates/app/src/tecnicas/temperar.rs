//! Parâmetros de temperar (D10, D21): reduzir precisão (arredondar, faixas, truncar
//! datas), reescalar a dispersão em torno da média ou aplicar um peso (não em datas).

use gpui_kit::component::{
    Sizable as _, h_flex,
    input::{Input, InputState},
};
use gpui_kit::*;
use pii_veil_nucleo::{Arredondamento, ConfigColuna, FormaTemperar, NomeTecnica, Tipo, Truncar};

use super::{Coluna, Painel, ao_escolher, config_basica, entrada, numero, texto_numero, valor};
use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::t;
use crate::ui::{self, Opcao};

pub struct Temperar {
    forma: FormaTemperar,
    multiplo: Entity<InputState>,
    arredondamento: Arredondamento,
    truncar: Truncar,
    fator: Entity<InputState>,
    _assinaturas: Vec<Subscription>,
}

fn extrair(p: &mut Painel) -> Option<&mut Temperar> {
    match p {
        Painel::Temperar(r) => Some(r),
        _ => None,
    }
}

impl Temperar {
    /// Padrões do protótipo: reduzir precisão; múltiplos de 5 (inteiros) ou 100
    /// (decimais); datas truncadas ao mês; fator 0,5.
    pub fn novo(
        cfg: Option<&ConfigColuna>,
        coluna: &Coluna,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Self {
        let multiplo_padrao = if coluna.tipo == Tipo::Inteiro {
            5.0
        } else {
            100.0
        };
        let multiplo = match cfg {
            Some(c) => c.multiplo.map(texto_numero).unwrap_or_default(),
            None => texto_numero(multiplo_padrao),
        };
        let fator = match cfg {
            Some(c) => c.fator.map(texto_numero).unwrap_or_default(),
            None => texto_numero(0.5),
        };
        let (multiplo, a1) = entrada(multiplo, "", window, cx);
        let (fator, a2) = entrada(fator, "", window, cx);
        Temperar {
            forma: cfg.and_then(|c| c.forma).unwrap_or(FormaTemperar::Precisao),
            multiplo,
            arredondamento: cfg.and_then(|c| c.arredondamento).unwrap_or_default(),
            truncar: cfg.and_then(|c| c.truncar).unwrap_or(Truncar::Mes),
            fator,
            _assinaturas: vec![a1, a2],
        }
    }

    pub fn config(&self, coluna: &Coluna, cx: &App) -> ConfigColuna {
        let mut c = config_basica(coluna.nome, NomeTecnica::Temperar);
        c.forma = Some(self.forma);
        match self.forma {
            FormaTemperar::Precisao if coluna.tipo == Tipo::Data => c.truncar = Some(self.truncar),
            FormaTemperar::Precisao => {
                c.multiplo = numero(&valor(&self.multiplo, cx));
                c.arredondamento = Some(self.arredondamento);
            }
            FormaTemperar::Dispersao | FormaTemperar::Peso => {
                c.fator = numero(&valor(&self.fator, cx));
            }
        }
        c
    }

    pub fn render(&self, coluna: &Coluna, cx: &mut Context<Janela>) -> impl IntoElement {
        let p = paleta(cx);
        let data = coluna.tipo == Tipo::Data;
        let nome = coluna.nome;
        let janela = cx.entity().downgrade();
        let id = |campo: &str| SharedString::from(format!("{campo}-{nome}"));

        let rotulo_forma = |f: FormaTemperar| match f {
            FormaTemperar::Precisao => "forma_precisao",
            FormaTemperar::Dispersao => "forma_dispersao",
            FormaTemperar::Peso => "forma_peso",
        };
        let mut formas = vec![FormaTemperar::Precisao, FormaTemperar::Dispersao];
        if !data {
            formas.push(FormaTemperar::Peso);
        }
        let opcoes_forma = formas
            .into_iter()
            .map(|f| Opcao {
                rotulo: t(cx, rotulo_forma(f)),
                marcada: self.forma == f,
                desabilitada: false,
                ao_escolher: ao_escolher(&janela, nome, extrair, move |r| r.forma = f),
            })
            .collect();
        let mut linha =
            h_flex()
                .gap(px(16.))
                .items_start()
                .child(
                    ui::campo(p, t(cx, "forma")).child(h_flex().child(ui::escolha(
                        id("forma"),
                        t(cx, rotulo_forma(self.forma)),
                        opcoes_forma,
                    ))),
                );

        let campo_numero =
            |estado: &Entity<InputState>| div().w(px(110.)).child(Input::new(estado).small());
        linha = match self.forma {
            FormaTemperar::Precisao if data => {
                let rotulo = |v: Truncar| match v {
                    Truncar::Mes => "truncar_mes",
                    Truncar::Ano => "truncar_ano",
                };
                let opcoes = [Truncar::Mes, Truncar::Ano]
                    .into_iter()
                    .map(|v| Opcao {
                        rotulo: t(cx, rotulo(v)),
                        marcada: self.truncar == v,
                        desabilitada: false,
                        ao_escolher: ao_escolher(&janela, nome, extrair, move |r| r.truncar = v),
                    })
                    .collect();
                linha.child(
                    ui::campo(p, t(cx, "truncar_para")).child(h_flex().child(ui::escolha(
                        id("truncar"),
                        t(cx, rotulo(self.truncar)),
                        opcoes,
                    ))),
                )
            }
            FormaTemperar::Precisao => {
                let rotulo = |v: Arredondamento| match v {
                    Arredondamento::Proximo => "arredondar_proximo",
                    Arredondamento::Abaixo => "arredondar_abaixo",
                };
                let opcoes = [Arredondamento::Proximo, Arredondamento::Abaixo]
                    .into_iter()
                    .map(|v| Opcao {
                        rotulo: t(cx, rotulo(v)),
                        marcada: self.arredondamento == v,
                        desabilitada: false,
                        ao_escolher: ao_escolher(&janela, nome, extrair, move |r| {
                            r.arredondamento = v
                        }),
                    })
                    .collect();
                linha
                    .child(ui::campo(p, t(cx, "multiplos_de")).child(campo_numero(&self.multiplo)))
                    .child(ui::campo(p, t(cx, "arredondamento")).child(h_flex().child(
                        ui::escolha(
                            id("arredondamento"),
                            t(cx, rotulo(self.arredondamento)),
                            opcoes,
                        ),
                    )))
            }
            FormaTemperar::Dispersao => linha.child(
                ui::campo(
                    p,
                    h_flex().gap(px(6.)).child(t(cx, "fator")).child(ui::dica(
                        id("dica-dispersao"),
                        t(cx, "dica_dispersao"),
                        cx,
                    )),
                )
                .child(campo_numero(&self.fator)),
            ),
            FormaTemperar::Peso => linha.child(
                ui::campo(
                    p,
                    h_flex().gap(px(6.)).child(t(cx, "fator")).child(ui::dica(
                        id("dica-peso"),
                        t(cx, "dica_peso"),
                        cx,
                    )),
                )
                .child(campo_numero(&self.fator)),
            ),
        };
        linha
    }
}
