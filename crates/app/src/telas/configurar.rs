//! Etapa 3 — Configurar: um bloco expansível por coluna marcada, com técnica,
//! parâmetros e "antes → depois" (D36). A configuração vale para a coluna de mesmo nome
//! em todos os arquivos (D37, D50): cada coluna aparece uma vez, sob o primeiro arquivo
//! em que ocorre.

use std::rc::Rc;

use gpui_kit::component::{
    Icon, IconName, Sizable as _, button::Button, checkbox::Checkbox, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::erros::{self, nome_tipo};
use crate::janela::{Coluna, Janela};
use crate::paleta::paleta;
use crate::tecnicas;
use crate::telas::previa::motivo;
use crate::textos::{t, tf};
use crate::ui::{self, Opcao};

impl Janela {
    pub fn render_configurar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = paleta(cx);
        let mut cartao =
            ui::cartao(p)
                .child(
                    h_flex()
                        .justify_between()
                        .items_start()
                        .child(ui::h2(t(cx, "configurar_titulo")))
                        .child(
                            h_flex()
                                .gap(px(8.))
                                .child(
                                    Button::new("carregar-receita")
                                        .outline()
                                        .small()
                                        .label(t(cx, "carregar_receita"))
                                        .on_click(cx.listener(|j, _, window, cx| {
                                            j.carregar_receita(window, cx)
                                        })),
                                )
                                .child(
                                    Button::new("salvar-receita-config")
                                        .outline()
                                        .small()
                                        .label(t(cx, "salvar_receita"))
                                        .on_click(cx.listener(|j, _, window, cx| {
                                            j.salvar_receita(window, cx)
                                        })),
                                ),
                        ),
                )
                .child(ui::apagado(p, t(cx, "configurar_dica")));

        let mut vistos = std::collections::HashSet::new();
        for a in &self.arquivos {
            let nomes: Vec<String> = a
                .inspecao
                .colunas
                .iter()
                .map(|c| c.nome.clone())
                .filter(|n| self.colunas.get(n).is_some_and(|c| c.marcada))
                .filter(|n| vistos.insert(n.clone()))
                .collect();
            if nomes.is_empty() {
                continue;
            }
            cartao = cartao.child(ui::h3(a.nome()));
            for nome in nomes {
                let outros: Vec<String> = self
                    .arquivos
                    .iter()
                    .filter(|o| !std::ptr::eq(*o, a))
                    .filter(|o| o.inspecao.colunas.iter().any(|c| c.nome == nome))
                    .map(|o| o.nome())
                    .collect();
                let c = &self.colunas[&nome];
                let ligadas = self.ligadas(&nome, cx);
                cartao = cartao.child(self.render_bloco(&nome, c, &outros, &ligadas, cx));
            }
        }
        cartao.child(ui::pequeno(p, t(cx, "configurar_outras")).mt(px(12.)))
    }

    /// As outras colunas marcadas ligadas a esta (D37), como "arquivo › coluna".
    fn ligadas(&self, nome: &str, cx: &App) -> Vec<String> {
        let chave_de = |n: &str| {
            let c = self.colunas.get(n).filter(|c| c.marcada)?;
            c.painel.config(&c.contexto(n), cx).ligacao()
        };
        let Some(chave) = chave_de(nome) else {
            return Vec::new();
        };
        self.nomes_em_ordem()
            .into_iter()
            .filter(|n| n != nome && chave_de(n).as_ref() == Some(&chave))
            .map(|n| {
                let arquivo = self
                    .arquivos
                    .iter()
                    .find(|a| a.inspecao.colunas.iter().any(|c| c.nome == n))
                    .map(|a| a.nome())
                    .unwrap_or_default();
                format!("{arquivo} › {n}")
            })
            .collect()
    }

    fn render_bloco(
        &self,
        nome: &str,
        c: &Coluna,
        outros: &[String],
        ligadas: &[String],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = paleta(cx);
        let tecnica = c.painel.tecnica();
        let n = nome.to_string();
        let resumo = h_flex()
            .id(SharedString::from(format!("resumo-{nome}")))
            .gap(px(10.))
            .px(px(14.))
            .py(px(10.))
            .cursor_pointer()
            .when(c.aberta, |d| d.border_b_1().border_color(p.borda))
            .child(
                Icon::new(if c.aberta {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .small()
                .text_color(p.apagado),
            )
            .child(div().font_weight(FontWeight::BOLD).child(nome.to_string()))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(p.apagado)
                    .child(nome_tipo(cx, c.tipo)),
            )
            .when_some(c.suspeita, |d, s| {
                d.child(ui::etiqueta_pii(
                    p,
                    SharedString::from(format!("pii-{nome}")),
                    t(cx, "pii"),
                    motivo(cx, s.categoria),
                ))
            })
            .child(div().flex_1())
            .child(ui::chip(p, tecnicas::nome(cx, tecnica)))
            .on_click(cx.listener(move |j, _, _, cx| {
                if let Some(c) = j.colunas.get_mut(&n) {
                    c.aberta = !c.aberta;
                }
                cx.notify();
            }));

        let mut bloco = v_flex()
            .mt(px(8.))
            .border_1()
            .border_color(p.borda)
            .rounded(px(9.))
            .bg(p.superficie)
            .child(resumo);
        if c.aberta {
            bloco = bloco.child(self.render_corpo(nome, c, outros, ligadas, cx));
        }
        bloco
    }

    fn render_corpo(
        &self,
        nome: &str,
        c: &Coluna,
        outros: &[String],
        ligadas: &[String],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = paleta(cx);
        let ctx = tecnicas::Coluna {
            ligadas,
            ..c.contexto(nome)
        };
        let tecnica = c.painel.tecnica();
        let janela = cx.entity().downgrade();

        // Escolha da técnica: só as compatíveis com o tipo.
        let mut lista = tecnicas::oferecidas(c.tipo);
        if !lista.contains(&tecnica) {
            lista.push(tecnica);
        }
        let opcoes = lista
            .into_iter()
            .map(|tec| {
                let janela = janela.clone();
                let n = nome.to_string();
                // Cifragem reversível bloqueada (D19): aparece, mas não pode ser escolhida.
                let (rotulo, desabilitada) = tecnicas::cifra::opcao(tec, &ctx, cx)
                    .unwrap_or_else(|| (tecnicas::nome(cx, tec), false));
                Opcao {
                    rotulo,
                    marcada: tec == tecnica,
                    desabilitada,
                    ao_escolher: Rc::new(move |window, cx| {
                        let _ = janela.update(cx, |j, cx| j.trocar_tecnica(&n, tec, window, cx));
                    }),
                }
            })
            .collect();

        // Antes → depois com as 3 primeiras linhas, pelo próprio núcleo.
        let cfg = c.painel.config(&ctx, cx);
        let depois = pii_veil_nucleo::simular(&cfg, c.tipo, &c.amostra, self.semente_previa);
        let nulo = t(cx, "nulo");
        let valor = |v: &Option<String>, cor: Hsla| match v {
            Some(v) => div().text_color(cor).child(v.clone()),
            None => div().italic().text_color(p.apagado).child(nulo.clone()),
        };
        let mut tabela = v_flex().mt(px(12.)).text_size(px(12.5)).child(
            h_flex()
                .text_size(px(11.))
                .text_color(p.apagado)
                .child(div().w(px(220.)).child(t(cx, "antes")))
                .child(div().w(px(30.)))
                .child(div().child(t(cx, "depois"))),
        );
        let mut problema = None;
        match &depois {
            Ok(depois) => {
                for (antes, depois) in c.amostra.iter().zip(depois) {
                    tabela = tabela.child(
                        h_flex()
                            .py(px(3.))
                            .border_b_1()
                            .border_color(p.borda)
                            .child(div().w(px(220.)).child(valor(antes, p.texto)))
                            .child(div().w(px(30.)).text_color(p.apagado).child("→"))
                            .child(valor(depois, p.depois).font_weight(FontWeight::MEDIUM)),
                    );
                }
            }
            Err(e) => problema = Some(erros::mensagem(cx, e)),
        }

        let n = nome.to_string();
        v_flex()
            .px(px(16.))
            .pt(px(6.))
            .pb(px(14.))
            .child(
                Checkbox::new(SharedString::from(format!("tratar-{nome}")))
                    .label(t(cx, "tratar_coluna"))
                    .checked(true)
                    .on_click(
                        cx.listener(move |j, marcada: &bool, _, cx| j.marcar(&n, *marcada, cx)),
                    ),
            )
            .when(!outros.is_empty(), |d| {
                d.child(
                    ui::pequeno(p, tf(cx, "tambem_em", &[("arquivos", &outros.join(", "))]))
                        .mt(px(6.)),
                )
            })
            .child(
                ui::campo(
                    p,
                    h_flex().gap(px(6.)).child(t(cx, "tecnica")).child(ui::dica(
                        SharedString::from(format!("dica-tec-{nome}")),
                        tecnicas::dica(cx, tecnica),
                        cx,
                    )),
                )
                .child(h_flex().child(ui::escolha(
                    SharedString::from(format!("tecnica-{nome}")),
                    tecnicas::nome(cx, tecnica),
                    opcoes,
                ))),
            )
            .children(tecnicas::cifra::aviso_bloqueada(&ctx, cx))
            .child(c.painel.render(&ctx, cx))
            .when_some(problema, |d, msg| {
                d.child(
                    div()
                        .mt(px(6.))
                        .text_size(px(12.5))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(p.aviso_fundo)
                        .text_color(p.aviso)
                        .child(msg),
                )
            })
            .child(tabela)
    }
}
