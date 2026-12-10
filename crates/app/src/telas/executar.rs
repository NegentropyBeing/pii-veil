//! Etapa 4 — Executar: pasta e nome de cada saída (D24), escolha entre chave gerada e
//! senha quando há cifragem reversível (D17), e execução em segundo plano, com
//! progresso, sem travar a interface.

use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    radio::{Radio, RadioGroup},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pii_veil_nucleo::{NomeTecnica, Segredo};

use crate::janela::Janela;
use crate::paleta::paleta;
use crate::segredo;
use crate::textos::{t, tf};
use crate::ui::{self, Nivel};

/// Origem da chave da cifragem reversível (D17): gerada (padrão) ou senha.
pub struct EscolhaChave {
    pub senha: bool,
    pub campo_senha: Entity<InputState>,
    /// A senha repetida, como na linha de comando: um erro de digitação tornaria a
    /// reversão impossível.
    pub confirmacao: Entity<InputState>,
    _assinaturas: Vec<Subscription>,
}

impl EscolhaChave {
    pub fn nova(window: &mut Window, cx: &mut Context<Janela>) -> Self {
        let campo_senha = segredo::campo(t(cx, "chave_senha_placeholder"), window, cx);
        let confirmacao = segredo::campo(t(cx, "chave_confirmar_placeholder"), window, cx);
        // Redesenha o aviso de senha curta a cada tecla; a senha não é configuração.
        let ao_mudar = |_: &mut Janela, _, e: &InputEvent, cx: &mut Context<Janela>| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        };
        EscolhaChave {
            senha: false,
            _assinaturas: vec![
                cx.subscribe(&campo_senha, ao_mudar),
                cx.subscribe(&confirmacao, ao_mudar),
            ],
            campo_senha,
            confirmacao,
        }
    }

    pub fn atualizar_textos(&self, window: &mut Window, cx: &mut Context<Janela>) {
        let senha = t(cx, "chave_senha_placeholder");
        let repetir = t(cx, "chave_confirmar_placeholder");
        self.campo_senha
            .update(cx, |s, cx| s.set_placeholder(senha, window, cx));
        self.confirmacao
            .update(cx, |s, cx| s.set_placeholder(repetir, window, cx));
    }

    /// Escolhe entre senha e chave gerada; ao voltar à chave gerada, a senha digitada
    /// sai dos campos.
    pub fn escolher(&mut self, senha: bool, window: &mut Window, cx: &mut Context<Janela>) {
        self.senha = senha;
        if !senha {
            self.apagar(window, cx);
        }
    }

    /// Esvazia os campos de senha (depois do uso, ou ao voltar à chave gerada).
    pub fn apagar(&self, window: &mut Window, cx: &mut Context<Janela>) {
        segredo::apagar(&self.campo_senha, window, cx);
        segredo::apagar(&self.confirmacao, window, cx);
    }

    /// O segredo para o núcleo, ou a chave do texto de erro.
    pub fn segredo(&self, cx: &App) -> Result<Segredo, &'static str> {
        if !self.senha {
            return Ok(Segredo::GerarChave);
        }
        let senha = segredo::ler(&self.campo_senha, cx);
        if senha.is_empty() {
            return Err("erro_senha_vazia");
        }
        if *senha != *segredo::ler(&self.confirmacao, cx) {
            return Err("chave_senhas_diferentes");
        }
        Ok(Segredo::Senha(senha))
    }
}

impl Janela {
    /// Alguma coluna marcada usa cifragem reversível (precisa de chave).
    pub fn usa_cifra_reversivel(&self) -> bool {
        self.colunas
            .values()
            .any(|c| c.marcada && c.painel.tecnica() == NomeTecnica::CifraReversivel)
    }

    pub fn render_executar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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
        cartao = cartao.child(ui::nota(p, t(cx, "nota_receita")).mt(px(4.)));
        cartao = if self.usa_cifra_reversivel() {
            cartao.child(self.render_escolha_chave(rodando, window, cx))
        } else {
            cartao.child(ui::nota(p, t(cx, "sem_cifra")).mt(px(8.)))
        };
        if let Some(erro) = &self.erro {
            cartao = cartao.child(ui::aviso(p, Nivel::Erro).child(erro.clone()));
        }
        match self.progresso() {
            Some(fracao) => {
                let pct = (fracao * 100.).round() as u32;
                cartao = cartao.child(ui::barra_progresso(
                    p,
                    fracao,
                    tf(cx, "processando", &[("n", &pct.to_string())]),
                ));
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

    fn render_escolha_chave(
        &self,
        rodando: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = paleta(cx);
        let escolha = &self.escolha_chave;
        let curta =
            escolha.senha && segredo::caracteres(&escolha.campo_senha, cx) < segredo::SENHA_LONGA;
        v_flex()
            .mt(px(14.))
            .px(px(14.))
            .py(px(10.))
            .border_1()
            .border_color(p.borda)
            .rounded(px(8.))
            .child(
                h_flex()
                    .gap(px(6.))
                    .font_weight(FontWeight::BOLD)
                    .child(t(cx, "chave_titulo"))
                    .child(ui::dica("dica-chave", t(cx, "chave_dica"), cx)),
            )
            .child(
                RadioGroup::vertical("modo-chave")
                    .mt(px(6.))
                    .disabled(rodando)
                    .child(Radio::new("gerar").label(t(cx, "chave_gerar")))
                    .child(Radio::new("senha").label(t(cx, "chave_senha")))
                    .selected_index(Some(usize::from(escolha.senha)))
                    .on_click(cx.listener(|j, i: &usize, window, cx| {
                        j.escolha_chave.escolher(*i == 1, window, cx);
                        j.erro = None;
                        cx.notify();
                    })),
            )
            .when(escolha.senha, |d| {
                d.child(
                    v_flex()
                        .gap(px(6.))
                        .mt(px(8.))
                        .child(
                            Input::new(&escolha.campo_senha)
                                .mask_toggle()
                                .disabled(rodando),
                        )
                        .child(Input::new(&escolha.confirmacao).disabled(rodando))
                        .child(if curta {
                            ui::nota_aviso(p, t(cx, "chave_senha_aviso"))
                        } else {
                            ui::nota(p, t(cx, "chave_senha_aviso"))
                                .bg(p.ok_fundo)
                                .text_color(p.ok)
                        }),
                )
            })
    }
}
