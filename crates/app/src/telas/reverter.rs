//! Modo Reverter (D23, histórias 53–55): arquivo(s) tratado(s) + receita + chave ou
//! senha → originais. Mostra antes quais colunas são recuperáveis; segredo errado é
//! recusado sem gravar nada.

use std::path::{Path, PathBuf};

use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pii_veil_nucleo::{
    ArquivoEntrada, Erro, Idioma, ModoChave, NomeTecnica, Opcoes, Receita, Relatorio, Segredo,
    ValoresCurtos,
};

use crate::erros;
use crate::janela::{Execucao, Janela, nome_arquivo};
use crate::paleta::paleta;
use crate::segredo;
use crate::tecnicas;
use crate::textos::{idioma, t, texto, tf};
use crate::ui::{self, Nivel};

pub struct Reversao {
    pub arquivos: Vec<PathBuf>,
    pub receita: Option<(PathBuf, Receita)>,
    pub segredo: Entity<InputState>,
    pub pasta: Entity<InputState>,
    pub resultado: Option<Result<Relatorio, SharedString>>,
    _assinaturas: Vec<Subscription>,
}

impl Reversao {
    pub fn nova(window: &mut Window, cx: &mut Context<Janela>) -> Self {
        let segredo = segredo::campo(t(cx, "rev_chave_placeholder"), window, cx);
        let pasta = cx.new(|cx| InputState::new(window, cx).placeholder(t(cx, "rev_pasta_padrao")));
        let ao_mudar = |j: &mut Janela, _, e: &InputEvent, cx: &mut Context<Janela>| {
            if matches!(e, InputEvent::Change) {
                j.reversao.resultado = None;
                cx.notify();
            }
        };
        Reversao {
            _assinaturas: vec![
                cx.subscribe(&segredo, ao_mudar),
                cx.subscribe(&pasta, ao_mudar),
            ],
            arquivos: Vec::new(),
            receita: None,
            segredo,
            pasta,
            resultado: None,
        }
    }

    pub fn atualizar_textos(&self, window: &mut Window, cx: &mut Context<Janela>) {
        let chave = t(cx, "rev_chave_placeholder");
        let pasta = t(cx, "rev_pasta_padrao");
        self.segredo
            .update(cx, |s, cx| s.set_placeholder(chave, window, cx));
        self.pasta
            .update(cx, |s, cx| s.set_placeholder(pasta, window, cx));
    }

    fn modo(&self) -> Option<ModoChave> {
        self.receita
            .as_ref()
            .and_then(|(_, r)| r.cifra.as_ref())
            .map(|c| c.modo)
    }

    fn tem_reversiveis(&self) -> bool {
        self.receita.as_ref().is_some_and(|(_, r)| {
            r.colunas
                .iter()
                .any(|c| c.tecnica == NomeTecnica::CifraReversivel)
        })
    }
}

/// Nome do arquivo restaurado: `pacientes_tratado.csv` → `pacientes_restaurado.csv`
/// (o sufixo do tratamento, em qualquer idioma, sai; entra o do idioma atual).
fn nome_restaurado(cx: &App, tratado: &Path) -> String {
    let radical = tratado.file_stem().unwrap_or_default().to_string_lossy();
    let original = [Idioma::Pt, Idioma::En]
        .iter()
        .find_map(|i| radical.strip_suffix(&format!("_{}", texto(*i, "sufixo"))))
        .unwrap_or(&radical);
    let sufixo = t(cx, "sufixo_restaurado");
    match tratado.extension() {
        Some(ext) => format!("{original}_{sufixo}.{}", ext.to_string_lossy()),
        None => format!("{original}_{sufixo}"),
    }
}

/// A receita gravada pelo Executar ao lado do arquivo tratado.
fn receita_ao_lado(tratado: &Path) -> Option<PathBuf> {
    let mut nome = tratado.file_stem()?.to_os_string();
    nome.push(".receita.toml");
    let caminho = tratado.with_file_name(nome);
    caminho.is_file().then_some(caminho)
}

