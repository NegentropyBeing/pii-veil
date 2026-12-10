//! Peças visuais do protótipo (D36): cartões, títulos, avisos, dicas "?", etiquetas,
//! campos e listas de escolha.

use std::rc::Rc;

use gpui_kit::component::{
    Sizable as _,
    button::Button,
    menu::{DropdownMenu as _, PopupMenuItem},
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::*;

use crate::paleta::{Paleta, paleta};

pub fn h2(texto: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(20.))
        .font_weight(FontWeight::BOLD)
        .mb(px(6.))
        .child(texto.into())
}

pub fn h3(texto: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .font_weight(FontWeight::BOLD)
        .mt(px(18.))
        .mb(px(6.))
        .child(texto.into())
}

pub fn apagado(p: &Paleta, texto: impl Into<SharedString>) -> Div {
    div().text_color(p.apagado).child(texto.into())
}

pub fn pequeno(p: &Paleta, texto: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .text_color(p.apagado)
        .child(texto.into())
}

pub fn codigo(p: &Paleta, texto: impl Into<SharedString>) -> Div {
    div()
        .font_family("Consolas")
        .text_size(px(12.5))
        .px(px(4.))
        .rounded(px(4.))
        .bg(p.superficie2)
        .child(texto.into())
}

/// O cartão central de cada etapa.
pub fn cartao(p: &Paleta) -> Div {
    v_flex()
        .w_full()
        .bg(p.superficie)
        .border_1()
        .border_color(p.borda)
        .rounded(px(12.))
        .px(px(24.))
        .py(px(22.))
        .shadow(vec![BoxShadow {
            color: p.sombra,
            offset: point(px(0.), px(6.)),
            blur_radius: px(20.),
            spread_radius: px(0.),
            inset: false,
        }])
}

#[derive(Clone, Copy)]
pub enum Nivel {
    Ok,
    Aviso,
    Erro,
}

/// Aviso com borda esquerda colorida (`.callout` do protótipo).
pub fn aviso(p: &Paleta, nivel: Nivel) -> Div {
    let (cor, fundo) = match nivel {
        Nivel::Ok => (p.ok, p.ok_fundo),
        Nivel::Aviso => (p.aviso, p.aviso_fundo),
        Nivel::Erro => (p.erro, p.erro_fundo),
    };
    v_flex()
        .gap(px(4.))
        .my(px(10.))
        .px(px(14.))
        .py(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_l_4()
        .border_color(cor)
        .bg(fundo)
}

/// Nota discreta (`.note` do protótipo).
pub fn nota(p: &Paleta, texto: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.5))
        .px(px(10.))
        .py(px(6.))
        .rounded(px(6.))
        .bg(p.superficie2)
        .text_color(p.apagado)
        .child(texto.into())
}

/// Nota de aviso (`.note.warn` do protótipo).
pub fn nota_aviso(p: &Paleta, texto: impl Into<SharedString>) -> Div {
    nota(p, texto).bg(p.aviso_fundo).text_color(p.aviso)
}

/// Selo pequeno (`.badge` do protótipo); `ok` = verde.
pub fn selo(p: &Paleta, texto: impl Into<SharedString>, ok: bool) -> Div {
    div()
        .text_size(px(11.))
        .px(px(7.))
        .py(px(1.))
        .rounded(px(10.))
        .bg(if ok { p.ok_fundo } else { p.superficie2 })
        .text_color(if ok { p.ok } else { p.apagado })
        .child(texto.into())
}

/// Barra de progresso com o texto abaixo (fração de 0 a 1).
pub fn barra_progresso(p: &Paleta, fracao: f32, texto: impl Into<SharedString>) -> Div {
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
        .child(pequeno(p, texto))
}

/// Etiqueta "PII" com o motivo da suspeita no tooltip.
pub fn etiqueta_pii(
    p: &Paleta,
    id: impl Into<ElementId>,
    texto: SharedString,
    motivo: SharedString,
) -> Stateful<Div> {
    div()
        .id(id)
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(p.pii)
        .bg(p.pii_fundo)
        .rounded(px(4.))
        .px(px(5.))
        .child(texto)
        .tooltip(move |window, cx| Tooltip::new(motivo.clone()).build(window, cx))
}

/// Etiqueta com a técnica, no resumo de cada coluna (`.chip`).
pub fn chip(p: &Paleta, texto: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(p.destaque)
        .bg(p.destaque_suave)
        .rounded(px(12.))
        .px(px(10.))
        .py(px(2.))
        .child(texto.into())
}

/// O ícone "?" que mostra uma explicação ao passar o mouse (tooltips obrigatórios).
pub fn dica(id: impl Into<ElementId>, texto: SharedString, cx: &App) -> Stateful<Div> {
    let p = paleta(cx);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.))
        .rounded_full()
        .border_1()
        .border_color(p.apagado)
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(p.apagado)
        .child("?")
        .tooltip(move |window, cx| {
            let texto = texto.clone();
            Tooltip::element(move |_, _| {
                v_flex()
                    .max_w(px(290.))
                    .text_size(px(12.))
                    .gap(px(2.))
                    .children(texto.split('\n').map(|l| div().child(l.to_string())))
            })
            .build(window, cx)
        })
}

/// Campo com rótulo acima (`.field`).
pub fn campo(p: &Paleta, rotulo: impl IntoElement) -> Div {
    v_flex().gap(px(4.)).my(px(10.)).child(
        div()
            .text_size(px(12.))
            .font_weight(FontWeight::BOLD)
            .text_color(p.apagado)
            .child(rotulo),
    )
}

pub type AoEscolher = Rc<dyn Fn(&mut Window, &mut App)>;

/// Uma opção de [`escolha`].
pub struct Opcao {
    pub rotulo: SharedString,
    pub marcada: bool,
    pub desabilitada: bool,
    pub ao_escolher: AoEscolher,
}

/// Lista de escolha (o `<select>` do protótipo): um botão com a opção atual que abre
/// um menu com as demais.
pub fn escolha(
    id: impl Into<ElementId>,
    atual: SharedString,
    opcoes: Vec<Opcao>,
) -> impl IntoElement {
    let opcoes = Rc::new(opcoes);
    Button::new(id)
        .outline()
        .small()
        .label(atual)
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _, _| {
            for o in opcoes.iter() {
                let acao = o.ao_escolher.clone();
                menu = menu.item(
                    PopupMenuItem::new(o.rotulo.clone())
                        .checked(o.marcada)
                        .disabled(o.desabilitada)
                        .on_click(move |_, window, cx| acao(window, cx)),
                );
            }
            menu
        })
}
