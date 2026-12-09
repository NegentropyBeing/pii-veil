//! Etapa 5 — Relatório: o que foi alterado, sem nenhum valor dos dados (D24, D32).

use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;
use pii_veil_nucleo::{NomeTecnica, RelatorioColuna};

use crate::erros;
use crate::janela::{Janela, nome_arquivo};
use crate::paleta::paleta;
use crate::tecnicas;
use crate::textos::{numero, t, tf};
use crate::ui::{self, Nivel};

fn observacoes(cx: &App, c: &RelatorioColuna) -> String {
    let mut notas: Vec<String> = Vec::new();
    let n = |v: usize| numero(cx, v);
    if c.curtos > 0 {
        let chave = if c.curtos_redigidos {
            "obs_curtos_redigidos"
        } else {
            "obs_curtos_cifrados"
        };
        notas.push(tf(cx, chave, &[("n", &n(c.curtos))]).to_string());
    } else if c.tecnica == NomeTecnica::CifraReversivel {
        notas.push(t(cx, "obs_reversivel").to_string());
    }
    if c.ignorados > 0 {
        notas.push(tf(cx, "obs_ignorados", &[("n", &n(c.ignorados))]).to_string());
    }
    if c.colisoes > 0 {
        notas.push(tf(cx, "obs_colisoes", &[("n", &n(c.colisoes))]).to_string());
    }
    if notas.is_empty() {
        "—".into()
    } else {
        notas.join("; ")
    }
}

impl Janela {
    pub fn render_relatorio(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = paleta(cx);
        let mut cartao = ui::cartao(p).child(ui::h2(t(cx, "relatorio_titulo")));
        let Some(rel) = &self.relatorio else {
            return cartao.child(ui::apagado(p, t(cx, "sem_relatorio")));
        };
        let pasta = rel
            .arquivos
            .first()
            .and_then(|a| a.saida.parent())
            .map(|d| d.to_path_buf())
            .unwrap_or_default();
        let pasta_texto = pasta.display().to_string();
        cartao = cartao.child(
            ui::aviso(p, Nivel::Ok).child(
                h_flex()
                    .gap(px(10.))
                    .justify_between()
                    .child(div().flex_1().min_w_0().child(format!(
                        "✓ {}",
                        tf(cx, "gravados_em", &[("pasta", &pasta_texto)])
                    )))
                    .child(
                        Button::new("abrir-pasta")
                            .ghost()
                            .small()
                            .label(t(cx, "abrir_pasta"))
                            .on_click(move |_, _, cx| cx.open_with_system(&pasta)),
                    ),
            ),
        );
        if let Some(receita) = &rel.receita {
            cartao = cartao.child(
                h_flex()
                    .gap(px(6.))
                    .child(ui::codigo(p, nome_arquivo(receita)))
                    .child(t(cx, "receita_nota")),
            );
        }
        cartao = cartao.child(
            h_flex()
                .gap(px(6.))
                .mt(px(4.))
                .child(ui::codigo(p, nome_arquivo(&rel.caminho)))
                .child(t(cx, "relatorio_nota")),
        );

        for a in &rel.arquivos {
            cartao = cartao.child(
                h_flex()
                    .gap(px(8.))
                    .items_baseline()
                    .child(ui::h3(nome_arquivo(&a.saida)))
                    .child(ui::pequeno(p, format!("← {}", nome_arquivo(&a.entrada)))),
            );
            if a.colunas.is_empty() {
                cartao = cartao.child(ui::apagado(p, t(cx, "nenhuma_coluna")));
            } else {
                let celula = |texto: SharedString, largura: f32| {
                    div().w(px(largura)).flex_none().child(texto)
                };
                let mut tabela = v_flex().text_size(px(13.)).child(
                    h_flex()
                        .py(px(6.))
                        .border_b_1()
                        .border_color(p.borda)
                        .font_weight(FontWeight::BOLD)
                        .child(celula(t(cx, "coluna"), 180.))
                        .child(celula(t(cx, "tecnica"), 170.))
                        .child(celula(t(cx, "valores_alterados"), 130.))
                        .child(celula(t(cx, "nulos_mantidos"), 120.))
                        .child(div().flex_1().child(t(cx, "observacoes"))),
                );
                for c in &a.colunas {
                    let nome = match &c.aba {
                        Some(aba) => format!("{aba} › {}", c.nome),
                        None => c.nome.clone(),
                    };
                    tabela = tabela.child(
                        h_flex()
                            .py(px(6.))
                            .border_b_1()
                            .border_color(p.borda)
                            .child(h_flex().w(px(180.)).flex_none().child(ui::codigo(p, nome)))
                            .child(celula(tecnicas::nome(cx, c.tecnica), 170.))
                            .child(celula(numero(cx, c.tratados).into(), 130.))
                            .child(celula(numero(cx, c.nulos).into(), 120.))
                            .child(div().flex_1().child(observacoes(cx, c))),
                    );
                }
                cartao = cartao.child(tabela);
            }
            if !a.perdas.is_empty() {
                cartao = cartao.child(
                    ui::aviso(p, Nivel::Aviso)
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .child(t(cx, "perdas_xlsx")),
                        )
                        .child(
                            v_flex().pl(px(16.)).children(
                                a.perdas
                                    .iter()
                                    .map(|x| format!("•  {}", erros::perda(cx, *x))),
                            ),
                        ),
                );
            }
        }
        cartao
            .child(ui::pequeno(p, t(cx, "sem_valores")).mt(px(12.)))
            .child(
                h_flex()
                    .gap(px(8.))
                    .mt(px(14.))
                    .child(
                        Button::new("salvar-receita")
                            .outline()
                            .label(t(cx, "salvar_receita"))
                            .on_click(cx.listener(|j, _, window, cx| j.salvar_receita(window, cx))),
                    )
                    .child(
                        Button::new("ajustar")
                            .ghost()
                            .label(t(cx, "ajustar_de_novo"))
                            .on_click(cx.listener(|j, _, _, cx| j.ajustar_de_novo(cx))),
                    ),
            )
    }
}
