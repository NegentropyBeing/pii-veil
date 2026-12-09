//! Etapa 4 — Executar: pasta e nome de cada saída (D24) e execução em segundo plano,
//! com progresso, sem travar a interface.

use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    v_flex,
};
use gpui_kit::*;

use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::{t, tf};
use crate::ui::{self, Nivel};

impl Janela {
    pub fn render_executar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = paleta(cx);
        let rodando = self.execucao.is_some();
        let mut cartao = ui::cartao(p).child(ui::h2(t(cx, "executar_titulo"))).child(
            ui::campo(p, t(cx, "pasta_destino")).child(
                h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.pasta).disabled(rodando)),
                    )
                    .child(
                        Button::new("procurar-pasta")
                            .outline()
                            .label(t(cx, "procurar"))
                            .disabled(rodando)
                            .on_click(cx.listener(|j, _, window, cx| j.procurar_pasta(window, cx))),
                    ),
            ),
        );
        for a in &self.arquivos {
            let rotulo = tf(cx, "nome_saida", &[("arquivo", &a.nome())]);
            cartao =
                cartao.child(ui::campo(p, rotulo).child(Input::new(&a.saida).disabled(rodando)));
        }
        cartao = cartao
            .child(ui::nota(p, t(cx, "nota_receita")).mt(px(4.)))
            .child(ui::nota(p, t(cx, "sem_cifra")).mt(px(8.)));
        if let Some(erro) = &self.erro {
            cartao = cartao.child(ui::aviso(p, Nivel::Erro).child(erro.clone()));
        }
        match self.progresso() {
            Some(fracao) => {
                let pct = (fracao * 100.).round() as u32;
                cartao = cartao.child(
                    v_flex()
                        .mt(px(16.))
                        .gap(px(6.))
                        .child(
                            div()
                                .h(px(10.))
                                .w_full()
                                .rounded(px(6.))
                                .bg(p.superficie2)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(fracao.clamp(0.02, 1.)))
                                        .bg(p.destaque),
                                ),
                        )
                        .child(ui::pequeno(
                            p,
                            tf(cx, "processando", &[("n", &pct.to_string())]),
                        )),
                );
            }
            None => {
                cartao = cartao.child(
                    h_flex().mt(px(16.)).child(
                        Button::new("executar")
                            .primary()
                            .large()
                            .icon(Icon::new(IconName::Play))
                            .label(t(cx, "executar_botao"))
                            .on_click(cx.listener(|j, _, window, cx| j.executar(window, cx))),
                    ),
                );
            }
        }
        cartao
    }
}
