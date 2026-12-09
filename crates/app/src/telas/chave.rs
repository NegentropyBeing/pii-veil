//! A chave gerada, exibida uma única vez (D17): janela sobre a tela, com botão de
//! copiar. A cópia sai da área de transferência depois de alguns segundos — só se ela
//! ainda estiver lá — e também ao fechar o app.

use std::time::Duration;

use gpui_kit::component::{
    Icon, IconName, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    notification::Notification,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pii_veil_nucleo::ChaveGerada;

use crate::area_transferencia::{self, Copia};
use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::{t, tf};
use crate::ui;

#[derive(Default)]
pub struct EstadoChave {
    /// A chave à espera de ser guardada; solta (e apagada da memória) ao fechar.
    exibida: Option<ChaveGerada>,
    /// O texto exibido, criado uma vez ao mostrar a chave (não a cada desenho) e solto
    /// junto com ela (D55: este texto do GPUI não pode ser apagado por nós).
    texto: Option<SharedString>,
    copiada: bool,
    /// Cópia na área de transferência que ainda precisa ser apagada.
    copia: Option<Copia>,
    _limpeza: Option<Task<()>>,
}

impl Janela {
    pub fn mostrar_chave(&mut self, chave: ChaveGerada) {
        self.chave.texto = Some(SharedString::from(chave.texto().to_string()));
        self.chave.exibida = Some(chave);
        self.chave.copiada = false;
    }

    fn copiar_chave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chave) = &self.chave.exibida else {
            return;
        };
        match area_transferencia::copiar(chave.texto(), cx) {
            Some(copia) => {
                self.chave.copia = Some(copia);
                self.chave.copiada = true;
                self.chave._limpeza = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_secs(area_transferencia::SEGUNDOS))
                        .await;
                    let _ = this.update(cx, |j, cx| j.apagar_copia(cx));
                }));
            }
            None => window.push_notification(Notification::error(t(cx, "chave_copia_falhou")), cx),
        }
        cx.notify();
    }

    /// Apaga a chave da área de transferência, se ela ainda estiver lá.
    pub fn apagar_copia(&mut self, cx: &mut Context<Self>) {
        if let Some(copia) = self.chave.copia.take() {
            area_transferencia::apagar_se_ainda(&copia, cx);
        }
        self.chave._limpeza = None;
    }

    fn guardei_chave(&mut self, cx: &mut Context<Self>) {
        // `ChaveGerada` apaga o texto da memória ao ser solta.
        self.chave.exibida = None;
        self.chave.texto = None;
        self.chave.copiada = false;
        cx.notify();
    }

    /// A janela da chave sobre a tela, enquanto ela não foi guardada.
    pub fn render_chave(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let texto = self.chave.texto.clone()?;
        let p = paleta(cx);
        let modal = v_flex()
            .id("modal-chave")
            .w_full()
            .max_w(px(560.))
            .gap(px(10.))
            .bg(p.superficie)
            .rounded(px(12.))
            .p(px(24.))
            .shadow(vec![BoxShadow {
                color: p.sombra,
                offset: point(px(0.), px(6.)),
                blur_radius: px(20.),
                spread_radius: px(0.),
                inset: false,
            }])
            .child(ui::h2(t(cx, "chave_modal_titulo")))
            .child(div().child(t(cx, "chave_modal_texto")))
            .child(
                div()
                    .font_family("Consolas")
                    .text_size(px(15.))
                    .border_1()
                    .border_color(p.borda)
                    .rounded(px(6.))
                    .p(px(12.))
                    .bg(p.superficie2)
                    .child(texto),
            )
            .child(
                h_flex()
                    .gap(px(10.))
                    .child(
                        Button::new("copiar-chave")
                            .outline()
                            .icon(Icon::new(IconName::Copy))
                            .label(t(cx, "chave_copiar"))
                            .on_click(cx.listener(|j, _, window, cx| j.copiar_chave(window, cx))),
                    )
                    .when(self.chave.copiada, |d| {
                        d.child(ui::pequeno(
                            p,
                            tf(
                                cx,
                                "chave_copiada",
                                &[("s", &area_transferencia::SEGUNDOS.to_string())],
                            ),
                        ))
                    }),
            )
            .child(
                h_flex().justify_end().mt(px(6.)).child(
                    Button::new("guardei-chave")
                        .primary()
                        .label(t(cx, "chave_guardei"))
                        .on_click(cx.listener(|j, _, _, cx| j.guardei_chave(cx))),
                ),
            );
        Some(
            div()
                .id("fundo-chave")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .bg(hsla(0., 0., 0., 0.45))
                .occlude()
                .child(modal)
                .into_any_element(),
        )
    }
}
