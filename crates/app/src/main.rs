//! App GPUI mínimo (issue #4): valida cedo que GPUI / gpui-kit roda no Windows 10 e 11 (D31).
//!
//! Uma janela com uma tabela de 100 mil linhas fictícias (rolagem virtual) e alternância
//! claro/escuro. As telas reais (D36) entram nas issues #11–#13.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, Theme, ThemeMode,
    button::Button,
    h_flex,
    table::{Column, DataTable, TableDelegate, TableState},
    v_flex,
};
use gpui_kit::*;

const LINHAS: usize = 100_000;

const COLUNAS: [(&str, &str, f32); 6] = [
    ("id", "id_paciente", 110.),
    ("nome", "nome", 220.),
    ("cpf", "cpf", 150.),
    ("nascimento", "nascimento", 120.),
    ("cidade", "cidade", 150.),
    ("salario", "salario", 110.),
];

const NOMES: [&str; 12] = [
    "Ana", "Bruno", "Camila", "Daniel", "Elaine", "Felipe", "Gabriela", "Henrique", "Isabela",
    "Jorge", "Larissa", "Marcelo",
];
const SOBRENOMES: [&str; 10] = [
    "Almeida", "Barbosa", "Cardoso", "Dias", "Ferreira", "Gomes", "Lopes", "Martins", "Ribeiro",
    "Santos",
];
const CIDADES: [&str; 8] = [
    "Campinas",
    "São Paulo",
    "Santos",
    "Sorocaba",
    "Jundiaí",
    "Ribeirão Preto",
    "Bauru",
    "Piracicaba",
];

/// Dados fictícios gerados sob demanda a partir do número da linha: nada é guardado em
/// memória, o que também exercita a rolagem virtual da tabela.
struct Ficticios;

fn misturar(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51afd7ed558ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
    x ^ (x >> 33)
}

impl Ficticios {
    fn texto(linha: usize, coluna: usize) -> String {
        let h = misturar(linha as u64 + 1);
        let n = |deslocamento: u32, m: u64| ((h >> deslocamento) % m) as usize;
        match coluna {
            0 => (100_000 + linha).to_string(),
            1 => format!("{} {}", NOMES[n(0, 12)], SOBRENOMES[n(8, 10)]),
            2 => format!(
                "{:03}.{:03}.{:03}-{:02}",
                n(12, 1000),
                n(22, 1000),
                n(32, 1000),
                n(42, 100)
            ),
            3 => format!(
                "{:02}/{:02}/{}",
                1 + n(50, 28),
                1 + n(55, 12),
                1940 + n(4, 65)
            ),
            4 => CIDADES[n(16, 8)].to_string(),
            _ => format!("{},{:02}", 1500 + n(20, 12000), n(30, 100)),
        }
    }
}

impl TableDelegate for Ficticios {
    fn columns_count(&self, _: &App) -> usize {
        COLUNAS.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        LINHAS
    }

    fn column(&self, coluna: usize, _: &App) -> Column {
        let (chave, titulo, largura) = COLUNAS[coluna];
        Column::new(chave, titulo).width(px(largura))
    }

    fn render_td(
        &mut self,
        linha: usize,
        coluna: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div().child(Self::texto(linha, coluna))
    }

    fn cell_label(&self, linha: usize, coluna: usize, _: &App) -> Option<SharedString> {
        Some(Self::texto(linha, coluna).into())
    }
}

struct Janela {
    tabela: Entity<TableState<Ficticios>>,
}

impl Janela {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tabela = cx.new(|cx| TableState::new(Ficticios, window, cx));
        Janela { tabela }
    }
}

impl Render for Janela {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let escuro = cx.theme().is_dark();
        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .child("pii·veil"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("Teste de janela · 100.000 linhas fictícias · rolagem virtual"),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("tema")
                            .small()
                            .label(if escuro {
                                "☀ Modo claro"
                            } else {
                                "☾ Modo noturno"
                            })
                            .on_click(cx.listener(|_, _, window, cx| {
                                let novo = if cx.theme().is_dark() {
                                    ThemeMode::Light
                                } else {
                                    ThemeMode::Dark
                                };
                                Theme::change(novo, Some(window), cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(DataTable::new(&self.tabela).stripe(true)),
            )
    }
}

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
            let bounds = Bounds::centered(None, size(px(1000.), px(640.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("pii-veil".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    // D29: na abertura, segue o tema do Windows.
                    Theme::sync_system_appearance(Some(window), cx);
                    cx.new(|cx| Janela::new(window, cx))
                },
            )
            .detach_and_log_err(cx);
        });
}
