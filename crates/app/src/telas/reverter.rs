//! Modo Reverter (D23): ainda um marcador. A reversão chega com a cifragem reversível
//! (issue #13), que preenche esta tela com arquivo tratado, receita e chave.

use gpui_kit::*;

use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::t;
use crate::ui;

impl Janela {
    pub fn render_reverter(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = paleta(cx);
        div().pt(px(10.)).child(
            ui::cartao(p)
                .child(ui::h2(t(cx, "reverter_titulo")))
                .child(ui::apagado(p, t(cx, "reverter_dica")))
                .child(ui::nota(p, t(cx, "reverter_em_breve")).mt(px(14.))),
        )
    }
}
