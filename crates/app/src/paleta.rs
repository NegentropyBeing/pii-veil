//! Cores do protótipo aprovado (D36), nos modos claro e escuro (D26, D29).
//!
//! Os componentes do gpui-component usam o `Theme`; as mesmas cores são aplicadas a ele,
//! para que botões, caixas e campos combinem com o resto da tela.

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::{App, Hsla, Window, px, rgb, rgba};

pub struct Paleta {
    pub fundo: Hsla,
    pub superficie: Hsla,
    pub superficie2: Hsla,
    pub borda: Hsla,
    pub texto: Hsla,
    pub apagado: Hsla,
    pub destaque: Hsla,
    pub destaque_suave: Hsla,
    pub sobre_destaque: Hsla,
    pub ok: Hsla,
    pub ok_fundo: Hsla,
    pub aviso: Hsla,
    pub aviso_fundo: Hsla,
    pub erro: Hsla,
    pub erro_fundo: Hsla,
    pub pii: Hsla,
    pub pii_fundo: Hsla,
    /// O valor "depois" no antes → depois.
    pub depois: Hsla,
    pub sombra: Hsla,
}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn paleta_clara() -> Paleta {
    Paleta {
        fundo: c(0xf5f6f8),
        superficie: c(0xffffff),
        superficie2: c(0xeef0f3),
        borda: c(0xd9dde3),
        texto: c(0x1b1f24),
        apagado: c(0x5f6873),
        destaque: c(0x3b5bdb),
        destaque_suave: c(0xe7ecff),
        sobre_destaque: c(0xffffff),
        ok: c(0x2b8a3e),
        ok_fundo: c(0xebfbee),
        aviso: c(0xc2410c),
        aviso_fundo: c(0xfff4e6),
        erro: c(0xc92a2a),
        erro_fundo: c(0xfff5f5),
        pii: c(0x9c36b5),
        pii_fundo: c(0xf8f0fc),
        depois: c(0x2b8a3e),
        sombra: rgba(0x0000000f).into(),
    }
}

fn paleta_escura() -> Paleta {
    Paleta {
        fundo: c(0x121417),
        superficie: c(0x1b1e23),
        superficie2: c(0x23272d),
        borda: c(0x333941),
        texto: c(0xe5e8ec),
        apagado: c(0x9aa4af),
        destaque: c(0x7c93ff),
        destaque_suave: c(0x252c47),
        sobre_destaque: c(0x0d0f14),
        ok: c(0x69db7c),
        ok_fundo: c(0x16261b),
        aviso: c(0xffa94d),
        aviso_fundo: c(0x2a2016),
        erro: c(0xff8787),
        erro_fundo: c(0x2b1818),
        pii: c(0xe599f7),
        pii_fundo: c(0x2a1d2e),
        depois: c(0x8ce99a),
        sombra: rgba(0x00000066).into(),
    }
}

pub fn paleta(cx: &App) -> &'static Paleta {
    use std::sync::OnceLock;
    static CLARA: OnceLock<Paleta> = OnceLock::new();
    static ESCURA: OnceLock<Paleta> = OnceLock::new();
    if cx.theme().is_dark() {
        ESCURA.get_or_init(paleta_escura)
    } else {
        CLARA.get_or_init(paleta_clara)
    }
}

/// Troca o modo do tema e aplica as cores e medidas do protótipo aos componentes.
pub fn aplicar(escuro: bool, window: &mut Window, cx: &mut App) {
    Theme::change(
        if escuro {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        Some(window),
        cx,
    );
    let p = paleta(cx);
    Theme::update(cx, |t| {
        t.font_size = px(14.);
        t.radius = px(6.);
        t.radius_lg = px(12.);
        let k = &mut t.colors;
        k.background = p.fundo;
        k.foreground = p.texto;
        k.border = p.borda;
        k.input = p.borda;
        k.ring = p.destaque;
        k.caret = p.destaque;
        k.muted = p.superficie2;
        k.muted_foreground = p.apagado;
        k.popover = p.superficie;
        k.popover_foreground = p.texto;
        k.primary = p.destaque;
        k.primary_hover = p.destaque.opacity(0.9);
        k.primary_active = p.destaque.opacity(0.8);
        k.primary_foreground = p.sobre_destaque;
        k.button_primary = p.destaque;
        k.button_primary_hover = p.destaque.opacity(0.9);
        k.button_primary_active = p.destaque.opacity(0.8);
        k.button_primary_foreground = p.sobre_destaque;
        k.secondary = p.superficie;
        k.secondary_hover = p.superficie2;
        k.secondary_active = p.superficie2;
        k.secondary_foreground = p.texto;
        k.accent = p.superficie2;
        k.accent_foreground = p.texto;
        k.table = p.superficie;
        k.table_head = p.superficie2;
        k.table_head_foreground = p.texto;
        k.table_even = p.superficie;
        k.table_row_border = p.borda;
        k.selection = p.destaque.opacity(0.25);
        k.progress_bar = p.destaque;
        k.success = p.ok;
        k.warning = p.aviso;
        k.danger = p.erro;
    });
}
