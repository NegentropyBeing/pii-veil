//! App GPUI do pii-veil (D28, D36): o assistente Abrir → Prévia → Configurar →
//! Executar → Relatório sobre o núcleo, em português ou inglês, claro ou escuro.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod area_transferencia;
mod erros;
mod janela;
mod paleta;
mod preferencias;
mod segredo;
mod tecnicas;
mod telas;
mod textos;
mod ui;

use std::path::PathBuf;

use gpui_kit::*;

use crate::janela::{Janela, definir_idioma};
use crate::preferencias::{Preferencias, Tema, idioma_do_sistema};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let preferencias = Preferencias::carregar();
            // D30: idioma escolhido à mão; senão, o do Windows.
            definir_idioma(preferencias.idioma.unwrap_or_else(idioma_do_sistema), cx);
            let bounds = Bounds::centered(None, size(px(1100.), px(780.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("pii-veil".into()),
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(720.), px(520.))),
                    ..Default::default()
                },
                cx,
                move |window, cx| {
                    // D29: tema escolhido à mão; senão, o do Windows.
                    let escuro = match preferencias.tema {
                        Some(tema) => tema == Tema::Escuro,
                        None => matches!(
                            window.appearance(),
                            WindowAppearance::Dark | WindowAppearance::VibrantDark
                        ),
                    };
                    paleta::aplicar(escuro, window, cx);
                    // Arquivos passados na linha de comando ("Abrir com") já entram abertos.
                    let caminhos: Vec<PathBuf> =
                        std::env::args_os().skip(1).map(PathBuf::from).collect();
                    cx.new(|cx| {
                        let mut janela = Janela::new(preferencias, window, cx);
                        if !caminhos.is_empty() {
                            janela.abrir(caminhos, window, cx);
                        }
                        janela
                    })
                },
            )
            .detach_and_log_err(cx);
        });
}