impl Janela {
    fn escolher_tratados(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(caminhos))) = rx.await {
                let _ = this.update_in(cx, |j, window, cx| {
                    let r = &mut j.reversao;
                    for c in caminhos {
                        if !r.arquivos.contains(&c) {
                            r.arquivos.push(c);
                        }
                    }
                    r.resultado = None;
                    if r.receita.is_none()
                        && let Some(receita) = r.arquivos.iter().find_map(|a| receita_ao_lado(a))
                    {
                        j.carregar_receita_reverter(receita, window, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn procurar_receita_reverter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(caminhos))) = rx.await
                && let Some(caminho) = caminhos.into_iter().next()
            {
                let _ = this.update_in(cx, |j, window, cx| {
                    j.carregar_receita_reverter(caminho, window, cx)
                });
            }
        })
        .detach();
    }

    fn carregar_receita_reverter(
        &mut self,
        caminho: PathBuf,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let r = &mut self.reversao;
        r.resultado = None;
        match Receita::carregar(&caminho) {
            Ok(receita) => r.receita = Some((caminho, receita)),
            Err(e) => {
                r.receita = None;
                r.resultado = Some(Err(erros::mensagem(cx, &e)));
            }
        }
        cx.notify();
    }

    fn reverter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.execucao.is_some() {
            return;
        }
        let r = &self.reversao;
        let Some((_, receita)) = r.receita.as_ref().filter(|_| !r.arquivos.is_empty()) else {
            self.reversao.resultado = Some(Err(t(cx, "rev_selecione")));
            cx.notify();
            return;
        };
        let receita = receita.clone();
        // Lido direto para memória apagada ao sair de escopo; vai para a thread da
        // reversão e é solto lá.
        let lido = segredo::ler(&r.segredo, cx);
        let segredo = match self.reversao.modo() {
            None => Err(Erro::ReceitaSemCifra),
            Some(_) if lido.is_empty() => Err(Erro::SegredoAusente),
            Some(ModoChave::Chave) => Ok(Segredo::Chave(lido)),
            Some(ModoChave::Senha) => Ok(Segredo::Senha(lido)),
        };
        let segredo = match segredo {
            Ok(s) => s,
            Err(e) => {
                self.reversao.resultado = Some(Err(erros::mensagem(cx, &e)));
                cx.notify();
                return;
            }
        };
        let entradas: Vec<ArquivoEntrada> = r
            .arquivos
            .iter()
            .map(|a| ArquivoEntrada::new(a).com_saida(nome_restaurado(cx, a)))
            .collect();
        let pasta = r.pasta.read(cx).value().trim().to_string();
        let (execucao, progresso) = Execucao::iniciar(cx);
        let opcoes = Opcoes {
            pasta_saida: (!pasta.is_empty()).then(|| PathBuf::from(pasta)),
            progresso: Some(progresso),
            idioma: idioma(cx),
            segredo,
            ..Opcoes::default()
        };
        self.reversao.resultado = None;
        let tarefa =
            cx.background_spawn(
                async move { pii_veil_nucleo::reverter(&receita, &entradas, &opcoes) },
            );
        cx.spawn_in(window, async move |this, cx| {
            let resultado = tarefa.await;
            let _ = this.update_in(cx, |j, window, cx| j.fim_reversao(resultado, window, cx));
        })
        .detach();
        self.execucao = Some(execucao);
        cx.notify();
    }

    fn fim_reversao(
        &mut self,
        resultado: Result<Relatorio, Erro>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.execucao = None;
        self.reversao.resultado = Some(match resultado {
            Ok(rel) => {
                // Usado: o segredo sai do campo.
                segredo::apagar(&self.reversao.segredo, window, cx);
                Ok(rel)
            }
            Err(e) => Err(erros::mensagem(cx, &e)),
        });
        cx.notify();
    }

    pub fn render_reverter(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = paleta(cx);
        let rodando = self.execucao.is_some();
        let r = &self.reversao;

        // Arquivos tratados.
        let mut lista = v_flex().gap(px(4.));
        if r.arquivos.is_empty() {
            lista = lista.child(ui::pequeno(p, t(cx, "rev_nenhum_arquivo")));
        }
        for (i, a) in r.arquivos.iter().enumerate() {
            lista = lista.child(
                h_flex()
                    .gap(px(8.))
                    .child(ui::codigo(p, nome_arquivo(a)))
                    .child(
                        Button::new(("remover-tratado", i))
                            .ghost()
                            .xsmall()
                            .label(t(cx, "remover"))
                            .disabled(rodando)
                            .on_click(cx.listener(move |j, _, _, cx| {
                                if i < j.reversao.arquivos.len() {
                                    j.reversao.arquivos.remove(i);
                                }
                                j.reversao.resultado = None;
                                cx.notify();
                            })),
                    ),
            );
        }
        let mut cartao = ui::cartao(p)
            .child(ui::h2(t(cx, "reverter_titulo")))
            .child(ui::apagado(p, t(cx, "reverter_dica")))
            .child(
                ui::campo(p, t(cx, "rev_arquivos")).child(lista).child(
                    h_flex().mt(px(4.)).child(
                        Button::new("escolher-tratados")
                            .outline()
                            .small()
                            .label(t(cx, "rev_escolher_arquivos"))
                            .disabled(rodando)
                            .on_click(
                                cx.listener(|j, _, window, cx| j.escolher_tratados(window, cx)),
                            ),
                    ),
                ),
            );

        // Receita e colunas recuperáveis.
        let mut receita = ui::campo(
            p,
            h_flex()
                .gap(px(6.))
                .child(t(cx, "rev_receita"))
                .child(ui::dica("dica-receita-rev", t(cx, "rev_receita_dica"), cx)),
        )
        .child(
            h_flex()
                .gap(px(10.))
                .child(
                    Button::new("carregar-receita-rev")
                        .outline()
                        .small()
                        .label(t(cx, "carregar_receita"))
                        .disabled(rodando)
                        .on_click(
                            cx.listener(|j, _, window, cx| j.procurar_receita_reverter(window, cx)),
                        ),
                )
                .when_some(r.receita.as_ref(), |d, (caminho, _)| {
                    d.child(
                        h_flex()
                            .gap(px(4.))
                            .text_color(p.ok)
                            .child(Icon::new(IconName::Check).small())
                            .child(ui::codigo(p, nome_arquivo(caminho))),
                    )
                }),
        );
        if let Some((_, rec)) = &r.receita {
            let mut tabela = v_flex().mt(px(8.)).text_size(px(13.)).child(
                h_flex()
                    .py(px(6.))
                    .border_b_1()
                    .border_color(p.borda)
                    .font_weight(FontWeight::BOLD)
                    .child(div().w(px(200.)).flex_none().child(t(cx, "coluna")))
                    .child(div().w(px(200.)).flex_none().child(t(cx, "tecnica")))
                    .child(div().flex_1()),
            );
            for c in &rec.colunas {
                let recuperavel = c.tecnica == NomeTecnica::CifraReversivel;
                let curtos_redigidos =
                    recuperavel && c.valores_curtos == Some(ValoresCurtos::Redigir);
                tabela = tabela.child(
                    h_flex()
                        .py(px(6.))
                        .gap(px(8.))
                        .border_b_1()
                        .border_color(p.borda)
                        .child(
                            h_flex()
                                .w(px(200.))
                                .flex_none()
                                .child(ui::codigo(p, c.nome.clone())),
                        )
                        .child(
                            div()
                                .w(px(192.))
                                .flex_none()
                                .child(tecnicas::nome(cx, c.tecnica)),
                        )
                        .child(ui::selo(
                            p,
                            t(
                                cx,
                                if recuperavel {
                                    "rev_recuperavel"
                                } else {
                                    "rev_nao_recuperavel"
                                },
                            ),
                            recuperavel,
                        ))
                        .when(curtos_redigidos, |d| {
                            d.child(ui::pequeno(p, t(cx, "rev_curtos_redigidos")))
                        }),
                );
            }
            receita = receita.child(tabela);
            if !r.tem_reversiveis() {
                receita =
                    receita.child(ui::aviso(p, Nivel::Aviso).child(t(cx, "rev_nada_a_recuperar")));
            } else if rec.cifra.is_none() {
                receita = receita.child(
                    ui::aviso(p, Nivel::Erro).child(erros::mensagem(cx, &Erro::ReceitaSemCifra)),
                );
            }
        }
        cartao = cartao.child(receita);

        // Chave ou senha, conforme a receita.
        let rotulo = match r.modo() {
            Some(ModoChave::Chave) => "rev_chave",
            Some(ModoChave::Senha) => "rev_senha",
            None => "rev_chave_ou_senha",
        };
        cartao = cartao
            .child(
                ui::campo(p, t(cx, rotulo))
                    .child(Input::new(&r.segredo).mask_toggle().disabled(rodando)),
            )
            .child(
                ui::campo(p, t(cx, "pasta_destino")).child(Input::new(&r.pasta).disabled(rodando)),
            );

        match &r.resultado {
            Some(Ok(rel)) => {
                let saidas: Vec<String> = rel
                    .arquivos
                    .iter()
                    .map(|a| nome_arquivo(&a.saida))
                    .collect();
                let pasta = rel
                    .arquivos
                    .first()
                    .and_then(|a| a.saida.parent())
                    .map(Path::to_path_buf)
                    .unwrap_or_default();
                let mut aviso = ui::aviso(p, Nivel::Ok).child(
                    h_flex()
                        .gap(px(10.))
                        .justify_between()
                        .child(div().flex_1().min_w_0().child(format!(
                            "✓ {}",
                            tf(cx, "rev_sucesso", &[("arquivos", &saidas.join(", "))])
                        )))
                        .child(
                            Button::new("abrir-pasta-rev")
                                .ghost()
                                .small()
                                .label(t(cx, "abrir_pasta"))
                                .on_click(move |_, _, cx| cx.open_with_system(&pasta)),
                        ),
                );
                for a in &rel.arquivos {
                    let arquivo = nome_arquivo(&a.entrada);
                    if !a.nao_recuperaveis.is_empty() {
                        aviso = aviso.child(ui::pequeno(
                            p,
                            tf(
                                cx,
                                "rev_nao_recuperaveis",
                                &[
                                    ("arquivo", &arquivo),
                                    ("colunas", &a.nao_recuperaveis.join(", ")),
                                ],
                            ),
                        ));
                    }
                    if !a.ausentes.is_empty() {
                        aviso = aviso.child(ui::pequeno(
                            p,
                            tf(
                                cx,
                                "rev_ausentes",
                                &[("arquivo", &arquivo), ("colunas", &a.ausentes.join(", "))],
                            ),
                        ));
                    }
                }
                cartao = cartao.child(aviso);
            }
            Some(Err(msg)) => cartao = cartao.child(ui::aviso(p, Nivel::Erro).child(msg.clone())),
            None => {}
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
                let pronto = !r.arquivos.is_empty() && r.tem_reversiveis();
                cartao = cartao.child(
                    h_flex().mt(px(12.)).child(
                        Button::new("reverter")
                            .primary()
                            .large()
                            .icon(Icon::new(IconName::Undo))
                            .label(t(cx, "rev_botao"))
                            .disabled(!pronto)
                            .on_click(cx.listener(|j, _, window, cx| j.reverter(window, cx))),
                    ),
                );
            }
        }
        div().pt(px(10.)).child(cartao)
    }
}
