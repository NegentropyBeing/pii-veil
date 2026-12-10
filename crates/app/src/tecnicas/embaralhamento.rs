//! Embaralhamento entre linhas (D7): sem parâmetros.

use gpui_kit::*;

use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::t;
use crate::ui;

pub fn render(cx: &mut Context<Janela>) -> impl IntoElement {
    ui::nota(paleta(cx), t(cx, "embaralhamento_nota")).mt(px(10.))
}
