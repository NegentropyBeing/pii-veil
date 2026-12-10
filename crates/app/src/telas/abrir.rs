//! Etapa 1 — Abrir: seleção de vários arquivos e aviso do que se perde num .xlsx (D12).

use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex, v_flex,
};
use gpui_kit::*;
use pii_veil_nucleo::Perda;

use crate::erros;
use crate::janela::{ArquivoAberto, Janela};
use crate::paleta::paleta;
use crate::textos::{numero, t, tamanho};
use crate::ui::{self, Nivel};

/// Rótulo do formato no ícone do arquivo (CSV, XLSX…).
fn formato(a: &ArquivoAberto) -> String {
    match a.inspecao.codificacao {
        "Parquet" => "PARQUET".into(),
        _ => a
            .inspecao
            .caminho
            .extension()
            .map(|e| e.to_string_lossy().to_uppercase())
            .unwrap_or_else(|| "?".into()),
    }
}

impl Janela {
    pub fn render_abrir(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = paleta(cx);
        let mut cartao = ui::cartao(p)
            .child(ui::h2(t(cx, "abrir_titulo")))
            .child(ui::apagado(p, t(cx, "abrir_dica")))
            .child(
                h_flex()
                    .id("soltar")
                    .mt(px(14.))
                    .gap(px(10.))
                    .justify_center()
                    .p(px(20.))
                    .border_2()
                    .border_dashed()
                    .border_color(p.borda)
                    .rounded(px(10.))
                    .text_color(p.apagado)
                    .drag_over::<ExternalPaths>(move |estilo, _, _, _| {
                        estilo.border_color(p.destaque).bg(p.destaque_suave)
                    })
                    .on_drop(cx.listener(|j, caminhos: &ExternalPaths, window, cx| {
                        j.abrir(caminhos.paths().to_vec(), window, cx)
                    }))
                    .child(t(cx, "soltar"))
                    .child(
                        Button::new("procurar")
                            .outline()
                            .small()
                            .label(t(cx, "procurar"))
                            .on_click(
                                cx.listener(|j, _, window, cx| j.procurar_arquivos(window, cx)),
                            ),
                    ),
            );
        if !self.arquivos.is_empty() || self.abrindo > 0 {
            cartao = cartao.child(ui::h3(t(cx, "arquivos_abertos")));
        }
        for (i, a) in self.arquivos.iter().enumerate() {
            let abas = {
                let mut nomes: Vec<&str> = a
                    .inspecao
                    .colunas
                    .iter()
                    .filter_map(|c| c.aba.as_deref())
                    .collect();
                nomes.dedup();
                nomes.len()
            };
            let mut detalhes = format!(
                "{} · {} {} · {} {}",
                tamanho(cx, a.tamanho),
                numero(cx, a.inspecao.registros),
                t(cx, "linhas"),
                numero(cx, a.inspecao.colunas.len()),
                t(cx, "colunas"),
            );
            if abas > 1 {
                detalhes.push_str(&format!(" · {} {}", abas, t(cx, "abas")));
            }
            cartao = cartao.child(
                h_flex()
                    .gap(px(12.))
                    .mt(px(8.))
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(p.destaque)
                    .bg(p.destaque_suave)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(44.))
                            .rounded(px(8.))
                            .bg(p.superficie2)
                            .text_size(px(10.))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(p.apagado)
                            .child(formato(a)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::BOLD).child(a.nome()))
                            .child(ui::pequeno(p, detalhes)),
                    )
                    .child(
                        Button::new(("remover", i))
                            .ghost()
                            .small()
                            .label(t(cx, "remover"))
                            .on_click(cx.listener(move |j, _, _, cx| j.remover(i, cx))),
                    ),
            );
        }
        if self.abrindo > 0 {
            cartao = cartao.child(ui::pequeno(p, t(cx, "abrindo")).mt(px(8.)));
        }

        // Aviso do .xlsx (D12): o que se perde em cada planilha aberta.
        let mut perdas: Vec<Perda> = Vec::new();
        for a in self.arquivos.iter().filter(|a| a.e_planilha()) {
            for perda in &a.inspecao.perdas {
                if !perdas.contains(perda) {
                    perdas.push(*perda);
                }
            }
        }
        if !perdas.is_empty() {
            let ciente = self.xlsx_ciente;
            cartao = cartao.child(
                ui::aviso(p, Nivel::Aviso)
                    .mt(px(14.))
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .child(t(cx, "xlsx_titulo")),
                            )
                            .child(ui::dica("dica-xlsx", t(cx, "dica_xlsx"), cx)),
                    )
                    .child(
                        v_flex().pl(px(16.)).children(
                            perdas
                                .iter()
                                .map(|p| format!("•  {}", erros::perda(cx, *p))),
                        ),
                    )
                    .child(ui::pequeno(p, t(cx, "xlsx_mantem")))
                    .child(
                        Checkbox::new("xlsx-ciente")
                            .label(t(cx, "xlsx_entendi"))
                            .checked(ciente)
                            .on_click(cx.listener(|j, marcado: &bool, _, cx| {
                                j.xlsx_ciente = *marcado;
                                cx.notify();
                            })),
                    ),
            );
        }
        cartao
    }
}
