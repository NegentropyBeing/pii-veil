//! Parâmetros da substituição por lógicas (D6, D14–D16, D45): nome fictício, CPF/CNPJ
//! com dígitos verificadores errados ou máscara customizada (com sugestão de
//! Inspecionar), e o interruptor "Consistente".

use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::Button,
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pii_veil_nucleo::{Categoria, ConfigColuna, NomeTecnica, Substituto, Tipo};

use super::{Coluna, Consistencia, Painel, ao_escolher, config_basica, entrada, valor};
use crate::janela::Janela;
use crate::paleta::paleta;
use crate::textos::t;
use crate::ui::{self, Opcao};

pub struct Substituicao {
    substituto: Substituto,
    mascara: Entity<InputState>,
    pub consistencia: Consistencia,
    _assinaturas: Vec<Subscription>,
}

fn extrair(p: &mut Painel) -> Option<&mut Substituicao> {
    match p {
        Painel::Substituicao(s) => Some(s),
        _ => None,
    }
}

/// Os substitutos possíveis para o tipo: nomes só em texto.
fn substitutos(tipo: Tipo) -> Vec<Substituto> {
    let mut v = vec![Substituto::Cpf, Substituto::Cnpj, Substituto::Mascara];
    if tipo == Tipo::Texto {
        v.insert(0, Substituto::Nome);
    }
    v
}

/// O substituto sugerido pelo motivo da suspeita de PII.
fn substituto_padrao(coluna: &Coluna) -> Substituto {
    match coluna.categoria {
        Some(Categoria::Cpf) => Substituto::Cpf,
        Some(Categoria::Cnpj) => Substituto::Cnpj,
        Some(Categoria::NomePessoa) if coluna.tipo == Tipo::Texto => Substituto::Nome,
        _ if coluna.mascara_sugerida.is_some() || coluna.tipo != Tipo::Texto => Substituto::Mascara,
        _ => Substituto::Nome,
    }
}

/// Máscara inicial de uma coluna inteira (Inspecionar só sugere em texto, D45): um `#`
/// por dígito do primeiro valor, sinal como literal.
fn mascara_de_inteiros(coluna: &Coluna) -> Option<String> {
    if coluna.tipo != Tipo::Inteiro {
        return None;
    }
    let v = coluna.amostra.iter().flatten().next()?;
    Some(
        v.trim()
            .chars()
            .map(|c| if c.is_ascii_digit() { '#' } else { c })
            .collect(),
    )
}

impl Substituicao {
    pub fn nova(
        cfg: Option<&ConfigColuna>,
        coluna: &Coluna,
        window: &mut Window,
        cx: &mut Context<Janela>,
    ) -> Self {
        let mascara_inicial = cfg
            .and_then(|c| c.mascara.clone())
            .or_else(|| coluna.mascara_sugerida.map(String::from))
            .or_else(|| mascara_de_inteiros(coluna))
            .unwrap_or_default();
        let (mascara, assinatura) = entrada(mascara_inicial, "#######A", window, cx);
        Substituicao {
            substituto: cfg
                .and_then(|c| c.substituto)
                .unwrap_or_else(|| substituto_padrao(coluna)),
            mascara,
            consistencia: Consistencia::nova(cfg),
            _assinaturas: vec![assinatura],
        }
    }

    pub fn config(&self, coluna: &Coluna, cx: &App) -> ConfigColuna {
        let mut c = config_basica(coluna.nome, NomeTecnica::Substituicao);
        c.substituto = Some(self.substituto);
        if self.substituto == Substituto::Mascara {
            // Sem aparar: espaços podem ser literais da máscara.
            let m = valor(&self.mascara, cx);
            c.mascara = (!m.is_empty()).then_some(m);
        }
        self.consistencia.aplicar(&mut c);
        c
    }

    pub fn render(&self, coluna: &Coluna, cx: &mut Context<Janela>) -> impl IntoElement {
        let p = paleta(cx);
        let nome = coluna.nome;
        let janela = cx.entity().downgrade();
        let id = |campo: &str| SharedString::from(format!("{campo}-{nome}"));
        let rotulo = |s: Substituto| match s {
            Substituto::Nome => "subst_nome",
            Substituto::Cpf => "subst_cpf",
            Substituto::Cnpj => "subst_cnpj",
            Substituto::Mascara => "subst_mascara",
        };
        let opcoes = substitutos(coluna.tipo)
            .into_iter()
            .map(|s| Opcao {
                rotulo: t(cx, rotulo(s)),
                marcada: self.substituto == s,
                desabilitada: false,
                ao_escolher: ao_escolher(&janela, nome, extrair, move |r| r.substituto = s),
            })
            .collect();

        let tipo_substituto = ui::campo(
            p,
            h_flex()
                .gap(px(6.))
                .child(t(cx, "tipo_substituto"))
                .when(self.substituto == Substituto::Nome, |d| {
                    d.child(ui::dica(id("dica-nome"), t(cx, "dica_nome"), cx))
                }),
        )
        .child(h_flex().child(ui::escolha(
            id("substituto"),
            t(cx, rotulo(self.substituto)),
            opcoes,
        )));

        let sugestao = coluna.mascara_sugerida.map(String::from);
        let mascara = self.mascara.clone();
        let janela = janela.clone();
        v_flex()
            .child(tipo_substituto)
            .when(self.substituto == Substituto::Mascara, |d| {
                d.child(
                    ui::campo(
                        p,
                        h_flex().gap(px(6.)).child(t(cx, "mascara")).child(ui::dica(
                            id("dica-mascara"),
                            t(cx, "dica_mascara"),
                            cx,
                        )),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .w(px(260.))
                                    .font_family("Consolas")
                                    .child(Input::new(&self.mascara).small()),
                            )
                            .child(
                                Button::new(id("sugerir"))
                                    .outline()
                                    .small()
                                    .label(t(cx, "sugerir_mascara"))
                                    .tooltip(if sugestao.is_some() {
                                        t(cx, "sugerir_mascara_dica")
                                    } else {
                                        t(cx, "sem_sugestao_mascara")
                                    })
                                    .disabled(sugestao.is_none())
                                    .on_click(move |_, window, cx| {
                                        if let Some(s) = &sugestao {
                                            mascara.update(cx, |m, cx| {
                                                m.set_value(s.clone(), window, cx)
                                            });
                                            // `set_value` não emite `Change`.
                                            let _ = janela.update(cx, |j, cx| j.config_mudou(cx));
                                        }
                                    }),
                            ),
                    ),
                )
                .child(ui::nota(p, t(cx, "mascara_nota")))
            })
            .child(self.consistencia.render(coluna, cx))
    }
}
