//! Etapa 2 — Prévia: tabela rolável (rolagem virtual) com as colunas suspeitas de PII
//! pré-marcadas (D23). A decisão é sempre do usuário.

use std::collections::HashSet;

use gpui_kit::component::{
    Sizable as _,
    button::Button,
    checkbox::Checkbox,
    h_flex,
    table::{Column, DataTable, TableDelegate, TableState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pii_veil_nucleo::{Categoria, InspecaoColuna};

use crate::erros::nome_tipo;
use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::t;
use crate::ui;

pub fn motivo(cx: &App, categoria: Categoria) -> SharedString {
    t(
        cx,
        match categoria {
            Categoria::NomePessoa => "cat_nome_pessoa",
            Categoria::Cpf => "cat_cpf",
            Categoria::Cnpj => "cat_cnpj",
            Categoria::Rg => "cat_rg",
            Categoria::Email => "cat_email",
            Categoria::Telefone => "cat_telefone",
            Categoria::Cep => "cat_cep",
            Categoria::Endereco => "cat_endereco",
            Categoria::DataNascimento => "cat_data_nascimento",
            Categoria::Identificador => "cat_identificador",
        },
    )
}

/// Os dados de um arquivo para a tabela da Prévia.
pub struct TabelaPrevia {
    janela: WeakEntity<Janela>,
    colunas: Vec<InspecaoColuna>,
    linhas: usize,
    /// Colunas marcadas para tratar (por nome, em todos os arquivos).
    pub marcadas: HashSet<String>,
}

impl TabelaPrevia {
    pub fn new(
        janela: WeakEntity<Janela>,
        colunas: Vec<InspecaoColuna>,
        marcadas: HashSet<String>,
    ) -> Self {
        let linhas = colunas.iter().map(|c| c.valores.len()).max().unwrap_or(0);
        TabelaPrevia {
            janela,
            colunas,
            linhas,
            marcadas,
        }
    }

    fn largura(c: &InspecaoColuna) -> Pixels {
        let amostra = (0..c.valores.len().min(50))
            .filter_map(|l| c.valores.get(l))
            .map(|v| v.chars().count())
            .max()
            .unwrap_or(4);
        let cabecalho = c.nome.chars().count() + if c.suspeita.is_some() { 10 } else { 6 };
        px((amostra.max(cabecalho) as f32 * 7.5 + 28.).clamp(90., 280.))
    }
}

impl TableDelegate for TabelaPrevia {
    fn columns_count(&self, _: &App) -> usize {
        self.colunas.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.linhas
    }

    fn column(&self, i: usize, _: &App) -> Column {
        let c = &self.colunas[i];
        let chave = SharedString::from(format!("c{i}"));
        let nome = match &c.aba {
            Some(aba) => format!("{aba} › {}", c.nome),
            None => c.nome.clone(),
        };
        Column::new(chave, nome).width(Self::largura(c))
    }

    fn render_th(
        &mut self,
        i: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let p = paleta(cx);
        let c = &self.colunas[i];
        let marcada = self.marcadas.contains(&c.nome);
        let janela = self.janela.clone();
        let nome = c.nome.clone();
        v_flex()
            .w_full()
            .py(px(2.))
            .when(marcada, |d| d.border_b_2().border_color(p.destaque))
            .child(
                h_flex()
                    .gap(px(6.))
                    .child(Checkbox::new(("marcar", i)).checked(marcada).on_click(
                        move |valor: &bool, _, cx| {
                            let _ = janela.update(cx, |j, cx| j.marcar(&nome, *valor, cx));
                        },
                    ))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(match &c.aba {
                                Some(aba) => format!("{aba} › {}", c.nome),
                                None => c.nome.clone(),
                            }),
                    )
                    .when_some(c.suspeita, |d, s| {
                        d.child(ui::etiqueta_pii(
                            p,
                            ("pii", i),
                            t(cx, "pii"),
                            motivo(cx, s.categoria),
                        ))
                    }),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(p.apagado)
                    .font_weight(FontWeight::NORMAL)
                    .child(nome_tipo(cx, c.tipo)),
            )
    }

    fn render_td(
        &mut self,
        linha: usize,
        coluna: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        match self.colunas[coluna].valores.get(linha) {
            Some(v) => div().text_size(px(13.)).child(v.to_string()),
            None => div()
                .italic()
                .text_size(px(12.))
                .text_color(paleta(cx).apagado)
                .child(t(cx, "nulo")),
        }
    }

    fn cell_label(&self, linha: usize, coluna: usize, _: &App) -> Option<SharedString> {
        self.colunas[coluna]
            .valores
            .get(linha)
            .map(|v| v.to_string().into())
    }
}

impl Janela {
    pub fn render_previa(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = paleta(cx);
        let ativo = self.ativo.min(self.arquivos.len().saturating_sub(1));
        let altura = (window.viewport_size().height * 0.62).max(px(260.));
        let mut cartao = ui::cartao(p)
            .child(
                h_flex()
                    .justify_between()
                    .items_start()
                    .child(ui::h2(t(cx, "previa_titulo")))
                    .child(
                        Button::new("carregar-receita-previa")
                            .outline()
                            .small()
                            .label(t(cx, "carregar_receita"))
                            .on_click(
                                cx.listener(|j, _, window, cx| j.carregar_receita(window, cx)),
                            ),
                    ),
            )
            .child(ui::apagado(p, t(cx, "previa_dica")).mb(px(10.)));
        if self.arquivos.len() > 1 {
            cartao = cartao.child(
                h_flex()
                    .border_b_1()
                    .border_color(p.borda)
                    .mb(px(10.))
                    .children(self.arquivos.iter().enumerate().map(|(i, a)| {
                        let atual = i == ativo;
                        div()
                            .id(("aba-arquivo", i))
                            .px(px(14.))
                            .py(px(8.))
                            .cursor_pointer()
                            .map(|d| {
                                if atual {
                                    d.font_weight(FontWeight::BOLD)
                                        .border_b_2()
                                        .border_color(p.destaque)
                                } else {
                                    d.text_color(p.apagado)
                                }
                            })
                            .child(a.nome())
                            .on_click(cx.listener(move |j, _, _, cx| {
                                j.ativo = i;
                                cx.notify();
                            }))
                    })),
            );
        }
        if let Some(a) = self.arquivos.get(ativo) {
            cartao = cartao.child(
                div()
                    .h(altura)
                    .border_1()
                    .border_color(p.borda)
                    .rounded(px(8.))
                    .overflow_hidden()
                    .child(
                        DataTable::new(&a.tabela)
                            .stripe(false)
                            .header_row_height(px(48.)),
                    ),
            );
            // Legenda: por que cada coluna foi marcada como suspeita.
            let suspeitas: Vec<_> = a
                .inspecao
                .colunas
                .iter()
                .filter_map(|c| c.suspeita.map(|s| (c.nome.clone(), s.categoria)))
                .collect();
            if !suspeitas.is_empty() {
                cartao = cartao.child(
                    h_flex()
                        .flex_wrap()
                        .gap(px(14.))
                        .mt(px(10.))
                        .text_size(px(12.5))
                        .text_color(p.apagado)
                        .child(t(cx, "suspeitas"))
                        .children(suspeitas.into_iter().map(|(nome, categoria)| {
                            h_flex()
                                .gap(px(4.))
                                .child(ui::codigo(p, nome))
                                .child(format!("— {}", motivo(cx, categoria)))
                        })),
                );
            }
        }
        cartao
    }
}
